//! bun_uws_pure — Pure-Rust prototype of `bun_uws::App` core facade (REQ-PURE-011).
//!
//! This crate re-exports the public API of `bun_uws::App` in safe Rust, using
//! `tokio` for TCP listening, `hyper` for HTTP/1.1 + HTTP/2 service and
//! `tokio-tungstenite` for the async WebSocket session. Per-WebViewId H2 SETTINGS
//! injection is provided through the `H2SettingsRegistry`/`WebViewIdSelector` surface.
//!
//! The public facade aims for API shape parity with the incumbent `bun_uws::App`
//! (see `README.md` for the parity matrix), while the underlying implementation
//! uses safe Rust idioms and owned types instead of C FFI pointers.
//!
//! # Usage
//!
//! ```
//! use std::sync::Arc;
//! use bun_uws_pure::{App, Request, Response, RouteHandler};
//!
//! let mut app = App::<false>::new();
//! let handler: RouteHandler = Arc::new(|_req: &Request, resp: &mut Response| {
//!     resp.write_status(b"200 OK");
//!     resp.end(b"hello", false);
//! });
//! app.get(b"/hello", handler);
//! ```
//!
//! # API shape parity
//!
//! See `README.md` for the parity matrix mapping incumbent `bun_uws::App`
//! methods to this crate's methods.

pub mod app;
pub mod h2_settings;
pub mod ws;

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub use h2_settings::{
    ConnectionMeta, H2Settings, H2SettingsRegistry, PriorityFrame, PriorityFrameMode, WebViewId,
    WebViewIdSelector,
};
pub use ws::{WebSocket, WebSocketBehavior};

/// Opaque handle to a uSockets App instance, generic over the SSL flag.
///
/// Mirrors `bun_uws_sys::App<const SSL: bool>`.
pub struct App<const SSL: bool> {
    inner: app::AppInner,
    #[allow(dead_code)]
    ssl: bool,
}

impl<const SSL: bool> App<SSL> {
    /// Creates a new App instance with default configuration.
    pub fn new() -> Self {
        Self {
            inner: app::AppInner::new(),
            ssl: SSL,
        }
    }

    /// Register an HTTP GET route.
    pub fn get(&mut self, pattern: &[u8], handler: RouteHandler) -> &mut Self {
        self.inner.add_route(Some(Method::GET), pattern, handler);
        self
    }

    /// Register an HTTP POST route.
    pub fn post(&mut self, pattern: &[u8], handler: RouteHandler) -> &mut Self {
        self.inner.add_route(Some(Method::POST), pattern, handler);
        self
    }

    /// Register an HTTP PUT route.
    pub fn put(&mut self, pattern: &[u8], handler: RouteHandler) -> &mut Self {
        self.inner.add_route(Some(Method::PUT), pattern, handler);
        self
    }

    /// Register an HTTP DELETE route.
    pub fn delete(&mut self, pattern: &[u8], handler: RouteHandler) -> &mut Self {
        self.inner.add_route(Some(Method::DELETE), pattern, handler);
        self
    }

    /// Register an HTTP PATCH route.
    pub fn patch(&mut self, pattern: &[u8], handler: RouteHandler) -> &mut Self {
        self.inner.add_route(Some(Method::PATCH), pattern, handler);
        self
    }

    /// Register an HTTP OPTIONS route.
    pub fn options(&mut self, pattern: &[u8], handler: RouteHandler) -> &mut Self {
        self.inner
            .add_route(Some(Method::OPTIONS), pattern, handler);
        self
    }

    /// Register an HTTP HEAD route.
    pub fn head(&mut self, pattern: &[u8], handler: RouteHandler) -> &mut Self {
        self.inner.add_route(Some(Method::HEAD), pattern, handler);
        self
    }

    /// Register an HTTP CONNECT route.
    pub fn connect(&mut self, pattern: &[u8], handler: RouteHandler) -> &mut Self {
        self.inner
            .add_route(Some(Method::CONNECT), pattern, handler);
        self
    }

    /// Register an HTTP TRACE route.
    pub fn trace(&mut self, pattern: &[u8], handler: RouteHandler) -> &mut Self {
        self.inner.add_route(Some(Method::TRACE), pattern, handler);
        self
    }

    /// Register a route that matches any HTTP method.
    pub fn any(&mut self, pattern: &[u8], handler: RouteHandler) -> &mut Self {
        self.inner.add_route(None, pattern, handler);
        self
    }

    /// Alias of `delete`.
    pub fn del(&mut self, pattern: &[u8], handler: RouteHandler) -> &mut Self {
        self.delete(pattern, handler)
    }

    /// Register a route with an explicit method.
    pub fn method(&mut self, method: Method, pattern: &[u8], handler: RouteHandler) -> &mut Self {
        self.inner.add_route(Some(method), pattern, handler);
        self
    }

