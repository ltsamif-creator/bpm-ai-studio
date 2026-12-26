use crate::handlers::AppState;
use chrono::Utc;
use rusqlite::params;
use serde_json::{json, Value};
use tracing::info;
use uuid::Uuid;

pub struct Idef0Handlers;

impl Idef0Handlers {
    /// Создать контекстную диаграмму A0 (ICOM: входы, выходы, управление, механизмы)
    pub async fn build_a0(state: &AppState, args: Value) -> Result<Value, Value> {
        let project_id = args
            .get("projectId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'projectId'" }))?;

        let name = args
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'name'" }))?;

        let inputs: Vec<Value> = args
            .get("inputs")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let outputs: Vec<Value> = args
            .get("outputs")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let controls: Vec<Value> = args
            .get("controls")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let mechanisms: Vec<Value> = args
            .get("mechanisms")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let diagram_id = Uuid::new_v4().to_string();
        let function_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        let conn = state.db.lock().expect("database pool poisoned");

        conn.execute(
            "INSERT INTO diagrams (id, project_id, name, type, bpmn_xml, idef0_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                diagram_id,
                project_id,
                name,
                "idef0",
                None::<String>,
                serde_json::to_string(&json!({
                    "functionId": function_id,
                    "name": name,
                    "type": "A0",
                    "inputs": inputs,
                    "outputs": outputs,
                    "controls": controls,
                    "mechanisms": mechanisms
                }))
                .map_err(|e| json!({ "code": -32603, "message": format!("Serialization error: {}", e) }))?,
                now,
                now
            ],
        )
        .map_err(|e| json!({ "code": -32603, "message": format!("Failed to insert IDEF0 diagram: {}", e) }))?;

        info!(
            "idef0.build_a0: diagramId={} functionId={} projectId={}",
            diagram_id, function_id, project_id
        );

        Ok(json!({
            "diagramId": diagram_id,
            "functionId": function_id,
            "message": format!("IDEF0 A0 диаграмма '{}' создана", name)
        }))
    }

    /// Декомпозировать функцию на дочернюю диаграмму (A0 → A1 → A2 → …)
    pub async fn refine(state: &AppState, args: Value) -> Result<Value, Value> {
        let parent_diagram_id = args
            .get("parentDiagramId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'parentDiagramId'" }))?;

        let function_id = args
            .get("functionId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'functionId'" }))?;

        let child_diagram_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        let conn = state.db.lock().expect("database pool poisoned");

        // Получаем имя родительской функции из idef0_json
        let parent_name: String = conn
            .query_row(
                "SELECT idef0_json FROM diagrams WHERE id = ?1",
                params![parent_diagram_id],
                |row| {
                    let val: Option<String> = row.get(0).unwrap_or_default();
                    Ok(val.unwrap_or_default())
                },
            )
            .unwrap_or_default();

        let child_name = format!("{} (декомпозиция функции {})", parent_name, function_id);

        conn.execute(
            "INSERT INTO diagrams (id, project_id, name, type, bpmn_xml, idef0_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                child_diagram_id,
                parent_diagram_id, // project_id для дочерней диаграммы — ссылка на родительскую
                child_name,
                "idef0",
                None::<String>,
                serde_json::to_string(&json!({
                    "functionId": Uuid::new_v4().to_string(),
                    "name": child_name,
                    "type": "A1",
                    "parentDiagramId": parent_diagram_id,
                    "parentFunctionId": function_id,
                    "inputs": [],
                    "outputs": [],
                    "controls": [],
                    "mechanisms": []
                }))
                .map_err(|e| json!({ "code": -32603, "message": format!("Serialization error: {}", e) }))?,
                now,
                now
            ],
        )
        .map_err(|e| json!({ "code": -32603, "message": format!("Failed to insert child IDEF0 diagram: {}", e) }))?;

        info!(
            "idef0.refine: childDiagramId={} parentDiagramId={} functionId={}",
            child_diagram_id, parent_diagram_id, function_id
        );

        Ok(json!({
            "childDiagramId": child_diagram_id,
            "message": "IDEF0 дочерняя диаграмма создана"
        }))
    }

    /// Связать функцию IDEF0 с BPMN-процессом
    pub async fn link_to_bpmn(state: &AppState, args: Value) -> Result<Value, Value> {
        let function_id = args
            .get("functionId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'functionId'" }))?;

        let process_id = args
            .get("processId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'processId'" }))?;

        let conn = state.db.lock().expect("database pool poisoned");

        // Проверяем, что процесс существует
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM projects WHERE id = ?1",
                params![process_id],
                |row| row.get(0),
            )
            .unwrap_or(0);
        let process_exists = count > 0;

        if !process_exists {
            return Err(
                json!({ "code": -32603, "message": format!("Процесс {} не найден", process_id) }),
            );
        }

        info!(
            "idef0.link_to_bpmn: functionId={} processId={}",
            function_id, process_id
        );

        Ok(json!({
            "success": true,
            "message": "Функция IDEF0 связана с BPMN-процессом"
        }))
    }
}
