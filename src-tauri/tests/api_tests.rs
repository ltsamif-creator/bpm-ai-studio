//! Интеграционные тесты внутреннего UI API: реестр процессов, оргструктура и ФСА.

use axum::http::StatusCode;
use serde_json::{json, Value};

use bpm_ai_studio::db;
use bpm_ai_studio::handlers::convention::ConventionHandlers;
use bpm_ai_studio::handlers::fca::FcaHandlers;
use bpm_ai_studio::handlers::idef0::Idef0Handlers;
use bpm_ai_studio::handlers::kb::KnowledgeHandlers;
use bpm_ai_studio::handlers::org::OrgHandlers;
use bpm_ai_studio::handlers::process::ProcessHandlers;
use bpm_ai_studio::handlers::registry::RegistryHandlers;
use bpm_ai_studio::handlers::AppState;
use bpm_ai_studio::mcp_server::McpServer;
use std::sync::Arc;

async fn make_state() -> AppState {
    let pool = db::init_pool(":memory:")
        .await
        .expect("failed to open in-memory db");
    db::run_migrations(&pool).expect("failed to run migrations");
    AppState {
        db: pool,
        kb: KnowledgeHandlers::new("knowledge"),
    }
}

async fn create_process(state: &AppState, name: &str) -> String {
    let result = ProcessHandlers::dispatch(state, "process.create", json!({ "name": name })).await;
    result
        .get("diagramId")
        .and_then(Value::as_str)
        .expect("process.create must return diagramId")
        .to_string()
}

async fn add_task(
    state: &AppState,
    diagram_id: &str,
    element_type: &str,
    name: &str,
    properties: Value,
) -> String {
    let result = ProcessHandlers::dispatch(
        state,
        "process.add_element",
        json!({
            "diagramId": diagram_id,
            "elementType": element_type,
            "name": name,
            "x": 100.0,
            "y": 100.0,
            "properties": properties
        }),
    )
    .await;
    result
        .get("elementId")
        .and_then(Value::as_str)
        .expect("process.add_element must return elementId")
        .to_string()
}

fn process_by_id<'a>(list: &'a Value, diagram_id: &str) -> &'a Value {
    list.get("processes")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|item| item.get("diagramId").and_then(Value::as_str) == Some(diagram_id))
        })
        .expect("process must exist in registry")
}