    /// Clear all registered HTTP routes.
    pub fn clear_routes(&mut self) {
        self.inner.routes.clear();
    }

    /// Register a WebSocket upgrade route.
    pub fn ws(&mut self, pattern: &[u8], behavior: WebSocketBehavior) -> &mut Self {
        self.inner.ws_routes.push((pattern.to_vec(), behavior));
        self
    }

    /// Close the server and signal the event loop to stop.
    pub fn close(&mut self) {
        self.inner.closed.store(true, Ordering::SeqCst);
    }

    /// Return a handle that can stop the server from another thread.
    pub fn shutdown_handle(&self) -> ShutdownHandle {
        ShutdownHandle {
            closed: Arc::clone(&self.inner.closed),
        }
    }

    /// Run the event loop until close() is called.
    pub fn run(&mut self) -> Result<(), AppError> {
        app::run_server(&mut self.inner)
    }

    /// The local socket address this app is listening on, if listen() was called.
    pub fn local_addr(&self) -> Option<SocketAddr> {
        self.inner.local_addr
    }

    /// Set the per-WebViewId HTTP/2 SETTINGS registry.
    pub fn set_h2_settings_registry(&mut self, registry: H2SettingsRegistry) {
        self.inner.h2_registry = Some(registry);
    }

    /// Configure a closure that selects a WebViewId at connection-accept time.
    pub fn set_webview_selector(&mut self, selector: WebViewIdSelector) {
        self.inner.webview_selector = Some(selector);
    }

    /// Bind the server to `port` and invoke `handler` with a `ListenSocket`.
    pub fn listen(&mut self, port: i32, handler: ListenHandler) -> Result<(), AppError> {
        let config = ListenConfig {
            port,
            host: None,
            options: 0,
        };
        self.listen_with_config(config, handler)
    }

    /// Bind the server according to `config` and invoke `handler` with a `ListenSocket`.
    pub fn listen_with_config(
        &mut self,
        config: ListenConfig,
        handler: ListenHandler,
    ) -> Result<(), AppError> {
        let ip = config.host.unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
        let port = u16::try_from(config.port)
            .map_err(|_| AppError::BindError(format!("invalid port {}", config.port)))?;
        let addr = SocketAddr::new(ip, port);
        let std_listener =
            std::net::TcpListener::bind(addr).map_err(|e| AppError::BindError(format!("{}", e)))?;
        std_listener
            .set_nonblocking(true)
            .map_err(|e| AppError::BindError(format!("{}", e)))?;
        let local = std_listener
            .local_addr()
            .map_err(|e| AppError::BindError(format!("{}", e)))?;
        self.inner.listener = Some(std_listener);
        self.inner.local_addr = Some(local);
        let mut socket = ListenSocket::new(local);
        handler(&mut socket);
        Ok(())
    }
}

/// An HTTP method identifier mirroring bun_uws::Method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    GET,
    POST,
    PUT,
    DELETE,
    PATCH,
    OPTIONS,
    HEAD,
    CONNECT,
    TRACE,
}

impl Method {
    pub fn from_http_method(m: &http::Method) -> Option<Method> {
        match m.as_str() {
            "GET" => Some(Method::GET),
            "POST" => Some(Method::POST),
            "PUT" => Some(Method::PUT),
            "DELETE" => Some(Method::DELETE),
            "PATCH" => Some(Method::PATCH),
            "OPTIONS" => Some(Method::OPTIONS),
            "HEAD" => Some(Method::HEAD),
            "CONNECT" => Some(Method::CONNECT),
            "TRACE" => Some(Method::TRACE),
            _ => None,
        }
    }
}

/// A Rust-idiomatic request representation mirroring bun_uws::Request.
#[derive(Debug, Clone)]
pub struct Request {
    pub method: Vec<u8>,
    pub url: Vec<u8>,
    pub headers: Vec<(Vec<u8>, Vec<u8>)>,
    pub body: Vec<u8>,
    pub params: Vec<Vec<u8>>,
}

impl Request {
    /// Return the request method bytes.
    pub fn method(&self) -> &[u8] {
        &self.method
    }

    /// Return the request URL bytes.
    pub fn url(&self) -> &[u8] {
        &self.url
    }

    /// Return a header value by lower-cased name.
    pub fn header(&self, name: &[u8]) -> Option<&[u8]> {
        let needle = name.to_ascii_lowercase();
        self.headers
            .iter()
            .find(|(k, _)| k == &needle)
            .map(|(_, v)| v.as_slice())
    }

    /// Iterate all headers.
    pub fn for_each_header<F>(&self, mut cb: F)
    where
        F: FnMut(&[u8], &[u8]),
    {
        for (k, v) in &self.headers {
            cb(k, v);
        }
    }

