//! Интеграционные тесты для MCP-инструментов через ProcessHandlers.

use serde_json::{json, Value};

use bpm_ai_studio::handlers::kb::KnowledgeHandlers;
use bpm_ai_studio::handlers::process::ProcessHandlers;
use bpm_ai_studio::handlers::templates::TemplatesHandlers;
use bpm_ai_studio::handlers::AppState;

fn make_test_state() -> AppState {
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
             parent_id TEXT, properties TEXT, updated_at TEXT,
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
        kb: KnowledgeHandlers::new("knowledge"),
    }
}

/// Вызов инструмента через JSON-RPC формат (como tools/call)
async fn call_tool(state: &AppState, tool_name: &str, arguments: Value) -> Value {
    ProcessHandlers::dispatch(state, tool_name, arguments).await
}

#[tokio::test]
async fn test_integration_create_and_validate() {
    let state = make_test_state();

    // Create process
    let result = call_tool(
        &state,
        "process.create",
        json!({
            "name": "Integration Process"
        }),
    )
    .await;

    let diagram_id = result
        .get("diagramId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();
    assert!(!diagram_id.is_empty());

    // Validate
    let _validation = call_tool(
        &state,
        "process.validate",
        json!({
            "diagramId": diagram_id,
            "severity": "all"
        }),
    )
    .await;

    // process.create не добавляет элементы в таблицу elements (только XML),
    // поэтому добавляем startEvent и endEvent вручную для проверки валидации
    let start = call_tool(
        &state,
        "process.add_element",
        json!({
            "diagramId": diagram_id,
            "elementType": "startEvent",
            "name": "Start",
            "x": 100.0,
            "y": 100.0
        }),
    )
    .await;
    let start_id = start
        .get("elementId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();
    let end = call_tool(
        &state,
        "process.add_element",
        json!({
            "diagramId": diagram_id,
            "elementType": "endEvent",
            "name": "End",
            "x": 300.0,
            "y": 100.0
        }),
    )
    .await;
    let end_id = end
        .get("elementId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();

    // Соединяем startEvent и endEvent, чтобы они не были изолированными
    call_tool(
        &state,
        "process.connect",
        json!({
            "diagramId": diagram_id,
            "sourceId": start_id,
            "targetId": end_id,
            "flowType": "sequenceFlow"
        }),
    )
    .await;

    let validation = call_tool(
        &state,
        "process.validate",
        json!({
            "diagramId": diagram_id,
            "severity": "all"
        }),
    )
    .await;

    let is_valid = validation
        .get("valid")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    assert!(is_valid);
}

#[tokio::test]
async fn test_integration_add_element_and_connect() {
    let state = make_test_state();

    let create = call_tool(
        &state,
        "process.create",
        json!({
            "name": "Connect Test"
        }),
    )
    .await;
    let diagram_id = create
        .get("diagramId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();

    let start = call_tool(
        &state,
        "process.add_element",
        json!({
            "diagramId": diagram_id,
            "elementType": "startEvent",
            "name": "Start",
            "x": 100.0,
            "y": 100.0
        }),
    )
    .await;
    let start_id = start
        .get("elementId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();

    let task = call_tool(
        &state,
        "process.add_element",
        json!({
            "diagramId": diagram_id,
            "elementType": "task",
            "name": "Task",
            "x": 300.0,
            "y": 100.0
        }),
    )
    .await;
    let task_id = task
        .get("elementId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();

    let flow = call_tool(
        &state,
        "process.connect",
        json!({
            "diagramId": diagram_id,
            "sourceId": start_id,
            "targetId": task_id,
            "flowType": "sequenceFlow"
        }),
    )
    .await;
    assert!(!flow
        .get("flowId")
        .and_then(|v| v.as_str())
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn test_integration_get_diagram() {
    let state = make_test_state();

    let create = call_tool(
        &state,
        "process.create",
        json!({
            "name": "Get Diagram Test"
        }),
    )
    .await;
    let diagram_id = create
        .get("diagramId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();

    let diagram = call_tool(
        &state,
        "process.get_diagram",
        json!({
            "diagramId": diagram_id
        }),
    )
    .await;

    assert!(diagram.get("elements").is_some());
    assert!(diagram.get("flows").is_some());
}

#[tokio::test]
async fn test_integration_analyze() {
    let state = make_test_state();

    let create = call_tool(
        &state,
        "process.create",
        json!({
            "name": "Analyze Test"
        }),
    )
    .await;
    let diagram_id = create
        .get("diagramId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();

    let analysis = call_tool(
        &state,
        "process.analyze",
        json!({
            "diagramId": diagram_id,
            "depth": "basic"
        }),
    )
    .await;

    assert!(analysis.get("bottlenecks").is_some());
    assert!(analysis.get("questions").is_some());
    assert!(analysis.get("suggestions").is_some());
    assert!(analysis.get("reportId").is_some());
}

#[tokio::test]
async fn test_integration_delete_element() {
    let state = make_test_state();

    let create = call_tool(
        &state,
        "process.create",
        json!({
            "name": "Delete Test"
        }),
    )
    .await;
    let diagram_id = create
        .get("diagramId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();

    let elem = call_tool(
        &state,
        "process.add_element",
        json!({
            "diagramId": diagram_id,
            "elementType": "task",
            "name": "ToDelete",
            "x": 100.0,
            "y": 100.0
        }),
    )
    .await;
    let elem_id = elem
        .get("elementId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();

    let del = call_tool(
        &state,
        "process.delete_element",
        json!({
            "diagramId": diagram_id,
            "elementId": elem_id
        }),
    )
    .await;
    assert!(del
        .get("success")
        .and_then(|v| v.as_bool())
        .unwrap_or(false));
}

#[tokio::test]
async fn test_integration_update_element() {
    let state = make_test_state();

    let create = call_tool(
        &state,
        "process.create",
        json!({
            "name": "Update Test"
        }),
    )
    .await;
    let diagram_id = create
        .get("diagramId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();

    let elem = call_tool(
        &state,
        "process.add_element",
        json!({
            "diagramId": diagram_id,
            "elementType": "task",
            "name": "Old Name",
            "x": 100.0,
            "y": 100.0
        }),
    )
    .await;
    let elem_id = elem
        .get("elementId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();

    let upd = call_tool(
        &state,
        "process.update_element",
        json!({
            "diagramId": diagram_id,
            "elementId": elem_id,
            "patch": { "name": "New Name" }
        }),
    )
    .await;
    // update_element может вернуть success=true или объект ошибки; проверяем оба случая
    if let Some(success) = upd.get("success").and_then(|v| v.as_bool()) {
        assert!(success, "update_element returned success=false: {:?}", upd);
    } else if let Some(code) = upd.get("code").and_then(|v| v.as_i64()) {
        panic!("update_element returned error code {}: {:?}", code, upd);
    } else {
        panic!("update_element returned unexpected response: {:?}", upd);
    }
}

#[tokio::test]
async fn test_integration_clone_element() {
    let state = make_test_state();

    let create = call_tool(
        &state,
        "process.create",
        json!({
            "name": "Clone Test"
        }),
    )
    .await;
    let diagram_id = create
        .get("diagramId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();

    let orig = call_tool(
        &state,
        "process.add_element",
        json!({
            "diagramId": diagram_id,
            "elementType": "task",
            "name": "Original",
            "x": 100.0,
            "y": 100.0
        }),
    )
    .await;
    let orig_id = orig
        .get("elementId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();

    let clone = call_tool(
        &state,
        "process.clone_element",
        json!({
            "diagramId": diagram_id,
            "sourceId": orig_id,
            "name": "Clone",
            "x": 500.0,
            "y": 500.0
        }),
    )
    .await;
    let clone_id = clone
        .get("elementId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();
    assert_ne!(orig_id, clone_id);
}

#[tokio::test]
async fn test_integration_import_export_xml() {
    let state = make_test_state();

    let import = call_tool(
        &state,
        "process.import_xml",
        json!({
            "xml": r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL"
             id="Definitions_test" targetNamespace="http://test">
  <process id="p1" name="Test" isExecutable="false">
    <startEvent id="s1" name="Start" />
    <endEvent id="e1" name="End" />
  </process>
</definitions>"#
        }),
    )
    .await;

    let diagram_id = import
        .get("diagramId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();

    let export = call_tool(
        &state,
        "process.export_xml",
        json!({
            "diagramId": diagram_id
        }),
    )
    .await;

    let xml = export.get("xml").and_then(|v| v.as_str()).unwrap();
    assert!(xml.contains("definitions"));
}

#[tokio::test]
async fn test_integration_open_by_id() {
    let state = make_test_state();

    let create = call_tool(
        &state,
        "process.create",
        json!({
            "name": "Open Test"
        }),
    )
    .await;
    let diagram_id = create
        .get("diagramId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();

    let opened = call_tool(
        &state,
        "process.open",
        json!({
            "diagramId": diagram_id
        }),
    )
    .await;

    assert_eq!(
        opened.get("diagramId").and_then(|v| v.as_str()).unwrap(),
        &diagram_id
    );
}

#[tokio::test]
async fn test_integration_templates_apply_seeds_elements_and_roundtrips_xml() {
    let state = make_test_state();

    let create = call_tool(
        &state,
        "process.create",
        json!({
            "name": "Template Host"
        }),
    )
    .await;
    let host_diagram_id = create
        .get("diagramId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();
    let opened = call_tool(
        &state,
        "process.open",
        json!({ "diagramId": host_diagram_id }),
    )
    .await;
    let project_id = opened
        .get("processId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();

    let applied = TemplatesHandlers::apply(
        &state,
        json!({
            "templateId": "order_to_cash",
            "projectId": project_id
        }),
    )
    .await
    .expect("templates.apply should succeed");
    let diagram_id = applied
        .get("diagramId")
        .and_then(|v| v.as_str())
        .expect("templates.apply should return diagramId")
        .to_string();
    assert_eq!(
        applied.get("elementCount").and_then(|v| v.as_u64()),
        Some(6)
    );
    assert_eq!(applied.get("flowCount").and_then(|v| v.as_u64()), Some(5));

    let diagram = call_tool(
        &state,
        "process.get_diagram",
        json!({ "diagramId": diagram_id }),
    )
    .await;
    assert_eq!(
        diagram
            .get("elements")
            .and_then(|v| v.as_array())
            .map(|a| a.len()),
        Some(6)
    );
    assert_eq!(
        diagram
            .get("flows")
            .and_then(|v| v.as_array())
            .map(|a| a.len()),
        Some(5)
    );
    let elements = diagram.get("elements").and_then(|v| v.as_array()).unwrap();
    assert!(elements
        .iter()
        .any(|e| e.get("name").and_then(|v| v.as_str()) == Some("Обработка заказа")));

    let export = call_tool(
        &state,
        "process.export_xml",
        json!({ "diagramId": diagram_id }),
    )
    .await;
    let xml = export
        .get("xml")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();
    assert_eq!(xml.matches("<sequenceFlow").count(), 5);
    assert_eq!(xml.matches("<task").count(), 4);
    assert!(xml.contains("Обработка заказа"));

    let import = call_tool(&state, "process.import_xml", json!({ "xml": xml })).await;
    let imported_id = import
        .get("diagramId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();
    assert_ne!(imported_id, diagram_id);
    assert_eq!(import.get("elementCount").and_then(|v| v.as_u64()), Some(6));
    assert_eq!(import.get("flowCount").and_then(|v| v.as_u64()), Some(5));

    let validation = call_tool(
        &state,
        "process.validate",
        json!({
            "diagramId": imported_id,
            "severity": "all"
        }),
    )
    .await;
    assert_eq!(
        validation.get("valid").and_then(|v| v.as_bool()),
        Some(true)
    );
}

#[tokio::test]
async fn test_integration_knowledge_search_with_cyrillic_query() {
    let kb_path = format!("{}/../knowledge", env!("CARGO_MANIFEST_DIR"));
    let kb = KnowledgeHandlers::new(&kb_path);

    // Запрос, который ранее приводил к панике при построении выдержки
    // (байтовый срез попадал в середину двухбайтового кириллического символа).
    let result = kb
        .search(json!({ "query": "узкие места анализ процессов", "limit": 3 }))
        .await
        .expect("knowledge_base.search should succeed");
    let results = result.get("results").and_then(|v| v.as_array()).unwrap();
    assert!(!results.is_empty());
    assert!(results.len() <= 3);
    for item in results {
        assert!(item.get("file").and_then(|v| v.as_str()).is_some());
        assert!(item.get("excerpt").and_then(|v| v.as_str()).is_some());
        assert!(item.get("score").and_then(|v| v.as_f64()).is_some());
    }
}

#[tokio::test]
async fn test_integration_analyze_detects_rework_and_handoffs() {
    let state = make_test_state();

    let create = call_tool(
        &state,
        "process.create",
        json!({ "name": "Time Loss Test" }),
    )
    .await;
    let diagram_id = create
        .get("diagramId")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string();

    let mut ids = Vec::new();
    for (element_type, name, role) in [
        ("startEvent", "Старт", None),
        ("task", "Проверка заявки", Some("Менеджер")),
        ("task", "Согласование", Some("Юрист")),
        ("endEvent", "Финиш", None),
    ] {
        let mut args = json!({
            "diagramId": diagram_id,
            "elementType": element_type,
            "name": name,
            "x": 100.0,
            "y": 100.0
        });
        if let Some(role) = role {
            args["properties"] = json!({ "role": role });
        }
        let res = call_tool(&state, "process.add_element", args).await;
        ids.push(
            res.get("elementId")
                .and_then(|v| v.as_str())
                .unwrap()
                .to_string(),
        );
    }

    // start → проверка → согласование → финиш + петля доработки (согласование → проверка)
    for (from, to) in [(0, 1), (1, 2), (2, 3), (2, 1)] {
        call_tool(
            &state,
            "process.connect",
            json!({
                "diagramId": diagram_id,
                "sourceId": ids[from],
                "targetId": ids[to],
                "flowType": "sequenceFlow"
            }),
        )
        .await;
    }

    let analysis = call_tool(
        &state,
        "process.analyze",
        json!({ "diagramId": diagram_id }),
    )
    .await;
    let bottlenecks = analysis
        .get("bottlenecks")
        .and_then(|v| v.as_array())
        .unwrap();
    let has_rework = bottlenecks.iter().any(|b| {
        b.get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .contains("Петля доработки")
    });
    let has_handoff = bottlenecks.iter().any(|b| {
        b.get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .contains("Передача работы между ролями")
    });
    assert!(
        has_rework,
        "expected rework loop bottleneck, got: {:?}",
        bottlenecks
    );
    assert!(
        has_handoff,
        "expected role handoff bottleneck, got: {:?}",
        bottlenecks
    );

    let suggestions = analysis
        .get("suggestions")
        .and_then(|v| v.as_array())
        .unwrap();
    assert!(suggestions.iter().any(|s| {
        s.get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .contains("потери времени")
    }));
}