#[tokio::test]
async fn registry_hierarchy_rename_delete_and_validation() {
    let state = make_state().await;
    let parent_id = create_process(&state, "Родительский процесс").await;
    let child_id = create_process(&state, "Дочерний процесс").await;

    let empty_list = RegistryHandlers::list(&state).expect("list processes");
    assert_eq!(empty_list["count"], 2);
    assert_eq!(empty_list["edges"].as_array().map(Vec::len), Some(0));

    // Привязка существующего процесса
    let linked =
        RegistryHandlers::add_child(&state, &parent_id, json!({ "childDiagramId": child_id }))
            .expect("attach existing child");
    assert_eq!(linked["success"], true);
    assert_eq!(linked["created"], false);
    assert_eq!(linked["childDiagramId"], child_id.as_str());
    assert!(linked["elementId"]
        .as_str()
        .is_some_and(|id| !id.is_empty()));

    let list = RegistryHandlers::list(&state).expect("list after link");
    assert_eq!(list["edges"].as_array().map(Vec::len), Some(1));
    let edge = &list["edges"][0];
    assert_eq!(edge["parentDiagramId"], parent_id.as_str());
    assert_eq!(edge["childDiagramId"], child_id.as_str());
    assert_eq!(edge["elementType"], "callActivity");
    let parent = process_by_id(&list, &parent_id);
    assert_eq!(parent["childCount"], 1);
    assert_eq!(parent["callActivityCount"], 1);
    assert_eq!(parent["taskCount"], 1);
    let child = process_by_id(&list, &child_id);
    assert_eq!(child["childCount"], 0);
    assert_eq!(child["parentIds"].as_array().map(Vec::len), Some(1));
    assert_eq!(child["parentIds"][0], parent_id.as_str());

    // Повторная привязка и циклы запрещены
    let duplicate =
        RegistryHandlers::add_child(&state, &parent_id, json!({ "childDiagramId": child_id }))
            .expect_err("duplicate child must fail");
    assert_eq!(duplicate.status, StatusCode::CONFLICT);

    let self_link =
        RegistryHandlers::add_child(&state, &parent_id, json!({ "childDiagramId": parent_id }))
            .expect_err("self link must fail");
    assert_eq!(self_link.status, StatusCode::CONFLICT);

    let cycle =
        RegistryHandlers::add_child(&state, &child_id, json!({ "childDiagramId": parent_id }))
            .expect_err("cycle must fail");
    assert_eq!(cycle.status, StatusCode::CONFLICT);
    assert!(cycle.message.contains("цикл"));

    // Создание нового дочернего процесса сразу с привязкой
    let created_child = RegistryHandlers::add_child(
        &state,
        &parent_id,
        json!({ "name": "Новый дочерний процесс" }),
    )
    .expect("create and attach child");
    assert_eq!(created_child["created"], true);
    let new_child_id = created_child["childDiagramId"]
        .as_str()
        .expect("childDiagramId")
        .to_string();
    assert_ne!(new_child_id, child_id);
    assert_eq!(created_child["parentName"], "Родительский процесс");

    let list = RegistryHandlers::list(&state).expect("list after new child");
    assert_eq!(list["count"], 3);
    assert_eq!(list["edges"].as_array().map(Vec::len), Some(2));
    assert_eq!(process_by_id(&list, &parent_id)["childCount"], 2);

    // Ошибки валидации
    let no_args = RegistryHandlers::add_child(&state, &parent_id, json!({}))
        .expect_err("empty payload must fail");
    assert_eq!(no_args.status, StatusCode::BAD_REQUEST);
    let missing_child = RegistryHandlers::add_child(
        &state,
        &parent_id,
        json!({ "childDiagramId": "missing-id" }),
    )
    .expect_err("unknown child must fail");
    assert_eq!(missing_child.status, StatusCode::NOT_FOUND);
    let unknown_parent = RegistryHandlers::add_child(
        &state,
        "missing-parent",
        json!({ "childDiagramId": child_id }),
    )
    .expect_err("unknown parent must fail");
    assert_eq!(unknown_parent.status, StatusCode::NOT_FOUND);

    // Переименование
    let renamed =
        RegistryHandlers::rename(&state, &child_id, json!({ "name": "  Оплата заказа  " }))
            .expect("rename process");
    assert_eq!(renamed["name"], "Оплата заказа");
    let list = RegistryHandlers::list(&state).expect("list after rename");
    assert_eq!(process_by_id(&list, &child_id)["name"], "Оплата заказа");

    let empty_name = RegistryHandlers::rename(&state, &child_id, json!({ "name": "   " }))
        .expect_err("empty name must fail");
    assert_eq!(empty_name.status, StatusCode::BAD_REQUEST);
    let missing_rename = RegistryHandlers::rename(&state, "nope", json!({ "name": "X" }))
        .expect_err("missing diagram must fail");
    assert_eq!(missing_rename.status, StatusCode::NOT_FOUND);

    // Удаление дочернего процесса очищает ссылку calledDiagramId в родителе
    let deleted = RegistryHandlers::delete(&state, &child_id).expect("delete child");
    assert_eq!(deleted["clearedCalls"], 1);
    let list = RegistryHandlers::list(&state).expect("list after delete");
    assert_eq!(list["count"], 2);
    assert_eq!(list["edges"].as_array().map(Vec::len), Some(1));
    assert_eq!(process_by_id(&list, &parent_id)["childCount"], 1);

    let props_json: String = {
        let conn = state.db.lock().expect("db lock");
        conn.query_row(
            "SELECT properties FROM elements WHERE diagram_id = ?1",
            rusqlite::params![parent_id],
            |row| row.get(0),
        )
        .expect("remaining call element")
    };
    let props: Value = serde_json::from_str(&props_json).expect("valid properties json");
    assert!(
        props.get("calledDiagramId").is_none(),
        "calledDiagramId must be cleared, got {props_json}"
    );

    // Удаление оставшихся процессов подчищает осиротевшие проекты
    RegistryHandlers::delete(&state, &new_child_id).expect("delete new child");
    RegistryHandlers::delete(&state, &parent_id).expect("delete parent");
    let list = RegistryHandlers::list(&state).expect("list after delete all");
    assert_eq!(list["count"], 0);
    let projects_left: i64 = {
        let conn = state.db.lock().expect("db lock");
        conn.query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))
            .expect("count projects")
    };
    assert_eq!(projects_left, 0);

    let delete_missing = RegistryHandlers::delete(&state, "nope").expect_err("missing delete");
    assert_eq!(delete_missing.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn org_structure_crud_cycles_and_position_cleanup() {
    let state = make_state().await;
    assert_eq!(
        OrgHandlers::list(&state).expect("org list")["units"]
            .as_array()
            .map(Vec::len),
        Some(0)
    );

    let company = OrgHandlers::create_unit(
        &state,
        json!({ "name": "Компания", "description": "Головное подразделение" }),
    )
    .expect("create root unit");
    let company_id = company["unit"]["id"].as_str().expect("unit id").to_string();
    assert_eq!(company["unit"]["parentId"], Value::Null);

    let sales = OrgHandlers::create_unit(
        &state,
        json!({ "name": "Отдел продаж", "parentId": company_id }),
    )
    .expect("create child unit");
    let sales_id = sales["unit"]["id"].as_str().expect("unit id").to_string();
    assert_eq!(sales["unit"]["parentId"], company_id.as_str());

    let bad_parent = OrgHandlers::create_unit(
        &state,
        json!({ "name": "Сирота", "parentId": "missing-unit" }),
    )
    .expect_err("unknown parent");
    assert_eq!(bad_parent.status, StatusCode::BAD_REQUEST);
    let empty_name =
        OrgHandlers::create_unit(&state, json!({ "name": "  " })).expect_err("empty name");
    assert_eq!(empty_name.status, StatusCode::BAD_REQUEST);

    // Проверка циклов и переименования
    let self_parent = OrgHandlers::update_unit(&state, &sales_id, json!({ "parentId": sales_id }))
        .expect_err("self parent");
    assert_eq!(self_parent.status, StatusCode::BAD_REQUEST);
    let cycle = OrgHandlers::update_unit(&state, &company_id, json!({ "parentId": sales_id }))
        .expect_err("cycle parent");
    assert_eq!(cycle.status, StatusCode::BAD_REQUEST);
    let updated = OrgHandlers::update_unit(
        &state,
        &sales_id,
        json!({ "name": "Коммерческий отдел", "description": "Продажи и клиенты" }),
    )
    .expect("update unit");
    assert_eq!(updated["unit"]["name"], "Коммерческий отдел");
    assert_eq!(updated["unit"]["description"], "Продажи и клиенты");
    assert_eq!(updated["unit"]["parentId"], company_id.as_str());

    // Должности
    let position = OrgHandlers::create_position(
        &state,
        json!({
            "unitId": sales_id,
            "name": "Менеджер по продажам",
            "roleCode": "sales_manager",
            "ratePerHour": 750.5,
            "monthlyHours": 160,
            "headcount": 3,
            "description": "Работа с заявками"
        }),
    )
    .expect("create position");
    let position_id = position["position"]["id"]
        .as_str()
        .expect("position id")
        .to_string();
    assert_eq!(position["position"]["ratePerHour"], 750.5);
    assert_eq!(position["position"]["headcount"], 3);
    assert_eq!(position["position"]["roleCode"], "sales_manager");

    let negative_rate = OrgHandlers::create_position(
        &state,
        json!({ "unitId": sales_id, "name": "Стажёр", "ratePerHour": -10 }),
    )
    .expect_err("negative rate");
    assert_eq!(negative_rate.status, StatusCode::BAD_REQUEST);
    let bad_hours = OrgHandlers::create_position(
        &state,
        json!({ "unitId": sales_id, "name": "Стажёр", "ratePerHour": 100, "monthlyHours": 0 }),
    )
    .expect_err("zero hours");
    assert_eq!(bad_hours.status, StatusCode::BAD_REQUEST);
    let unknown_unit = OrgHandlers::create_position(
        &state,
        json!({ "unitId": "missing-unit", "name": "Стажёр", "ratePerHour": 100 }),
    )
    .expect_err("unknown unit");
    assert_eq!(unknown_unit.status, StatusCode::BAD_REQUEST);
    let bad_headcount = OrgHandlers::create_position(
        &state,
        json!({ "unitId": sales_id, "name": "Стажёр", "ratePerHour": 100, "headcount": 0 }),
    )
    .expect_err("zero headcount");
    assert_eq!(bad_headcount.status, StatusCode::BAD_REQUEST);

    let updated_position = OrgHandlers::update_position(
        &state,
        &position_id,
        json!({ "ratePerHour": 800, "headcount": 4, "roleCode": null }),
    )
    .expect("update position");
    assert_eq!(updated_position["position"]["ratePerHour"], 800.0);
    assert_eq!(updated_position["position"]["headcount"], 4);
    assert_eq!(updated_position["position"]["roleCode"], Value::Null);
    assert_eq!(updated_position["position"]["monthlyHours"], 160.0);

    // Назначаем должность задаче и проверяем очистку при удалении должности
    let diagram_id = create_process(&state, "Процесс с должностью").await;
    let task_id = add_task(
        &state,
        &diagram_id,
        "task",
        "Оформить заказ",
        json!({ "assigneePositionId": position_id, "role": "sales_manager" }),
    )
    .await;

    // Подразделение с должностью удалить нельзя
    let unit_busy = OrgHandlers::delete_unit(&state, &sales_id).expect_err("unit has positions");
    assert_eq!(unit_busy.status, StatusCode::CONFLICT);
    let company_busy = OrgHandlers::delete_unit(&state, &company_id).expect_err("unit has child");
    assert_eq!(company_busy.status, StatusCode::CONFLICT);

    let deleted_position =
        OrgHandlers::delete_position(&state, &position_id).expect("delete position");
    assert_eq!(deleted_position["clearedAssignments"], 1);
    let remaining_props: String = {
        let conn = state.db.lock().expect("db lock");
        conn.query_row(
            "SELECT properties FROM elements WHERE id = ?1",
            rusqlite::params![task_id],
            |row| row.get(0),
        )
        .expect("element properties")
    };
    let remaining: Value = serde_json::from_str(&remaining_props).expect("valid json");
    assert!(remaining.get("assigneePositionId").is_none());
    assert_eq!(remaining["role"], "sales_manager");

    let missing_position =
        OrgHandlers::delete_position(&state, &position_id).expect_err("position already deleted");
    assert_eq!(missing_position.status, StatusCode::NOT_FOUND);

    OrgHandlers::delete_unit(&state, &sales_id).expect("delete empty sales unit");
    OrgHandlers::delete_unit(&state, &company_id).expect("delete empty company unit");
    let org = OrgHandlers::list(&state).expect("org list after delete");
    assert_eq!(org["unitCount"], 0);
    assert_eq!(org["positionCount"], 0);
}

#[tokio::test]
async fn fca_report_computes_costs_rollup_and_warnings() {
    let state = make_state().await;

    // Оргструктура
    let unit =
        OrgHandlers::create_unit(&state, json!({ "name": "Отдел закупок" })).expect("create unit");
    let unit_id = unit["unit"]["id"].as_str().expect("unit id").to_string();
    let finance_unit = OrgHandlers::create_unit(&state, json!({ "name": "Финансовый отдел" }))
        .expect("create finance unit");
    let finance_unit_id = finance_unit["unit"]["id"]
        .as_str()
        .expect("unit id")
        .to_string();

    let manager = OrgHandlers::create_position(
        &state,
        json!({
            "unitId": unit_id,
            "name": "Менеджер по закупкам",
            "roleCode": "buyer",
            "ratePerHour": 600,
            "headcount": 2
        }),
    )
    .expect("create manager");
    let manager_id = manager["position"]["id"].as_str().expect("id").to_string();
    let director = OrgHandlers::create_position(
        &state,
        json!({
            "unitId": finance_unit_id,
            "name": "Финансовый контролёр",
            "roleCode": "finance_controller",
            "ratePerHour": 1000
        }),
    )
    .expect("create director");
    let _director_id = director["position"]["id"].as_str().expect("id").to_string();
    let _accountant = OrgHandlers::create_position(
        &state,
        json!({
            "unitId": finance_unit_id,
            "name": "Бухгалтер",
            "roleCode": "accountant",
            "ratePerHour": 500
        }),
    )
    .expect("create accountant");

    // Процессы: родитель вызывает дочерний процесс
    let parent_id = create_process(&state, "Закупка товаров").await;
    let child_id = create_process(&state, "Оплата поставщику").await;
    RegistryHandlers::add_child(&state, &parent_id, json!({ "childDiagramId": child_id }))
        .expect("link child process");

    add_task(
        &state,
        &parent_id,
        "task",
        "Сбор заявок",
        json!({
            "durationMin": 30,
            "valueType": "VA",
            "assigneePositionId": manager_id,
            "role": "buyer"
        }),
    )
    .await;
    add_task(
        &state,
        &parent_id,
        "task",
        "Согласование бюджета",
        json!({ "durationMin": 30, "valueType": "NVA", "role": "финансовый контролёр" }),
    )
    .await;
    add_task(
        &state,
        &parent_id,
        "serviceTask",
        "Автоуведомление",
        json!({ "durationMin": 5 }),
    )
    .await;
    add_task(
        &state,
        &child_id,
        "userTask",
        "Оплата поставщику",
        json!({ "durationMin": 15, "valueType": "VA", "role": "accountant" }),
    )
    .await;

    // Параметры ФСА
    let params = FcaHandlers::set_params(
        &state,
        &parent_id,
        json!({ "frequencyMonth": 10, "includeChildren": true }),
    )
    .expect("save params");
    assert_eq!(params["params"]["frequencyMonth"], 10.0);
    assert_eq!(params["params"]["includeChildren"], true);

    let report = FcaHandlers::report(&state, &parent_id).expect("fca report with children");
    let summary = &report["summary"];
    assert_eq!(summary["taskCount"], 4);
    assert_eq!(summary["durationPerInstanceMin"], 80.0);
    assert_eq!(summary["laborCostPerInstance"], 925.0);
    assert_eq!(summary["laborCostMonth"], 9250.0);
    assert_eq!(summary["durationMonthMin"], 800.0);
    assert_eq!(summary["automatedTaskCount"], 1);
    assert_eq!(summary["unassignedTaskCount"], 0);
    assert_eq!(summary["missingDurationTaskCount"], 0);
    assert_eq!(summary["warningCount"], 0);
    assert_eq!(summary["vaShare"], 0.4595);
    assert_eq!(summary["nvaShare"], 0.5405);
    assert_eq!(summary["bvaShare"], 0.0);
    assert_eq!(summary["fte"], 0.0833);

    // Задачи: составной шаг-вызов не попадает в список как задача, а его дочерняя задача — попадает
    let tasks = report["tasks"].as_array().expect("tasks array");
    assert_eq!(tasks.len(), 4);
    let payment = tasks
        .iter()
        .find(|task| task["name"] == "Оплата поставщику")
        .expect("child task present");
    assert_eq!(payment["depth"], 1);
    assert_eq!(payment["positionName"], "Бухгалтер");
    assert_eq!(payment["durationMin"], 15.0);
    assert_eq!(payment["ratePerHour"], 500.0);
    assert_eq!(payment["costPerInstance"], 125.0);
    assert_eq!(payment["costMonth"], 1250.0);

    // Свёртка по должностям и подразделениям
    let by_position = report["byPosition"].as_array().expect("byPosition array");
    assert_eq!(by_position.len(), 4);
    let by_position_cost = |name: &str| -> f64 {
        by_position
            .iter()
            .find(|item| item["positionName"] == name)
            .and_then(|item| item["costPerInstance"].as_f64())
            .unwrap_or(-1.0)
    };
    assert_eq!(by_position_cost("Менеджер по закупкам"), 300.0);
    assert_eq!(by_position_cost("Финансовый контролёр"), 500.0);
    assert_eq!(by_position_cost("Бухгалтер"), 125.0);
    assert_eq!(by_position_cost("Автоматизировано"), 0.0);

    let by_unit = report["byUnit"].as_array().expect("byUnit array");
    let purchases_unit = by_unit
        .iter()
        .find(|item| item["unitName"] == "Отдел закупок")
        .expect("purchases unit");
    assert_eq!(purchases_unit["costPerInstance"], 300.0);
    let finance_unit_entry = by_unit
        .iter()
        .find(|item| item["unitName"] == "Финансовый отдел")
        .expect("finance unit");
    assert_eq!(finance_unit_entry["costPerInstance"], 625.0);
    assert_eq!(finance_unit_entry["taskCount"], 2);

    // Типы ценности
    let by_value = report["byValue"].as_array().expect("byValue array");
    let value_entry = |code: &str| -> &Value {
        by_value
            .iter()
            .find(|item| item["valueType"] == code)
            .expect("value type entry")
    };
    assert_eq!(value_entry("VA")["costPerInstance"], 425.0);
    assert_eq!(value_entry("VA")["durationMin"], 45.0);
    assert_eq!(value_entry("BVA")["taskCount"], 1);
    assert_eq!(value_entry("BVA")["costPerInstance"], 0.0);
    assert_eq!(value_entry("NVA")["costPerInstance"], 500.0);
    assert_eq!(value_entry("NVA")["taskCount"], 1);

    // Иерархия процессов
    let by_process = report["byProcess"].as_array().expect("byProcess array");
    assert_eq!(by_process.len(), 2);
    let root_proc = by_process
        .iter()
        .find(|item| item["diagramId"] == parent_id.as_str())
        .expect("root process");
    assert_eq!(root_proc["depth"], 0);
    assert_eq!(root_proc["taskCount"], 4);
    assert_eq!(root_proc["directTaskCount"], 3);
    assert_eq!(root_proc["costPerInstance"], 925.0);
    assert_eq!(root_proc["costMonth"], 9250.0);
    let child_proc = by_process
        .iter()
        .find(|item| item["diagramId"] == child_id.as_str())
        .expect("child process");
    assert_eq!(child_proc["depth"], 1);
    assert_eq!(child_proc["costPerInstance"], 125.0);
    assert_eq!(child_proc["taskCount"], 1);

    // Без свёртки дочерних процессов вызов учитывается как обычная задача с предупреждениями
    FcaHandlers::set_params(&state, &parent_id, json!({ "includeChildren": false }))
        .expect("disable rollup");
    let flat = FcaHandlers::report(&state, &parent_id).expect("fca report without children");
    let flat_summary = &flat["summary"];
    assert_eq!(flat_summary["includeChildren"], false);
    assert_eq!(flat_summary["taskCount"], 4);
    assert_eq!(flat_summary["durationPerInstanceMin"], 65.0);
    assert_eq!(flat_summary["laborCostPerInstance"], 800.0);
    assert_eq!(flat_summary["missingDurationTaskCount"], 1);
    assert_eq!(flat_summary["unassignedTaskCount"], 1);
    let warning_codes: Vec<String> = flat["warnings"]
        .as_array()
        .expect("warnings array")
        .iter()
        .filter_map(|item| item["code"].as_str().map(str::to_string))
        .collect();
    assert!(warning_codes.contains(&"missing_duration".to_string()));
    assert!(warning_codes.contains(&"missing_assignee".to_string()));
    assert_eq!(flat["byProcess"].as_array().map(Vec::len), Some(1));

    // Валидация параметров и ошибки
    let missing = FcaHandlers::report(&state, "missing-process").expect_err("unknown process");
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    let empty_id = FcaHandlers::report(&state, "  ").expect_err("empty id");
    assert_eq!(empty_id.status, StatusCode::BAD_REQUEST);
    let bad_frequency = FcaHandlers::set_params(&state, &parent_id, json!({ "frequencyMonth": 0 }))
        .expect_err("zero frequency");
    assert_eq!(bad_frequency.status, StatusCode::BAD_REQUEST);
    let non_numeric =
        FcaHandlers::set_params(&state, &parent_id, json!({ "frequencyMonth": "abc" }))
            .expect_err("non numeric frequency");
    assert_eq!(non_numeric.status, StatusCode::BAD_REQUEST);
    let bad_flag = FcaHandlers::set_params(&state, &parent_id, json!({ "includeChildren": "yes" }))
        .expect_err("non bool includeChildren");
    assert_eq!(bad_flag.status, StatusCode::BAD_REQUEST);
    let no_fields = FcaHandlers::set_params(&state, &parent_id, json!({})).expect_err("no params");
    assert_eq!(no_fields.status, StatusCode::BAD_REQUEST);
    let unknown_process =
        FcaHandlers::set_params(&state, "missing-process", json!({ "frequencyMonth": 2 }))
            .expect_err("unknown process params");
    assert_eq!(unknown_process.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn legacy_elements_table_is_migrated_and_updates_work() {
    // Старая БД пользователя: таблица elements без колонки updated_at.
    let pool = db::init_pool(":memory:")
        .await
        .expect("failed to open in-memory db");
    {
        let conn = pool.lock().expect("db lock");
        conn.execute_batch(
            "CREATE TABLE elements (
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
                FOREIGN KEY (diagram_id) REFERENCES diagrams(id)
            );",
        )
        .expect("legacy elements table");
    }

    db::run_migrations(&pool).expect("migrations on legacy db");
    db::run_migrations(&pool).expect("migrations must be idempotent");
    {
        let conn = pool.lock().expect("db lock");
        let mut stmt = conn.prepare("PRAGMA table_info(elements)").expect("pragma");
        let columns: Vec<String> = stmt
            .query_map([], |row| row.get::<_, String>(1))
            .expect("table_info rows")
            .filter_map(Result::ok)
            .collect();
        assert!(
            columns.iter().any(|column| column == "updated_at"),
            "updated_at must be added by migration: {columns:?}"
        );
    }

    let state = AppState {
        db: pool,
        kb: KnowledgeHandlers::new("knowledge"),
    };
    let created = ProcessHandlers::dispatch(
        &state,
        "process.create",
        json!({ "name": "Процесс на старой БД" }),
    )
    .await;
    let diagram_id = created["diagramId"]
        .as_str()
        .expect("diagramId")
        .to_string();
    let added = ProcessHandlers::dispatch(
        &state,
        "process.add_element",
        json!({
            "diagramId": diagram_id,
            "elementType": "task",
            "name": "Задача",
            "x": 100.0,
            "y": 200.0
        }),
    )
    .await;
    let element_id = added["elementId"].as_str().expect("elementId").to_string();

    let patches = [
        json!({ "x": 240.0 }),
        json!({ "y": 320.0 }),
        json!({ "x": 260.0, "y": 340.0 }),
        json!({ "width": 180.0, "height": 90.0 }),
        json!({ "name": "Переименовано" }),
        json!({ "properties": { "role": "manager", "durationMin": 15 } }),
    ];
    for (index, patch) in patches.iter().enumerate() {
        let result = ProcessHandlers::dispatch(
            &state,
            "process.update_element",
            json!({ "diagramId": diagram_id, "elementId": element_id, "patch": patch }),
        )
        .await;
        assert_eq!(
            result["success"], true,
            "patch #{index} must succeed: {result}"
        );
    }

    let diagram = ProcessHandlers::dispatch(
        &state,
        "process.get_diagram",
        json!({ "diagramId": diagram_id }),
    )
    .await;
    let element = diagram["elements"]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["id"] == element_id.as_str()))
        .expect("element must exist");
    assert_eq!(element["x"].as_f64(), Some(260.0));
    assert_eq!(element["y"].as_f64(), Some(340.0));
    assert_eq!(element["width"].as_f64(), Some(180.0));
    assert_eq!(element["height"].as_f64(), Some(90.0));
    assert_eq!(element["name"], "Переименовано");
    assert_eq!(element["properties"]["role"], "manager");
    assert_eq!(element["properties"]["durationMin"], 15);
}

