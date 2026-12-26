//! Интеграционные тесты внутреннего UI API: реестр процессов, оргструктура и ФСА.

use axum::http::StatusCode;
use serde_json::{json, Value};

use bpm_ai_studio::db;
use bpm_ai_studio::handlers::fca::FcaHandlers;
use bpm_ai_studio::handlers::kb::KnowledgeHandlers;
use bpm_ai_studio::handlers::org::OrgHandlers;
use bpm_ai_studio::handlers::process::ProcessHandlers;
use bpm_ai_studio::handlers::registry::RegistryHandlers;
use bpm_ai_studio::handlers::AppState;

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
