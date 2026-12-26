use axum::{
    extract::State,
    http::{header, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Json, Response},
    routing::{get, post},
    Router,
};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tracing::{debug, info, warn};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use bpm_ai_studio::db;
use bpm_ai_studio::handlers::kb::KnowledgeHandlers;
use bpm_ai_studio::handlers::AppState;
use bpm_ai_studio::mcp_server::McpServer;

const DEFAULT_PORT: u16 = 3100;

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into()),
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let db_path = resolve_db_path();
    let pool = db::init_pool(&db_path)
        .await
        .expect("failed to init database");
    db::run_migrations(&pool).expect("failed to run migrations");
    info!("Database: {}", db_path);

    let kb_dir = resolve_knowledge_dir();
    info!("Knowledge base dir: {}", kb_dir);
    let kb_handlers = KnowledgeHandlers::new(&kb_dir);

    let app_state = Arc::new(AppState {
        db: pool,
        kb: kb_handlers,
    });
    let mcp_server = McpServer::new(app_state);

    let static_dir = find_static_dir();
    info!("Static files served from: {}", static_dir);

    let app_state = AppServerState {
        mcp_server,
        static_dir,
    };

    let app = Router::new()
        .route("/mcp", post(mcp_handler))
        .route("/health", get(health))
        .route("/favicon.ico", get(favicon))
        .route("/", get(serve_index))
        .route("/assets/*path", get(serve_static))
        .route("/*path", get(spa_fallback))
        .with_state(Arc::new(app_state));

    let port = resolve_port();
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let url = format!("http://{}/", addr);
    let open_browser_enabled = !is_env_truthy("BPM_NO_BROWSER");

    // Сначала занимаем порт. Если он уже занят другим экземпляром приложения —
    // не падаем, а открываем уже работающий экземпляр в браузере.
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(listener) => listener,
        Err(e) => {
            if tokio::net::TcpStream::connect(addr).await.is_ok() {
                warn!(
                    "Порт {} уже занят запущенным экземпляром BPM AI Studio — открываю {}",
                    port, url
                );
                if open_browser_enabled {
                    let _ = open_browser(&url);
                }
                return;
            }
            tracing::error!("Не удалось занять {}: {}", addr, e);
            std::process::exit(1);
        }
    };

    info!("BPM AI Studio MCP server listening on http://{}", addr);
    if open_browser_enabled {
        if let Err(e) = open_browser(&url) {
            warn!("Не удалось открыть браузер: {}", e);
        }
    }

    if let Err(e) = axum::serve(listener, app).await {
        tracing::error!("Server error: {}", e);
        std::process::exit(1);
    }
}

fn is_env_truthy(name: &str) -> bool {
    match std::env::var(name) {
        Ok(value) => matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        ),
        Err(_) => false,
    }
}

fn resolve_port() -> u16 {
    std::env::var("BPM_PORT")
        .ok()
        .and_then(|v| v.trim().parse::<u16>().ok())
        .filter(|port| *port > 0)
        .unwrap_or(DEFAULT_PORT)
}

/// Каталог данных приложения: `%LOCALAPPDATA%\BPM AI Studio` (Windows),
/// иначе — каталог рядом с исполняемым файлом.
fn data_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let trimmed = local.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("BPM AI Studio");
        }
    }
    exe_dir().unwrap_or_else(|| PathBuf::from("."))
}

fn resolve_db_path() -> String {
    if let Ok(path) = std::env::var("BPM_STUDIO_DB_PATH") {
        if !path.trim().is_empty() {
            return path;
        }
    }

    let data = data_dir();
    let _ = std::fs::create_dir_all(&data);
    let target = data.join("bpm_ai_studio.db");

    // Переносим базу из старой установки рядом с exe, если она там есть,
    // а в каталоге данных базы ещё нет.
    if !target.exists() {
        if let Some(dir) = exe_dir() {
            let legacy = dir.join("bpm_ai_studio.db");
            if legacy.is_file() {
                if let Err(e) = std::fs::copy(&legacy, &target) {
                    warn!(
                        "Не удалось скопировать существующую базу {}: {}",
                        legacy.display(),
                        e
                    );
                    return legacy.to_string_lossy().to_string();
                }
                info!(
                    "База перенесена из {} в {}",
                    legacy.display(),
                    target.display()
                );
            }
        }
    }

    target.to_string_lossy().to_string()
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|p| p.to_path_buf()))
}

fn resolve_knowledge_dir() -> String {
    if let Ok(dir) = std::env::var("BPM_KNOWLEDGE_DIR") {
        if !dir.trim().is_empty() {
            return dir;
        }
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(dir) = exe_dir() {
        candidates.push(dir.join("knowledge"));
    }
    let cwd = std::env::current_dir().unwrap_or_default();
    candidates.push(cwd.join("knowledge"));
    candidates.push(cwd.join("..").join("knowledge"));

    for candidate in &candidates {
        if candidate.is_dir() && has_markdown_files(candidate) {
            return candidate.to_string_lossy().to_string();
        }
    }
    candidates
        .first()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "knowledge".to_string())
}

