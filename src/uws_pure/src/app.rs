//! Core App implementation — tokio listen loop, hyper HTTP service, tokio-tungstenite WS
//! session, route dispatch, and H2 SETTINGS injection.

use crate::h2_settings::{ConnectionMeta, H2Settings, H2SettingsRegistry, WebViewIdSelector};
use crate::ws::{WebSocketBehavior, serve_websocket};
use crate::{AppError, Method, Request, Response, RouteHandler};

use bytes::Bytes;
use http::header::{CONNECTION, SEC_WEBSOCKET_ACCEPT, SEC_WEBSOCKET_KEY, UPGRADE};
use http::{HeaderValue, StatusCode};
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::service::service_fn;
use hyper::{Request as HyperRequest, Response as HyperResponse};
use hyper_util::rt::TokioIo;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const ACCEPT_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(50);

pub struct AppInner {
    pub routes: Vec<(Option<Method>, Vec<u8>, RouteHandler)>,
    pub ws_routes: Vec<(Vec<u8>, WebSocketBehavior)>,
    pub h2_registry: Option<H2SettingsRegistry>,
    pub webview_selector: Option<WebViewIdSelector>,
    pub closed: Arc<AtomicBool>,
    pub local_addr: Option<SocketAddr>,
    pub listener: Option<std::net::TcpListener>,
    pub runtime: Option<tokio::runtime::Runtime>,
}

impl AppInner {
    pub fn new() -> Self {
        Self {
            routes: Vec::new(),
            ws_routes: Vec::new(),
            h2_registry: None,
            webview_selector: None,
            closed: Arc::new(AtomicBool::new(false)),
            local_addr: None,
            listener: None,
            runtime: None,
        }
    }

    pub fn add_route(&mut self, method: Option<Method>, pattern: &[u8], handler: RouteHandler) {
        self.routes.push((method, pattern.to_vec(), handler));
    }
}

fn dispatch_route<'a>(
    method: Option<Method>,
    path: &[u8],
    routes: &'a [(Option<Method>, Vec<u8>, RouteHandler)],
) -> Option<&'a RouteHandler> {
    // Exact match with method specificity: method-matching route wins, then wildcard method.
    for (route_method, pattern, handler) in routes {
        if pattern.as_slice() == path {
            match (*route_method, method) {
                (Some(rm), Some(m)) if rm == m => return Some(handler),
                (None, _) => return Some(handler),
                _ => {}
            }
        }
    }
    // Second pass for wildcard method routes when path matched but method didn't.
    for (route_method, pattern, handler) in routes {
        if pattern.as_slice() == path && route_method.is_none() {
            return Some(handler);
        }
    }
    None
}

fn find_ws_behavior<'a>(
    path: &[u8],
    ws_routes: &'a [(Vec<u8>, WebSocketBehavior)],
) -> Option<&'a WebSocketBehavior> {
    for (pattern, behavior) in ws_routes {
        if pattern.as_slice() == path {
            return Some(behavior);
        }
    }
    None
}

fn is_websocket_upgrade(req: &HyperRequest<Incoming>) -> bool {
    let method_is_get = req.method() == http::Method::GET;
    let conn_upgrade = req
        .headers()
        .get(CONNECTION)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_ascii_lowercase().contains("upgrade"))
        .unwrap_or(false);
    let upgrade_ws = req
        .headers()
        .get(UPGRADE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.eq_ignore_ascii_case("websocket"))
        .unwrap_or(false);
    method_is_get && conn_upgrade && upgrade_ws
}

