use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::{Html, IntoResponse},
    routing::get,
    Router,
};
use futures_util::{SinkExt, StreamExt};
use rand::Rng;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::mpsc;

const MAX_TEXT_CHARS: usize = 2000;
const MAX_IMAGE_CHARS: usize = 3_000_000; // base64 data URL, roughly 2 MB image
const MAX_HISTORY: usize = 200;
const MAX_ROOM_MEMBERS: usize = 2;

type Tx = mpsc::UnboundedSender<String>;

#[derive(Default)]
struct Room {
    members: Vec<(u64, Tx)>,
    history: Vec<Value>,
}

#[derive(Clone)]
struct AppState {
    rooms: Arc<Mutex<HashMap<String, Room>>>,
    next_id: Arc<AtomicU64>,
}

#[tokio::main]
async fn main() {
    let state = AppState {
        rooms: Arc::new(Mutex::new(HashMap::new())),
        next_id: Arc::new(AtomicU64::new(1)),
    };

    let app = Router::new()
        .route("/", get(index))
        .route("/ws", get(ws_handler))
        .with_state(state);

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(10000);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    println!("listening on {addr}");
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("bind failed");
    axum::serve(listener, app).await.expect("server error");
}

async fn index() -> Html<&'static str> {
    Html(include_str!("../static/index.html"))
}

async fn ws_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> impl IntoResponse {
    ws.max_message_size(4 * 1024 * 1024)
        .on_upgrade(move |socket| handle_socket(socket, state))
}

fn new_code() -> String {
    rand::thread_rng().gen_range(100_000..=999_999).to_string()
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn send_json(tx: &Tx, v: Value) {
    let _ = tx.send(v.to_string());
}

/// Adds a user to a room. Returns the room history on success.
fn try_join(state: &AppState, code: &str, id: u64, tx: Tx) -> Result<Vec<Value>, &'static str> {
    let mut rooms = state.rooms.lock().unwrap();
    let room = rooms.get_mut(code).ok_or("Room not found")?;
    if room.members.len() >= MAX_ROOM_MEMBERS {
        return Err("Room is full");
    }
    let notice = json!({"type": "peer_joined"}).to_string();
    for (_, t) in &room.members {
        let _ = t.send(notice.clone());
    }
    room.members.push((id, tx));
    Ok(room.history.clone())
}

/// Stores a message in the room and sends it to everyone in it.
fn store_and_broadcast(state: &AppState, code: &str, msg: Value) -> bool {
    let mut rooms = state.rooms.lock().unwrap();
    let Some(room) = rooms.get_mut(code) else {
        return false;
    };
    let text = msg.to_string();
    for (_, t) in &room.members {
        let _ = t.send(text.clone());
    }
    room.history.push(msg);
    if room.history.len() > MAX_HISTORY {
        let overflow = room.history.len() - MAX_HISTORY;
        room.history.drain(0..overflow);
    }
    true
}

/// Removes a user from a room. Empty rooms are dropped.
fn leave_room(state: &AppState, code: &str, id: u64) {
    let mut rooms = state.rooms.lock().unwrap();
    let Some(room) = rooms.get_mut(code) else {
        return;
    };
    room.members.retain(|(mid, _)| *mid != id);
    if room.members.is_empty() {
        rooms.remove(code);
        return;
    }
    let notice = json!({"type": "peer_left"}).to_string();
    for (_, t) in &room.members {
        let _ = t.send(notice.clone());
    }
}

async fn handle_socket(socket: WebSocket, state: AppState) {
    let (mut sink, mut stream) = socket.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let my_id = state.next_id.fetch_add(1, Ordering::Relaxed);

    let writer = tokio::spawn(async move {
        while let Some(text) = rx.recv().await {
            if sink.send(Message::Text(text)).await.is_err() {
                break;
            }
        }
    });

    let mut current: Option<String> = None;

    while let Some(Ok(msg)) = stream.next().await {
        let Message::Text(text) = msg else { continue };
        let Ok(req) = serde_json::from_str::<Value>(&text) else {
            continue;
        };

        match req["type"].as_str().unwrap_or("") {
            "create" => {
                if current.is_some() {
                    send_json(&tx, json!({"type": "error", "msg": "Already in a room"}));
                    continue;
                }
                let code = {
                    let mut rooms = state.rooms.lock().unwrap();
                    let mut code = new_code();
                    while rooms.contains_key(&code) {
                        code = new_code();
                    }
                    rooms.insert(code.clone(), Room::default());
                    code
                };
                match try_join(&state, &code, my_id, tx.clone()) {
                    Ok(_) => {
                        send_json(&tx, json!({"type": "room", "code": code, "you": my_id}));
                        current = Some(code);
                    }
                    Err(e) => send_json(&tx, json!({"type": "error", "msg": e})),
                }
            }

            "join" => {
                if current.is_some() {
                    send_json(&tx, json!({"type": "error", "msg": "Already in a room"}));
                    continue;
                }
                let code = req["code"].as_str().unwrap_or("").trim().to_string();
                if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
                    send_json(&tx, json!({"type": "error", "msg": "6 digit code podunga"}));
                    continue;
                }
                match try_join(&state, &code, my_id, tx.clone()) {
                    Ok(history) => {
                        send_json(
                            &tx,
                            json!({"type": "joined", "code": code, "you": my_id, "history": history}),
                        );
                        current = Some(code);
                    }
                    Err(e) => send_json(&tx, json!({"type": "error", "msg": e})),
                }
            }

            "text" => {
                let Some(code) = current.as_deref() else {
                    send_json(&tx, json!({"type": "error", "msg": "Room la illa"}));
                    continue;
                };
                let body = req["text"].as_str().unwrap_or("").trim().to_string();
                if body.is_empty() || body.chars().count() > MAX_TEXT_CHARS {
                    send_json(&tx, json!({"type": "error", "msg": "Message invalid"}));
                    continue;
                }
                let msg = json!({
                    "type": "message",
                    "kind": "text",
                    "from": my_id,
                    "content": body,
                    "time": now_secs()
                });
                if !store_and_broadcast(&state, code, msg) {
                    send_json(&tx, json!({"type": "error", "msg": "Room illa"}));
                }
            }

            "image" => {
                let Some(code) = current.as_deref() else {
                    send_json(&tx, json!({"type": "error", "msg": "Room la illa"}));
                    continue;
                };
                let data = req["data"].as_str().unwrap_or("");
                let valid = data.starts_with("data:image/")
                    && data.contains(";base64,")
                    && data.len() <= MAX_IMAGE_CHARS;
                if !valid {
                    send_json(&tx, json!({"type": "error", "msg": "Image too big or invalid"}));
                    continue;
                }
                let msg = json!({
                    "type": "message",
                    "kind": "image",
                    "from": my_id,
                    "content": data,
                    "time": now_secs()
                });
                if !store_and_broadcast(&state, code, msg) {
                    send_json(&tx, json!({"type": "error", "msg": "Room illa"}));
                }
            }

            "delete" => {
                if let Some(code) = current.take() {
                    let mut rooms = state.rooms.lock().unwrap();
                    if let Some(room) = rooms.remove(&code) {
                        let notice = json!({"type": "deleted"}).to_string();
                        for (_, t) in &room.members {
                            let _ = t.send(notice.clone());
                        }
                    }
                }
            }

            _ => {}
        }
    }

    if let Some(code) = current.take() {
        leave_room(&state, &code, my_id);
    }
    writer.abort();
}
