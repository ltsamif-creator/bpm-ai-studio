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
        "#,
    )?;

    info!("Database migrations completed");
    Ok(())
}