fn compute_sec_websocket_accept(key: &str) -> String {
    // RFC 6455: SHA-1(key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11") base64.
    // Implemented locally (compact SHA-1 per RFC 3174 + base64) to keep the
    // dependency surface minimal; see also tungstenite::handshake::derive_accept_key.
    let mut data = Vec::with_capacity(key.len() + 36);
    data.extend_from_slice(key.as_bytes());
    data.extend_from_slice(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    let digest = sha1_digest(&data);
    base64_encode(&digest)
}

fn sha1_digest(data: &[u8]) -> [u8; 20] {
    // Minimal SHA-1 per RFC 3174.
    fn rol(v: u32, n: u32) -> u32 {
        (v << n) | (v >> (32 - n))
    }
    let mut h0: u32 = 0x67452301;
    let mut h1: u32 = 0xEFCDAB89;
    let mut h2: u32 = 0x98BADCFE;
    let mut h3: u32 = 0x10325476;
    let mut h4: u32 = 0xC3D2E1F0;

    let ml = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0x00);
    }
    msg.extend_from_slice(&ml.to_be_bytes());

    let mut i = 0usize;
    while i < msg.len() {
        let mut w = [0u32; 80];
        let mut j = 0usize;
        while j < 16 {
            let off = i + j * 4;
            w[j] = u32::from_be_bytes([msg[off], msg[off + 1], msg[off + 2], msg[off + 3]]);
            j += 1;
        }
        while j < 80 {
            w[j] = rol(w[j - 3] ^ w[j - 8] ^ w[j - 14] ^ w[j - 16], 1);
            j += 1;
        }

        let mut a = h0;
        let mut b = h1;
        let mut c = h2;
        let mut d = h3;
        let mut e = h4;
        let mut t = 0usize;
        while t < 80 {
            let (f, k) = if t < 20 {
                ((b & c) | ((!b) & d), 0x5A827999u32)
            } else if t < 40 {
                (b ^ c ^ d, 0x6ED9EBA1u32)
            } else if t < 60 {
                ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32)
            } else {
                (b ^ c ^ d, 0xCA62C1D6u32)
            };
            let temp = rol(a, 5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[t]);
            e = d;
            d = c;
            c = rol(b, 30);
            b = a;
            a = temp;
            t += 1;
        }

        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
        i += 64;
    }

    let mut out = [0u8; 20];
    out[0..4].copy_from_slice(&h0.to_be_bytes());
    out[4..8].copy_from_slice(&h1.to_be_bytes());
    out[8..12].copy_from_slice(&h2.to_be_bytes());
    out[12..16].copy_from_slice(&h3.to_be_bytes());
    out[16..20].copy_from_slice(&h4.to_be_bytes());
    out
}