    /// Return a query parameter value by name.
    pub fn query(&self, name: &[u8]) -> &[u8] {
        let Some(qpos) = self.url.iter().position(|&b| b == b'?') else {
            return b"";
        };
        let query = &self.url[qpos + 1..];
        for pair in query.split(|&b| b == b'&') {
            let eq = pair.iter().position(|&b| b == b'=');
            match eq {
                Some(e) if &pair[..e] == name => return &pair[e + 1..],
                None if pair == name => return b"",
                _ => {}
            }
        }
        b""
    }

    /// Return a captured route parameter by index.
    pub fn parameter(&self, index: u16) -> &[u8] {
        match self.params.get(index as usize) {
            Some(p) => p.as_slice(),
            None => b"",
        }
    }
}

/// A Rust-idiomatic response representation mirroring bun_uws::Response surface methods.
#[derive(Debug, Clone)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(Vec<u8>, Vec<u8>)>,
    pub body: Vec<u8>,
    pub ended: bool,
    pub close_connection: bool,
}

impl Response {
    pub fn new(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Vec::new(),
            ended: false,
            close_connection: false,
        }
    }

    /// Write an HTTP status line. Mirrors bun_uws::Response::write_status.
    pub fn write_status(&mut self, status: &[u8]) {
        let text = String::from_utf8_lossy(status).into_owned();
        let first = text.split_whitespace().next().unwrap_or("");
        if let Ok(code) = first.parse::<u16>() {
            self.status = code;
        }
    }

    /// Write a header key/value pair. Mirrors bun_uws::Response::write_header.
    pub fn write_header(&mut self, key: &[u8], value: &[u8]) {
        self.headers.push((key.to_vec(), value.to_vec()));
    }

    /// Write a header with integer value. Mirrors bun_uws::Response::write_header_int.
    pub fn write_header_int(&mut self, key: &[u8], value: u64) {
        let val = value.to_string();
        self.write_header(key, val.as_bytes());
    }

    /// End the response with data. Mirrors bun_uws::Response::end.
    pub fn end(&mut self, data: &[u8], close_connection: bool) {
        self.body.extend_from_slice(data);
        self.ended = true;
        self.close_connection = close_connection;
    }

    /// End without a body. Mirrors bun_uws::Response::end_without_body.
    pub fn end_without_body(&mut self, close_connection: bool) {
        self.ended = true;
        self.close_connection = close_connection;
    }

    /// Try to end the response, returning whether it completed. Mirrors bun_uws::Response::try_end.
    pub fn try_end(&mut self, data: &[u8], total: usize, close_: bool) -> bool {
        if self.body.len() < total {
            self.body.extend_from_slice(data);
            false
        } else {
            self.body.truncate(total);
            self.ended = true;
            self.close_connection = close_;
            true
        }
    }

    /// True if the response has already been ended.
    pub fn has_responded(&self) -> bool {
        self.ended
    }
}

/// Handler type mirroring bun_uws::App route handlers. The closure receives
/// `(req, res)` and may write status/headers/body into `res`.
pub type RouteHandler = Arc<dyn Fn(&Request, &mut Response) + Send + Sync + 'static>;

/// Listen socket handle handed to the listen callback.
#[derive(Debug)]
pub struct ListenSocket {
    local_addr: SocketAddr,
}

impl ListenSocket {
    pub(crate) fn new(local_addr: SocketAddr) -> Self {
        Self { local_addr }
    }

    /// Local port of the listening socket.
    pub fn get_local_port(&self) -> i32 {
        self.local_addr.port() as i32
    }

    /// Local address of the listening socket.
    pub fn get_local_address(&self) -> SocketAddr {
        self.local_addr
    }

    /// Close the listening socket. Implemented as a no-op kept for parity; the
    /// socket is closed when the app shuts down.
    pub fn close(&mut self) {}
}

/// Configuration for listen_with_config.
#[derive(Debug, Clone)]
pub struct ListenConfig {
    pub port: i32,
    pub host: Option<IpAddr>,
    pub options: i32,
}

/// Callback invoked after a successful listen bind.
pub type ListenHandler = Arc<dyn Fn(&mut ListenSocket) + Send + Sync + 'static>;

/// Handle that can stop a running server from another thread.
#[derive(Clone)]
pub struct ShutdownHandle {
    closed: Arc<AtomicBool>,
}

impl ShutdownHandle {
    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}

/// Errors produced by App operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppError {
    BindError(String),
    AlreadyRunning(String),
    RuntimeError(String),
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppError::BindError(msg) => write!(f, "bind error: {}", msg),
            AppError::AlreadyRunning(msg) => write!(f, "already running: {}", msg),
            AppError::RuntimeError(msg) => write!(f, "runtime error: {}", msg),
        }
    }
}

impl std::error::Error for AppError {}

/// WebSocket message record.
#[derive(Debug, Clone)]
pub struct WsMessage {
    pub data: Vec<u8>,
    pub opcode: u16,
}
