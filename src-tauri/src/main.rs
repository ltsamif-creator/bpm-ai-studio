#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Json, Response},
    routing::{get, patch, post, put},
    Router,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path as FsPath, PathBuf};
use std::sync::Arc;
use tracing::{debug, info, warn};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use bpm_ai_studio::db;
use bpm_ai_studio::handlers::convention::ConventionHandlers;
use bpm_ai_studio::handlers::fca::FcaHandlers;
use bpm_ai_studio::handlers::idef0::Idef0Handlers;
use bpm_ai_studio::handlers::kb::KnowledgeHandlers;
use bpm_ai_studio::handlers::org::OrgHandlers;
use bpm_ai_studio::handlers::registry::RegistryHandlers;
use bpm_ai_studio::handlers::{ApiError, AppState};
use bpm_ai_studio::mcp_server::McpServer;

const DEFAULT_PORT: u16 = 3100;

/// Аргументы командной строки. Release-сборка под Windows собирается как GUI-приложение
/// (без консольного окна), поэтому управление вынесено в необязательные флаги.
#[derive(Debug, Default)]
struct CliOptions {
    /// Запуск в фоне: сервер не открывает браузер (используется автозапуском).
    background: bool,
    /// Принудительно открыть UI в браузере, даже если задан `--background`/`BPM_NO_BROWSER`.
    open: bool,
    /// Прописать автозапуск в HKCU\...\Run для текущего пользователя.
    install_autostart: bool,
    /// Удалить автозапуск из HKCU\...\Run.
    uninstall_autostart: bool,
    /// Остановить уже запущенный экземпляр сервера.
    shutdown: bool,
    /// Не показывать значок в системном трее (для тестов/CI).
    no_tray: bool,
}

fn parse_cli() -> CliOptions {
    let mut options = CliOptions::default();
    for arg in std::env::args().skip(1) {
        match arg.trim().to_ascii_lowercase().as_str() {
            "--background" | "--hidden" | "--service" => options.background = true,
            "--open" => options.open = true,
            "--install-autostart" => options.install_autostart = true,
            "--uninstall-autostart" => options.uninstall_autostart = true,
            "--shutdown" | "--stop" => options.shutdown = true,
            "--no-tray" => options.no_tray = true,
            _ => {}
        }
    }
    options
}

