//! WebSocket client for the PixelPlace socket.io endpoint.
//! Mirrors `Connection.Connect` (ws with auth headers) and the reader/writer
//! task split.

use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_tungstenite::{
    connect_async_with_config,
    tungstenite::{
        client::IntoClientRequest,
        protocol::{frame::coding::CloseCode, CloseFrame, Message},
    },
    MaybeTlsStream, WebSocketStream,
};

/// Events forwarded from the socket tasks to the bot core.
#[derive(Debug)]
pub enum SocketEvent {
    Open,
    Text(String),
    Closed(Option<u16>, String),
    Failed(String),
}

/// Handle used by the bot core to talk to the active connection.
#[derive(Clone)]
pub struct SocketHandle {
    out_tx: mpsc::UnboundedSender<String>,
    close_tx: mpsc::UnboundedSender<(u16, String)>,
}

impl SocketHandle {
    /// JS `Connection.send` (raw text frame).
    pub fn send(&self, value: impl Into<String>) {
        let _ = self.out_tx.send(value.into());
    }
    /// JS `socket.close(code)`.
    pub fn close(&self, code: u16, reason: &str) {
        let _ = self.close_tx.send((code, reason.to_string()));
    }
    pub fn is_alive(&self) -> bool {
        !self.out_tx.is_closed()
    }
}

fn build_request(
    url: &str,
    cookie: &str,
    user_agent: &str,
) -> anyhow::Result<tokio_tungstenite::tungstenite::http::Request<()>> {
    let mut req = url
        .into_client_request()
        .map_err(|e| anyhow::anyhow!("invalid ws url: {e}"))?;
    let headers = req.headers_mut();
    if !cookie.is_empty() {
        headers.insert("Cookie", cookie.parse().unwrap());
    }
    if !user_agent.is_empty() {
        headers.insert("User-Agent", user_agent.parse().unwrap());
    }
    // JS headers('socket') adds Cache-Control: no-cache; Connection/Upgrade
    // are handled by the handshake itself.
    headers.insert("Cache-Control", "no-cache".parse().unwrap());
    Ok(req)
}

/// Connects and spawns reader/writer tasks. `events` receives everything.
pub async fn connect(
    url: &str,
    cookie: &str,
    user_agent: &str,
    events: mpsc::UnboundedSender<SocketEvent>,
) -> anyhow::Result<SocketHandle> {
    let req = build_request(url, cookie, user_agent)?;
    // disable_nagle=true: 90pps'lik kucuk piksel paketleri TCP Nagle
    // tamponunda bekletilmez (aralikli 40-200ms gecikme salinimini onler).
    let (ws, _resp) = connect_async_with_config(req, None, true)
        .await
        .map_err(|e| anyhow::anyhow!("ws connect: {e}"))?;

    let (out_tx, out_rx) = mpsc::unbounded_channel::<String>();
    let (close_tx, close_rx) = mpsc::unbounded_channel::<(u16, String)>();
    spawn_pipeline(ws, out_rx, close_rx, events);

    Ok(SocketHandle { out_tx, close_tx })
}

fn spawn_pipeline(
    ws: WebSocketStream<MaybeTlsStream<TcpStream>>,
    mut out_rx: mpsc::UnboundedReceiver<String>,
    mut close_rx: mpsc::UnboundedReceiver<(u16, String)>,
    events: mpsc::UnboundedSender<SocketEvent>,
) {
    let (mut sink, mut stream) = ws.split();

    // Writer task: outbound text frames + close frames.
    tokio::spawn(async move {
        loop {
            tokio::select! {
                text = out_rx.recv() => match text {
                    Some(t) => {
                        if sink.send(Message::Text(t)).await.is_err() {
                            break;
                        }
                    }
                    None => break,
                },
                close = close_rx.recv() => match close {
                    Some((code, reason)) => {
                        let frame = CloseFrame {
                            code: CloseCode::from(code),
                            reason: reason.to_string().into(),
                        };
                        let _ = sink.send(Message::Close(Some(frame))).await;
                        let _ = sink.close().await;
                        break;
                    }
                    None => break,
                },
            }
        }
    });

    // Reader task: forward messages / detect closure.
    tokio::spawn(async move {
        let _ = events.send(SocketEvent::Open);
        loop {
            match stream.next().await {
                Some(Ok(Message::Text(t))) => {
                    let _ = events.send(SocketEvent::Text(t));
                }
                Some(Ok(Message::Binary(b))) => {
                    if let Ok(s) = String::from_utf8(b) {
                        let _ = events.send(SocketEvent::Text(s));
                    }
                }
                Some(Ok(Message::Ping(_))) => {
                    // tungstenite answers pings automatically while reading.
                }
                            Some(Ok(Message::Close(cf))) => {
                    let _ = events.send(SocketEvent::Closed(
                        cf.as_ref().map(|f| u16::from(f.code)),
                        cf.map(|f| f.reason.to_string()).unwrap_or_default(),
                    ));
                    break;
                }
                Some(Err(e)) => {
                    let _ = events.send(SocketEvent::Failed(e.to_string()));
                    break;
                }
                None => {
                    let _ = events.send(SocketEvent::Closed(None, "stream ended".into()));
                    break;
                }
                _ => {}
            }
        }
    });
}
