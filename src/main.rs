use axum::{
    extract::{ConnectInfo, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{Mutex, RwLock};
use tower_http::{limit::RequestBodyLimitLayer, trace::TraceLayer};
use uuid::Uuid;

const ROOM_TTL_SECONDS: u64 = 60 * 60;
const MAX_MESSAGES: usize = 200;
const MAX_MEMBERS: usize = 2;
const MAX_ACTIVE_ROOMS: usize = 200;
const MAX_TEXT_CHARS: usize = 2_000;

#[derive(Clone)]
struct AppState {
    rooms: Arc<RwLock<HashMap<String, Room>>>,
    rate_limits: Arc<Mutex<HashMap<String, RateWindow>>>,
}

struct Room {
    members: HashMap<String, String>,
    messages: Vec<Message>,
    next_id: u64,
    touched_at: u64,
}

#[derive(Clone)]
struct RateWindow {
    started_at: u64,
    count: u32,
}

#[derive(Clone, Serialize)]
struct Message {
    id: u64,
    member_id: String,
    name: String,
    text: String,
    created_at: u64,
}

#[derive(Serialize)]
struct Created {
    code: String,
    member_id: String,
}

#[derive(Serialize)]
struct Joined {
    member_id: String,
}

#[derive(Serialize)]
struct MessageList {
    messages: Vec<Message>,
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

#[derive(Deserialize)]
struct NameBody {
    name: Option<String>,
}

#[derive(Deserialize)]
struct SendBody {
    text: String,
}

#[derive(Deserialize)]
struct Since {
    after: Option<u64>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn error(status: StatusCode, message: &'static str) -> Response {
    (status, Json(ErrorBody { error: message.into() })).into_response()
}

fn clean_name(value: Option<String>) -> String {
    let value: String = value
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(24)
        .collect();
    let value = value.trim();
    if value.is_empty() { "Guest".to_string() } else { value.to_string() }
}

fn make_room_code() -> String {
    let random = u128::from_be_bytes(*Uuid::new_v4().as_bytes());
    format!("{:05}", random % 100_000)
}

fn member_id(headers: &HeaderMap) -> Option<String> {
    let value = headers.get("x-member-id")?.to_str().ok()?;
    if value.is_empty() || value.len() > 64 { return None; }
    Some(value.to_string())
}

fn client_ip(headers: &HeaderMap, remote: SocketAddr) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').rev().find_map(|part| part.trim().parse::<IpAddr>().ok()))
        .unwrap_or(remote.ip())
        .to_string()
}

async fn allow_rate(state: &AppState, key: String, max_requests: u32, window_seconds: u64) -> bool {
    let current = now();
    let mut limits = state.rate_limits.lock().await;
    if limits.len() > 4_096 {
        limits.retain(|_, entry| current.saturating_sub(entry.started_at) < 3_600);
    }
    if !limits.contains_key(&key) && limits.len() >= 8_192 {
        return false;
    }
    let entry = limits.entry(key).or_insert(RateWindow { started_at: current, count: 0 });
    if current.saturating_sub(entry.started_at) >= window_seconds {
        entry.started_at = current;
        entry.count = 0;
    }
    if entry.count >= max_requests { return false; }
    entry.count += 1;
    true
}

async fn index() -> Html<&'static str> {
    Html(include_str!("../static/index.html"))
}

async fn health() -> &'static str { "ok" }

async fn create_room(
    State(state): State<AppState>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<NameBody>,
) -> Response {
    let ip = client_ip(&headers, remote);
    if !allow_rate(&state, format!("create:{ip}"), 6, 60).await {
        return error(StatusCode::TOO_MANY_REQUESTS, "Too many room requests. Try again in a minute.");
    }

    let display_name = clean_name(body.name);
    let mut rooms = state.rooms.write().await;
    if rooms.len() >= MAX_ACTIVE_ROOMS {
        return error(StatusCode::SERVICE_UNAVAILABLE, "The server is at its temporary room limit. Try again later.");
    }
    let mut code = make_room_code();
    while rooms.contains_key(&code) { code = make_room_code(); }

    let member = Uuid::new_v4().to_string();
    let mut members = HashMap::new();
    members.insert(member.clone(), display_name);
    rooms.insert(code.clone(), Room {
        members, messages: Vec::new(), next_id: 1, touched_at: now(),
    });

    Json(Created { code, member_id: member }).into_response()
}

async fn join_room(
    State(state): State<AppState>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(code): Path<String>,
    Json(body): Json<NameBody>,
) -> Response {
    let ip = client_ip(&headers, remote);
    if !allow_rate(&state, format!("join:{ip}"), 12, 60).await {
        return error(StatusCode::TOO_MANY_REQUESTS, "Too many join attempts. Try again in a minute.");
    }
    if code.len() != 5 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return error(StatusCode::BAD_REQUEST, "Enter a valid 5-digit room code.");
    }

    let mut rooms = state.rooms.write().await;
    let expired = rooms.get(&code)
        .map(|room| now().saturating_sub(room.touched_at) >= ROOM_TTL_SECONDS)
        .unwrap_or(false);
    if expired {
        rooms.remove(&code);
        return error(StatusCode::NOT_FOUND, "This room has expired.");
    }

    let room = match rooms.get_mut(&code) {
        Some(room) => room,
        None => return error(StatusCode::NOT_FOUND, "Room not found. Check the code and try again."),
    };
    if room.members.len() >= MAX_MEMBERS {
        return error(StatusCode::CONFLICT, "This room is full. Only 2 people can join.");
    }

    let member = Uuid::new_v4().to_string();
    room.members.insert(member.clone(), clean_name(body.name));
    room.touched_at = now();
    Json(Joined { member_id: member }).into_response()
}

async fn list_messages(
    State(state): State<AppState>,
    Path(code): Path<String>,
    headers: HeaderMap,
    Query(query): Query<Since>,
) -> Response {
    let member = match member_id(&headers) {
        Some(value) => value,
        None => return error(StatusCode::UNAUTHORIZED, "Join this room first."),
    };
    let mut rooms = state.rooms.write().await;
    let expired = rooms.get(&code)
        .map(|room| now().saturating_sub(room.touched_at) >= ROOM_TTL_SECONDS)
        .unwrap_or(false);
    if expired {
        rooms.remove(&code);
        return error(StatusCode::NOT_FOUND, "This room has expired.");
    }

    let room = match rooms.get_mut(&code) {
        Some(room) => room,
        None => return error(StatusCode::NOT_FOUND, "This room has been closed or expired."),
    };
    if !room.members.contains_key(&member) {
        return error(StatusCode::FORBIDDEN, "You are not a member of this room.");
    }
    room.touched_at = now();
    let after = query.after.unwrap_or(0);
    let messages = room.messages.iter()
        .filter(|message| message.id > after)
        .cloned()
        .collect();
    Json(MessageList { messages }).into_response()
}

async fn send_message(
    State(state): State<AppState>,
    Path(code): Path<String>,
    headers: HeaderMap,
    Json(body): Json<SendBody>,
) -> Response {
    let member = match member_id(&headers) {
        Some(value) => value,
        None => return error(StatusCode::UNAUTHORIZED, "Join this room first."),
    };
    let text = body.text.trim();
    if text.is_empty() {
        return error(StatusCode::BAD_REQUEST, "Message cannot be empty.");
    }
    if text.chars().count() > MAX_TEXT_CHARS {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "Message is too long. Maximum 2,000 characters.");
    }

    let mut rooms = state.rooms.write().await;
    let expired = rooms.get(&code)
        .map(|room| now().saturating_sub(room.touched_at) >= ROOM_TTL_SECONDS)
        .unwrap_or(false);
    if expired {
        rooms.remove(&code);
        return error(StatusCode::NOT_FOUND, "This room has expired.");
    }

    let room = match rooms.get_mut(&code) {
        Some(room) => room,
        None => return error(StatusCode::NOT_FOUND, "This room has been closed or expired."),
    };
    let display_name = match room.members.get(&member) {
        Some(name) => name.clone(),
        None => return error(StatusCode::FORBIDDEN, "You are not a member of this room."),
    };
    if !allow_rate(&state, format!("send:{member}"), 20, 10).await {
        return error(StatusCode::TOO_MANY_REQUESTS, "You're sending messages too quickly. Please slow down.");
    }

    let timestamp = now();
    let message = Message {
        id: room.next_id,
        member_id: member,
        name: display_name,
        text: text.to_string(),
        created_at: timestamp,
    };
    room.next_id += 1;
    room.messages.push(message.clone());
    if room.messages.len() > MAX_MESSAGES {
        let remove_count = room.messages.len() - MAX_MESSAGES;
        room.messages.drain(0..remove_count);
    }
    room.touched_at = timestamp;
    Json(message).into_response()
}

