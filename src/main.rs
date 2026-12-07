mod mega;

use axum::{
    extract::State,
    http::{header, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use std::{collections::HashMap, env, sync::Arc};
use tokio::sync::Mutex;

type Sessions = Arc<Mutex<HashMap<String, mega::MegaSession>>>;

#[derive(Clone)]
struct AppState {
    sessions: Sessions,
}

#[derive(Deserialize)]
struct LoginReq {
    email: String,
    password: String,
}

#[derive(Deserialize)]
struct SaveReq {
    title: String,
    content: String,
}

#[tokio::main]
async fn main() {
    let state = AppState {
        sessions: Arc::new(Mutex::new(HashMap::new())),
    };

    let app = Router::new()
        .route("/", get(index))
        .route("/api/login", post(login))
        .route("/api/save", post(save))
        .route("/api/logout", post(logout))
        .with_state(state);

    let port = env::var("PORT").unwrap_or_else(|_| "3000".into());
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}"))
        .await
        .unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn index() -> Html<&'static str> {
    Html(include_str!("index.html"))
}

/// Password server-la store aagaadhu. Login aana session token mattum cookie-la pogum.
async fn login(State(st): State<AppState>, Json(req): Json<LoginReq>) -> Response {
    match mega::MegaSession::login(&req.email, &req.password).await {
        Ok(session) => {
            let token = uuid::Uuid::new_v4().to_string();
            st.sessions.lock().await.insert(token.clone(), session);
            (
                StatusCode::OK,
                [(header::SET_COOKIE, format!("sid={token}; HttpOnly; Secure; SameSite=Strict; Path=/"))],
                "ok",
            )
                .into_response()
        }
        Err(e) => (StatusCode::UNAUTHORIZED, format!("Login failed: {e}")).into_response(),
    }
}

async fn save(
    State(st): State<AppState>,
    headers: axum::http::HeaderMap,
    Json(req): Json<SaveReq>,
) -> Response {
    let Some(token) = sid_from_cookie(&headers) else {
        return (StatusCode::UNAUTHORIZED, "Login pannu first").into_response();
    };
    let sessions = st.sessions.lock().await;
    let Some(session) = sessions.get(&token) else {
        return (StatusCode::UNAUTHORIZED, "Session expired").into_response();
    };
    match session.upload_text(&req.title, &req.content).await {
        Ok(()) => (StatusCode::OK, "Saved to MEGA").into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("Save failed: {e}")).into_response(),
    }
}

async fn logout(State(st): State<AppState>, headers: axum::http::HeaderMap) -> Response {
    if let Some(token) = sid_from_cookie(&headers) {
        st.sessions.lock().await.remove(&token);
    }
    (StatusCode::OK, [(header::SET_COOKIE, "sid=; Max-Age=0; Path=/")], "ok").into_response()
}

fn sid_from_cookie(headers: &axum::http::HeaderMap) -> Option<String> {
    headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|c| c.trim().strip_prefix("sid=").map(str::to_string))
        }