#[tokio::main]
async fn main() {
    let cli = parse_cli();

    if cli.shutdown {
        let port = resolve_port();
        let stopped = request_shutdown(port);
        std::process::exit(if stopped { 0 } else { 1 });
    }

    if cli.install_autostart {
        let result = install_autostart();
        log_cli_result("install-autostart", result);
        return;
    }

    if cli.uninstall_autostart {
        let result = uninstall_autostart();
        log_cli_result("uninstall-autostart", result);
        return;
    }

    init_tracing(cli.background);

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
    let mcp_server = McpServer::new(app_state.clone());

    let static_dir = find_static_dir();
    info!("Static files served from: {}", static_dir);

    let (shutdown_tx, mut shutdown_rx) = tokio::sync::watch::channel(false);
    let tray_shutdown = shutdown_tx.clone();
    let app_state = AppServerState {
        app_state,
        mcp_server,
        static_dir,
        shutdown: shutdown_tx,
    };

    let app = Router::new()
        .route("/mcp", post(mcp_handler))
        .route("/health", get(health))
        .route("/api/shutdown", post(api_shutdown))
        .route("/api/processes", get(api_list_processes))
        .route(
            "/api/processes/:id",
            patch(api_rename_process).delete(api_delete_process),
        )
        .route("/api/processes/:id/children", post(api_add_child_process))
        .route(
            "/api/processes/:id/content",
            put(api_restore_process_content),
        )
        .route("/api/processes/:id/idef0", put(api_update_idef0))
        .route("/api/org", get(api_org_get))
        .route("/api/org/units", post(api_org_create_unit))
        .route(
            "/api/org/units/:id",
            patch(api_org_update_unit).delete(api_org_delete_unit),
        )
        .route("/api/org/positions", post(api_org_create_position))
        .route(
            "/api/org/positions/:id",
            patch(api_org_update_position).delete(api_org_delete_position),
        )
        .route("/api/fca/report", get(api_fca_report))
        .route("/api/fca/params/:diagramId", put(api_fca_set_params))
        .route("/api/convention/get", get(convention_get))
        .route("/api/convention/list_presets", get(convention_list_presets))
        .route("/api/convention/update", post(convention_update))
        .route(
            "/api/convention/apply_preset",
            post(convention_apply_preset),
        )
        .route("/favicon.ico", get(favicon))
        .route("/", get(serve_index))
        .route("/assets/*path", get(serve_static))
        .route("/*path", get(spa_fallback))
        .with_state(Arc::new(app_state));

    let port = resolve_port();
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let url = format!("http://{}/", addr);
    let open_browser_enabled = cli.open || (!cli.background && !is_env_truthy("BPM_NO_BROWSER"));

    // Сначала занимаем порт. Если он уже занят другим экземпляром приложения —
    // не падаем, а открываем уже работающий экземпляр в браузере (если запуск
    // интерактивный; фоновый автозапуск просто завершается).
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(listener) => listener,
        Err(e) => {
            if tokio::net::TcpStream::connect(addr).await.is_ok() {
                info!(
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

    info!(
        "BPM AI Studio MCP server listening on http://{} (background={})",
        addr, cli.background
    );
    if cli.background {
        info!("Фоновая служба запущена без окна; остановить: bpm-ai-studio.exe --shutdown");
    }
    if open_browser_enabled {
        if let Err(e) = open_browser(&url) {
            warn!("Не удалось открыть браузер: {}", e);
        }
    }

    // Значок в системном трее: открыть UI, открыть журнал, остановить сервер.
    let tray = if cli.no_tray || is_env_truthy("BPM_NO_TRAY") {
        None
    } else {
        tray::spawn(port, tray_shutdown)
    };

    let server = axum::serve(listener, app).with_graceful_shutdown(async move {
        let _ = shutdown_rx.wait_for(|value| *value).await;
        info!("Получена команда завершения работы — сервер останавливается");
    });
    let result = server.await;
    if let Some(tray) = tray {
        tray.close();
    }
    if let Err(e) = result {
        tracing::error!("Server error: {}", e);
        std::process::exit(1);
    }
}

/// Логирование: в release-сборке под Windows и в фоновом режиме пишем в файл
/// `%LOCALAPPDATA%\BPM AI Studio\logs\server.log` (консоли у GUI-приложения нет).
fn init_tracing(background: bool) {
    let file_logging = background || cfg!(all(windows, not(debug_assertions)));
    if !file_logging {
        tracing_subscriber::registry()
            .with(tracing_subscriber::EnvFilter::new(log_filter()))
            .with(tracing_subscriber::fmt::layer())
            .init();
        return;
    }

    let log_dir = data_dir().join("logs");
    let _ = std::fs::create_dir_all(&log_dir);
    let log_path = log_dir.join("server.log");
    if let Ok(metadata) = std::fs::metadata(&log_path) {
        if metadata.len() > 5 * 1024 * 1024 {
            let _ = std::fs::rename(&log_path, log_dir.join("server.old.log"));
        }
    }

    match std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
    {
        Ok(file) => {
            let writer = SharedLogWriter(Arc::new(std::sync::Mutex::new(file)));
            tracing_subscriber::registry()
                .with(tracing_subscriber::EnvFilter::new(log_filter()))
                .with(
                    tracing_subscriber::fmt::layer()
                        .with_ansi(false)
                        .with_writer(writer),
                )
                .init();
        }
        Err(_) => {
            tracing_subscriber::registry()
                .with(tracing_subscriber::EnvFilter::new(log_filter()))
                .with(tracing_subscriber::fmt::layer())
                .init();
        }
    }
}

fn log_filter() -> String {
    std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into())
}

#[derive(Clone)]
struct SharedLogWriter(Arc<std::sync::Mutex<std::fs::File>>);

struct SharedLogGuard(Arc<std::sync::Mutex<std::fs::File>>);

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for SharedLogWriter {
    type Writer = SharedLogGuard;

    fn make_writer(&'a self) -> Self::Writer {
        SharedLogGuard(self.0.clone())
    }
}

impl std::io::Write for SharedLogGuard {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self.0.lock() {
            Ok(mut file) => file.write(buf),
            Err(_) => Ok(buf.len()),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self.0.lock() {
            Ok(mut file) => file.flush(),
            Err(_) => Ok(()),
        }
    }
}

/// Останавливает запущенный экземпляр через локальный `POST /api/shutdown`.
/// Возвращает `true`, если сервер остановлен или уже не запущен.
fn request_shutdown(port: u16) -> bool {
    use std::io::{Read, Write};
    use std::time::Duration;

    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let Ok(mut stream) = std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(800))
    else {
        return true;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let request = format!(
        "POST /api/shutdown HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        port
    );
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut buffer = [0u8; 128];
    let accepted = match stream.read(&mut buffer) {
        Ok(count) if count > 0 => {
            let head = String::from_utf8_lossy(&buffer[..count]);
            head.starts_with("HTTP/1.1 200") || head.starts_with("HTTP/1.0 200")
        }
        _ => false,
    };
    drop(stream);
    if !accepted {
        return false;
    }
    // Дожидаемся, пока процесс освободит порт (важно для установщика/обновления).
    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(100));
        if std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(100)).is_err() {
            return true;
        }
    }
    false
}

