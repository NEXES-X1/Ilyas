use axum::{extract::State, http::StatusCode, response::{Html, IntoResponse}, routing::get, Json, Router};
use serde::Serialize;
use std::{env, sync::Arc, time::{Duration, SystemTime, UNIX_EPOCH}};
use tokio::sync::RwLock;
use tower_http::trace::TraceLayer;

#[derive(Clone)]
struct AppState {
    started_at: u64,
    target_url: Option<String>,
    interval_seconds: u64,
    status: Arc<RwLock<PingStatus>>,
    client: reqwest::Client,
}

#[derive(Clone, Default, Serialize)]
struct PingStatus {
    last_check_at: Option<u64>,
    last_success_at: Option<u64>,
    last_http_status: Option<u16>,
    last_error: Option<String>,
    checks: u64,
    successes: u64,
}

#[derive(Serialize)]
struct StatusResponse {
    app: &'static str,
    started_at: u64,
    uptime_seconds: u64,
    target_url: Option<String>,
    interval_seconds: u64,
    ping: PingStatus,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

async fn home() -> Html<&'static str> {
    Html(include_str!("../static/index.html"))
}

async fn health() -> impl IntoResponse {
    (StatusCode::OK, "ok")
}

async fn api_status(State(state): State<AppState>) -> Json<StatusResponse> {
    let ping = state.status.read().await.clone();
    Json(StatusResponse {
        app: "Render KeepAlive",
        started_at: state.started_at,
        uptime_seconds: now().saturating_sub(state.started_at),
        target_url: state.target_url.clone(),
        interval_seconds: state.interval_seconds,
        ping,
    })
}

async fn ping_worker(state: AppState) {
    let Some(url) = state.target_url.clone() else {
        tracing::warn!("TARGET_URL is not configured; background pings are disabled");
        return;
    };

    let mut ticker = tokio::time::interval(Duration::from_secs(state.interval_seconds));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        ticker.tick().await;
        let checked_at = now();
        let result = state.client.get(&url).send().await;
        let mut status = state.status.write().await;
        status.checks += 1;
        status.last_check_at = Some(checked_at);
        match result {
            Ok(response) => {
                let code = response.status().as_u16();
                status.last_http_status = Some(code);
                if response.status().is_success() {
                    status.successes += 1;
                    status.last_success_at = Some(checked_at);
                    status.last_error = None;
                    tracing::info!("Keepalive ping succeeded: HTTP {code}");
                } else {
                    status.last_error = Some(format!("Target returned HTTP {code}"));
                    tracing::warn!("Keepalive target returned HTTP {code}");
                }
            }
            Err(error) => {
                status.last_http_status = None;
                status.last_error = Some(error.to_string());
                tracing::warn!("Keepalive ping failed: {error}");
            }
        }
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(env::var("RUST_LOG").unwrap_or_else(|_| "info".into()))
        .init();

    let port: u16 = env::var("PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(3000);
    let interval_seconds: u64 = env::var("PING_INTERVAL_SECONDS")
        .ok().and_then(|v| v.parse().ok()).unwrap_or(600).clamp(60, 3600);
    let target_url = env::var("TARGET_URL").ok().filter(|v| {
        let value = v.trim();
        value.starts_with("https://") || value.starts_with("http://")
    });
    if env::var("TARGET_URL").is_ok() && target_url.is_none() {
        tracing::warn!("TARGET_URL must begin with http:// or https://; pings disabled");
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("Render-KeepAlive/1.0")
        .build()
        .expect("HTTP client could not be created");

    let state = AppState {
        started_at: now(),
        target_url,
        interval_seconds,
        status: Arc::new(RwLock::new(PingStatus::default())),
        client,
    };

    tokio::spawn(ping_worker(state.clone()));

    let app = Router::new()
        .route("/", get(home))
        .route("/health", get(health))
        .route("/api/status", get(api_status))
        .with_state(state)
        .layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
        .await
        .expect("server failed to bind");
    tracing::info!("Render KeepAlive listening on 0.0.0.0:{port}");
    axum::serve(listener, app).await.expect("server failed");
}