fn has_markdown_files(dir: &Path) -> bool {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries.flatten().any(|entry| {
                entry
                    .path()
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("md"))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

/// Поиск каталога со статикой фронтенда.
fn find_static_dir() -> String {
    // 1. Явное указание через переменную окружения
    if let Ok(dir) = std::env::var("BPM_STATIC_DIR") {
        if !dir.trim().is_empty() && Path::new(&dir).join("index.html").exists() {
            info!("Found www directory via BPM_STATIC_DIR env: {}", dir);
            return dir;
        }
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(dir) = exe_dir() {
        // 2. Рядом с exe (установленное приложение и портативная сборка)
        candidates.push(dir.join("www"));
        // 3. Относительно target/release при запуске из репозитория
        candidates.push(dir.join("..").join("..").join("gen").join("dist"));
    }
    let cwd = std::env::current_dir().unwrap_or_default();
    // 4. Текущий каталог (портативная сборка / запуск из корня репозитория)
    candidates.push(cwd.join("www"));
    candidates.push(cwd.join("src-tauri").join("gen").join("dist"));
    // 5. Запуск `cargo run` из каталога src-tauri
    candidates.push(cwd.join("gen").join("dist"));

    for candidate in &candidates {
        if candidate.join("index.html").exists() {
            info!("Found www directory: {}", candidate.display());
            return candidate.to_string_lossy().to_string();
        }
    }

    let fallback = "src-tauri/gen/dist".to_string();
    warn!("www directory not found, using fallback: {}", fallback);
    fallback
}

/// Состояние HTTP-сервера приложения
struct AppServerState {
    mcp_server: McpServer,
    static_dir: String,
}

/// Открытие URL в браузере по умолчанию (Windows)
fn open_browser(url: &str) -> Result<(), Box<dyn std::error::Error>> {
    info!("Opening browser: {}", url);
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()?;
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        std::process::Command::new(opener).arg(url).spawn()?;
        Ok(())
    }
}

/// Отдаёт index.html (точка входа SPA)
async fn serve_index(State(state): State<Arc<AppServerState>>) -> Response {
    let index_path = Path::new(&state.static_dir).join("index.html");
    debug!("Serving index.html from: {}", index_path.display());
    match std::fs::read_to_string(&index_path) {
        Ok(content) => Html(content).into_response(),
        Err(e) => {
            warn!("Failed to read index.html: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Html(format!(
                    "<html><body><h1>BPM AI Studio</h1><p>Frontend files not found.</p><p>Expected at: {}</p><p>Please ensure the application is installed correctly.</p></body></html>",
                    index_path.display()
                )),
            )
                .into_response()
        }
    }
}

/// Отдаёт статические ассеты (JS, CSS, шрифты, изображения и т.д.)
async fn serve_static(
    State(state): State<Arc<AppServerState>>,
    axum::extract::Path(path): axum::extract::Path<String>,
) -> Response {
    // В axum путь после префикса "/assets/*path" приходит без ведущего "assets/"
    let safe = is_safe_relative_path(&path);
    if !safe {
        return Response::builder()
            .status(StatusCode::BAD_REQUEST)
            .body(axum::body::Body::empty())
            .unwrap_or_else(|_| StatusCode::BAD_REQUEST.into_response());
    }

    let asset_path = format!("assets/{}", path);
    let file_path = Path::new(&state.static_dir).join(&asset_path);
    debug!(
        "Serving static file: {} (raw path: {})",
        file_path.display(),
        path
    );
    match serve_file(&file_path) {
        Ok(response) => response,
        Err(e) => {
            warn!("Failed to serve static file {}: {}", file_path.display(), e);
            Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(axum::body::Body::empty())
                .unwrap_or_else(|_| StatusCode::NOT_FOUND.into_response())
        }
    }
}

/// Защита от выхода за пределы каталога статики.
fn is_safe_relative_path(path: &str) -> bool {
    if path.is_empty() || path.contains('\\') || path.contains(':') || path.contains('\0') {
        return false;
    }
    path.split('/')
        .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

/// SPA fallback: для любого неизвестного роута возвращаем index.html
async fn spa_fallback(State(state): State<Arc<AppServerState>>) -> Response {
    serve_index(State(state)).await
}

/// Иконка по умолчанию (сама иконка встроена в index.html)
async fn favicon() -> Response {
    StatusCode::NO_CONTENT.into_response()
}

/// Чтение файла с определением content-type
fn serve_file(path: &Path) -> std::io::Result<Response> {
    let content = std::fs::read(path)?;
    let content_type = content_type_from_path(path);
    let mut response = Response::new(axum::body::Body::from(content));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(content_type)
            .unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=31536000, immutable"),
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
        "jpg" | "jpeg" => "image/jpeg",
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
    Json(json!({
        "status": "ok",
        "service": "bpm-ai-studio-mcp",
        "version": env!("CARGO_PKG_VERSION")
    }))
}

async fn mcp_handler(
    State(state): State<Arc<AppServerState>>,
    body: axum::body::Body,
) -> Result<Json<Value>, axum::http::StatusCode> {
    let bytes = match axum::body::to_bytes(body, 16 * 1024 * 1024).await {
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
