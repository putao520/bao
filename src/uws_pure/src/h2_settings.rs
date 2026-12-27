//! Per-WebViewId HTTP/2 SETTINGS injection surface.
//!
//! Mirrors [`crate::bao_stealth::Http2Fingerprint`] shapes so the prototype can be
//! compared against the Chromium wire oracle one-to-one. All profile data is carried
//! as JSON-serializable struct fields — no hand-rolled grammar.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

/// Opaque WebView identifier (mirrors servo `WebViewId` usage in the stealth wire
/// registry: per-WebViewId stealth TLS/H2 configuration).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WebViewId(pub u64);

impl From<u64> for WebViewId {
    fn from(id: u64) -> Self {
        WebViewId(id)
    }
}

impl WebViewId {
    pub fn new(id: u64) -> Self {
        WebViewId(id)
    }
    pub fn id(&self) -> u64 {
        self.0
    }
}

/// PRIORITY frame emission mode (REQ-STL-002-C3) — reused in H2 profile parity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PriorityFrameMode {
    /// Browser sends explicit PRIORITY frames (Firefox behaviour).
    Explicit,
    /// Browser no longer sends PRIORITY frames (Chrome v106+ behaviour).
    None,
}

/// One HTTP/2 SETTINGS entry as defined by RFC 7540 §6.5.2 — id/value pairs carried
/// verbatim on the wire. Ordering matters for fingerprint parity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct H2Settings {
    pub header_table_size: u32,
    pub enable_push: bool,
    pub max_concurrent_streams: u32,
    pub initial_window_size: u32,
    pub max_frame_size: u32,
    pub max_header_list_size: u32,
    pub window_update_size: u32,
    pub pseudo_header_order: Vec<String>,
    pub priority_frame_mode: PriorityFrameMode,
    pub priority_frames: Vec<PriorityFrame>,
}

/// RFC 7540 §6.3 PRIORITY frame: stream id + dependency + weight.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriorityFrame {
    pub stream_id: u32,
    pub stream_dependency: u32,
    pub exclusive: bool,
    pub weight: u8,
}

impl H2Settings {
    /// Firefox profile (default per SPEC REQ-STL-002 mandates Firefox-matching).
    pub fn firefox() -> Self {
        Self {
            header_table_size: 65536,
            enable_push: false,
            max_concurrent_streams: 100,
            initial_window_size: 131072,
            max_frame_size: 16384,
            max_header_list_size: 262144,
            window_update_size: 131072,
            pseudo_header_order: vec![
                ":method".into(),
                ":path".into(),
                ":authority".into(),
                ":scheme".into(),
            ],
            priority_frame_mode: PriorityFrameMode::Explicit,
            priority_frames: vec![
                PriorityFrame {
                    stream_id: 3,
                    stream_dependency: 0,
                    exclusive: false,
                    weight: 40,
                },
                PriorityFrame {
                    stream_id: 5,
                    stream_dependency: 0,
                    exclusive: false,
                    weight: 109,
                },
                PriorityFrame {
                    stream_id: 7,
                    stream_dependency: 0,
                    exclusive: false,
                    weight: 138,
                },
                PriorityFrame {
                    stream_id: 11,
                    stream_dependency: 0,
                    exclusive: false,
                    weight: 255,
                },
            ],
        }
    }

    /// Chrome profile.
    pub fn chrome() -> Self {
        Self {
            header_table_size: 65536,
            enable_push: false,
            max_concurrent_streams: 1000,
            initial_window_size: 6291456,
            max_frame_size: 16384,
            max_header_list_size: 262144,
            window_update_size: 15663105,
            pseudo_header_order: vec![
                ":method".into(),
                ":authority".into(),
                ":scheme".into(),
                ":path".into(),
            ],
            priority_frame_mode: PriorityFrameMode::None,
            priority_frames: Vec::new(),
        }
    }

    /// Serialise settings to a JSON data file shape (no invented grammar).
    pub fn to_json_string(&self) -> serde_json::Result<String> {
        serde_json::to_string_pretty(self)
    }

    /// Deserialise settings from JSON data.
    pub fn from_json_string(s: &str) -> serde_json::Result<Self> {
        serde_json::from_str(s)
    }

    /// Returns the wire payload (id/value pairs) of the SETTINGS frame this profile
    /// would emit — used by gate 2.2 wire-oracle comparison.
    pub fn settings_frame_payload(&self) -> Vec<(u16, u32)> {
        vec![
            (0x01, self.header_table_size),
            (0x02, if self.enable_push { 1 } else { 0 }),
            (0x03, self.max_concurrent_streams),
            (0x04, self.initial_window_size),
            (0x05, self.max_frame_size),
            (0x06, self.max_header_list_size),
        ]
    }

    /// RFC 7540 §6.5.2 settings frame id: connection-level initial window size is
    /// expressed via SETTINGS_INITIAL_WINDOW_SIZE (0x04) — `window_update_size` is
    /// applied as the connection initial window via hyper's
    /// `initial_connection_window_size` and is intentionally not a SETTINGS entry.
    pub fn sends_priority_frames(&self) -> bool {
        self.priority_frame_mode == PriorityFrameMode::Explicit
    }
}