fn base64_encode(input: &[u8]) -> String {
    const ALPH: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    let mut i = 0usize;
    while i < input.len() {
        let b0 = input[i];
        let b1 = if i + 1 < input.len() { input[i + 1] } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] } else { 0 };
        out.push(ALPH[((b0 >> 2) & 0x3f) as usize] as char);
        out.push(ALPH[(((b0 & 0x03) << 4) | ((b1 >> 4) & 0x0f)) as usize] as char);
        if i + 1 < input.len() {
            out.push(ALPH[(((b1 & 0x0f) << 2) | ((b2 >> 6) & 0x03)) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < input.len() {
            out.push(ALPH[(b2 & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

async fn handle_http_request(
    req: HyperRequest<Incoming>,
    routes: Arc<Vec<(Option<Method>, Vec<u8>, RouteHandler)>>,
    ws_routes: Arc<Vec<(Vec<u8>, WebSocketBehavior)>>,
) -> Result<HyperResponse<Full<Bytes>>, std::convert::Infallible> {
    let method = Method::from_http_method(req.method());
    let path = req.uri().path().as_bytes().to_vec();
    let is_ws = is_websocket_upgrade(&req);

    if is_ws {
        if let Some(behavior) = find_ws_behavior(&path, &ws_routes).cloned() {
            let ws_key = req
                .headers()
                .get(SEC_WEBSOCKET_KEY)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_string();
            let accept = compute_sec_websocket_accept(&ws_key);
            let upgraded = hyper::upgrade::on(req);
            let behavior = Arc::new(behavior);
            tokio::spawn(async move {
                if let Ok(upgraded) = upgraded.await {
                    let io = TokioIo::new(upgraded);
                    serve_websocket(io, behavior).await;
                }
            });

            let resp = HyperResponse::builder()
                .status(StatusCode::SWITCHING_PROTOCOLS)
                .header(UPGRADE, "websocket")
                .header(CONNECTION, "Upgrade")
                .header(SEC_WEBSOCKET_ACCEPT, accept);
            if let Ok(r) = resp.body(Full::new(Bytes::new())) {
                return Ok(r);
            }
        }
        let resp = HyperResponse::builder()
            .status(StatusCode::BAD_REQUEST)
            .body(Full::new(Bytes::from_static(b"websocket upgrade rejected")))
            .unwrap();
        return Ok(resp);
    }

    let (parts, body) = req.into_parts();
    let body_bytes = match body.collect().await {
        Ok(c) => c.to_bytes().to_vec(),
        Err(_) => Vec::new(),
    };
    let mut header_pairs: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for (name, value) in parts.headers.iter() {
        header_pairs.push((name.as_str().as_bytes().to_vec(), value.as_bytes().to_vec()));
    }
    let url = parts
        .uri
        .path_and_query()
        .map(|pq| pq.as_str().as_bytes().to_vec())
        .unwrap_or_else(|| parts.uri.path().as_bytes().to_vec());
    let req_model = Request {
        method: parts.method.as_str().as_bytes().to_vec(),
        url,
        headers: header_pairs,
        body: body_bytes,
        params: Vec::new(),
    };

    let mut resp_model = Response::new(200);
    if let Some(handler) = dispatch_route(method, &path, &routes) {
        handler(&req_model, &mut resp_model);
    } else {
        resp_model.status = 404;
        resp_model.write_header(b"content-type", b"text/plain");
        resp_model.end(b"Not Found", false);
    }

    let mut builder = HyperResponse::builder().status(resp_model.status);
    for (k, v) in resp_model.headers {
        if let (Ok(name), Ok(value)) = (
            http::header::HeaderName::from_bytes(&k),
            HeaderValue::from_bytes(&v),
        ) {
            builder = builder.header(name, value);
        }
    }
    let resp = builder
        .body(Full::new(Bytes::from(resp_model.body)))
        .unwrap_or_else(|_| {
            HyperResponse::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Full::new(Bytes::from_static(b"internal error")))
                .unwrap()
        });
    Ok(resp)
}

pub fn run_server(inner: &mut AppInner) -> Result<(), AppError> {
    let std_listener = inner
        .listener
        .take()
        .ok_or_else(|| AppError::BindError("listen() must be called before run()".to_string()))?;
    let local_addr = inner
        .local_addr
        .ok_or_else(|| AppError::BindError("listen() did not record local address".to_string()))?;
    let closed = Arc::clone(&inner.closed);
    let routes: Arc<Vec<(Option<Method>, Vec<u8>, RouteHandler)>> = Arc::new(inner.routes.clone());
    let ws_routes: Arc<Vec<(Vec<u8>, WebSocketBehavior)>> = Arc::new(inner.ws_routes.clone());
    let h2_registry = inner.h2_registry.clone();
    let webview_selector = inner.webview_selector.clone();

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| AppError::RuntimeError(format!("{}", e)))?;
    inner.runtime = None;

    runtime.block_on(async move {
        // `TcpListener::from_std` requires an active Tokio reactor (IO driver), so it
        // must be constructed inside `block_on`.
        let listener = tokio::net::TcpListener::from_std(std_listener)
            .map_err(|e| AppError::RuntimeError(format!("{}", e)))?;
        loop {
            if closed.load(Ordering::SeqCst) {
                break;
            }
            let accept_res = tokio::select! {
                res = listener.accept() => res,
                _ = tokio::time::sleep(ACCEPT_POLL_INTERVAL) => continue,
            };
            let (tokio_stream, peer_addr) = match accept_res {
                Ok(pair) => pair,
                Err(_) => continue,
            };
            if closed.load(Ordering::SeqCst) {
                break;
            }
            let routes_conn = Arc::clone(&routes);
            let ws_routes_conn = Arc::clone(&ws_routes);
            let h2_registry_conn = h2_registry.clone();
            let selector_conn = webview_selector.clone();
            let local_for_select = local_addr;
            tokio::spawn(async move {
                let io = TokioIo::new(tokio_stream);
                let routes_svc = Arc::clone(&routes_conn);
                let ws_routes_svc = Arc::clone(&ws_routes_conn);
                let service = service_fn(move |req: HyperRequest<Incoming>| {
                    let routes = Arc::clone(&routes_svc);
                    let ws_routes = Arc::clone(&ws_routes_svc);
                    async move { handle_http_request(req, routes, ws_routes).await }
                });

                let selected_webview = selector_conn.as_ref().and_then(|sel| {
                    sel(&ConnectionMeta {
                        local_addr: local_for_select,
                        peer_addr,
                    })
                });
                let settings = h2_registry_conn
                    .as_ref()
                    .map(|reg| reg.resolve(selected_webview).clone())
                    .unwrap_or_else(H2Settings::firefox);

                let mut builder = hyper_util::server::conn::auto::Builder::new(
                    hyper_util::rt::TokioExecutor::new(),
                );
                {
                    let mut h2 = builder.http2();
                    h2.initial_stream_window_size(settings.initial_window_size);
                    h2.initial_connection_window_size(settings.window_update_size);
                    h2.max_frame_size(settings.max_frame_size);
                    h2.max_concurrent_streams(settings.max_concurrent_streams);
                    h2.max_header_list_size(settings.max_header_list_size);
                    // header_table_size and enable_push are retained in H2Settings for
                    // oracle parity; hyper 1.10's auto/http2 server builder exposes
                    // no SETTINGS_HEADER_TABLE_SIZE or ENABLE_PUSH setter
                    // (see README gate-2.2 note).
                }

                let conn = builder.serve_connection_with_upgrades(io, service);
                let _ = conn.await;
            });
        }
        Ok::<(), AppError>(())
    })
}