#[tokio::test]
async fn restore_content_restores_snapshot_with_same_ids_and_validates_input() {
    let state = make_state().await;
    let diagram_id = create_process(&state, "Процесс с историей действий").await;
    let start_id = add_task(&state, &diagram_id, "startEvent", "Начало", json!({})).await;
    let task_id = add_task(
        &state,
        &diagram_id,
        "userTask",
        "Задача",
        json!({ "role": "manager", "durationMin": 10 }),
    )
    .await;
    let end_id = add_task(&state, &diagram_id, "endEvent", "Конец", json!({})).await;

    let connected = ProcessHandlers::dispatch(
        &state,
        "process.connect",
        json!({
            "diagramId": diagram_id,
            "sourceId": start_id,
            "targetId": task_id,
            "conditionExpression": "${ok == true}"
        }),
    )
    .await;
    let flow_id = connected["flowId"].as_str().expect("flowId").to_string();
    ProcessHandlers::dispatch(
        &state,
        "process.connect",
        json!({ "diagramId": diagram_id, "sourceId": task_id, "targetId": end_id }),
    )
    .await;

    let snapshot = ProcessHandlers::dispatch(
        &state,
        "process.get_diagram",
        json!({ "diagramId": diagram_id }),
    )
    .await;

    // Имитируем действия пользователя: перемещение, изменение свойств и удаление элемента.
    ProcessHandlers::dispatch(
        &state,
        "process.update_element",
        json!({
            "diagramId": diagram_id,
            "elementId": task_id,
            "patch": {
                "x": 999.0,
                "y": 888.0,
                "name": "Изменено",
                "properties": { "role": "other" }
            }
        }),
    )
    .await;
    ProcessHandlers::dispatch(
        &state,
        "process.delete_element",
        json!({ "diagramId": diagram_id, "elementId": end_id }),
    )
    .await;
    let changed = ProcessHandlers::dispatch(
        &state,
        "process.get_diagram",
        json!({ "diagramId": diagram_id }),
    )
    .await;
    assert_eq!(changed["elements"].as_array().map(Vec::len), Some(2));
    assert_eq!(changed["flows"].as_array().map(Vec::len), Some(1));

    // Отмена: восстанавливаем снимок с исходными id, свойствами, геометрией и потоками.
    let restored = RegistryHandlers::restore_content(
        &state,
        &diagram_id,
        json!({ "elements": snapshot["elements"], "flows": snapshot["flows"] }),
    )
    .expect("restore snapshot");
    assert_eq!(restored["success"], true);
    assert_eq!(restored["elementCount"], 3);
    assert_eq!(restored["flowCount"], 2);

    let after = ProcessHandlers::dispatch(
        &state,
        "process.get_diagram",
        json!({ "diagramId": diagram_id }),
    )
    .await;
    let elements = after["elements"].as_array().expect("elements");
    assert_eq!(elements.len(), 3);
    let restored_task = elements
        .iter()
        .find(|item| item["id"] == task_id.as_str())
        .expect("task keeps its id");
    assert_eq!(restored_task["name"], "Задача");
    assert_eq!(restored_task["x"].as_f64(), Some(100.0));
    assert_eq!(restored_task["y"].as_f64(), Some(100.0));
    assert_eq!(restored_task["properties"]["role"], "manager");
    assert_eq!(restored_task["properties"]["durationMin"], 10);

    let flows = after["flows"].as_array().expect("flows");
    assert_eq!(flows.len(), 2);
    let restored_flow = flows
        .iter()
        .find(|item| item["id"] == flow_id.as_str())
        .expect("flow keeps its id");
    assert_eq!(restored_flow["conditionExpression"], "${ok == true}");
    assert!(flows
        .iter()
        .any(|flow| flow["sourceId"] == task_id.as_str() && flow["targetId"] == end_id.as_str()));

    // Валидация входных данных: ошибки не должны повреждать текущую диаграмму.
    let missing_elements =
        RegistryHandlers::restore_content(&state, &diagram_id, json!({ "flows": [] }))
            .expect_err("missing elements");
    assert_eq!(missing_elements.status, StatusCode::BAD_REQUEST);
    let missing_flows =
        RegistryHandlers::restore_content(&state, &diagram_id, json!({ "elements": [] }))
            .expect_err("missing flows");
    assert_eq!(missing_flows.status, StatusCode::BAD_REQUEST);
    let duplicate = RegistryHandlers::restore_content(
        &state,
        &diagram_id,
        json!({
            "elements": [
                { "id": "e1", "elementType": "task", "name": "A", "x": 1, "y": 2, "width": 100, "height": 60 },
                { "id": "e1", "elementType": "task", "name": "B", "x": 1, "y": 2, "width": 100, "height": 60 }
            ],
            "flows": []
        }),
    )
    .expect_err("duplicate id");
    assert_eq!(duplicate.status, StatusCode::BAD_REQUEST);
    let bad_flow = RegistryHandlers::restore_content(
        &state,
        &diagram_id,
        json!({
            "elements": [
                { "id": "e1", "elementType": "task", "name": "A", "x": 1, "y": 2, "width": 100, "height": 60 }
            ],
            "flows": [{ "id": "f1", "sourceId": "e1", "targetId": "missing" }]
        }),
    )
    .expect_err("bad flow reference");
    assert_eq!(bad_flow.status, StatusCode::BAD_REQUEST);
    let bad_size = RegistryHandlers::restore_content(
        &state,
        &diagram_id,
        json!({
            "elements": [
                { "id": "e1", "elementType": "task", "name": "A", "x": 1, "y": 2, "width": 0, "height": 60 }
            ],
            "flows": []
        }),
    )
    .expect_err("zero width");
    assert_eq!(bad_size.status, StatusCode::BAD_REQUEST);
    let unknown = RegistryHandlers::restore_content(
        &state,
        "missing-diagram",
        json!({ "elements": [], "flows": [] }),
    )
    .expect_err("unknown diagram");
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);

    let intact = ProcessHandlers::dispatch(
        &state,
        "process.get_diagram",
        json!({ "diagramId": diagram_id }),
    )
    .await;
    assert_eq!(intact["elements"].as_array().map(Vec::len), Some(3));
    assert_eq!(intact["flows"].as_array().map(Vec::len), Some(2));
}

