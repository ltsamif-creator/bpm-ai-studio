use axum::{
    extract::State,
    response::Json,
    routing::post,
    Router,
};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::sync::Arc;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use bpm_ai_studio::mcp_server::McpServer;
use bpm_ai_studio::handlers::AppState;
use bpm_ai_studio::handlers::kb::KnowledgeHandlers;
use bpm_ai_studio::db;

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into()),
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let db_path = std::env::var("BPM_STUDIO_DB_PATH")
        .unwrap_or_else(|_| "bpm_ai_studio.db".to_string());

    let pool = db::init_pool(&db_path).await.expect("failed to init database");
    db::run_migrations(&pool).expect("failed to run migrations");

    let kb_dir = std::env::var("BPM_KNOWLEDGE_DIR")
        .unwrap_or_else(|_| "knowledge".to_string());
    let kb_handlers = KnowledgeHandlers::new(&kb_dir);

    let app_state = Arc::new(AppState {
        db: pool,
        kb: kb_handlers,
    });
    let mcp_server = McpServer::new(app_state);

    let app = Router::new()
        .route("/mcp", post(mcp_handler))
        .route("/health", axum::routing::get(health))
        .with_state(Arc::new(mcp_server));

    let addr: SocketAddr = "127.0.0.1:3100".parse().expect("invalid address");
    tracing::info!("BPM AI Studio MCP server listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.expect("failed to bind");
    axum::serve(listener, app).await.expect("server error");
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok", "service": "bpm-ai-studio-mcp" }))
}

async fn mcp_handler(
    State(server): State<Arc<McpServer>>,
    body: axum::body::Body,
) -> Result<Json<Value>, axum::http::StatusCode> {
    let bytes = match axum::body::to_bytes(body, usize::MAX).await {
        Ok(b) => b,
        Err(_) => return Err(axum::http::StatusCode::BAD_REQUEST),
    };

    let request: Value = match serde_json::from_slice(&bytes) {
        Ok(v) => v,
        Err(_) => return Err(axum::http::StatusCode::BAD_REQUEST),
    };

    let response = server.handle_request(request).await;
    Ok(Json(response))
}
