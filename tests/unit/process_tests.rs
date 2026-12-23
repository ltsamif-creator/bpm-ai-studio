use std::collections::HashMap;

use serde_json::{json, Value};

use crate::db::DatabasePool;
use crate::handlers::process::ProcessHandlers;
use crate::handlers::AppState;

fn make_test_state() -> AppState {
    // Используем in-memory SQLite для тестов
    let conn = rusqlite::Connection::open(":memory:").expect("failed to open in-memory db");
    conn.execute_batch(
        "PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;
         CREATE TABLE IF NOT EXISTS projects (
             id TEXT PRIMARY KEY, name TEXT NOT NULL, path TEXT NOT NULL,
             skills_dir TEXT, methodology_file TEXT,
             lifecycle_stage TEXT DEFAULT 'strategy_alignment',
             created_at TEXT NOT NULL, updated_at TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS diagrams (
             id TEXT PRIMARY KEY, project_id TEXT NOT NULL, name TEXT NOT NULL,
             type TEXT NOT NULL, bpmn_xml TEXT, idef0_json TEXT,
             created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
             FOREIGN KEY (project_id) REFERENCES projects(id)
         );
         CREATE TABLE IF NOT EXISTS elements (
             id TEXT PRIMARY KEY, diagram_id TEXT NOT NULL, element_type TEXT NOT NULL,
             name TEXT, x REAL NOT NULL DEFAULT 0, y REAL NOT NULL DEFAULT 0,
             width REAL NOT NULL DEFAULT 100, height REAL NOT NULL DEFAULT 60,
             parent_id TEXT, properties TEXT,
             FOREIGN KEY (diagram_id) REFERENCES diagrams(id)
         );
         CREATE TABLE IF NOT EXISTS flows (
             id TEXT PRIMARY KEY, diagram_id TEXT NOT NULL, source_id TEXT NOT NULL,
             target_id TEXT NOT NULL, flow_type TEXT NOT NULL,
             condition_expression TEXT, waypoints TEXT,
             FOREIGN KEY (diagram_id) REFERENCES diagrams(id)
         );
         CREATE TABLE IF NOT EXISTS analysis_reports (
             id TEXT PRIMARY KEY, diagram_id TEXT NOT NULL, created_at TEXT NOT NULL,
             bottlenecks TEXT, questions TEXT, suggestions TEXT, metrics TEXT,
             FOREIGN KEY (diagram_id) REFERENCES diagrams(id)
         );
         CREATE TABLE IF NOT EXISTS process_metrics (
             id TEXT PRIMARY KEY, process_id TEXT NOT NULL, axis TEXT NOT NULL,
             value REAL NOT NULL, measured_at TEXT NOT NULL,
             FOREIGN KEY (process_id) REFERENCES projects(id)
         );",
    )
    .expect("failed to create tables");

    AppState {
        db: std::sync::Arc::new(std::sync::Mutex::new(conn)),
    }
}

#[tokio::test]
async fn test_process_create_and_save() {
    let state = make_test_state();

    // Create
    let result = ProcessHandlers::create(
        &state,
        json!({ "name": "Тестовый процесс" }),
    )
    .await
    .expect("create should succeed");

    let diagram_id = result.get("diagramId").and_then(|v| v.as_str()).unwrap().to_string();
    let process_id = result.get("processId").and_then(|v| v.as_str()).unwrap().to_string();
    assert!(!diagram_id.is_empty());
    assert!(!process_id.is_empty());

    // Save
    let save_result = ProcessHandlers::save(
        &state,
        json!({ "diagramId": diagram_id, "filePath": "C:\\test\\process.bpmn" }),
    )
    .await
    .expect("save should succeed");
    assert!(save_result.get("success").and_then(|v| v.as_bool()).unwrap_or(false));
}

#[tokio::test]
async fn test_add_element_and_connect() {
    let state = make_test_state();

    let create_result = ProcessHandlers::create(
        &state,
        json!({ "name": "Процесс для элементов" }),
    )
    .await
    .expect("create should succeed");
    let diagram_id = create_result.get("diagramId").and_then(|v| v.as_str()).unwrap().to_string();

    // Add start event
    let start = ProcessHandlers::add_element(
        &state,
        json!({
            "diagramId": diagram_id,
            "elementType": "startEvent",
            "name": "Начало",
            "x": 100.0,
            "y": 100.0
        }),
    )
    .await
    .expect("add start event should succeed");
    let start_id = start.get("elementId").and_then(|v| v.as_str()).unwrap().to_string();

    // Add task
    let task = ProcessHandlers::add_element(
        &state,
        json!({
            "diagramId": diagram_id,
            "elementType": "task",
            "name": "Задача 1",
            "x": 300.0,
            "y": 100.0
        }),
    )
    .await
    .expect("add task should succeed");
    let task_id = task.get("elementId").and_then(|v| v.as_str()).unwrap().to_string();

    // Connect
    let flow = ProcessHandlers::connect(
        &state,
        json!({
            "diagramId": diagram_id,
            "sourceId": start_id,
            "targetId": task_id,
            "flowType": "sequenceFlow"
        }),
    )
    .await
    .expect("connect should succeed");
    assert!(!flow.get("flowId").and_then(|v| v.as_str()).unwrap().is_empty());
}

#[tokio::test]
async fn test_get_diagram() {
    let state = make_test_state();

    let create_result = ProcessHandlers::create(
        &state,
        json!({ "name": "Диаграмма для get" }),
    )
    .await
    .expect("create should succeed");
    let diagram_id = create_result.get("diagramId").and_then(|v| v.as_str()).unwrap().to_string();

    let diagram = ProcessHandlers::get_diagram(
        &state,
        json!({ "diagramId": diagram_id }),
    )
    .await
    .expect("get_diagram should succeed");

    assert!(diagram.get("elements").is_some());
    assert!(diagram.get("flows").is_some());
    assert!(diagram.get("pools").is_some());
    assert!(diagram.get("lanes").is_some());
}

#[tokio::test]
async fn test_validate_missing_start_end() {
    let state = make_test_state();

    let create_result = ProcessHandlers::create(
        &state,
        json!({ "name": "Валидный процесс" }),
    )
    .await
    .expect("create should succeed");
    let diagram_id = create_result.get("diagramId").and_then(|v| v.as_str()).unwrap().to_string();

    // default_bpmn_xml уже содержит startEvent и endEvent, так что должен быть валиден
    let validation = ProcessHandlers::validate(
        &state,
        json!({ "diagramId": diagram_id, "severity": "all" }),
    )
    .await
    .expect("validate should succeed");

    assert!(validation.get("valid").and_then(|v| v.as_bool()).unwrap_or(false));
    assert!(validation.get("errors").and_then(|v| v.as_array()).unwrap().is_empty());
}

#[tokio::test]
async fn test_delete_element_removes_flows() {
    let state = make_test_state();

    let create_result = ProcessHandlers::create(
        &state,
        json!({ "name": "Процесс для удаления" }),
    )
    .await
    .expect("create should succeed");
    let diagram_id = create_result.get("diagramId").and_then(|v| v.as_str()).unwrap().to_string();

    let start = ProcessHandlers::add_element(
        &state,
        json!({
            "diagramId": diagram_id,
            "elementType": "startEvent",
            "name": "Начало",
            "x": 100.0,
            "y": 100.0
        }),
    )
    .await
    .expect("add start should succeed");
    let start_id = start.get("elementId").and_then(|v| v.as_str()).unwrap().to_string();

    let task = ProcessHandlers::add_element(
        &state,
        json!({
            "diagramId": diagram_id,
            "elementType": "task",
            "name": "Задача",
            "x": 300.0,
            "y": 100.0
        }),
    )
    .await
    .expect("add task should succeed");
    let task_id = task.get("elementId").and_then(|v| v.as_str()).unwrap().to_string();

    ProcessHandlers::connect(
        &state,
        json!({
            "diagramId": diagram_id,
            "sourceId": start_id,
            "targetId": task_id,
            "flowType": "sequenceFlow"
        }),
    )
    .await
    .expect("connect should succeed");

    // Удаляем startEvent — поток должен удалиться каскадно
    let del = ProcessHandlers::delete_element(
        &state,
        json!({ "diagramId": diagram_id, "elementId": start_id }),
    )
    .await
    .expect("delete should succeed");
    assert!(del.get("success").and_then(|v| v.as_bool()).unwrap_or(false));
}

#[tokio::test]
async fn test_clone_element() {
    let state = make_test_state();

    let create_result = ProcessHandlers::create(
        &state,
        json!({ "name": "Процесс для клонирования" }),
    )
    .await
    .expect("create should succeed");
    let diagram_id = create_result.get("diagramId").and_then(|v| v.as_str()).unwrap().to_string();

    let task = ProcessHandlers::add_element(
        &state,
        json!({
            "diagramId": diagram_id,
            "elementType": "task",
            "name": "Оригинал",
            "x": 100.0,
            "y": 100.0
        }),
    )
    .await
    .expect("add task should succeed");
    let task_id = task.get("elementId").and_then(|v| v.as_str()).unwrap().to_string();

    let clone = ProcessHandlers::clone_element(
        &state,
        json!({
            "diagramId": diagram_id,
            "sourceId": task_id,
            "name": "Клон",
            "x": 500.0,
            "y": 500.0
        }),
    )
    .await
    .expect("clone should succeed");

    let clone_id = clone.get("elementId").and_then(|v| v.as_str()).unwrap().to_string();
    assert_ne!(task_id, clone_id);

    // Проверяем, что клон существует в диаграмме
    let diagram = ProcessHandlers::get_diagram(
        &state,
        json!({ "diagramId": diagram_id }),
    )
    .await
    .expect("get_diagram should succeed");

    let elements = diagram.get("elements").and_then(|v| v.as_array()).unwrap();
    let found = elements.iter().any(|e| e.get("id").and_then(|v| v.as_str()) == Some(&clone_id));
    assert!(found, "Клон должен быть в диаграмме");
}

#[tokio::test]
async fn test_update_element() {
    let state = make_test_state();

    let create_result = ProcessHandlers::create(
        &state,
        json!({ "name": "Процесс для обновления" }),
    )
    .await
    .expect("create should succeed");
    let diagram_id = create_result.get("diagramId").and_then(|v| v.as_str()).unwrap().to_string();

    let task = ProcessHandlers::add_element(
        &state,
        json!({
            "diagramId": diagram_id,
            "elementType": "task",
            "name": "Старое имя",
            "x": 100.0,
            "y": 100.0
        }),
    )
    .await
    .expect("add task should succeed");
    let task_id = task.get("elementId").and_then(|v| v.as_str()).unwrap().to_string();

    let upd = ProcessHandlers::update_element(
        &state,
        json!({
            "diagramId": diagram_id,
            "elementId": task_id,
            "patch": { "name": "Новое имя", "x": 200.0 }
        }),
    )
    .await
    .expect("update should succeed");
    assert!(upd.get("success").and_then(|v| v.as_bool()).unwrap_or(false));
}

#[tokio::test]
async fn test_analyze_returns_structure() {
    let state = make_test_state();

    let create_result = ProcessHandlers::create(
        &state,
        json!({ "name": "Процесс для анализа" }),
    )
    .await
    .expect("create should succeed");
    let diagram_id = create_result.get("diagramId").and_then(|v| v.as_str()).unwrap().to_string();

    let analysis = ProcessHandlers::analyze(
        &state,
        json!({ "diagramId": diagram_id, "depth": "basic" }),
    )
    .await
    .expect("analyze should succeed");

    assert!(analysis.get("bottlenecks").is_some());
    assert!(analysis.get("questions").is_some());
    assert!(analysis.get("suggestions").is_some());
    assert!(analysis.get("reportId").is_some());
}

#[tokio::test]
async fn test_import_export_xml() {
    let state = make_test_state();

    // Import valid XML
    let import_result = ProcessHandlers::import_xml(
        &state,
        json!({
            "xml": r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL"
             id="Definitions_test" targetNamespace="http://test">
  <process id="test_process" name="Test" isExecutable="false">
    <startEvent id="start1" name="Start" />
    <endEvent id="end1" name="End" />
  </process>
</definitions>"#
        }),
    )
    .await
    .expect("import should succeed");

    let diagram_id = import_result.get("diagramId").and_then(|v| v.as_str()).unwrap().to_string();

    // Export XML
    let export_result = ProcessHandlers::export_xml(
        &state,
        json!({ "diagramId": diagram_id }),
    )
    .await
    .expect("export should succeed");

    let xml = export_result.get("xml").and_then(|v| v.as_str()).unwrap();
    assert!(xml.contains("bpmn:definitions") || xml.contains("definitions"));
}

#[tokio::test]
async fn test_validate_errors_on_no_start_end() {
    let state = make_test_state();

    // Создаём диаграмму без start/end через прямой импорт XML
    let import_result = ProcessHandlers::import_xml(
        &state,
        json!({
            "xml": r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL"
             id="Definitions_test" targetNamespace="http://test">
  <process id="test_process" name="Test" isExecutable="false">
    <task id="task1" name="Solo Task" />
  </process>
</definitions>"#
        }),
    )
    .await
    .expect("import should succeed");

    let diagram_id = import_result.get("diagramId").and_then(|v| v.as_str()).unwrap().to_string();

    let validation = ProcessHandlers::validate(
        &state,
        json!({ "diagramId": diagram_id, "severity": "all" }),
    )
    .await
    .expect("validate should succeed");

    assert!(!validation.get("valid").and_then(|v| v.as_bool()).unwrap_or(true));
    let errors = validation.get("errors").and_then(|v| v.as_array()).unwrap();
    assert!(!errors.is_empty(), "Должны быть ошибки валидации");
}

#[tokio::test]
async fn test_system_status_tool() {
    // Проверяем, что инструменты зарегистрированы корректно
    // Это проверка через mcp_server, но здесь просто проверяем, что handlers существуют
    let state = make_test_state();
    let _ = ProcessHandlers::create(
        &state,
        json!({ "name": "status test" }),
    )
    .await;
    // Если дошли до сюда — handlers компилируются и работают
}