async fn mcp_call(server: &McpServer, name: &str, arguments: Value) -> Value {
    server
        .handle_request(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        }))
        .await
}

fn mcp_ok(response: Value) -> Value {
    assert!(
        response.get("error").is_none(),
        "unexpected MCP error: {response}"
    );
    response
        .get("result")
        .cloned()
        .unwrap_or_else(|| panic!("MCP response has no result: {response}"))
}

async fn mcp_add_task(
    server: &McpServer,
    diagram_id: &str,
    name: &str,
    properties: Value,
) -> String {
    let added = mcp_ok(
        mcp_call(
            server,
            "process.add_element",
            json!({
                "diagramId": diagram_id,
                "elementType": "userTask",
                "name": name,
                "x": 100,
                "y": 100,
                "properties": properties
            }),
        )
        .await,
    );
    added["elementId"].as_str().expect("elementId").to_string()
}

#[tokio::test]
async fn mcp_exposes_org_and_fca_tools_with_functional_analysis() {
    let state = make_state().await;
    let server = McpServer::new(Arc::new(state));

    // 1. Реестр MCP-инструментов: 33 инструмента, включая org.*, fca.* и convention.*
    let list = server
        .handle_request(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/list",
            "params": {}
        }))
        .await;
    let tools = list["result"]["tools"].as_array().expect("tools array");
    assert_eq!(tools.len(), 33, "expected 33 MCP tools");
    let names: Vec<String> = tools
        .iter()
        .filter_map(|tool| tool["name"].as_str().map(str::to_string))
        .collect();
    for expected in [
        "org.get_structure",
        "org.create_unit",
        "org.update_unit",
        "org.delete_unit",
        "org.create_position",
        "org.update_position",
        "org.delete_position",
        "fca.set_params",
        "fca.report",
        "convention.get",
        "convention.list_presets",
    ] {
        assert!(
            names.contains(&expected.to_string()),
            "missing tool {expected}"
        );
    }

    // 2. Оргструктура через MCP
    let empty_org = mcp_ok(mcp_call(&server, "org.get_structure", json!({})).await);
    assert_eq!(empty_org["unitCount"], 0);
    assert_eq!(empty_org["positionCount"], 0);

    let root = mcp_ok(
        mcp_call(
            &server,
            "org.create_unit",
            json!({ "name": "Отдел продаж" }),
        )
        .await,
    );
    let unit_id = root["unit"]["id"].as_str().expect("unit id").to_string();
    let child = mcp_ok(
        mcp_call(
            &server,
            "org.create_unit",
            json!({ "name": "Группа оформления", "parentId": unit_id }),
        )
        .await,
    );
    let child_id = child["unit"]["id"].as_str().expect("child id").to_string();
    let renamed = mcp_ok(
        mcp_call(
            &server,
            "org.update_unit",
            json!({ "id": child_id, "name": "Группа заказов" }),
        )
        .await,
    );
    assert_eq!(renamed["unit"]["name"], "Группа заказов");
    let deleted_unit =
        mcp_ok(mcp_call(&server, "org.delete_unit", json!({ "id": child_id })).await);
    assert_eq!(deleted_unit["success"], true);

    let position = mcp_ok(
        mcp_call(
            &server,
            "org.create_position",
            json!({
                "unitId": unit_id,
                "name": "Менеджер по продажам",
                "roleCode": "manager",
                "ratePerHour": 600,
                "monthlyHours": 160,
                "headcount": 2
            }),
        )
        .await,
    );
    let position_id = position["position"]["id"]
        .as_str()
        .expect("position id")
        .to_string();
    let updated_position = mcp_ok(
        mcp_call(
            &server,
            "org.update_position",
            json!({ "id": position_id, "ratePerHour": 600, "roleCode": "sales_manager" }),
        )
        .await,
    );
    assert_eq!(updated_position["position"]["roleCode"], "sales_manager");

    // 3. Процесс с функциями ФСА: значимость, тип функции, стоимость
    let created =
        mcp_ok(mcp_call(&server, "process.create", json!({ "name": "ФСА процесс" })).await);
    let diagram_id = created["diagramId"]
        .as_str()
        .expect("diagramId")
        .to_string();
    let va_id = mcp_add_task(
        &server,
        &diagram_id,
        "Оформить заказ",
        json!({
            "role": "sales_manager",
            "assigneePositionId": position_id,
            "durationMin": 60,
            "valueType": "VA",
            "functionFormula": "Оформляет заказ",
            "functionalType": "main",
            "significance": 9
        }),
    )
    .await;
    let nva_id = mcp_add_task(
        &server,
        &diagram_id,
        "Согласовать заказ",
        json!({
            "role": "sales_manager",
            "assigneePositionId": position_id,
            "durationMin": 30,
            "valueType": "NVA",
            "functionFormula": "Согласует заказ",
            "functionalType": "auxiliary",
            "significance": 3
        }),
    )
    .await;
    assert_ne!(va_id, nva_id);

    // 4. Параметры и отчёт ФСА через MCP
    let params = mcp_ok(
        mcp_call(
            &server,
            "fca.set_params",
            json!({ "diagramId": diagram_id, "frequencyMonth": 10, "includeChildren": true }),
        )
        .await,
    );
    assert_eq!(params["params"]["frequencyMonth"], 10.0);

    let report = mcp_ok(mcp_call(&server, "fca.report", json!({ "diagramId": diagram_id })).await);
    assert_eq!(report["summary"]["laborCostPerInstance"], 900.0);
    assert_eq!(report["summary"]["laborCostMonth"], 9000.0);
    assert_eq!(report["summary"]["taskCount"], 2);

    let functional = &report["functional"];
    assert_eq!(functional["functionCount"], 2);
    assert_eq!(functional["explicitFormulaCount"], 2);
    assert_eq!(functional["missingFormulaCount"], 0);
    assert_eq!(functional["significanceAssessedCount"], 2);
    assert_eq!(functional["byType"]["main"], 1);
    assert_eq!(functional["byType"]["auxiliary"], 1);
    assert_eq!(functional["problemZoneCount"], 2);
    assert_eq!(functional["overpricedCount"], 1);
    assert_eq!(functional["underfundedCount"], 1);
    assert!(functional["recommendations"]
        .as_array()
        .is_some_and(|items| items.len() >= 2));

    let tasks = report["tasks"].as_array().expect("tasks");
    let va = tasks
        .iter()
        .find(|task| task["elementId"] == va_id.as_str())
        .expect("VA task");
    assert_eq!(va["functionFormula"], "Оформляет заказ");
    assert_eq!(va["functionalType"], "main");
    assert_eq!(va["functionalTypeSource"], "explicit");
    assert_eq!(va["significance"], 9.0);
    assert_eq!(va["costPerInstance"], 600.0);
    assert_eq!(va["costShare"], 0.6667);
    assert_eq!(va["significanceShare"], 0.75);
    assert_eq!(va["coefficient"], -0.0833);
    assert_eq!(va["coefficientPercent"], -8.33);
    assert_eq!(va["diagnosis"], "underfunded");

    let nva = tasks
        .iter()
        .find(|task| task["elementId"] == nva_id.as_str())
        .expect("NVA task");
    assert_eq!(nva["costPerInstance"], 300.0);
    assert_eq!(nva["costShare"], 0.3333);
    assert_eq!(nva["significanceShare"], 0.25);
    assert_eq!(nva["coefficient"], 0.0833);
    assert_eq!(nva["diagnosis"], "overpriced");
    assert!(nva["functionalRecommendation"]
        .as_str()
        .is_some_and(|text| text.contains("снизить затраты")));

    let zones = functional["problemZones"]
        .as_array()
        .expect("problem zones");
    assert!(zones.iter().any(|zone| zone["diagnosis"] == "underfunded"));
    assert!(zones.iter().any(|zone| zone["diagnosis"] == "overpriced"));

    // Без significance задача получает insufficient_data (агент должен задать вопрос о значимости)
    let unassessed_id = mcp_add_task(
        &server,
        &diagram_id,
        "Проверить документы",
        json!({
            "role": "sales_manager",
            "assigneePositionId": position_id,
            "durationMin": 6,
            "valueType": "BVA"
        }),
    )
    .await;
    assert!(!unassessed_id.is_empty());
    let report2 = mcp_ok(mcp_call(&server, "fca.report", json!({ "diagramId": diagram_id })).await);
    let unassessed = report2["tasks"]
        .as_array()
        .expect("tasks")
        .iter()
        .find(|task| task["elementId"] == unassessed_id.as_str())
        .expect("unassessed task");
    assert_eq!(unassessed["functionalType"], "auxiliary");
    assert_eq!(
        unassessed["functionalTypeSource"],
        "derived_from_value_type"
    );
    assert_eq!(unassessed["diagnosis"], "insufficient_data");
    assert_eq!(report2["functional"]["missingFormulaCount"], 1);
    assert_eq!(report2["functional"]["insufficientDataCount"], 1);

    // 5. Ошибки через MCP (JSON-RPC error)
    let missing_id = mcp_call(&server, "fca.report", json!({})).await;
    assert!(
        missing_id.get("error").is_some(),
        "missing diagramId must fail"
    );
    let bad_frequency = mcp_call(
        &server,
        "fca.set_params",
        json!({ "diagramId": diagram_id, "frequencyMonth": 0 }),
    )
    .await;
    assert!(
        bad_frequency.get("error").is_some(),
        "zero frequency must fail"
    );
    let busy_unit = mcp_call(&server, "org.delete_unit", json!({ "id": unit_id })).await;
    assert!(
        busy_unit.get("error").is_some(),
        "unit with position must not be deleted"
    );
    let missing_position_id = mcp_call(
        &server,
        "org.update_position",
        json!({ "ratePerHour": 100 }),
    )
    .await;
    assert!(
        missing_position_id.get("error").is_some(),
        "missing position id must fail"
    );
    let unknown_report = mcp_call(&server, "fca.report", json!({ "diagramId": "missing" })).await;
    assert!(
        unknown_report.get("error").is_some(),
        "unknown diagram must fail"
    );

    // 6. Удаление должности через MCP очищает назначение у задач
    let deleted_position =
        mcp_ok(mcp_call(&server, "org.delete_position", json!({ "id": position_id })).await);
    assert_eq!(deleted_position["clearedAssignments"], 3);
}