impl Default for H2Settings {
    fn default() -> Self {
        Self::firefox()
    }
}

/// Process-global registry of per-WebViewId H2 profiles plus a default profile for
/// connections whose WebViewId cannot be resolved.
#[derive(Debug, Clone)]
pub struct H2SettingsRegistry {
    default: H2Settings,
    webviews: HashMap<WebViewId, H2Settings>,
}

impl H2SettingsRegistry {
    pub fn new(default: H2Settings) -> Self {
        Self {
            default,
            webviews: HashMap::new(),
        }
    }

    pub fn set_default(&mut self, settings: H2Settings) {
        self.default = settings;
    }

    pub fn set_webview(&mut self, id: WebViewId, settings: H2Settings) {
        self.webviews.insert(id, settings);
    }

    pub fn remove_webview(&mut self, id: WebViewId) -> Option<H2Settings> {
        self.webviews.remove(&id)
    }

    pub fn default(&self) -> &H2Settings {
        &self.default
    }

    pub fn resolve(&self, id: Option<WebViewId>) -> &H2Settings {
        id.and_then(|id| self.webviews.get(&id))
            .unwrap_or(&self.default)
    }

    pub fn iter(&self) -> impl Iterator<Item = (WebViewId, &H2Settings)> {
        self.webviews.iter().map(|(id, s)| (*id, s))
    }

    /// Applies this profile's applicable settings to a hyper http2 server `Builder`.
    /// `enable_push` cannot be set on hyper's http2 server builder (see module docs);
    /// it is recorded here for oracle comparison only.
    pub fn apply_to_builder<E>(
        settings: &H2Settings,
        builder: &mut hyper::server::conn::http2::Builder<E>,
    ) {
        builder.initial_stream_window_size(settings.initial_window_size);
        builder.initial_connection_window_size(settings.window_update_size);
        builder.max_frame_size(settings.max_frame_size);
        builder.max_concurrent_streams(settings.max_concurrent_streams);
        builder.max_header_list_size(settings.max_header_list_size);
        builder.header_table_size(settings.header_table_size);
    }
}

impl Default for H2SettingsRegistry {
    fn default() -> Self {
        Self::new(Default::default())
    }
}

/// Connection metadata available when resolving a per-connection WebViewId. Evaluated
/// before hyper serves the connection so SETTINGS injection happens at connection
/// setup (hyper http2 `Builder` settings are fixed per connection).
#[derive(Debug, Clone)]
pub struct ConnectionMeta {
    pub local_addr: std::net::SocketAddr,
    pub peer_addr: std::net::SocketAddr,
}

