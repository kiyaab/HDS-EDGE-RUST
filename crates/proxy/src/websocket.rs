use axum::extract::ws::{Message, WebSocket};
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::connect_async;
use tracing::{debug, error, info};
use url::Url;

pub async fn handle_websocket_proxy(
    mut client_ws: WebSocket,
    target_base_url: &str,
    path_and_query: &str,
) {
    let ws_url = if target_base_url.starts_with("https://") {
        format!("wss://{}{}", &target_base_url[8..], path_and_query)
    } else if target_base_url.starts_with("http://") {
        format!("ws://{}{}", &target_base_url[7..], path_and_query)
    } else {
        format!("ws://{}{}", target_base_url, path_and_query)
    };

    info!("Establishing upstream WebSocket connection to {}", ws_url);

    let (upstream_ws, _) = match connect_async(&ws_url).await {
        Ok(res) => res,
        Err(err) => {
            error!("Failed to connect to upstream WebSocket {}: {}", ws_url, err);
            let _ = client_ws
                .send(Message::Text(format!("Gateway WebSocket connection failed: {}", err)))
                .await;
            return;
        }
    };

    let (mut upstream_write, mut upstream_read) = upstream_ws.split();
    let (mut client_write, mut client_read) = client_ws.split();

    // Spawn bidirectional relay
    let client_to_upstream = async {
        while let Some(Ok(msg)) = client_read.next().await {
            let tungstenite_msg = match msg {
                Message::Text(t) => tokio_tungstenite::tungstenite::Message::Text(t),
                Message::Binary(b) => tokio_tungstenite::tungstenite::Message::Binary(b),
                Message::Ping(p) => tokio_tungstenite::tungstenite::Message::Ping(p),
                Message::Pong(p) => tokio_tungstenite::tungstenite::Message::Pong(p),
                Message::Close(c) => {
                    let frame = c.map(|f| tokio_tungstenite::tungstenite::protocol::CloseFrame {
                        code: tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode::from(f.code),
                        reason: f.reason.into(),
                    });
                    tokio_tungstenite::tungstenite::Message::Close(frame)
                }
            };
            if upstream_write.send(tungstenite_msg).await.is_err() {
                break;
            }
        }
    };

    let upstream_to_client = async {
        while let Some(Ok(msg)) = upstream_read.next().await {
            let axum_msg = match msg {
                tokio_tungstenite::tungstenite::Message::Text(t) => Message::Text(t),
                tokio_tungstenite::tungstenite::Message::Binary(b) => Message::Binary(b),
                tokio_tungstenite::tungstenite::Message::Ping(p) => Message::Ping(p),
                tokio_tungstenite::tungstenite::Message::Pong(p) => Message::Pong(p),
                tokio_tungstenite::tungstenite::Message::Close(c) => {
                    let frame = c.map(|f| axum::extract::ws::CloseFrame {
                        code: f.code.into(),
                        reason: f.reason.to_string().into(),
                    });
                    Message::Close(frame)
                }
                tokio_tungstenite::tungstenite::Message::Frame(_) => continue,
            };
            if client_write.send(axum_msg).await.is_err() {
                break;
            }
        }
    };

    tokio::select! {
        _ = client_to_upstream => debug!("Client to upstream WebSocket closed"),
        _ = upstream_to_client => debug!("Upstream to client WebSocket closed"),
    }
}