async fn close_room(
    State(state): State<AppState>,
    Path(code): Path<String>,
    headers: HeaderMap,
) -> Response {
    let member = match member_id(&headers) {
        Some(value) => value,
        None => return error(StatusCode::UNAUTHORIZED, "Join this room first."),
    };
    let mut rooms = state.rooms.write().await;
    match rooms.get(&code) {
        Some(room) if room.members.contains_key(&member) => {
            // Removing this room drops its messages and member records from server memory.
            rooms.remove(&code);
            StatusCode::NO_CONTENT.into_response()
        }
        Some(_) => error(StatusCode::FORBIDDEN, "You are not a member of this room."),
        None => error(StatusCode::NOT_FOUND, "This room is already closed."),
    }
}

#[tokio::main]
async fn main() {
    let state = AppState {
        rooms: Arc::new(RwLock::new(HashMap::new())),
        rate_limits: Arc::new(Mutex::new(HashMap::new())),
    };
    let cleaner = state.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(60));
        loop {
            tick.tick().await;
            let cutoff = now().saturating_sub(ROOM_TTL_SECONDS);
            cleaner.rooms.write().await.retain(|_, room| room.touched_at > cutoff);
        }
    });

    let app = Router::new()
        .route("/", get(index))
        .route("/health", get(health))
        .route("/api/rooms", post(create_room))
        .route("/api/rooms/{code}/join", post(join_room))
        .route("/api/rooms/{code}/messages", get(list_messages).post(send_message))
        .route("/api/rooms/{code}", delete(close_room))
        .layer(RequestBodyLimitLayer::new(8 * 1024))
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let address: SocketAddr = format!("0.0.0.0:{port}").parse().expect("PORT must be a valid number");
    let listener = tokio::net::TcpListener::bind(address).await.expect("Failed to bind HTTP listener");
    println!("Ilyas TempChat listening on {address}");
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .await
        .expect("HTTP server failed");
}
