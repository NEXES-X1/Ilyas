use axum::{extract::{Path, Query, State}, http::{HeaderMap, StatusCode}, response::{Html, IntoResponse}, routing::{get, post, delete}, Json, Router};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, net::SocketAddr, sync::Arc, time::{Duration, SystemTime, UNIX_EPOCH}};
use tokio::sync::RwLock;
use tower_http::{limit::RequestBodyLimitLayer, trace::TraceLayer};
use uuid::Uuid;

const TTL: u64 = 3600;
const MAX_MESSAGES: usize = 500;
const MAX_MEMBERS: usize = 50;
const MAX_TEXT: usize = 4000;

#[derive(Clone)] struct AppState { rooms: Arc<RwLock<HashMap<String, Room>>> }
#[derive(Clone, Serialize)] struct Message { id: u64, member_id: String, name: String, text: String, created_at: u64 }
struct Room { owner: String, members: HashSet<String>, messages: Vec<Message>, next_id: u64, touched: u64 }
#[derive(Serialize)] struct Created { code: String, member_id: String, owner_token: String }
#[derive(Serialize)] struct Joined { member_id: String }
#[derive(Serialize)] struct Messages { messages: Vec<Message> }
#[derive(Serialize)] struct ErrorBody { error: String }
#[derive(Deserialize)] struct JoinBody { name: Option<String> }
#[derive(Deserialize)] struct SendBody { member_id: String, name: String, text: String }
#[derive(Deserialize)] struct Since { after: Option<u64> }
#[derive(Deserialize)] struct CloseBody { owner_token: String }

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() }
fn err(code: StatusCode, msg: &'static str) -> (StatusCode, Json<ErrorBody>) { (code, Json(ErrorBody { error: msg.into() })) }
fn name(v: Option<String>) -> String {
    let s: String = v.unwrap_or_default().chars().filter(|c| !c.is_control()).take(24).collect();
    let s = s.trim(); if s.is_empty() { "Guest".into() } else { s.into() }
}
fn code() -> String {
    const A: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let b = Uuid::new_v4(); (0..6).map(|i| A[(b.as_bytes()[i] as usize) % A.len()] as char).collect()
}
async fn index() -> Html<&'static str> { Html(include_str!("../static/index.html")) }
async fn health() -> &'static str { "ok" }

async fn create(State(s): State<AppState>) -> impl IntoResponse {
    let mut rooms = s.rooms.write().await;
    let mut c = code(); while rooms.contains_key(&c) { c = code(); }
    let member = Uuid::new_v4().to_string(); let owner = Uuid::new_v4().to_string();
    let mut members = HashSet::new(); members.insert(member.clone());
    rooms.insert(c.clone(), Room { owner: owner.clone(), members, messages: vec![], next_id: 1, touched: now() });
    Json(Created { code: c, member_id: member, owner_token: owner })
}
async fn join(State(s): State<AppState>, Path(c): Path<String>, Json(_b): Json<JoinBody>) -> impl IntoResponse {
    let c = c.to_ascii_uppercase(); let mut rooms = s.rooms.write().await;
    let expired = rooms.get(&c).map(|r| now().saturating_sub(r.touched) >= TTL).unwrap_or(false);
    if expired { rooms.remove(&c); return err(StatusCode::NOT_FOUND, "Room expired").into_response(); }
    let room = match rooms.get_mut(&c) { Some(r) => r, None => return err(StatusCode::NOT_FOUND, "Room not found or expired").into_response() };
    if room.members.len() >= MAX_MEMBERS { return err(StatusCode::CONFLICT, "Room is full").into_response(); }
    let member = Uuid::new_v4().to_string(); room.members.insert(member.clone()); room.touched = now();
    Json(Joined { member_id: member }).into_response()
}
fn member(h: &HeaderMap) -> Option<String> { h.get("x-member-id")?.to_str().ok().map(str::to_owned) }
async fn list(State(s): State<AppState>, Path(c): Path<String>, h: HeaderMap, Query(q): Query<Since>) -> impl IntoResponse {
    let id = match member(&h) { Some(v) => v, None => return err(StatusCode::UNAUTHORIZED, "Join the room first").into_response() };
    let mut rooms = s.rooms.write().await;
    let r = match rooms.get_mut(&c.to_ascii_uppercase()) { Some(v) => v, None => return err(StatusCode::NOT_FOUND, "Room not found or expired").into_response() };
    if !r.members.contains(&id) { return err(StatusCode::FORBIDDEN, "Not a room member").into_response(); }
    if now().saturating_sub(r.touched) >= TTL { return err(StatusCode::NOT_FOUND, "Room expired").into_response(); }
    r.touched = now(); let after = q.after.unwrap_or(0);
    let messages = r.messages.iter().filter(|m| m.id > after).cloned().collect();
    Json(Messages { messages }).into_response()
}
async fn send(State(s): State<AppState>, Path(c): Path<String>, Json(b): Json<SendBody>) -> impl IntoResponse {
    let text = b.text.trim();
    if text.is_empty() { return err(StatusCode::BAD_REQUEST, "Message cannot be empty").into_response(); }
    if text.chars().count() > MAX_TEXT { return err(StatusCode::PAYLOAD_TOO_LARGE, "Message is too long").into_response(); }
    let mut rooms = s.rooms.write().await;
    let r = match rooms.get_mut(&c.to_ascii_uppercase()) { Some(v) => v, None => return err(StatusCode::NOT_FOUND, "Room not found or expired").into_response() };
    if !r.members.contains(&b.member_id) { return err(StatusCode::FORBIDDEN, "Not a room member").into_response(); }
    let t = now(); if t.saturating_sub(r.touched) >= TTL { return err(StatusCode::NOT_FOUND, "Room expired").into_response(); }
    let m = Message { id: r.next_id, member_id: b.member_id, name: name(Some(b.name)), text: text.into(), created_at: t };
    r.next_id += 1; r.messages.push(m.clone());
    if r.messages.len() > MAX_MESSAGES { let n = r.messages.len() - MAX_MESSAGES; r.messages.drain(0..n); }
    r.touched = t; Json(m).into_response()
}
async fn close(State(s): State<AppState>, Path(c): Path<String>, Json(b): Json<CloseBody>) -> impl IntoResponse {
    let mut rooms = s.rooms.write().await; let key = c.to_ascii_uppercase();
    match rooms.get(&key) {
        Some(r) if r.owner == b.owner_token => { rooms.remove(&key); StatusCode::NO_CONTENT.into_response() }
        Some(_) => err(StatusCode::FORBIDDEN, "Only the creator can close this room").into_response(),
        None => err(StatusCode::NOT_FOUND, "Room already expired").into_response()
    }
}
#[tokio::main] async fn main() {
    let state = AppState { rooms: Arc::new(RwLock::new(HashMap::new())) };
    let cleaner = state.clone();
    tokio::spawn(async move { let mut tick = tokio::time::interval(Duration::from_secs(60)); loop {
        tick.tick().await; let cutoff = now().saturating_sub(TTL);
        cleaner.rooms.write().await.retain(|_, r| r.touched > cutoff);
    }});
    let app = Router::new().route("/", get(index)).route("/health", get(health))
        .route("/api/rooms", post(create))
        .route("/api/rooms/{code}/join", post(join))
        .route("/api/rooms/{code}/messages", get(list).post(send))
        .route("/api/rooms/{code}", delete(close))
        .layer(RequestBodyLimitLayer::new(16 * 1024)).layer(TraceLayer::new_for_http()).with_state(state);
    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".into());
    let addr: SocketAddr = format!("0.0.0.0:{port}").parse().expect("PORT must be a number");
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind failed");
    println!("TempChat listening on {addr}"); axum::serve(listener, app).await.expect("server failed");
}