/// Selector callback evaluated at connection accept time to pick a WebViewId.
pub type WebViewIdSelector =
    Arc<dyn Fn(&ConnectionMeta) -> Option<WebViewId> + Send + Sync + 'static>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firefox_and_chrome_profiles_have_expected_values() {
        let ff = H2Settings::firefox();
        assert_eq!(ff.header_table_size, 65536);
        assert_eq!(ff.max_concurrent_streams, 100);
        assert_eq!(ff.initial_window_size, 131072);
        assert_eq!(ff.max_frame_size, 16384);
        assert_eq!(ff.max_header_list_size, 262144);
        assert!(ff.sends_priority_frames());

        let ch = H2Settings::chrome();
        assert_eq!(ch.max_concurrent_streams, 1000);
        assert_eq!(ch.initial_window_size, 6291456);
        assert_eq!(ch.window_update_size, 15663105);
        assert!(!ch.sends_priority_frames());
    }

    #[test]
    fn registry_resolve_returns_default_for_unknown_webview() {
        let reg = H2SettingsRegistry::new(H2Settings::firefox());
        assert!(reg.resolve(None).sends_priority_frames());
        assert!(
            reg.resolve(Some(WebViewId::new(999)))
                .sends_priority_frames()
        );
    }

    #[test]
    fn registry_override_is_webview_scoped() {
        let mut reg = H2SettingsRegistry::new(H2Settings::firefox());
        reg.set_webview(WebViewId::new(1), H2Settings::chrome());
        assert!(!reg.resolve(Some(WebViewId::new(1))).sends_priority_frames());
        assert!(reg.resolve(Some(WebViewId::new(2))).sends_priority_frames());
    }

    #[test]
    fn settings_frame_payload_shape_matches_rfc7540_ids() {
        let ff = H2Settings::firefox();
        let payload = ff.settings_frame_payload();
        assert_eq!(payload.len(), 6);
        assert_eq!(payload[0], (0x01, 65536));
        assert_eq!(payload[1], (0x02, 0));
        assert_eq!(payload[2], (0x03, 100));
        assert_eq!(payload[3], (0x04, 131072));
        assert_eq!(payload[4], (0x05, 16384));
        assert_eq!(payload[5], (0x06, 262144));
    }

    #[test]
    fn json_round_trip_preserves_profile() {
        let settings = H2Settings::chrome();
        let json = settings.to_json_string().unwrap();
        let parsed = H2Settings::from_json_string(&json).unwrap();
        assert_eq!(parsed.max_concurrent_streams, 1000);
    }

    #[test]
    fn chrome_profile_matches_bao_stealth_contract() {
        // Parity contract mirrored from bao_stealth::Http2Fingerprint::chrome()
        // (src/bao_stealth/src/http2.rs): header_table_size 65536, enable_push
        // false, max_concurrent_streams 1000, initial_window_size 6291456,
        // max_frame_size 16384, max_header_list_size 262144, window_update_size
        // 15663105, pseudo_header_order [":method",":authority",":scheme",":path"],
        // priority_frame_mode None (Chrome v106+ dropped PRIORITY frames),
        // priority_frames empty.
        let ch = H2Settings::chrome();
        assert_eq!(ch.header_table_size, 65536);
        assert_eq!(ch.enable_push, false);
        assert_eq!(ch.max_concurrent_streams, 1000);
        assert_eq!(ch.initial_window_size, 6291456);
        assert_eq!(ch.max_frame_size, 16384);
        assert_eq!(ch.max_header_list_size, 262144);
        assert_eq!(ch.window_update_size, 15663105);
        assert_eq!(
            ch.pseudo_header_order,
            vec![
                ":method".to_string(),
                ":authority".to_string(),
                ":scheme".to_string(),
                ":path".to_string(),
            ]
        );
        assert_eq!(ch.priority_frame_mode, PriorityFrameMode::None);
        assert!(ch.priority_frames.is_empty());
        assert!(!ch.sends_priority_frames());
    }

    #[test]
    fn firefox_profile_matches_bao_stealth_contract() {
        // Zero-drift regression guard: Firefox contract mirrored from
        // bao_stealth::Http2Fingerprint::firefox().
        let ff = H2Settings::firefox();
        assert_eq!(ff.header_table_size, 65536);
        assert_eq!(ff.enable_push, false);
        assert_eq!(ff.max_concurrent_streams, 100);
        assert_eq!(ff.initial_window_size, 131072);
        assert_eq!(ff.max_frame_size, 16384);
        assert_eq!(ff.max_header_list_size, 262144);
        assert_eq!(ff.window_update_size, 131072);
        assert_eq!(
            ff.pseudo_header_order,
            vec![
                ":method".to_string(),
                ":path".to_string(),
                ":authority".to_string(),
                ":scheme".to_string(),
            ]
        );
        assert_eq!(ff.priority_frame_mode, PriorityFrameMode::Explicit);
        assert_eq!(ff.priority_frames.len(), 4);
        assert!(ff.sends_priority_frames());
    }

    #[test]
    fn chrome_settings_frame_payload_is_rfc7540_order() {
        let ch = H2Settings::chrome();
        let payload = ch.settings_frame_payload();
        // RFC 7540 §6.5.2 SETTINGS entries in wire id order 0x01..=0x06.
        assert_eq!(payload.len(), 6);
        assert_eq!(payload[0], (0x01, 65536));
        assert_eq!(payload[1], (0x02, 0));
        assert_eq!(payload[2], (0x03, 1000));
        assert_eq!(payload[3], (0x04, 6291456));
        assert_eq!(payload[4], (0x05, 16384));
        assert_eq!(payload[5], (0x06, 262144));
        // Id order is strictly 0x01, 0x02, ..., 0x06.
        let ids: Vec<u16> = payload.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, vec![0x01, 0x02, 0x03, 0x04, 0x05, 0x06]);
    }

    #[test]
    fn chrome_settings_frame_payload_serializes_to_golden_bytes() {
        let ch = H2Settings::chrome();
        let payload = ch.settings_frame_payload();
        // 6 bytes per entry: u16 id + u32 value, both big-endian (RFC 7540 §6.5.2).
        let mut bytes = Vec::with_capacity(payload.len() * 6);
        for (id, value) in &payload {
            bytes.extend_from_slice(&id.to_be_bytes());
            bytes.extend_from_slice(&value.to_be_bytes());
        }
        let golden: &[u8] = &[
            0x00, 0x01, 0x00, 0x01, 0x00, 0x00, // 0x01 HEADER_TABLE_SIZE = 65536
            0x00, 0x02, 0x00, 0x00, 0x00, 0x00, // 0x02 ENABLE_PUSH = 0
            0x00, 0x03, 0x00, 0x00, 0x03, 0xE8, // 0x03 MAX_CONCURRENT_STREAMS = 1000
            0x00, 0x04, 0x00, 0x60, 0x00, 0x00, // 0x04 INITIAL_WINDOW_SIZE = 6291456
            0x00, 0x05, 0x00, 0x00, 0x40, 0x00, // 0x05 MAX_FRAME_SIZE = 16384
            0x00, 0x06, 0x00, 0x04, 0x00, 0x00, // 0x06 MAX_HEADER_LIST_SIZE = 262144
        ];
        assert_eq!(bytes, golden);
        assert_eq!(bytes.len(), 36);
    }
}
