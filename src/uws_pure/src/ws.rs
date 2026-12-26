//! WebSocket upgrade and echo/session helpers for the pure-Rust uWS PoC.
//!
//! Uses `tokio-tungstenite` for the async RFC 6455 session over the upgraded hyper
//! IO. `hyper::upgrade::Upgraded` implements `hyper::rt::Read + Write`;
//! `hyper_util::rt::TokioIo` bridges that to `tokio::io::AsyncRead + AsyncWrite`,
//! which is what `tokio_tungstenite::WebSocketStream` requires.

use std::sync::Arc;

use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_tungstenite::WebSocketStream;
use tungstenite::Utf8Bytes;
use tungstenite::protocol::{CloseFrame, Message, Role, WebSocketConfig as TungsteniteConfig};

/// WebSocket behavior callbacks mirroring bun_uws::WebSocketBehavior surface.
#[derive(Clone)]
pub struct WebSocketBehavior {
    pub max_payload_length: usize,
    pub idle_timeout: std::time::Duration,
    pub max_backpressure: usize,
    pub close_on_backpressure_limit: bool,
    pub send_pings_automatically: bool,
    pub open: Option<Arc<dyn Fn(&mut WebSocket) + Send + Sync>>,
    pub message: Option<Arc<dyn Fn(&mut WebSocket, &[u8], u16) + Send + Sync>>,
    pub ping: Option<Arc<dyn Fn(&mut WebSocket, &[u8]) + Send + Sync>>,
    pub pong: Option<Arc<dyn Fn(&mut WebSocket, &[u8]) + Send + Sync>>,
    pub close: Option<Arc<dyn Fn(&mut WebSocket, i32, &[u8]) + Send + Sync>>,
}

impl std::fmt::Debug for WebSocketBehavior {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WebSocketBehavior")
            .field("max_payload_length", &self.max_payload_length)
            .field("idle_timeout", &self.idle_timeout)
            .field("max_backpressure", &self.max_backpressure)
            .field(
                "close_on_backpressure_limit",
                &self.close_on_backpressure_limit,
            )
            .field("send_pings_automatically", &self.send_pings_automatically)
            .finish()
    }
}

impl Default for WebSocketBehavior {
    fn default() -> Self {
        Self {
            max_payload_length: 16 * 1024 * 1024,
            idle_timeout: std::time::Duration::from_secs(120),
            max_backpressure: 16 * 1024 * 1024,
            close_on_backpressure_limit: false,
            send_pings_automatically: false,
            open: None,
            message: None,
            ping: None,
            pong: None,
            close: None,
        }
    }
}

/// Minimal WebSocket wrapper exposed to behavior callbacks.
pub struct WebSocket {
    outgoing: Vec<Message>,
    closed: bool,
}

impl WebSocket {
    pub fn new() -> Self {
        Self {
            outgoing: Vec::new(),
            closed: false,
        }
    }

    /// Queue a text message for sending.
    pub fn send_text(&mut self, data: &str) {
        self.outgoing.push(Message::Text(Utf8Bytes::from(data)));
    }

    /// Queue a binary message for sending.
    pub fn send_binary(&mut self, data: &[u8]) {
        self.outgoing.push(Message::Binary(data.to_vec().into()));
    }

    /// Queue a close frame.
    pub fn close(&mut self, code: u16, reason: &str) {
        let frame = CloseFrame {
            code: tungstenite::protocol::frame::coding::CloseCode::from(code),
            reason: Utf8Bytes::from(reason),
        };
        self.outgoing.push(Message::Close(Some(frame)));
        self.closed = true;
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub(crate) fn drain_outgoing(&mut self) -> Vec<Message> {
        std::mem::take(&mut self.outgoing)
    }
}

/// Run an async tokio-tungstenite server session on the upgraded hyper connection.
///
/// Called from `tokio::spawn`; the stream is driven by the async runtime and the
/// `WebSocketBehavior` callback surface keeps the same semantics as the blocking
/// prototype (open/message/ping/pong/close plus the outgoing queue).
pub async fn serve_websocket<S>(io: S, behavior: Arc<WebSocketBehavior>)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let ws_config = TungsteniteConfig::default()
        .max_message_size(Some(behavior.max_payload_length))
        .max_frame_size(Some(behavior.max_payload_length));
    let mut ws = WebSocketStream::from_raw_socket(io, Role::Server, Some(ws_config)).await;

    let mut handle = WebSocket::new();
    if let Some(open) = &behavior.open {
        open(&mut handle);
    }
    flush_outgoing(&mut ws, &mut handle).await;
    if handle.is_closed() {
        return;
    }

    loop {
        let msg = match ws.next().await {
            Some(Ok(m)) => m,
            Some(Err(_)) | None => break,
        };
        match msg {
            Message::Text(text) => {
                let bytes = text.as_str().as_bytes().to_vec();
                if let Some(cb) = &behavior.message {
                    cb(&mut handle, &bytes, 1);
                } else {
                    handle.send_text(text.as_str());
                }
            }
            Message::Binary(bin) => {
                let bytes = bin.to_vec();
                if let Some(cb) = &behavior.message {
                    cb(&mut handle, &bytes, 2);
                } else {
                    handle.send_binary(&bytes);
                }
            }
            Message::Ping(payload) => {
                let bytes = payload.to_vec();
                if let Some(cb) = &behavior.ping {
                    cb(&mut handle, &bytes);
                } else {
                    handle.outgoing.push(Message::Pong(payload));
                }
            }
            Message::Pong(payload) => {
                let bytes = payload.to_vec();
                if let Some(cb) = &behavior.pong {
                    cb(&mut handle, &bytes);
                }
            }
            Message::Close(frame) => {
                let (code, reason) = match &frame {
                    Some(f) => (u16::from(f.code), f.reason.as_str().as_bytes().to_vec()),
                    None => (1000u16, Vec::new()),
                };
                if let Some(cb) = &behavior.close {
                    cb(&mut handle, i32::from(code), &reason);
                }
                let close_frame = frame.unwrap_or(CloseFrame {
                    code: tungstenite::protocol::frame::coding::CloseCode::Normal,
                    reason: Utf8Bytes::from_static(""),
                });
                let _ = ws.send(Message::Close(Some(close_frame))).await;
                break;
            }
            Message::Frame(_) => {}
        }

        flush_outgoing(&mut ws, &mut handle).await;
        if handle.is_closed() {
            break;
        }
    }
}

async fn flush_outgoing<S>(ws: &mut WebSocketStream<S>, handle: &mut WebSocket)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    for msg in handle.drain_outgoing() {
        let _ = ws.send(msg).await;
    }
    let _ = ws.flush().await;
}
