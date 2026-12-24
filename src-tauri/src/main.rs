use axum::{
    extract::State,
    http::{header, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Json, Response},
    routing::{get, post},
    Router,
};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use tracing::{debug, info, warn};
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

    // Определяем директорию со статическими файлами фронтенда
    let static_dir = find_static_dir();
    info!("Static files served from: {}", static_dir);

    let app_state = AppServerState {
        mcp_server,
        static_dir,
    };

    let app = Router::new()
        .route("/mcp", post(mcp_handler))
        .route("/health", get(health))
        .route("/", get(serve_index))
        .route("/assets/*path", get(serve_static))
        .route("/*path", get(spa_fallback))
        .with_state(Arc::new(app_state));

    let addr: SocketAddr = "127.0.0.1:3100".parse().expect("invalid address");
    tracing::info!("BPM AI Studio MCP server listening on http://{}", addr);

    // Открываем браузер при запуске
    let _ = open_browser("http://127.0.0.1:3100/");

    let listener = tokio::net::TcpListener::bind(addr).await.expect("failed to bind");
    axum::serve(listener, app).await.expect("server error");
}

/// Найти директорию со статическими файлами фронтенда
fn find_static_dir() -> String {
    // Вариант 1: переменная окружения
    if let Ok(dir) = std::env::var("BPM_STATIC_DIR") {
        if Path::new(&dir).join("index.html").exists() {
            info!("Found www directory via BPM_STATIC_DIR env: {}", dir);
            return dir;
        }
    }

    // Вариант 2: рядом с exe
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(dir) = exe_path.parent() {
            let www = dir.join("www");
            if www.join("index.html").exists() {
                info!("Found www directory next to exe: {}", www.display());
                return www.to_string_lossy().to_string();
            }
            // Вариант 3: в текущей директории
            let cwd = std::env::current_dir().unwrap_or_default();
            let www_cwd = cwd.join("www");
            if www_cwd.join("index.html").exists() {
                info!("Found www directory in cwd: {}", www_cwd.display());
                return www_cwd.to_string_lossy().to_string();
            }
        }
    }

    // Вариант 4: fallback для разработки
    let fallback = "src-tauri/gen/dist".to_string();
    warn!("www directory not found, using fallback: {}", fallback);
    fallback
}

/// Состояние сервера
struct AppServerState {
    mcp_server: McpServer,
    static_dir: String,
}

/// Открыть браузер по указанному URL (Windows)
fn open_browser(url: &str) -> Result<(), Box<dyn std::error::Error>> {
    info!("Opening browser: {}", url);
    std::process::Command::new("cmd")
        .args(["/C", "start", url])
        .spawn()?;
    Ok(())
}

/// Сервируем index.html (точка входа SPA)
async fn serve_index(State(state): State<Arc<AppServerState>>) -> Response {
    let index_path = Path::new(&state.static_dir).join("index.html");
    info!("Serving index.html from: {}", index_path.display());
    match std::fs::read_to_string(&index_path) {
        Ok(content) => Html(content).into_response(),
        Err(e) => {
            warn!("Failed to read index.html: {}", e);
            Html(format!(
                "<html><body><h1>BPM AI Studio</h1><p>Frontend files not found.</p><p>Expected at: {}</p><p>Please ensure the application is installed correctly.</p></body></html>",
                index_path.display()
            ))
            .into_response()
        }
    }
}

/// Сервируем статические файлы (JS, CSS, изображения и т.д.)
async fn serve_static(
    State(state): State<Arc<AppServerState>>,
    axum::extract::Path(path): axum::extract::Path<String>,
) -> Response {
    // В axum маршрут "/assets/*path" извлекает только часть после "/assets/",
    // поэтому добавляем "assets/" обратно к пути
    let asset_path = format!("assets/{}", path);
    let file_path = Path::new(&state.static_dir).join(&asset_path);
    debug!("Serving static file: {} (raw path: {})", file_path.display(), path);
    match serve_file(&file_path) {
        Ok(response) => response,
        Err(e) => {
            warn!("Failed to serve static file {}: {}", file_path.display(), e);
            Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(axum::body::Body::empty())
                .unwrap()
        }
    }
}

/// SPA fallback: для любого不明ного роута возвращаем index.html
async fn spa_fallback(
    State(state): State<Arc<AppServerState>>,
) -> Response {
    serve_index(State(state)).await
}

/// Чтение файла с определением content-type
fn serve_file(path: &Path) -> std::io::Result<Response> {
    let content = std::fs::read(path)?;
    let content_type = content_type_from_path(path);
    let mut response = Response::new(axum::body::Body::from(content));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(content_type.as_ref()).unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    Ok(response)
}

/// Определение content-type по расширению файла (без внешних зависимостей)
fn content_type_from_path(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "eot" => "application/vnd.ms-fontobject",
        "wasm" => "application/wasm",
        "xml" => "application/xml; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

async fn health(State(_state): State<Arc<AppServerState>>) -> Json<Value> {
    Json(json!({ "status": "ok", "service": "bpm-ai-studio-mcp" }))
}

async fn mcp_handler(
    State(state): State<Arc<AppServerState>>,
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

    let response = state.mcp_server.handle_request(request).await;
    Ok(Json(response))
}