#[tokio::test]
async fn modeling_convention_get_presets_update_and_validation() {
    let state = make_state().await;

    // 1. Соглашение по умолчанию и 4 встроенных пресета
    let convention = ConventionHandlers::get(&state).expect("get convention");
    assert_eq!(convention["params"]["strictness"], "warning");
    assert_eq!(convention["name"], "Соглашение о моделировании");

    let presets = ConventionHandlers::list_presets(&state).expect("list presets");
    assert_eq!(presets["count"], 4);
    let codes: Vec<String> = presets["presets"]
        .as_array()
        .expect("presets")
        .iter()
        .filter_map(|preset| preset["code"].as_str().map(str::to_string))
        .collect();
    for code in ["quick_start", "balanced", "strict_bpmn", "idef0"] {
        assert!(codes.contains(&code.to_string()), "missing preset {code}");
    }

    // 2. MCP-инструменты convention.get и convention.list_presets
    let server = McpServer::new(Arc::new(make_state().await));
    let mcp_convention = mcp_ok(mcp_call(&server, "convention.get", json!({})).await);
    assert_eq!(mcp_convention["params"]["strictness"], "warning");
    let mcp_presets = mcp_ok(mcp_call(&server, "convention.list_presets", json!({})).await);
    assert_eq!(mcp_presets["count"], 4);

    // 3. Применение пресета strict_bpmn и создание диаграммы
    let applied = ConventionHandlers::apply_preset(&state, json!({ "code": "strict_bpmn" }))
        .expect("apply preset");
    assert_eq!(applied["params"]["strictness"], "error");
    assert_eq!(applied["presetCode"], "strict_bpmn");

    let diagram_id = create_process(&state, "Конвенциональный процесс").await;
    add_task(&state, &diagram_id, "task", "Задача без роли", json!({})).await;
    let validation = ProcessHandlers::dispatch(
        &state,
        "process.validate",
        json!({ "diagramId": diagram_id, "severity": "all" }),
    )
    .await;
    let violations = validation["conventions"]
        .as_array()
        .expect("conventions array");
    assert!(
        violations
            .iter()
            .any(|item| item["rule"] == "invariants.competencyLogic" && item["severity"] == "error"),
        "competency invariant must always be error: {validation}"
    );
    assert_eq!(validation["convention"]["strictness"], "error");

    // 4. Обновление соглашения: невалидный regex отклоняется, корректные параметры сохраняются
    let mut params = applied["params"].clone();
    params["naming"]["taskPattern"] = json!("^Task");
    params["strictness"] = json!("info");
    params["invariants"]["enforceCompetencyLogic"] = json!(false);
    params["invariants"]["enforceTransferredInformation"] = json!(false);
    params["fsa"]["requireFunctionFormula"] = json!(false);
    params["fsa"]["requireFunctionalType"] = json!(false);
    params["fsa"]["requireSignificance"] = json!(false);
    params["org"]["forbidUnnamedRoles"] = json!(false);
    params["org"]["laneMustReferencePosition"] = json!(false);
    params["structure"]["laneRequired"] = json!(false);
    params["structure"]["requireCallActivity"] = json!(false);
    let updated = ConventionHandlers::update(
        &state,
        json!({
            "name": "Кастомное соглашение",
            "description": "Проверка обновления",
            "params": params
        }),
    )
    .expect("update convention");
    assert_eq!(updated["name"], "Кастомное соглашение");
    assert_eq!(updated["params"]["strictness"], "info");
    assert_eq!(updated["params"]["naming"]["taskPattern"], "^Task");

    let validation2 = ProcessHandlers::dispatch(
        &state,
        "process.validate",
        json!({ "diagramId": diagram_id, "severity": "all" }),
    )
    .await;
    let violations2 = validation2["conventions"]
        .as_array()
        .expect("conventions array");
    assert!(
        violations2
            .iter()
            .any(|item| item["rule"] == "naming.task" && item["severity"] == "info"),
        "naming violation must use strictness level info: {validation2}"
    );

    let mut bad_params = updated["params"].clone();
    bad_params["naming"]["taskPattern"] = json!("[unclosed");
    let bad = ConventionHandlers::update(&state, json!({ "params": bad_params }))
        .expect_err("invalid regex must fail");
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn process_create_idef0_a0_update_and_registry() {
    let state = make_state().await;

    // 1. Создание IDEF0-процесса через process.create (реальный проект + диаграмма A0)
    let created = ProcessHandlers::dispatch(
        &state,
        "process.create",
        json!({
            "name": "Обработать заявку",
            "type": "idef0",
            "inputs": ["Заявка клиента"],
            "outputs": ["Согласованный договор"],
            "controls": ["Регламент продаж", " "],
            "mechanisms": ["CRM", "Менеджер"]
        }),
    )
    .await;
    assert_eq!(created["type"], "idef0");
    let diagram_id = created["diagramId"]
        .as_str()
        .expect("diagramId")
        .to_string();
    let process_id = created["processId"]
        .as_str()
        .expect("processId")
        .to_string();
    assert_eq!(created["idef0Json"]["type"], "A0");
    assert_eq!(created["idef0Json"]["inputs"], json!(["Заявка клиента"]));
    assert_eq!(
        created["idef0Json"]["outputs"],
        json!(["Согласованный договор"])
    );
    assert_eq!(
        created["idef0Json"]["controls"],
        json!(["Регламент продаж"])
    );
    assert_eq!(
        created["idef0Json"]["mechanisms"],
        json!(["CRM", "Менеджер"])
    );

    // 2. process.open возвращает тип и данные IDEF0
    let opened =
        ProcessHandlers::dispatch(&state, "process.open", json!({ "diagramId": diagram_id })).await;
    assert_eq!(opened["type"], "idef0");
    assert_eq!(opened["idef0Json"]["name"], "Обработать заявку");
    assert_eq!(opened["elements"], json!([]));
    assert_eq!(opened["flows"], json!([]));

    // 3. Реестр процессов видит IDEF0-диаграмму с типом idef0
    let registry = RegistryHandlers::list(&state).expect("list processes");
    assert_eq!(registry["count"], 1);
    let idef0_entry = process_by_id(&registry, &diagram_id);
    assert_eq!(idef0_entry["type"], "idef0");
    assert_eq!(idef0_entry["processId"], process_id.as_str());
    assert_eq!(idef0_entry["name"], "Обработать заявку");

    // 4. Обновление диаграммы IDEF0 (PUT /api/processes/:id/idef0)
    let updated = Idef0Handlers::update_diagram(
        &state,
        &diagram_id,
        json!({
            "name": "Обработать заявку клиента",
            "inputs": ["Заявка клиента", "История обращений"],
            "outputs": ["Договор"],
            "controls": ["Регламент"],
            "mechanisms": ["CRM"]
        }),
    )
    .expect("update idef0");
    assert_eq!(updated["success"], true);
    assert_eq!(updated["name"], "Обработать заявку клиента");
    assert_eq!(
        updated["idef0Json"]["inputs"].as_array().map(Vec::len),
        Some(2)
    );

    let reopened =
        ProcessHandlers::dispatch(&state, "process.open", json!({ "diagramId": diagram_id })).await;
    assert_eq!(reopened["name"], "Обработать заявку клиента");
    assert_eq!(
        reopened["idef0Json"]["inputs"],
        json!(["Заявка клиента", "История обращений"])
    );

    // 5. Переименование через реестр синхронизирует name в idef0_json
    RegistryHandlers::rename(&state, &diagram_id, json!({ "name": "Новое имя A0" }))
        .expect("rename idef0");
    let after_rename =
        ProcessHandlers::dispatch(&state, "process.open", json!({ "diagramId": diagram_id })).await;
    assert_eq!(after_rename["name"], "Новое имя A0");
    assert_eq!(after_rename["idef0Json"]["name"], "Новое имя A0");

    // 6. Ошибки валидации
    let bad_type = ProcessHandlers::dispatch(
        &state,
        "process.create",
        json!({ "name": "Неизвестный", "type": "epc" }),
    )
    .await;
    assert_eq!(bad_type["code"], -32602);

    let bad_xml = ProcessHandlers::dispatch(
        &state,
        "process.create",
        json!({ "name": "IDEF0 с XML", "type": "idef0", "bpmn_xml": "<x/>" }),
    )
    .await;
    assert_eq!(bad_xml["code"], -32602);

    let bad_icom = ProcessHandlers::dispatch(
        &state,
        "process.create",
        json!({ "name": "IDEF0 с числом", "type": "idef0", "inputs": [42] }),
    )
    .await;
    assert_eq!(bad_icom["code"], -32602);

    let bpmn_id = create_process(&state, "BPMN-процесс").await;
    let not_idef0 = Idef0Handlers::update_diagram(
        &state,
        &bpmn_id,
        json!({ "name": "Нельзя", "inputs": [], "outputs": [], "controls": [], "mechanisms": [] }),
    )
    .expect_err("BPMN diagram must not be updated as IDEF0");
    assert_eq!(not_idef0.status, StatusCode::BAD_REQUEST);

    let missing =
        Idef0Handlers::update_diagram(&state, "missing-diagram", json!({ "name": "Нет" }))
            .expect_err("missing diagram");
    assert_eq!(missing.status, StatusCode::NOT_FOUND);

    let bad_field =
        Idef0Handlers::update_diagram(&state, &diagram_id, json!({ "inputs": "не массив" }))
            .expect_err("inputs must be an array");
    assert_eq!(bad_field.status, StatusCode::BAD_REQUEST);

    // 7. Удаление IDEF0-диаграммы убирает и осиротевший проект
    RegistryHandlers::delete(&state, &diagram_id).expect("delete idef0");
    let after_delete = RegistryHandlers::list(&state).expect("list after delete");
    assert_eq!(after_delete["count"], 1);
    let stale_project = state
        .db
        .lock()
        .expect("db lock")
        .query_row(
            "SELECT COUNT(*) FROM projects WHERE id = ?1",
            rusqlite::params![process_id],
            |row| row.get::<_, i64>(0),
        )
        .expect("count projects");
    assert_eq!(stale_project, 0);
}
