use rusqlite::Connection;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tracing::info;

pub type DatabasePool = Arc<Mutex<Connection>>;

pub async fn init_pool(db_path: &str) -> Result<DatabasePool, rusqlite::Error> {
    let path = Path::new(db_path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }

    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;

    info!("Database opened at: {}", db_path);
    Ok(Arc::new(Mutex::new(conn)))
}

pub fn run_migrations(pool: &DatabasePool) -> Result<(), rusqlite::Error> {
    let conn = pool.lock().expect("database pool poisoned");

    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS projects (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            path TEXT NOT NULL,
            skills_dir TEXT,
            methodology_file TEXT,
            lifecycle_stage TEXT DEFAULT 'strategy_alignment',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS diagrams (
            id TEXT PRIMARY KEY,
            project_id TEXT NOT NULL,
            name TEXT NOT NULL,
            type TEXT NOT NULL,
            bpmn_xml TEXT,
            idef0_json TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            FOREIGN KEY (project_id) REFERENCES projects(id)
        );

        CREATE TABLE IF NOT EXISTS elements (
            id TEXT PRIMARY KEY,
            diagram_id TEXT NOT NULL,
            element_type TEXT NOT NULL,
            name TEXT,
            x REAL NOT NULL DEFAULT 0,
            y REAL NOT NULL DEFAULT 0,
            width REAL NOT NULL DEFAULT 100,
            height REAL NOT NULL DEFAULT 60,
            parent_id TEXT,
            properties TEXT,
            updated_at TEXT,
            FOREIGN KEY (diagram_id) REFERENCES diagrams(id)
        );

        CREATE TABLE IF NOT EXISTS flows (
            id TEXT PRIMARY KEY,
            diagram_id TEXT NOT NULL,
            source_id TEXT NOT NULL,
            target_id TEXT NOT NULL,
            flow_type TEXT NOT NULL,
            condition_expression TEXT,
            waypoints TEXT,
            FOREIGN KEY (diagram_id) REFERENCES diagrams(id)
        );

        CREATE TABLE IF NOT EXISTS analysis_reports (
            id TEXT PRIMARY KEY,
            diagram_id TEXT NOT NULL,
            created_at TEXT NOT NULL,
            bottlenecks TEXT,
            questions TEXT,
            suggestions TEXT,
            metrics TEXT,
            FOREIGN KEY (diagram_id) REFERENCES diagrams(id)
        );

        CREATE TABLE IF NOT EXISTS process_metrics (
            id TEXT PRIMARY KEY,
            process_id TEXT NOT NULL,
            axis TEXT NOT NULL,
            value REAL NOT NULL,
            measured_at TEXT NOT NULL,
            FOREIGN KEY (process_id) REFERENCES projects(id)
        );

        CREATE TABLE IF NOT EXISTS org_units (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            parent_id TEXT,
            description TEXT,
            sort_order INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS org_positions (
            id TEXT PRIMARY KEY,
            unit_id TEXT NOT NULL,
            name TEXT NOT NULL,
            role_code TEXT,
            rate_per_hour REAL NOT NULL DEFAULT 0,
            monthly_hours REAL NOT NULL DEFAULT 160,
            headcount INTEGER NOT NULL DEFAULT 1,
            description TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            FOREIGN KEY (unit_id) REFERENCES org_units(id)
        );

        CREATE TABLE IF NOT EXISTS fca_params (
            diagram_id TEXT PRIMARY KEY,
            frequency_month REAL NOT NULL DEFAULT 1,
            include_children INTEGER NOT NULL DEFAULT 1,
            updated_at TEXT NOT NULL,
            FOREIGN KEY (diagram_id) REFERENCES diagrams(id)
        );

        CREATE INDEX IF NOT EXISTS idx_diagrams_project ON diagrams(project_id);
        CREATE INDEX IF NOT EXISTS idx_elements_diagram ON elements(diagram_id);
        CREATE INDEX IF NOT EXISTS idx_flows_diagram ON flows(diagram_id);
        CREATE INDEX IF NOT EXISTS idx_org_positions_unit ON org_positions(unit_id);

        -- Таблица активного соглашения о моделировании проекта
        CREATE TABLE IF NOT EXISTS modeling_convention (
          id           INTEGER PRIMARY KEY AUTOINCREMENT,
          project_id   INTEGER NOT NULL DEFAULT 1,       -- задел на мультипроектность/многопользовательскость
          name         TEXT NOT NULL DEFAULT 'Соглашение о моделировании',
          description  TEXT,
          is_active    INTEGER NOT NULL DEFAULT 1,
          params       TEXT NOT NULL DEFAULT '{}',        -- JSON со всеми параметрами
          updated_at   TEXT NOT NULL DEFAULT (datetime('now'))
        );

        -- Справочник пресетов (шаблонов) соглашения
        CREATE TABLE IF NOT EXISTS convention_presets (
          id           INTEGER PRIMARY KEY AUTOINCREMENT,
          code         TEXT NOT NULL UNIQUE,            -- 'quick_start' | 'balanced' | 'strict_bpmn' | 'idef0'
          name         TEXT NOT NULL,
          description  TEXT,
          params       TEXT NOT NULL DEFAULT '{}'       -- JSON-шаблон параметров
        );

        -- Индексы для новых таблиц
        CREATE INDEX IF NOT EXISTS idx_modeling_project ON modeling_convention(project_id);
        CREATE INDEX IF NOT EXISTS idx_presets_code ON convention_presets(code);
        "#,
    )?;

    // Миграция существующих БД, созданных до появления elements.updated_at:
    // CREATE TABLE IF NOT EXISTS не добавляет новые колонки в уже существующую таблицу.
    ensure_column(&conn, "elements", "updated_at", "TEXT")?;

    info!("Database migrations completed");
    Ok(())
}

/// Добавляет колонку в таблицу, если её ещё нет (идемпотентная миграция для старых БД).
/// Имена таблицы и колонки задаются только статически из кода миграций.
fn ensure_column(
    conn: &Connection,
    table: &str,
    column: &str,
    definition: &str,
) -> Result<(), rusqlite::Error> {
    let exists = {
        let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let names = stmt.query_map([], |row| row.get::<_, String>(1))?;
        let mut found = false;
        for name in names {
            if name?.eq_ignore_ascii_case(column) {
                found = true;
                break;
            }
        }
        found
    };
    if !exists {
        conn.execute_batch(&format!(
            "ALTER TABLE {table} ADD COLUMN {column} {definition};"
        ))?;
        info!("Migration: added column {}.{}", table, column);
    }
    Ok(())
}