fn log_cli_result(action: &str, result: Result<(), String>) {
    match result {
        Ok(()) => eprintln!("BPM AI Studio: {action} — OK"),
        Err(message) => eprintln!("BPM AI Studio: {action} — ошибка: {message}"),
    }
}

#[cfg(target_os = "windows")]
fn to_wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(target_os = "windows")]
const AUTOSTART_RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
#[cfg(target_os = "windows")]
const AUTOSTART_VALUE_NAME: &str = "BPM AI Studio";

/// Прописывает фоновый автозапуск сервера при входе пользователя в Windows
/// (HKCU\Software\Microsoft\Windows\CurrentVersion\Run). Не требует прав администратора.
#[cfg(target_os = "windows")]
fn install_autostart() -> Result<(), String> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, REG_SZ,
    };

    let exe = std::env::current_exe().map_err(|e| format!("не найден путь к exe: {e}"))?;
    let command = format!("\"{}\" --background", exe.to_string_lossy());
    let subkey = to_wide(AUTOSTART_RUN_KEY);
    let value_name = to_wide(AUTOSTART_VALUE_NAME);
    let data = to_wide(&command);
    let mut hkey: HKEY = std::ptr::null_mut();
    let status = unsafe { RegCreateKeyW(HKEY_CURRENT_USER, subkey.as_ptr(), &mut hkey) };
    if status != 0 {
        return Err(format!("RegCreateKeyW завершился с кодом {status}"));
    }
    let bytes = unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2) };
    let status = unsafe {
        RegSetValueExW(
            hkey,
            value_name.as_ptr(),
            0,
            REG_SZ,
            bytes.as_ptr(),
            bytes.len() as u32,
        )
    };
    unsafe {
        RegCloseKey(hkey);
    }
    if status != 0 {
        return Err(format!("RegSetValueExW завершился с кодом {status}"));
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn uninstall_autostart() -> Result<(), String> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE,
    };

    let subkey = to_wide(AUTOSTART_RUN_KEY);
    let value_name = to_wide(AUTOSTART_VALUE_NAME);
    let mut hkey: HKEY = std::ptr::null_mut();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
    };
    if status != 0 {
        // Ключ Run отсутствует — удалять нечего.
        return Ok(());
    }
    let status = unsafe { RegDeleteValueW(hkey, value_name.as_ptr()) };
    unsafe {
        RegCloseKey(hkey);
    }
    // 2 = ERROR_FILE_NOT_FOUND: значения уже нет.
    if status != 0 && status != 2 {
        return Err(format!("RegDeleteValueW завершился с кодом {status}"));
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn install_autostart() -> Result<(), String> {
    Err("автозапуск поддерживается только в Windows".to_string())
}

#[cfg(not(target_os = "windows"))]
fn uninstall_autostart() -> Result<(), String> {
    Err("автозапуск поддерживается только в Windows".to_string())
}

/// Значок в системном трее Windows (Shell_NotifyIconW) с контекстным меню:
/// открыть интерфейс, открыть журнал сервера, остановить сервер и выйти.
#[cfg(target_os = "windows")]
mod tray {
    use super::{data_dir, open_with_shell, to_wide};
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::{Arc, OnceLock};
    use tracing::{info, warn};
    use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
        DispatchMessageW, GetCursorPos, GetMessageW, LoadCursorW, LoadIconW, PostMessageW,
        PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow,
        TrackPopupMenu, TranslateMessage, HICON, IDC_ARROW, IDI_APPLICATION, MF_SEPARATOR,
        MF_STRING, MSG, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, WM_APP, WM_CLOSE,
        WM_COMMAND, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSEXW,
        WS_OVERLAPPED,
    };

    const TRAY_CLASS_NAME: &str = "BpmAiStudioTrayWindow";
    const TRAY_WINDOW_TITLE: &str = "BPM AI Studio — MCP-сервер";
    const TRAY_ICON_ID: u32 = 1;
    const TRAY_RESOURCE_ID: u32 = 1;
    const WM_TRAY_ICON: u32 = WM_APP + 1;
    const IDM_OPEN: u32 = 1001;
    const IDM_LOGS: u32 = 1002;
    const IDM_STOP: u32 = 1003;

    struct TrayContext {
        shutdown: tokio::sync::watch::Sender<bool>,
        url: String,
        log_path: String,
    }

    static CONTEXT: OnceLock<TrayContext> = OnceLock::new();
    static TRAY_TIP: OnceLock<String> = OnceLock::new();
    static TASKBAR_CREATED_MESSAGE: OnceLock<u32> = OnceLock::new();

    pub struct TrayHandle {
        hwnd: Arc<AtomicIsize>,
        join: Option<std::thread::JoinHandle<()>>,
    }

    impl TrayHandle {
        /// Закрывает скрытое окно значка (и удаляет значок из трея), дожидается потока.
        pub fn close(mut self) {
            let hwnd = self.hwnd.load(Ordering::SeqCst) as HWND;
            if !hwnd.is_null() {
                unsafe {
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                }
            }
            if let Some(join) = self.join.take() {
                let _ = join.join();
            }
        }
    }

    /// Запускает поток со скрытым окном и значком в трее.
    pub fn spawn(port: u16, shutdown: tokio::sync::watch::Sender<bool>) -> Option<TrayHandle> {
        let url = format!("http://127.0.0.1:{}/", port);
        let log_path = data_dir()
            .join("logs")
            .join("server.log")
            .to_string_lossy()
            .to_string();
        let _ = CONTEXT.set(TrayContext {
            shutdown,
            url,
            log_path,
        });

        let hwnd_slot = Arc::new(AtomicIsize::new(0));
        let slot = hwnd_slot.clone();
        let join = std::thread::Builder::new()
            .name("bpm-ai-studio-tray".to_string())
            .spawn(move || {
                let hwnd = unsafe { create_tray_window() };
                if hwnd.is_null() {
                    warn!("Не удалось создать значок BPM AI Studio в системном трее");
                    return;
                }
                slot.store(hwnd as isize, Ordering::SeqCst);
                info!("Значок BPM AI Studio добавлен в системный трей");
                unsafe { run_message_loop() };
            })
            .ok()?;
        Some(TrayHandle {
            hwnd: hwnd_slot,
            join: Some(join),
        })
    }

    unsafe fn load_tray_icon(hinstance: HINSTANCE) -> HICON {
        let icon = LoadIconW(hinstance, TRAY_RESOURCE_ID as usize as *const u16);
        if icon.is_null() {
            LoadIconW(std::ptr::null_mut(), IDI_APPLICATION)
        } else {
            icon
        }
    }

    fn wide_fixed(destination: &mut [u16], text: &str) {
        let mut index = 0;
        for unit in text.encode_utf16() {
            if index + 1 >= destination.len() {
                break;
            }
            destination[index] = unit;
            index += 1;
        }
        destination[index] = 0;
    }

    unsafe fn create_tray_window() -> HWND {
        let hinstance = GetModuleHandleW(std::ptr::null());
        let class_name = to_wide(TRAY_CLASS_NAME);
        let window_title = to_wide(TRAY_WINDOW_TITLE);

        let window_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(window_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: load_tray_icon(hinstance),
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: load_tray_icon(hinstance),
        };
        RegisterClassExW(&window_class);

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            window_title.as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinstance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return hwnd;
        }

        let port = CONTEXT
            .get()
            .map(|context| context.url.trim_end_matches('/').to_string())
            .and_then(|url| url.rsplit(':').next().map(str::to_string))
            .unwrap_or_default();
        let tip = if port.is_empty() {
            "BPM AI Studio — MCP-сервер работает".to_string()
        } else {
            format!("BPM AI Studio — MCP-сервер работает (127.0.0.1:{port})")
        };
        let _ = TRAY_TIP.set(tip);
        let taskbar_created = to_wide("TaskbarCreated");
        let created_message = RegisterWindowMessageW(taskbar_created.as_ptr());
        let _ = TASKBAR_CREATED_MESSAGE.set(created_message);

        if !add_tray_icon(hwnd, hinstance) {
            warn!(
                "Shell_NotifyIconW(NIM_ADD) не удался — значок в трее будет добавлен после запуска проводника"
            );
        }
        hwnd
    }

    /// Добавляет значок в системный трей (также вызывается заново при перезапуске проводника).
    unsafe fn add_tray_icon(hwnd: HWND, hinstance: HINSTANCE) -> bool {
        let mut data: NOTIFYICONDATAW = std::mem::zeroed();
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = hwnd;
        data.uID = TRAY_ICON_ID;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = WM_TRAY_ICON;
        data.hIcon = load_tray_icon(hinstance);
        if let Some(tip) = TRAY_TIP.get() {
            wide_fixed(&mut data.szTip, tip);
        }
        Shell_NotifyIconW(NIM_ADD, &data) != 0
    }

    unsafe fn open_url() {
        if let Some(context) = CONTEXT.get() {
            if let Err(error) = open_with_shell(&context.url) {
                warn!("Не удалось открыть интерфейс из трея: {error}");
            }
        }
    }

    unsafe fn open_log_file() {
        if let Some(context) = CONTEXT.get() {
            let _ = open_with_shell(&context.log_path);
        }
    }

    unsafe fn show_context_menu(hwnd: HWND) {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let open_label = to_wide("Открыть BPM AI Studio");
        let logs_label = to_wide("Открыть журнал сервера");
        let stop_label = to_wide("Остановить сервер и выйти");
        AppendMenuW(menu, MF_STRING, IDM_OPEN as usize, open_label.as_ptr());
        AppendMenuW(menu, MF_STRING, IDM_LOGS as usize, logs_label.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(menu, MF_STRING, IDM_STOP as usize, stop_label.as_ptr());

        let mut point = POINT { x: 0, y: 0 };
        GetCursorPos(&mut point);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_LEFTALIGN | TPM_BOTTOMALIGN,
            point.x,
            point.y,
            0,
            hwnd,
            std::ptr::null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
    }

    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if let Some(&taskbar_created) = TASKBAR_CREATED_MESSAGE.get() {
            if taskbar_created != 0 && message == taskbar_created {
                // Проводник перезапустился — возвращаем значок в трей.
                let hinstance = GetModuleHandleW(std::ptr::null());
                let _ = add_tray_icon(hwnd, hinstance);
                return 0;
            }
        }
        match message {
            WM_TRAY_ICON => {
                match (lparam as u32) & 0xFFFF {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => open_url(),
                    WM_RBUTTONUP => show_context_menu(hwnd),
                    _ => {}
                }
                0
            }
            WM_COMMAND => {
                match (wparam & 0xFFFF) as u32 {
                    IDM_OPEN => open_url(),
                    IDM_LOGS => open_log_file(),
                    IDM_STOP => {
                        if let Some(context) = CONTEXT.get() {
                            info!("Остановка сервера из меню в трее");
                            let _ = context.shutdown.send(true);
                        }
                    }
                    _ => {}
                }
                0
            }
            WM_CLOSE => {
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                let mut data: NOTIFYICONDATAW = std::mem::zeroed();
                data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                data.hWnd = hwnd;
                data.uID = TRAY_ICON_ID;
                Shell_NotifyIconW(NIM_DELETE, &data);
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }

    unsafe fn run_message_loop() {
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod tray {
    pub struct TrayHandle;

    impl TrayHandle {
        pub fn close(self) {}
    }

    pub fn spawn(_port: u16, _shutdown: tokio::sync::watch::Sender<bool>) -> Option<TrayHandle> {
        None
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

fn has_markdown_files(dir: &FsPath) -> bool {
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
        if !dir.trim().is_empty() && FsPath::new(&dir).join("index.html").exists() {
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
    app_state: Arc<AppState>,
    mcp_server: McpServer,
    static_dir: String,
    shutdown: tokio::sync::watch::Sender<bool>,
}

/// Открытие URL в браузере по умолчанию.
fn open_browser(url: &str) -> Result<(), Box<dyn std::error::Error>> {
    info!("Opening browser: {}", url);
    open_with_shell(url)
}

/// Открывает URL или файл системным приложением.
/// Под Windows используется ShellExecuteW, чтобы не создавать консольное окно.
fn open_with_shell(target: &str) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let operation = to_wide("open");
        let target_wide = to_wide(target);
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                operation.as_ptr(),
                target_wide.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if (result as isize) > 32 {
            Ok(())
        } else {
            Err(format!("ShellExecuteW вернул код {}", result as isize).into())
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        std::process::Command::new(opener).arg(target).spawn()?;
        Ok(())
    }
}

/// Локальный запрос на остановку сервера (используется CLI `--shutdown`
/// и установщиком/деинсталлятором). Сервер слушает только 127.0.0.1.
async fn api_shutdown(State(state): State<Arc<AppServerState>>) -> Json<Value> {
    let _ = state.shutdown.send(true);
    Json(json!({
        "success": true,
        "message": "Сервер BPM AI Studio завершает работу"
    }))
}

/// Отдаёт index.html (точка входа SPA)
async fn serve_index(State(state): State<Arc<AppServerState>>) -> Response {
    let index_path = FsPath::new(&state.static_dir).join("index.html");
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
    let file_path = FsPath::new(&state.static_dir).join(&asset_path);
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
fn serve_file(path: &FsPath) -> std::io::Result<Response> {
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
fn content_type_from_path(path: &FsPath) -> &'static str {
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

// ==========================================================================
//                    Внутренний UI API (не MCP)
// ==========================================================================

async fn read_json_body(body: axum::body::Body) -> Result<Value, ApiError> {
    let bytes = axum::body::to_bytes(body, 1024 * 1024)
        .await
        .map_err(|_| ApiError::bad_request("Не удалось прочитать тело запроса"))?;
    if bytes.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_slice(&bytes)
        .map_err(|error| ApiError::bad_request(format!("Некорректный JSON: {}", error)))
}

async fn api_list_processes(
    State(state): State<Arc<AppServerState>>,
) -> Result<Json<Value>, ApiError> {
    RegistryHandlers::list(&state.app_state).map(Json)
}

async fn api_rename_process(
    State(state): State<Arc<AppServerState>>,
    Path(id): Path<String>,
    body: axum::body::Body,
) -> Result<Json<Value>, ApiError> {
    let payload = read_json_body(body).await?;
    RegistryHandlers::rename(&state.app_state, &id, payload).map(Json)
}

async fn api_delete_process(
    State(state): State<Arc<AppServerState>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    RegistryHandlers::delete(&state.app_state, &id).map(Json)
}

async fn api_add_child_process(
    State(state): State<Arc<AppServerState>>,
    Path(id): Path<String>,
    body: axum::body::Body,
) -> Result<Json<Value>, ApiError> {
    let payload = read_json_body(body).await?;
    RegistryHandlers::add_child(&state.app_state, &id, payload).map(Json)
}

async fn api_restore_process_content(
    State(state): State<Arc<AppServerState>>,
    Path(id): Path<String>,
    body: axum::body::Body,
) -> Result<Json<Value>, ApiError> {
    let payload = read_json_body(body).await?;
    RegistryHandlers::restore_content(&state.app_state, &id, payload).map(Json)
}

async fn api_update_idef0(
    State(state): State<Arc<AppServerState>>,
    Path(id): Path<String>,
    body: axum::body::Body,
) -> Result<Json<Value>, ApiError> {
    let payload = read_json_body(body).await?;
    Idef0Handlers::update_diagram(&state.app_state, &id, payload).map(Json)
}

async fn api_org_get(State(state): State<Arc<AppServerState>>) -> Result<Json<Value>, ApiError> {
    OrgHandlers::list(&state.app_state).map(Json)
}

async fn api_org_create_unit(
    State(state): State<Arc<AppServerState>>,
    body: axum::body::Body,
) -> Result<Json<Value>, ApiError> {
    let payload = read_json_body(body).await?;
    OrgHandlers::create_unit(&state.app_state, payload).map(Json)
}

async fn api_org_update_unit(
    State(state): State<Arc<AppServerState>>,
    Path(id): Path<String>,
    body: axum::body::Body,
) -> Result<Json<Value>, ApiError> {
    let payload = read_json_body(body).await?;
    OrgHandlers::update_unit(&state.app_state, &id, payload).map(Json)
}

async fn api_org_delete_unit(
    State(state): State<Arc<AppServerState>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    OrgHandlers::delete_unit(&state.app_state, &id).map(Json)
}

async fn api_org_create_position(
    State(state): State<Arc<AppServerState>>,
    body: axum::body::Body,
) -> Result<Json<Value>, ApiError> {
    let payload = read_json_body(body).await?;
    OrgHandlers::create_position(&state.app_state, payload).map(Json)
}

async fn api_org_update_position(
    State(state): State<Arc<AppServerState>>,
    Path(id): Path<String>,
    body: axum::body::Body,
) -> Result<Json<Value>, ApiError> {
    let payload = read_json_body(body).await?;
    OrgHandlers::update_position(&state.app_state, &id, payload).map(Json)
}

async fn api_org_delete_position(
    State(state): State<Arc<AppServerState>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    OrgHandlers::delete_position(&state.app_state, &id).map(Json)
}

async fn api_fca_set_params(
    State(state): State<Arc<AppServerState>>,
    Path(diagram_id): Path<String>,
    body: axum::body::Body,
) -> Result<Json<Value>, ApiError> {
    let payload = read_json_body(body).await?;
    FcaHandlers::set_params(&state.app_state, &diagram_id, payload).map(Json)
}

async fn api_fca_report(
    State(state): State<Arc<AppServerState>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, ApiError> {
    let diagram_id = query.get("diagramId").map(String::as_str).unwrap_or("");
    FcaHandlers::report(&state.app_state, diagram_id).map(Json)
}

// ==========================================================================
//              Модуль «Соглашение о моделировании» (Modeling Convention)
// ==========================================================================

async fn convention_get(State(state): State<Arc<AppServerState>>) -> Result<Json<Value>, ApiError> {
    ConventionHandlers::get(&state.app_state).map(Json)
}

async fn convention_list_presets(
    State(state): State<Arc<AppServerState>>,
) -> Result<Json<Value>, ApiError> {
    ConventionHandlers::list_presets(&state.app_state).map(Json)
}

async fn convention_update(
    State(state): State<Arc<AppServerState>>,
    body: axum::body::Body,
) -> Result<Json<Value>, ApiError> {
    let payload = read_json_body(body).await?;
    ConventionHandlers::update(&state.app_state, payload).map(Json)
}

async fn convention_apply_preset(
    State(state): State<Arc<AppServerState>>,
    body: axum::body::Body,
) -> Result<Json<Value>, ApiError> {
    let payload = read_json_body(body).await?;
    ConventionHandlers::apply_preset(&state.app_state, payload).map(Json)
}
