
// SPDX-License-Identifier: GPL-3.0-or-later
use std::sync::{Arc, Mutex};

use anyhow::{bail, Result};
use futures_lite::{future, StreamExt};
use zbus::message::Type as MessageType;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CandidateState {
    pub preedit: String,
    pub preedit_visible: bool,
    pub candidates: Vec<String>,
    /// Original fcitx lookup-table index for each visible candidate (mode or
    /// annotation-only entries are dropped from `candidates`).
    pub orig: Vec<i32>,
    pub labels: Vec<String>,
    pub cursor: i32,
    pub has_prev: bool,
    pub has_next: bool,
    pub table_visible: bool,
    pub enabled: bool,
    pub aux: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PanelEvent {
    Updated(CandidateState),
    Error(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelRequest {
    Select(i32),
    PageUp,
    PageDown,
}

pub struct Kimpanel {
    requests: async_channel::Sender<PanelRequest>,
    _thread: std::thread::JoinHandle<()>,
}

impl Kimpanel {
    /// Spawns the kimpanel DBus service thread.
    pub fn spawn(on_event: impl Fn(PanelEvent) + Send + Sync + 'static) -> Self {
        let (requests_tx, requests_rx) = async_channel::bounded(64);
        let on_event: EventCallback = Arc::new(on_event);

        let thread_on_event = on_event.clone();
        let thread = std::thread::Builder::new()
            .name("duodeck-kimpanel".into())
            .spawn(move || loop {
                // The panel name or connection can be lost (another instance,
                // a bus hiccup); fcitx then drops the kimpanel and keeps its
                // own window. Re-register and announce the panel again.
                match zbus::block_on(run(requests_rx.clone(), thread_on_event.clone())) {
                    Ok(()) => break,
                    Err(err) => {
                        (thread_on_event.as_ref())(PanelEvent::Error(format!("{err:#}")));
                        std::thread::sleep(std::time::Duration::from_millis(700));
                    }
                }
            })
            .expect("failed to spawn duodeck-kimpanel thread");

        Self {
            requests: requests_tx,
            _thread: thread,
        }
    }

    pub fn request(&self, r: PanelRequest) {
        if let Err(err) = self.requests.send_blocking(r) {
            log::warn!("failed to send kimpanel request: {err}");
        }
    }
}

type EventCallback = Arc<dyn Fn(PanelEvent) + Send + Sync + 'static>;

struct Impanel2 {
    state: Arc<Mutex<CandidateState>>,
    on_event: EventCallback,
}

#[zbus::interface(name = "org.kde.impanel2")]
impl Impanel2 {
    #[zbus(name = "SetLookupTable")]
    async fn set_lookup_table(
        &self,
        labels: Vec<String>,
        texts: Vec<String>,
        _attrs: Vec<String>,
        has_prev: bool,
        has_next: bool,
        cursor: i32,
        _layout: i32,
    ) {
        log::debug!(
            "kimpanel: SetLookupTable labels={} texts={} attrs={} prev={has_prev} next={has_next} cursor={cursor} first={:?}",
            labels.len(),
            texts.len(),
            _attrs.len(),
            texts.first()
        );
        let snapshot = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            apply_lookup_table(&mut state, labels, texts, has_prev, has_next, cursor);
            state.clone()
        };

        (self.on_event.as_ref())(PanelEvent::Updated(snapshot));
    }

    #[zbus(name = "SetSpotRect")]
    async fn set_spot_rect(&self, _x: i32, _y: i32, _w: i32, _h: i32) {}

    #[zbus(name = "SetRelativeSpotRect")]
    async fn set_relative_spot_rect(&self, _x: i32, _y: i32, _w: i32, _h: i32) {}

    #[zbus(name = "SetRelativeSpotRectV2")]
    async fn set_relative_spot_rect_v2(
        &self,
        _x: i32,
        _y: i32,
        _w: i32,
        _h: i32,
        _scale: f64,
    ) {
    }
}

pub fn apply_lookup_table(
    state: &mut CandidateState,
    labels: Vec<String>,
    texts: Vec<String>,
    has_prev: bool,
    has_next: bool,
    cursor: i32,
) {
    state.labels = labels;
    let (shown, orig) = visible_candidates(&texts);
    state.candidates = shown;
    state.orig = orig;
    state.has_prev = has_prev;
    state.has_next = has_next;
    state.cursor = cursor;
}

/// Display text for a lookup-table entry, or None when the entry is only an
/// input-mode/annotation chip ("[ひらがな]", "[全]", "[アルファベット]").
/// Annotations trailing a real candidate ("亞 [亜の旧字体]") are dropped.
pub fn clean_candidate(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.starts_with('[') {
        return None;
    }
    let mut out = String::new();
    let mut depth = 0usize;
    for ch in trimmed.chars() {
        match ch {
            '[' => depth += 1,
            ']' => depth = depth.saturating_sub(1),
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    let out = out.trim().to_string();
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn visible_candidates(texts: &[String]) -> (Vec<String>, Vec<i32>) {
    let mut shown = Vec::with_capacity(texts.len());
    let mut orig = Vec::with_capacity(texts.len());
    for (index, text) in texts.iter().enumerate() {
        if let Some(clean) = clean_candidate(text) {
            shown.push(clean);
            orig.push(index as i32);
        }
    }
    (shown, orig)
}

enum Incoming {
    Request(std::result::Result<PanelRequest, async_channel::RecvError>),
    Signal(Option<std::result::Result<zbus::Message, zbus::Error>>),
}

async fn run(
    requests: async_channel::Receiver<PanelRequest>,
    on_event: EventCallback,
) -> Result<()> {
    let connection = zbus::Connection::session().await?;

    let state = Arc::new(Mutex::new(CandidateState::default()));

    let iface = Impanel2 {
        state: state.clone(),
        on_event: on_event.clone(),
    };
    connection
        .object_server()
        .at("/org/kde/impanel", iface)
        .await?;

    let reply = connection
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "RequestName",
            &("org.kde.impanel", 4u32),
        )
        .await?;

    let request_name_reply = reply.body().deserialize::<u32>()?;
    // 1 = primary owner, 4 = already the owner; 2/3 mean another panel has it,
    // so retry rather than giving up on the IME for the whole session.
    if request_name_reply != 1 && request_name_reply != 4 {
        bail!(
            "failed to acquire org.kde.impanel (RequestName reply {request_name_reply})"
        );
    }

    connection
        .emit_signal(
            None::<()>,
            "/org/kde/impanel",
            "org.kde.impanel",
            "PanelCreated",
            &(),
        )
        .await?;
    connection
        .emit_signal(
            None::<()>,
            "/org/kde/impanel",
            "org.kde.impanel2",
            "PanelCreated2",
            &(),
        )
        .await?;

    let rule = zbus::MatchRule::builder()
        .msg_type(MessageType::Signal)
        .interface("org.kde.kimpanel.inputmethod")?
        .path("/kimpanel")?
        .build();

    let mut signals = zbus::MessageStream::for_match_rule(rule, &connection, Some(64)).await?;

    loop {
        let req = async { Incoming::Request(requests.recv().await) };
        let sig = async { Incoming::Signal(signals.next().await) };

        match future::or(req, sig).await {
            Incoming::Request(Ok(request)) => {
                handle_request(&connection, request).await?;
            }
            Incoming::Request(Err(_)) => break,
            Incoming::Signal(Some(Ok(message))) => {
                process_signal_message(&state, &on_event, &message);
            }
            Incoming::Signal(Some(Err(err))) => {
                log::warn!("kimpanel signal stream error: {err}");
            }
            Incoming::Signal(None) => break,
        }
    }

    Ok(())
}

async fn handle_request(connection: &zbus::Connection, request: PanelRequest) -> Result<()> {
    match request {
        PanelRequest::Select(index) => {
            connection
                .emit_signal(
                    None::<()>,
                    "/org/kde/impanel",
                    "org.kde.impanel",
                    "SelectCandidate",
                    &(index,),
                )
                .await?;
        }
        PanelRequest::PageUp => {
            connection
                .emit_signal(
                    None::<()>,
                    "/org/kde/impanel",
                    "org.kde.impanel",
                    "LookupTablePageUp",
                    &(),
                )
                .await?;
        }
        PanelRequest::PageDown => {
            connection
                .emit_signal(
                    None::<()>,
                    "/org/kde/impanel",
                    "org.kde.impanel",
                    "LookupTablePageDown",
                    &(),
                )
                .await?;
        }
    }

    Ok(())
}

fn process_signal_message(
    state: &Arc<Mutex<CandidateState>>,
    on_event: &EventCallback,
    message: &zbus::Message,
) {
    let header = message.header();

    if header.interface().map(|name| name.as_str()) != Some("org.kde.kimpanel.inputmethod") {
        return;
    }
    if header.path().map(|path| path.as_str()) != Some("/kimpanel") {
        return;
    }

    let member = match header.member() {
        Some(member) => member.as_str(),
        None => return,
    };

    match handle_signal(state, member, &message.body()) {
        Ok(true) => {
            let snapshot = clone_state(state);
            (on_event.as_ref())(PanelEvent::Updated(snapshot));
        }
        Ok(false) => {}
        Err(err) => log::warn!("failed to parse kimpanel signal {member}: {err:#}"),
    }
}

fn handle_signal(
    state: &Arc<Mutex<CandidateState>>,
    member: &str,
    body: &zbus::message::Body,
) -> Result<bool> {
    match member {
        "ShowPreedit" => {
            let visible = body.deserialize::<bool>()?;
            update_state(state, |state| {
                state.preedit_visible = visible;
            });
            Ok(true)
        }
        "UpdatePreeditText" => {
            log::debug!("kimpanel: UpdatePreeditText");
            let (text, _attr) = body.deserialize::<(String, String)>()?;
            update_state(state, |state| {
                state.preedit = text;
            });
            Ok(true)
        }
        "UpdatePreeditCaret" => {
            let _caret = body.deserialize::<i32>()?;
            Ok(false)
        }
        "ShowLookupTable" => {
            let visible = body.deserialize::<bool>()?;
            update_state(state, |state| {
                // Do not clear the list here: fcitx sends the hide for the
                // prediction table around the same moment as the conversion
                // table, and clearing wiped the fresh candidates (Space looked
                // like it did nothing until pressed twice). An empty
                // SetLookupTable clears them instead.
                state.table_visible = visible;
            });
            Ok(true)
        }
        "UpdateLookupTableCursor" => {
            let cursor = body.deserialize::<i32>()?;
            update_state(state, |state| {
                state.cursor = cursor;
            });
            Ok(true)
        }
        "ShowAux" => {
            let visible = body.deserialize::<bool>()?;
            if !visible {
                update_state(state, |state| {
                    state.aux.clear();
                });
            }
            Ok(true)
        }
        "UpdateAux" => {
            let (text, _attr) = body.deserialize::<(String, String)>()?;
            update_state(state, |state| {
                state.aux = text;
            });
            Ok(true)
        }
        "Enable" => {
            let enabled = body.deserialize::<bool>()?;
            update_state(state, |state| {
                state.enabled = enabled;
            });
            Ok(true)
        }
        "RegisterProperties" => {
            let _properties = body.deserialize::<Vec<String>>()?;
            Ok(false)
        }
        "UpdateProperty" => {
            let _property = body.deserialize::<String>()?;
            Ok(false)
        }
        _ => Ok(false),
    }
}

fn update_state(
    state: &Arc<Mutex<CandidateState>>,
    update: impl FnOnce(&mut CandidateState),
) {
    let mut state = state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    update(&mut state);
}

fn clone_state(state: &Arc<Mutex<CandidateState>>) -> CandidateState {
    state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_lookup_table_updates_candidate_fields() {
        let mut state = CandidateState {
            preedit: "hello".to_string(),
            table_visible: true,
            ..CandidateState::default()
        };

        apply_lookup_table(
            &mut state,
            vec!["1".to_string(), "2".to_string()],
            vec!["a".to_string(), "b".to_string()],
            true,
            false,
            1,
        );

        assert_eq!(state.labels, vec!["1", "2"]);
        assert_eq!(state.candidates, vec!["a", "b"]);
        assert_eq!(state.orig, vec![0, 1]);
        assert!(state.has_prev);
        assert!(!state.has_next);
        assert_eq!(state.cursor, 1);
        assert_eq!(state.preedit, "hello");
        assert!(state.table_visible);
    }

    #[test]
    fn annotations_are_stripped_from_real_candidates() {
        assert_eq!(
            clean_candidate("亞 [亜の旧字体]").as_deref(),
            Some("亞")
        );
        assert_eq!(clean_candidate(" 蛙 ").as_deref(), Some("蛙"));
        assert_eq!(clean_candidate("[ひらがな]"), None);
        assert_eq!(clean_candidate("[全] アルファベット"), None);
        assert_eq!(clean_candidate("[]"), None);
    }

    #[test]
    fn hidden_entries_keep_their_original_index() {
        let texts = vec![
            "[ひらがな]".to_string(),
            "愛".to_string(),
            "[全] ア".to_string(),
            "ああ [ひらがな]".to_string(),
        ];
        let (shown, orig) = visible_candidates(&texts);
        assert_eq!(shown, vec!["愛", "ああ"]);
        assert_eq!(orig, vec![1, 3]);
    }

    #[test]
    fn apply_lookup_table_replaces_old_values() {
        let mut state = CandidateState {
            labels: vec!["old-label".to_string()],
            candidates: vec!["old-candidate".to_string()],
            has_prev: true,
            has_next: true,
            cursor: -1,
            ..CandidateState::default()
        };

        apply_lookup_table(
            &mut state,
            Vec::new(),
            vec!["new-candidate".to_string()],
            false,
            false,
            0,
        );

        assert!(state.labels.is_empty());
        assert_eq!(state.candidates, vec!["new-candidate"]);
        assert!(!state.has_prev);
        assert!(!state.has_next);
        assert_eq!(state.cursor, 0);
    }
}
