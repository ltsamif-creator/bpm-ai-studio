use crate::bpmn_engine::parser::{generate_bpmn_xml, parse_bpmn_xml, ParsedDiagram};
use crate::handlers::AppState;
use chrono::Utc;
use rusqlite::params;
use rusqlite::OptionalExtension;
use serde_json::{json, Map, Value};
use tracing::{debug, info, warn};
use uuid::Uuid;

pub struct ProcessHandlers;

fn parse_idef0_json(raw: Option<String>) -> Value {
    raw.and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .unwrap_or(Value::Null)
}

fn parse_icom_list(args: &Value, key: &str) -> Result<Vec<String>, Value> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => {
            let mut result = Vec::with_capacity(items.len());
            for item in items {
                let text = item.as_str().ok_or_else(|| {
                    json!({
                        "code": -32602,
                        "message": format!("Field '{}' must contain only strings", key)
                    })
                })?;
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    result.push(trimmed.to_string());
                }
            }
            Ok(result)
        }
        Some(_) => Err(json!({
            "code": -32602,
            "message": format!("Field '{}' must be an array of strings", key)
        })),
    }
}

impl ProcessHandlers {
    /// Создать новый процесс: BPMN 2.0 (по умолчанию) или IDEF0 (контекстная диаграмма A0).
    pub async fn create(state: &AppState, args: Value) -> Result<Value, Value> {
        let process_type = args
            .get("type")
            .and_then(Value::as_str)
            .map(|value| value.trim().to_lowercase())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "bpmn".to_string());

        match process_type.as_str() {
            "bpmn" => Self::create_bpmn(state, args).await,
            "idef0" => Self::create_idef0(state, args).await,
            other => Err(json!({
                "code": -32602,
                "message": format!(
                    "Unsupported process type '{}': expected 'bpmn' or 'idef0'",
                    other
                )
            })),
        }
    }

    async fn create_bpmn(state: &AppState, args: Value) -> Result<Value, Value> {
        let bpmn_xml = args.get("bpmn_xml").and_then(|v| v.as_str());

        // Если передан готовый BPMN XML — разбираем его заранее, чтобы не создавать
        // неполную запись при ошибке парсинга.
        let parsed_input = match bpmn_xml {
            Some(xml) => Some(parse_bpmn_xml(xml).map_err(
                |e| json!({ "code": -32603, "message": format!("Invalid BPMN 2.0 XML: {}", e) }),
            )?),
            None => None,
        };

        let name = args
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .or_else(|| parsed_input.as_ref().and_then(|p| p.name.clone()))
            .unwrap_or_else(|| "Новый процесс".to_string());

        let process_id = Uuid::new_v4().to_string();
        let diagram_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        let xml = match bpmn_xml {
            Some(xml) => xml.to_string(),
            None => Self::default_bpmn_xml(&name, &process_id),
        };

        // Сохраняем проект и диаграмму в SQLite
        let conn = state.db.lock().expect("database pool poisoned");
        conn.execute(
            "INSERT INTO projects (id, name, path, skills_dir, methodology_file, lifecycle_stage, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                process_id,
                name,
                "", // path будет заполнено при первом сохранении файла
                None::<String>,
                None::<String>,
                "strategy_alignment",
                now,
                now
            ],
        )
        .map_err(|e| json!({ "code": -32603, "message": format!("Failed to insert project: {}", e) }))?;

        conn.execute(
            "INSERT INTO diagrams (id, project_id, name, type, bpmn_xml, idef0_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                diagram_id,
                process_id,
                name,
                "bpmn",
                xml,
                None::<String>,
                now,
                now
            ],
        )
        .map_err(|e| json!({ "code": -32603, "message": format!("Failed to insert diagram: {}", e) }))?;

        let (element_count, flow_count) = match &parsed_input {
            Some(parsed) => Self::insert_parsed(&conn, &diagram_id, parsed)?,
            None => (0, 0),
        };

        info!(
            "process.create: processId={} diagramId={} name='{}' elements={} flows={}",
            process_id, diagram_id, name, element_count, flow_count
        );

        Ok(json!({
            "processId": process_id,
            "diagramId": diagram_id,
            "name": name,
            "type": "bpmn",
            "xml": xml,
            "elementCount": element_count,
            "flowCount": flow_count,
            "message": format!("Процесс '{}' создан", name)
        }))
    }

    async fn create_idef0(state: &AppState, args: Value) -> Result<Value, Value> {
        if args
            .get("bpmn_xml")
            .and_then(Value::as_str)
            .is_some_and(|xml| !xml.trim().is_empty())
        {
            return Err(json!({
                "code": -32602,
                "message": "'bpmn_xml' cannot be used with process type 'idef0'"
            }));
        }

        let name = args
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| "Новый процесс".to_string());

        let inputs = parse_icom_list(&args, "inputs")?;
        let outputs = parse_icom_list(&args, "outputs")?;
        let controls = parse_icom_list(&args, "controls")?;
        let mechanisms = parse_icom_list(&args, "mechanisms")?;

        let process_id = Uuid::new_v4().to_string();
        let diagram_id = Uuid::new_v4().to_string();
        let function_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        let idef0_doc = json!({
            "functionId": function_id,
            "name": name,
            "type": "A0",
            "inputs": inputs,
            "outputs": outputs,
            "controls": controls,
            "mechanisms": mechanisms
        });
        let idef0_json = serde_json::to_string(&idef0_doc).map_err(
            |error| json!({ "code": -32603, "message": format!("Serialization error: {}", error) }),
        )?;

        let mut conn = state
            .db
            .lock()
            .map_err(|_| json!({ "code": -32603, "message": "Database lock poisoned" }))?;
        let tx = conn.transaction().map_err(
            |error| json!({ "code": -32603, "message": format!("Transaction error: {}", error) }),
        )?;

        tx.execute(
            "INSERT INTO projects (id, name, path, skills_dir, methodology_file, lifecycle_stage, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                process_id,
                name,
                "",
                None::<String>,
                None::<String>,
                "strategy_alignment",
                now,
                now
            ],
        )
        .map_err(|error| json!({ "code": -32603, "message": format!("Failed to insert project: {}", error) }))?;

        tx.execute(
            "INSERT INTO diagrams (id, project_id, name, type, bpmn_xml, idef0_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                diagram_id,
                process_id,
                name,
                "idef0",
                None::<String>,
                idef0_json,
                now,
                now
            ],
        )
        .map_err(|error| json!({ "code": -32603, "message": format!("Failed to insert diagram: {}", error) }))?;

        tx.commit().map_err(
            |error| json!({ "code": -32603, "message": format!("Commit error: {}", error) }),
        )?;

        info!(
            "process.create (idef0): processId={} diagramId={} name='{}'",
            process_id, diagram_id, name
        );

        Ok(json!({
            "processId": process_id,
            "diagramId": diagram_id,
            "name": name,
            "type": "idef0",
            "idef0Json": idef0_doc,
            "elementCount": 0,
            "flowCount": 0,
            "message": format!("IDEF0-диаграмма '{}' создана", name)
        }))
    }

    /// Открыть существующий проект/диаграмму по diagramId
    pub async fn open(state: &AppState, args: Value) -> Result<Value, Value> {
        let diagram_id = args
            .get("diagramId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'diagramId'" }))?;

        let file_path = args.get("filePath").and_then(|v| v.as_str());

        let conn = state.db.lock().expect("database pool poisoned");

        // Если передан filePath, ищем по пути (проект.path или диаграмма)
        if let Some(fp) = file_path {
            let row = conn.query_row(
                "SELECT d.id, d.project_id, d.name, d.type, d.bpmn_xml, d.idef0_json, d.created_at, d.updated_at
                 FROM diagrams d
                 JOIN projects p ON d.project_id = p.id
                 WHERE p.path = ?1 OR d.id = ?1
                 LIMIT 1",
                params![fp],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, Option<String>>(4)?,
                        row.get::<_, Option<String>>(5)?,
                        row.get::<_, String>(6)?,
                        row.get::<_, String>(7)?,
                    ))
                },
            );

            match row {
                Ok((did, pid, name, dtype, bpmn_xml, idef0_json, created_at, updated_at)) => {
                    let elements = Self::load_elements(&conn, &did)?;
                    let flows = Self::load_flows(&conn, &did)?;

                    info!("process.open: diagramId={} filePath={}", did, fp);

                    return Ok(json!({
                        "diagramId": did,
                        "processId": pid,
                        "name": name,
                        "type": dtype,
                        "bpmnXml": bpmn_xml,
                        "idef0Json": parse_idef0_json(idef0_json),
                        "elements": elements,
                        "flows": flows,
                        "createdAt": created_at,
                        "updatedAt": updated_at,
                        "message": "Диаграмма открыта"
                    }));
                }
                Err(_) => {
                    return Err(
                        json!({ "code": -32603, "message": format!("Диаграмма не найдена по пути: {}", fp) }),
                    );
                }
            }
        }

        // Иначе ищем по diagramId
        let row = conn.query_row(
            "SELECT d.id, d.project_id, d.name, d.type, d.bpmn_xml, d.idef0_json, d.created_at, d.updated_at
             FROM diagrams d
             WHERE d.id = ?1",
            params![diagram_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                ))
            },
        );

        match row {
            Ok((did, pid, name, dtype, bpmn_xml, idef0_json, created_at, updated_at)) => {
                let elements = Self::load_elements(&conn, &did)?;
                let flows = Self::load_flows(&conn, &did)?;

                info!("process.open: diagramId={}", did);

                Ok(json!({
                    "diagramId": did,
                    "processId": pid,
                    "name": name,
                    "type": dtype,
                    "bpmnXml": bpmn_xml,
                    "idef0Json": parse_idef0_json(idef0_json),
                    "elements": elements,
                    "flows": flows,
                    "createdAt": created_at,
                    "updatedAt": updated_at,
                    "message": "Диаграмма открыта"
                }))
            }
            Err(_) => Err(
                json!({ "code": -32603, "message": format!("Диаграмма с id {} не найдена", diagram_id) }),
            ),
        }
    }

    /// Сохранить диаграмму в файл (локально)
    pub async fn save(state: &AppState, args: Value) -> Result<Value, Value> {
        let diagram_id = args
            .get("diagramId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'diagramId'" }))?;

        let file_path = args.get("filePath").and_then(|v| v.as_str());

        let conn = state.db.lock().expect("database pool poisoned");

        // Обновляем путь к файлу в проекте, если передан filePath
        if let Some(fp) = file_path {
            conn.execute(
                "UPDATE projects SET path = ?1, updated_at = ?2 WHERE id = (SELECT project_id FROM diagrams WHERE id = ?3)",
                params![fp, Utc::now().to_rfc3339(), diagram_id],
            )
            .map_err(|e| json!({ "code": -32603, "message": format!("Failed to update project path: {}", e) }))?;
        }

        info!(
            "process.save: diagramId={} filePath={:?}",
            diagram_id, file_path
        );

        Ok(json!({
            "success": true,
            "diagramId": diagram_id,
            "filePath": file_path.unwrap_or(""),
            "message": "Диаграмма сохранена"
        }))
    }

    /// Экспорт в BPMN 2.0 XML
    pub async fn export_xml(state: &AppState, args: Value) -> Result<Value, Value> {
        let diagram_id = args
            .get("diagramId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'diagramId'" }))?;

        let conn = state.db.lock().expect("database pool poisoned");

        let meta: Option<(String, String, Option<String>)> = conn
            .query_row(
                "SELECT d.name, d.project_id, d.bpmn_xml FROM diagrams d WHERE d.id = ?1",
                params![diagram_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(|e| json!({ "code": -32603, "message": format!("Database error: {}", e) }))?;

        let (diagram_name, project_id, stored_xml) = match meta {
            Some(meta) => meta,
            None => ("Процесс".to_string(), diagram_id.to_string(), None),
        };

        let elements = if stored_xml.is_some()
            || conn
                .query_row(
                    "SELECT COUNT(*) FROM elements WHERE diagram_id = ?1",
                    params![diagram_id],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap_or(0)
                > 0
        {
            Self::load_elements(&conn, diagram_id)?
        } else {
            Vec::new()
        };

        let xml = if elements.is_empty() {
            match stored_xml {
                Some(x) if !x.trim().is_empty() => x,
                _ => Self::default_bpmn_xml(&diagram_name, &project_id),
            }
        } else {
            let flows = Self::load_flows(&conn, diagram_id)?;
            let generated = generate_bpmn_xml(&project_id, &diagram_name, &elements, &flows);
            // Синхронизируем сохранённый XML с актуальным состоянием диаграммы
            if let Err(e) = conn.execute(
                "UPDATE diagrams SET bpmn_xml = ?1, updated_at = ?2 WHERE id = ?3",
                params![generated, Utc::now().to_rfc3339(), diagram_id],
            ) {
                warn!("process.export_xml: failed to update stored XML: {}", e);
            }
            generated
        };

        debug!("process.export_xml: diagramId={}", diagram_id);

        Ok(json!({
            "diagramId": diagram_id,
            "xml": xml
        }))
    }

    /// Импорт BPMN 2.0 XML
    pub async fn import_xml(state: &AppState, args: Value) -> Result<Value, Value> {
        let xml = args
            .get("xml")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'xml'" }))?;

        let valid = xml.contains("bpmn:definitions") || xml.contains("definitions");

        if !valid {
            warn!("process.import_xml: invalid BPMN XML");
            return Err(json!({ "code": -32603, "message": "Invalid BPMN 2.0 XML" }));
        }

        // Разбираем XML до записи в БД, чтобы не оставлять пустых диаграмм при ошибке
        let parsed = parse_bpmn_xml(xml).map_err(|e| {
            warn!("process.import_xml: XML parse error: {}", e);
            json!({ "code": -32603, "message": format!("Invalid BPMN 2.0 XML: {}", e) })
        })?;

        let process_name = parsed
            .name
            .clone()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| "Импортированный процесс".to_string());

        let diagram_id = Uuid::new_v4().to_string();
        let process_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        let conn = state.db.lock().expect("database pool poisoned");

        conn.execute(
            "INSERT INTO projects (id, name, path, skills_dir, methodology_file, lifecycle_stage, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                process_id,
                process_name,
                "",
                None::<String>,
                None::<String>,
                "strategy_alignment",
                now,
                now
            ],
        )
        .map_err(|e| json!({ "code": -32603, "message": format!("Failed to insert project: {}", e) }))?;

        conn.execute(
            "INSERT INTO diagrams (id, project_id, name, type, bpmn_xml, idef0_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                diagram_id,
                process_id,
                process_name,
                "bpmn",
                xml,
                None::<String>,
                now,
                now
            ],
        )
        .map_err(|e| json!({ "code": -32603, "message": format!("Failed to insert diagram: {}", e) }))?;

        let (element_count, flow_count) = Self::insert_parsed(&conn, &diagram_id, &parsed)?;

        info!(
            "process.import_xml: diagramId={} xml_len={} elements={} flows={}",
            diagram_id,
            xml.len(),
            element_count,
            flow_count
        );

        Ok(json!({
            "diagramId": diagram_id,
            "processId": process_id,
            "name": process_name,
            "elementCount": element_count,
            "flowCount": flow_count,
            "message": format!("Импортировано элементов: {}, потоков: {}", element_count, flow_count)
        }))
    }

    /// Добавить элемент на холст (в БД)
    pub async fn add_element(state: &AppState, args: Value) -> Result<Value, Value> {
        let diagram_id = args
            .get("diagramId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'diagramId'" }))?;

        let element_type = args
            .get("elementType")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'elementType'" }))?;

        let x = args
            .get("x")
            .and_then(|v| v.as_f64())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing or invalid 'x'" }))?;

        let y = args
            .get("y")
            .and_then(|v| v.as_f64())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing or invalid 'y'" }))?;

        let name = args
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let width = args.get("width").and_then(|v| v.as_f64()).unwrap_or(100.0);
        let height = args.get("height").and_then(|v| v.as_f64()).unwrap_or(60.0);
        let parent_id = args.get("parentId").and_then(|v| v.as_str());
        let properties = args.get("properties").cloned().unwrap_or(json!({}));

        let element_id = Uuid::new_v4().to_string();
        let _now = Utc::now().to_rfc3339();

        let conn = state.db.lock().expect("database pool poisoned");

        conn.execute(
            "INSERT INTO elements (id, diagram_id, element_type, name, x, y, width, height, parent_id, properties)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                element_id,
                diagram_id,
                element_type,
                name,
                x,
                y,
                width,
                height,
                parent_id,
                properties.to_string()
            ],
        )
        .map_err(|e| json!({ "code": -32603, "message": format!("Failed to insert element: {}", e) }))?;

        info!(
            "process.add_element: elementId={} type={} diagramId={}",
            element_id, element_type, diagram_id
        );

        Ok(json!({
            "elementId": element_id,
            "message": "Элемент добавлен"
        }))
    }

    /// Соединить два элемента потоком
    pub async fn connect(state: &AppState, args: Value) -> Result<Value, Value> {
        let diagram_id = args
            .get("diagramId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'diagramId'" }))?;

        let source_id = args
            .get("sourceId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'sourceId'" }))?;

        let target_id = args
            .get("targetId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'targetId'" }))?;

        let flow_type = args
            .get("flowType")
            .and_then(|v| v.as_str())
            .unwrap_or("sequenceFlow");

        let condition_expression = args.get("conditionExpression").and_then(|v| v.as_str());
        let waypoints = args.get("waypoints").cloned().unwrap_or(json!([]));

        let flow_id = Uuid::new_v4().to_string();
        let _now = Utc::now().to_rfc3339();

        let conn = state.db.lock().expect("database pool poisoned");

        conn.execute(
            "INSERT INTO flows (id, diagram_id, source_id, target_id, flow_type, condition_expression, waypoints)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                flow_id,
                diagram_id,
                source_id,
                target_id,
                flow_type,
                condition_expression,
                waypoints.to_string()
            ],
        )
        .map_err(|e| json!({ "code": -32603, "message": format!("Failed to insert flow: {}", e) }))?;

        info!(
            "process.connect: flowId={} source={} target={}",
            flow_id, source_id, target_id
        );

        Ok(json!({
            "flowId": flow_id,
            "message": "Поток создан"
        }))
    }

    /// Частичное обновление свойств элемента
    pub async fn update_element(state: &AppState, args: Value) -> Result<Value, Value> {
        let diagram_id = args
            .get("diagramId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'diagramId'" }))?;

        let element_id = args
            .get("elementId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'elementId'" }))?;

        let patch = args
            .get("patch")
            .and_then(|v| v.as_object())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing or invalid 'patch'" }))?;

        let conn = state.db.lock().expect("database pool poisoned");

        // Проверяем, что элемент существует
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM elements WHERE id = ?1 AND diagram_id = ?2",
                params![element_id, diagram_id],
                |row| row.get(0),
            )
            .map_err(|e| json!({ "code": -32603, "message": format!("Database error: {}", e) }))?;
        let exists = count > 0;

        if !exists {
            return Err(
                json!({ "code": -32603, "message": format!("Элемент {} не найден в диаграмме {}", element_id, diagram_id) }),
            );
        }

        // Собираем динамический UPDATE на основе полей в patch
        let mut sets: Vec<String> = Vec::new();
        let mut params: Vec<String> = Vec::new();

        if let Some(v) = patch.get("name").and_then(|v| v.as_str()) {
            sets.push("name = ?".to_string());
            params.push(v.to_string());
        }
        if let Some(v) = patch.get("x").and_then(|v| v.as_f64()) {
            sets.push("x = ?".to_string());
            params.push(v.to_string());
        }
        if let Some(v) = patch.get("y").and_then(|v| v.as_f64()) {
            sets.push("y = ?".to_string());
            params.push(v.to_string());
        }
        if let Some(v) = patch.get("width").and_then(|v| v.as_f64()) {
            sets.push("width = ?".to_string());
            params.push(v.to_string());
        }
        if let Some(v) = patch.get("height").and_then(|v| v.as_f64()) {
            sets.push("height = ?".to_string());
            params.push(v.to_string());
        }
        if let Some(v) = patch.get("properties") {
            sets.push("properties = ?".to_string());
            params.push(v.to_string());
        }

        sets.push("updated_at = ?".to_string());
        params.push(Utc::now().to_rfc3339());

        if sets.is_empty() {
            return Ok(json!({ "success": true, "message": "Нет полей для обновления" }));
        }

        let sql = format!(
            "UPDATE elements SET {} WHERE id = ? AND diagram_id = ?",
            sets.join(", ")
        );
        params.push(element_id.to_string());
        params.push(diagram_id.to_string());

        // rusqlite не поддерживает динамическое количество параметров легко,
        // поэтому делаем простой вариант через execute_batch или préparé с фиксированными полями.
        // Для надёжности обновим каждое поле отдельно.
        let _ = sql; // не используется напрямую

        if let Some(name) = patch.get("name").and_then(|v| v.as_str()) {
            conn.execute(
                "UPDATE elements SET name = ?1, updated_at = ?2 WHERE id = ?3 AND diagram_id = ?4",
                params![name, Utc::now().to_rfc3339(), element_id, diagram_id],
            )
            .map_err(
                |e| json!({ "code": -32603, "message": format!("Failed to update name: {}", e) }),
            )?;
        }
        if let Some(x) = patch.get("x").and_then(|v| v.as_f64()) {
            conn.execute(
                "UPDATE elements SET x = ?1, updated_at = ?2 WHERE id = ?3 AND diagram_id = ?4",
                params![x, Utc::now().to_rfc3339(), element_id, diagram_id],
            )
            .map_err(
                |e| json!({ "code": -32603, "message": format!("Failed to update x: {}", e) }),
            )?;
        }
        if let Some(y) = patch.get("y").and_then(|v| v.as_f64()) {
            conn.execute(
                "UPDATE elements SET y = ?1, updated_at = ?2 WHERE id = ?3 AND diagram_id = ?4",
                params![y, Utc::now().to_rfc3339(), element_id, diagram_id],
            )
            .map_err(
                |e| json!({ "code": -32603, "message": format!("Failed to update y: {}", e) }),
            )?;
        }
        if let Some(width) = patch.get("width").and_then(|v| v.as_f64()) {
            conn.execute(
                "UPDATE elements SET width = ?1, updated_at = ?2 WHERE id = ?3 AND diagram_id = ?4",
                params![width, Utc::now().to_rfc3339(), element_id, diagram_id],
            )
            .map_err(
                |e| json!({ "code": -32603, "message": format!("Failed to update width: {}", e) }),
            )?;
        }
        if let Some(height) = patch.get("height").and_then(|v| v.as_f64()) {
            conn.execute(
                "UPDATE elements SET height = ?1, updated_at = ?2 WHERE id = ?3 AND diagram_id = ?4",
                params![height, Utc::now().to_rfc3339(), element_id, diagram_id],
            ).map_err(|e| json!({ "code": -32603, "message": format!("Failed to update height: {}", e) }))?;
        }
        if let Some(properties) = patch.get("properties") {
            conn.execute(
                "UPDATE elements SET properties = ?1, updated_at = ?2 WHERE id = ?3 AND diagram_id = ?4",
                params![properties.to_string(), Utc::now().to_rfc3339(), element_id, diagram_id],
            ).map_err(|e| json!({ "code": -32603, "message": format!("Failed to update properties: {}", e) }))?;
        }

        info!(
            "process.update_element: elementId={} diagramId={}",
            element_id, diagram_id
        );

        Ok(json!({
            "success": true,
            "message": "Элемент обновлён"
        }))
    }

    /// Удалить элемент и все связанные с ним потоки
    pub async fn delete_element(state: &AppState, args: Value) -> Result<Value, Value> {
        let diagram_id = args
            .get("diagramId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'diagramId'" }))?;

        let element_id = args
            .get("elementId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'elementId'" }))?;

        let conn = state.db.lock().expect("database pool poisoned");

        // Удаляем все потоки, где элемент является source или target
        conn.execute(
            "DELETE FROM flows WHERE (source_id = ?1 OR target_id = ?1) AND diagram_id = ?2",
            params![element_id, diagram_id],
        )
        .map_err(
            |e| json!({ "code": -32603, "message": format!("Failed to delete flows: {}", e) }),
        )?;

        // Удаляем сам элемент
        let deleted = conn.execute(
            "DELETE FROM elements WHERE id = ?1 AND diagram_id = ?2",
            params![element_id, diagram_id],
        )
        .map_err(|e| json!({ "code": -32603, "message": format!("Failed to delete element: {}", e) }))?;

        if deleted == 0 {
            return Err(
                json!({ "code": -32603, "message": format!("Элемент {} не найден", element_id) }),
            );
        }

        info!(
            "process.delete_element: elementId={} diagramId={}",
            element_id, diagram_id
        );

        Ok(json!({
            "success": true,
            "message": "Элемент и связанные потоки удалены"
        }))
    }

    /// Клонировать элемент
    pub async fn clone_element(state: &AppState, args: Value) -> Result<Value, Value> {
        let diagram_id = args
            .get("diagramId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'diagramId'" }))?;

        let source_id = args
            .get("sourceId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'sourceId'" }))?;

        let name = args.get("name").and_then(|v| v.as_str());
        let x = args.get("x").and_then(|v| v.as_f64());
        let y = args.get("y").and_then(|v| v.as_f64());
        let _deep = args.get("deep").and_then(|v| v.as_bool()).unwrap_or(false);

        let conn = state.db.lock().expect("database pool poisoned");

        // Загружаем исходный элемент
        let row = conn.query_row(
            "SELECT element_type, name, x, y, width, height, parent_id, properties
             FROM elements WHERE id = ?1 AND diagram_id = ?2",
            params![source_id, diagram_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, f64>(2)?,
                    row.get::<_, f64>(3)?,
                    row.get::<_, f64>(4)?,
                    row.get::<_, f64>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, String>(7)?,
                ))
            },
        );

        let (element_type, orig_name, orig_x, orig_y, width, height, parent_id, properties) =
            match row {
                Ok(r) => r,
                Err(_) => {
                    return Err(
                        json!({ "code": -32603, "message": format!("Исходный элемент {} не найден", source_id) }),
                    )
                }
            };

        let new_id = Uuid::new_v4().to_string();
        let new_name = name.unwrap_or(&format!("Копия {}", orig_name)).to_string();
        let new_x = x.unwrap_or(orig_x + 20.0);
        let new_y = y.unwrap_or(orig_y + 20.0);

        conn.execute(
            "INSERT INTO elements (id, diagram_id, element_type, name, x, y, width, height, parent_id, properties)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                new_id,
                diagram_id,
                element_type,
                new_name,
                new_x,
                new_y,
                width,
                height,
                parent_id,
                properties
            ],
        )
        .map_err(|e| json!({ "code": -32603, "message": format!("Failed to clone element: {}", e) }))?;

        info!(
            "process.clone_element: sourceId={} newId={} diagramId={}",
            source_id, new_id, diagram_id
        );

        Ok(json!({
            "elementId": new_id,
            "message": "Элемент клонирован"
        }))
    }

    /// Получить полную модель диаграммы
    pub async fn get_diagram(state: &AppState, args: Value) -> Result<Value, Value> {
        let diagram_id = args
            .get("diagramId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'diagramId'" }))?;

        let conn = state.db.lock().expect("database pool poisoned");

        let elements = Self::load_elements(&conn, diagram_id)?;
        let flows = Self::load_flows(&conn, diagram_id)?;

        // Пул и дорожки выгружаются как отдельные группы (по element_type)
        let pools: Vec<Value> = elements
            .iter()
            .filter(|e| e.get("elementType").and_then(|v| v.as_str()) == Some("pool"))
            .cloned()
            .collect();

        let lanes: Vec<Value> = elements
            .iter()
            .filter(|e| e.get("elementType").and_then(|v| v.as_str()) == Some("lane"))
            .cloned()
            .collect();

        info!("process.get_diagram: diagramId={}", diagram_id);

        Ok(json!({
            "diagramId": diagram_id,
            "elements": elements,
            "flows": flows,
            "pools": pools,
            "lanes": lanes
        }))
    }

    /// Статическая валидация BPMN-диаграммы
    pub async fn validate(state: &AppState, args: Value) -> Result<Value, Value> {
        let diagram_id = args
            .get("diagramId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'diagramId'" }))?;

        let severity = args
            .get("severity")
            .and_then(|v| v.as_str())
            .unwrap_or("all");

        let conn = state.db.lock().expect("database pool poisoned");

        let elements = Self::load_elements(&conn, diagram_id)?;
        let flows = Self::load_flows(&conn, diagram_id)?;

        let mut errors: Vec<Value> = Vec::new();
        let mut warnings: Vec<Value> = Vec::new();

        // Индекс элементов по ID
        use std::collections::HashMap;
        let mut elem_map: HashMap<String, &Value> = HashMap::new();
        for e in &elements {
            if let Some(id) = e.get("id").and_then(|v| v.as_str()) {
                elem_map.insert(id.to_string(), e);
            }
        }

        // Подсчёт входящих и исходящих потоков
        let mut incoming: HashMap<String, usize> = HashMap::new();
        let mut outgoing: HashMap<String, usize> = HashMap::new();
        for f in &flows {
            let src = f.get("sourceId").and_then(|v| v.as_str()).unwrap_or("");
            let tgt = f.get("targetId").and_then(|v| v.as_str()).unwrap_or("");
            *outgoing.entry(src.to_string()).or_insert(0) += 1;
            *incoming.entry(tgt.to_string()).or_insert(0) += 1;
        }

        // Правило 1: есть хотя бы один startEvent
        let has_start = elements
            .iter()
            .any(|e| e.get("elementType").and_then(|v| v.as_str()) == Some("startEvent"));
        if !has_start {
            errors.push(json!({
                "elementId": null,
                "elementType": "process",
                "message": "Процесс не содержит ни одного startEvent (начального события)",
                "severity": "error"
            }));
        }

        // Правило 2: есть хотя бы один endEvent
        let has_end = elements
            .iter()
            .any(|e| e.get("elementType").and_then(|v| v.as_str()) == Some("endEvent"));
        if !has_end {
            errors.push(json!({
                "elementId": null,
                "elementType": "process",
                "message": "Процесс не содержит ни одного endEvent (конечного события)",
                "severity": "error"
            }));
        }

        // Правило 3: каждый gateway имеет хотя бы один входящий и один исходящий поток
        for e in &elements {
            let etype = e.get("elementType").and_then(|v| v.as_str()).unwrap_or("");
            if etype.contains("gateway") || etype == "gateway" {
                let id = e.get("id").and_then(|v| v.as_str()).unwrap_or("");
                let inc = *incoming.get(id).unwrap_or(&0);
                let out = *outgoing.get(id).unwrap_or(&0);
                if inc == 0 || out == 0 {
                    errors.push(json!({
                        "elementId": id,
                        "elementType": etype,
                        "message": format!("Шлюз {} не имеет входящего или исходящего потока", id),
                        "severity": "error"
                    }));
                }
            }
        }

        // Правило 4: нет изолированных элементов (кроме пулов и дорожек)
        for e in &elements {
            let etype = e.get("elementType").and_then(|v| v.as_str()).unwrap_or("");
            if etype == "pool" || etype == "lane" {
                continue;
            }
            let id = e.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let inc = *incoming.get(id).unwrap_or(&0);
            let out = *outgoing.get(id).unwrap_or(&0);
            if inc == 0 && out == 0 {
                errors.push(json!({
                    "elementId": id,
                    "elementType": etype,
                    "message": format!("Элемент {} ({}) изолирован (нет входящих и исходящих потоков)", id, e.get("name").and_then(|v| v.as_str()).unwrap_or("")),
                    "severity": "error"
                }));
            }
        }

        // Правило 5: предупреждение о циклах без выхода (упрощённо — элемент с только входящим потоком и без исходящего, который не endEvent)
        if severity == "warning" || severity == "all" {
            for e in &elements {
                let etype = e.get("elementType").and_then(|v| v.as_str()).unwrap_or("");
                if etype == "endEvent" {
                    continue;
                }
                let id = e.get("id").and_then(|v| v.as_str()).unwrap_or("");
                let inc = *incoming.get(id).unwrap_or(&0);
                let out = *outgoing.get(id).unwrap_or(&0);
                if inc > 0 && out == 0 {
                    warnings.push(json!({
                        "elementId": id,
                        "elementType": etype,
                        "message": format!("Элемент {} ({}) имеет только входящие потоки, возможно отсутствует выход", id, e.get("name").and_then(|v| v.as_str()).unwrap_or("")),
                        "severity": "warning"
                    }));
                }
            }
        }

        // Правило 6: проверка по соглашению о моделировании проекта
        let (convention_name, convention_strictness, convention_violations) =
            crate::handlers::convention::check_diagram(&conn, &elements, &flows);
        for violation in &convention_violations {
            let level = violation
                .get("severity")
                .and_then(|v| v.as_str())
                .unwrap_or("warning");
            match level {
                "error" => errors.push(violation.clone()),
                "warning" if severity == "warning" || severity == "all" => {
                    warnings.push(violation.clone())
                }
                _ => {}
            }
        }

        let valid = errors.is_empty();

        info!(
            "process.validate: diagramId={} valid={} errors={} warnings={} conventions={}",
            diagram_id,
            valid,
            errors.len(),
            warnings.len(),
            convention_violations.len()
        );

        Ok(json!({
            "valid": valid,
            "errors": errors,
            "warnings": warnings,
            "conventions": convention_violations,
            "convention": {
                "name": convention_name,
                "strictness": convention_strictness
            }
        }))
    }

    /// Статический анализ процесса по методологии BPM CBOK (глава 5)
    pub async fn analyze(state: &AppState, args: Value) -> Result<Value, Value> {
        let diagram_id = args
            .get("diagramId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'diagramId'" }))?;

        let _depth = args
            .get("depth")
            .and_then(|v| v.as_str())
            .unwrap_or("basic");

        let conn = state.db.lock().expect("database pool poisoned");

        let elements = Self::load_elements(&conn, diagram_id)?;
        let flows = Self::load_flows(&conn, diagram_id)?;

        let mut bottlenecks: Vec<Value> = Vec::new();
        let mut questions: Vec<Value> = Vec::new();
        let mut suggestions: Vec<Value> = Vec::new();

        use std::collections::HashMap;
        let mut incoming: HashMap<String, usize> = HashMap::new();
        let mut outgoing: HashMap<String, usize> = HashMap::new();
        for f in &flows {
            let src = f.get("sourceId").and_then(|v| v.as_str()).unwrap_or("");
            let tgt = f.get("targetId").and_then(|v| v.as_str()).unwrap_or("");
            *outgoing.entry(src.to_string()).or_insert(0) += 1;
            *incoming.entry(tgt.to_string()).or_insert(0) += 1;
        }

        // Имена элементов и роли задач для анализа потерь времени
        let mut names: HashMap<&str, &str> = HashMap::new();
        let mut task_roles: HashMap<&str, &str> = HashMap::new();
        for e in &elements {
            let id = e.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let name = e.get("name").and_then(|v| v.as_str()).unwrap_or("");
            if !id.is_empty() {
                names.insert(id, name);
            }
            let etype = e.get("elementType").and_then(|v| v.as_str()).unwrap_or("");
            if matches!(etype, "task" | "userTask" | "serviceTask" | "scriptTask") {
                let role = e
                    .get("properties")
                    .and_then(|v| v.as_object())
                    .and_then(|props| props.get("role"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|r| !r.is_empty());
                if let Some(role) = role {
                    task_roles.insert(id, role);
                }
            }
        }
        let describe = |id: &str, name: &str| {
            if name.is_empty() {
                id.to_string()
            } else {
                format!("'{}' ({})", name, id)
            }
        };

        // Петли доработки (rework loops): возврат к ранее пройденной задаче — потеря времени
        let loops = find_rework_loops(&flows);
        for (from, to) in &loops {
            let from_name = names.get(from.as_str()).copied().unwrap_or("");
            let to_name = names.get(to.as_str()).copied().unwrap_or("");
            bottlenecks.push(json!({
                "location": format!("flow:{}->{}", from, to),
                "elementId": from.as_str(),
                "description": format!(
                    "Петля доработки: {} → {}. Возврат к ранее выполненной задаче создаёт потери времени на повторную работу и ожидание",
                    describe(from, from_name),
                    describe(to, to_name)
                ),
                "severity": "medium",
                "rootCause": "Петля возврата на доработку (rework loop) — источник потерь времени (BPM CBOK, глава 5)"
            }));
        }

        // Передачи работы между ролями (handoffs): потенциальные задержки и потери информации
        let mut handoff_count = 0usize;
        for f in &flows {
            let src = f.get("sourceId").and_then(|v| v.as_str()).unwrap_or("");
            let tgt = f.get("targetId").and_then(|v| v.as_str()).unwrap_or("");
            let (Some(src_role), Some(tgt_role)) = (task_roles.get(src), task_roles.get(tgt))
            else {
                continue;
            };
            if src_role == tgt_role {
                continue;
            }
            handoff_count += 1;
            let src_name = names.get(src).copied().unwrap_or("");
            let tgt_name = names.get(tgt).copied().unwrap_or("");
            bottlenecks.push(json!({
                "location": format!("handoff:{}->{}", src, tgt),
                "elementId": src,
                "description": format!(
                    "Передача работы между ролями «{}» и «{}»: {} → {} — потенциальные задержки и потери информации",
                    src_role, tgt_role, describe(src, src_name), describe(tgt, tgt_name)
                ),
                "severity": "low",
                "rootCause": "Передача ответственности между ролями (принцип минимума передач, BPM CBOK, глава 6)"
            }));
        }

        // Узкие места: элементы с высокой степенью связности (>= 3 входящих) или задачи без роли
        for e in &elements {
            let etype = e.get("elementType").and_then(|v| v.as_str()).unwrap_or("");
            if etype == "pool" || etype == "lane" {
                continue;
            }
            let id = e.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let name = e.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let inc = *incoming.get(id).unwrap_or(&0);
            let out = *outgoing.get(id).unwrap_or(&0);
            let total = inc + out;

            if total >= 3 {
                bottlenecks.push(json!({
                    "location": format!("{}:{}", etype, id),
                    "elementId": id,
                    "description": format!("Элемент '{}' ({}) имеет высокую степень связности ({} потоков), возможное узкое место", name, etype, total),
                    "severity": if total >= 5 { "high" } else { "medium" },
                    "rootCause": "Избыточная концентрация потоков на одном элементе (нарушение принципа минимума передач)"
                }));
            }

            // Задача без assigned role (в properties нет role)
            if etype == "task"
                || etype == "userTask"
                || etype == "serviceTask"
                || etype == "scriptTask"
            {
                let empty_map = Map::new();
                let props = e
                    .get("properties")
                    .and_then(|v| v.as_object())
                    .unwrap_or(&empty_map);
                if props.get("role").is_none() {
                    questions.push(json!({
                        "id": Uuid::new_v4().to_string(),
                        "question": format!("Кто отвечает за выполнение задачи '{}'?", name),
                        "context": "Задача не имеет назначенной роли или исполнителя",
                        "elementId": Some(id.to_string()),
                        "suggestedAnswer": None::<String>
                    }));
                    suggestions.push(json!({
                        "type": "addRole",
                        "description": format!("Назначьте владельца процесса (process owner) для задачи '{}'", name),
                        "principle": "Принцип ясной ответственности (CBOK, глава 6)"
                    }));
                }
            }
        }

        // Шлюз с conditionExpression, но переменная не объявлена
        for e in &elements {
            let etype = e.get("elementType").and_then(|v| v.as_str()).unwrap_or("");
            if etype.contains("gateway") || etype == "gateway" {
                let id = e.get("id").and_then(|v| v.as_str()).unwrap_or("");
                // Ищем исходящие потоки с условиями
                for f in &flows {
                    let src = f.get("sourceId").and_then(|v| v.as_str()).unwrap_or("");
                    if src == id {
                        let cond = f.get("conditionExpression").and_then(|v| v.as_str());
                        if let Some(c) = cond {
                            if c.is_empty() {
                                questions.push(json!({
                                    "id": Uuid::new_v4().to_string(),
                                    "question": format!("Какое значение переменной определяет ветку из шлюза {}?", id),
                                    "context": "У шлюза есть исходящий поток с пустым или отсутствующим conditionExpression",
                                    "elementId": Some(id.to_string()),
                                    "suggestedAnswer": None::<String>
                                }));
                            }
                        }
                    }
                }
            }
        }

        // Стандартные уточняющие вопросы к аналитику (CBOK, глава 5)
        questions.push(json!({
            "id": Uuid::new_v4().to_string(),
            "question": "Где находятся точки передачи ответственности между отделами или ролями?",
            "context": "Передачи ответственности (handoffs) могут быть источником задержек и потерь",
            "elementId": None::<String>,
            "suggestedAnswer": None::<String>
        }));
        questions.push(json!({
            "id": Uuid::new_v4().to_string(),
            "question": "Какие метрики эффективности привязаны к этому процессу (время, стоимость, качество, пропускная способность)?",
            "context": "Необходимо определить КРЭ для оси времени, стоимости, качества и пропускной способности (CBOK, глава 7)",
            "elementId": None::<String>,
            "suggestedAnswer": None::<String>
        }));
        questions.push(json!({
            "id": Uuid::new_v4().to_string(),
            "question": "Что происходит при ошибке в любой из задач процесса?",
            "context": "Нужно определить boundary events и обработку исключений",
            "elementId": None::<String>,
            "suggestedAnswer": None::<String>
        }));

        // Предложения по улучшению (18 принципов проектирования CBOK, глава 6)
        suggestions.push(json!({
            "type": "eliminateWaste",
            "description": "Проанализируйте задачи без добавленной ценности и удалите потери (принцип устранения потерь, CBOK глава 6)",
            "principle": "Устранение потерь (CBOK, глава 6)"
        }));
        suggestions.push(json!({
            "type": "simplifyGateway",
            "description": "Проверьте возможность упрощения шлюзов и сокращения количества ветвлений (принцип простоты, CBOK глава 6)",
            "principle": "Простота и ясность (CBOK, глава 6)"
        }));
        if !loops.is_empty() || handoff_count > 0 {
            suggestions.push(json!({
                "type": "eliminateWaste",
                "description": format!(
                    "Сократите потери времени: петель доработки — {}, передач между ролями — {}. Пересмотрите маршрут процесса и распределение ролей (инициатива «Неутомимый аналитик»)",
                    loops.len(),
                    handoff_count
                ),
                "principle": "Устранение потерь и минимум передач (BPM CBOK, главы 5–6)"
            }));
        }
        suggestions.push(json!({
            "type": "singlePointOfContact",
            "description": "Назначьте одну точку контакта для всего процесса (process owner), чтобы избежать размытой ответственности",
            "principle": "Единая точка ответственности (CBOK, глава 6)"
        }));

        // Метрики (заглушки, заполняются при динамическом анализе)
        let metrics = json!({
            "timeAxis": null,
            "costAxis": null,
            "throughputAxis": null,
            "qualityAxis": null
        });

        info!(
            "process.analyze: diagramId={} bottlenecks={} questions={} suggestions={}",
            diagram_id,
            bottlenecks.len(),
            questions.len(),
            suggestions.len()
        );

        // Сохраняем отчёт анализа в БД
        let report_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO analysis_reports (id, diagram_id, created_at, bottlenecks, questions, suggestions, metrics)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                report_id,
                diagram_id,
                now,
                serde_json::to_string(&bottlenecks).unwrap_or_default(),
                serde_json::to_string(&questions).unwrap_or_default(),
                serde_json::to_string(&suggestions).unwrap_or_default(),
                serde_json::to_string(&metrics).unwrap_or_default()
            ],
        )
        .map_err(|e| json!({ "code": -32603, "message": format!("Failed to save analysis report: {}", e) }))?;

        Ok(json!({
            "bottlenecks": bottlenecks,
            "questions": questions,
            "suggestions": suggestions,
            "metrics": metrics,
            "reportId": report_id,
            "message": "Анализ завершён"
        }))
    }

    // --- Вспомогательные методы ---

    /// Записать разобранную BPMN-диаграмму (элементы и потоки) в БД.
    /// ID элементов и потоков перегенерируются, чтобы избежать конфликтов
    /// при повторном импорте одного и того же XML.
    pub(crate) fn insert_parsed(
        conn: &rusqlite::Connection,
        diagram_id: &str,
        parsed: &ParsedDiagram,
    ) -> Result<(usize, usize), Value> {
        use std::collections::HashMap;

        let mut id_map: HashMap<&str, String> = HashMap::new();
        for element in &parsed.elements {
            id_map.insert(element.id.as_str(), Uuid::new_v4().to_string());
        }

        let mut element_count = 0usize;
        for element in &parsed.elements {
            let Some(new_id) = id_map.get(element.id.as_str()) else {
                continue;
            };
            let parent_id = element
                .parent_id
                .as_deref()
                .and_then(|parent| id_map.get(parent))
                .cloned();
            conn.execute(
                "INSERT INTO elements (id, diagram_id, element_type, name, x, y, width, height, parent_id, properties)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    new_id,
                    diagram_id,
                    element.element_type,
                    element.name,
                    element.x,
                    element.y,
                    element.width,
                    element.height,
                    parent_id,
                    element.properties.to_string()
                ],
            )
            .map_err(|e| {
                json!({ "code": -32603, "message": format!("Failed to insert imported element: {}", e) })
            })?;
            element_count += 1;
        }

        let mut flow_count = 0usize;
        for flow in &parsed.flows {
            let (Some(source_id), Some(target_id)) = (
                id_map.get(flow.source_id.as_str()),
                id_map.get(flow.target_id.as_str()),
            ) else {
                continue;
            };
            let new_flow_id = Uuid::new_v4().to_string();
            let waypoints: Vec<Value> = flow
                .waypoints
                .iter()
                .map(|(x, y)| json!({ "x": x, "y": y }))
                .collect();
            conn.execute(
                "INSERT INTO flows (id, diagram_id, source_id, target_id, flow_type, condition_expression, waypoints)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    new_flow_id,
                    diagram_id,
                    source_id,
                    target_id,
                    flow.flow_type,
                    flow.condition_expression,
                    json!(waypoints).to_string()
                ],
            )
            .map_err(|e| {
                json!({ "code": -32603, "message": format!("Failed to insert imported flow: {}", e) })
            })?;
            flow_count += 1;
        }

        Ok((element_count, flow_count))
    }

    fn load_elements(conn: &rusqlite::Connection, diagram_id: &str) -> Result<Vec<Value>, Value> {
        let mut stmt = conn.prepare(
            "SELECT id, element_type, name, x, y, width, height, parent_id, properties FROM elements WHERE diagram_id = ?1"
        )
        .map_err(|e| json!({ "code": -32603, "message": format!("Failed to prepare elements query: {}", e) }))?;

        let rows = stmt.query_map(params![diagram_id], |row| {
            Ok(json!({
                "id": row.get::<_, String>(0)?,
                "elementType": row.get::<_, String>(1)?,
                "name": row.get::<_, Option<String>>(2)?,
                "x": row.get::<_, f64>(3)?,
                "y": row.get::<_, f64>(4)?,
                "width": row.get::<_, f64>(5)?,
                "height": row.get::<_, f64>(6)?,
                "parentId": row.get::<_, Option<String>>(7)?,
                "properties": serde_json::from_str::<Value>(&row.get::<_, String>(8).unwrap_or_default()).unwrap_or(json!({}))
            }))
        })
        .map_err(|e| json!({ "code": -32603, "message": format!("Failed to query elements: {}", e) }))?;

        let mut result = Vec::new();
        for r in rows {
            result.push(r.map_err(
                |e| json!({ "code": -32603, "message": format!("Failed to read element: {}", e) }),
            )?);
        }
        Ok(result)
    }

    fn load_flows(conn: &rusqlite::Connection, diagram_id: &str) -> Result<Vec<Value>, Value> {
        let mut stmt = conn.prepare(
            "SELECT id, source_id, target_id, flow_type, condition_expression, waypoints FROM flows WHERE diagram_id = ?1"
        )
        .map_err(|e| json!({ "code": -32603, "message": format!("Failed to prepare flows query: {}", e) }))?;

        let rows = stmt.query_map(params![diagram_id], |row| {
            Ok(json!({
                "id": row.get::<_, String>(0)?,
                "sourceId": row.get::<_, String>(1)?,
                "targetId": row.get::<_, String>(2)?,
                "flowType": row.get::<_, String>(3)?,
                "conditionExpression": row.get::<_, Option<String>>(4)?,
                "waypoints": serde_json::from_str::<Vec<Value>>(&row.get::<_, String>(5).unwrap_or("[]".to_string())).unwrap_or(vec![])
            }))
        })
        .map_err(|e| json!({ "code": -32603, "message": format!("Failed to query flows: {}", e) }))?;

        let mut result = Vec::new();
        for r in rows {
            result.push(r.map_err(
                |e| json!({ "code": -32603, "message": format!("Failed to read flow: {}", e) }),
            )?);
        }
        Ok(result)
    }

    /// Генерация базового BPMN 2.0 XML для нового процесса
    fn default_bpmn_xml(name: &str, process_id: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI"
             xmlns:dc="http://www.omg.org/spec/DD/20100524/DC"
             xmlns:di="http://www.omg.org/spec/DD/20100524/DI"
             id="Definitions_{}"
             targetNamespace="http://bpm.ai.studio"
             exporter="BPM AI Studio"
             exporterVersion="0.1.0">
  <process id="{}" name="{}" isExecutable="false">
    <startEvent id="StartEvent_1" name="Начало" />
    <endEvent id="EndEvent_1" name="Конец" />
  </process>
  <bpmndi:BPMNDiagram id="BPMNDiagram_{}">
    <bpmndi:BPMNPlane id="BPMNPlane_{}" bpmnElement="{}">
      <bpmndi:BPMNShape id="StartEvent_1_di" bpmnElement="StartEvent_1">
        <dc:Bounds x="100" y="100" width="36" height="36" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="EndEvent_1_di" bpmnElement="EndEvent_1">
        <dc:Bounds x="300" y="100" width="36" height="36" />
      </bpmndi:BPMNShape>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
</definitions>"#,
            process_id, process_id, name, process_id, process_id, process_id
        )
    }

    /// Диспетчер вызовов MCP-инструментов (для интеграционных тестов и внешних вызовов)
    pub async fn dispatch(state: &AppState, tool_name: &str, arguments: Value) -> Value {
        match tool_name {
            "process.create" => Self::create(state, arguments).await.unwrap_or_else(|e| e),
            "process.open" => Self::open(state, arguments).await.unwrap_or_else(|e| e),
            "process.save" => Self::save(state, arguments).await.unwrap_or_else(|e| e),
            "process.export_xml" => Self::export_xml(state, arguments)
                .await
                .unwrap_or_else(|e| e),
            "process.import_xml" => Self::import_xml(state, arguments)
                .await
                .unwrap_or_else(|e| e),
            "process.add_element" => Self::add_element(state, arguments)
                .await
                .unwrap_or_else(|e| e),
            "process.connect" => Self::connect(state, arguments).await.unwrap_or_else(|e| e),
            "process.update_element" => Self::update_element(state, arguments)
                .await
                .unwrap_or_else(|e| e),
            "process.delete_element" => Self::delete_element(state, arguments)
                .await
                .unwrap_or_else(|e| e),
            "process.clone_element" => Self::clone_element(state, arguments)
                .await
                .unwrap_or_else(|e| e),
            "process.get_diagram" => Self::get_diagram(state, arguments)
                .await
                .unwrap_or_else(|e| e),
            "process.validate" => Self::validate(state, arguments).await.unwrap_or_else(|e| e),
            "process.analyze" => Self::analyze(state, arguments).await.unwrap_or_else(|e| e),
            _ => json!({ "code": -32602, "message": format!("Unknown tool: {}", tool_name) }),
        }
    }
}

/// Находит обратные рёбра (петли доработки) в графе потоков.
/// Возвращает пары `(source_id, target_id)` в детерминированном порядке.
fn find_rework_loops(flows: &[Value]) -> Vec<(String, String)> {
    use std::collections::{BTreeMap, BTreeSet, HashMap};

    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut nodes: BTreeSet<String> = BTreeSet::new();
    for flow in flows {
        let src = flow.get("sourceId").and_then(|v| v.as_str()).unwrap_or("");
        let tgt = flow.get("targetId").and_then(|v| v.as_str()).unwrap_or("");
        if src.is_empty() || tgt.is_empty() {
            continue;
        }
        adjacency
            .entry(src.to_string())
            .or_default()
            .insert(tgt.to_string());
        nodes.insert(src.to_string());
        nodes.insert(tgt.to_string());
    }
    let adjacency: BTreeMap<String, Vec<String>> = adjacency
        .into_iter()
        .map(|(node, next)| (node, next.into_iter().collect()))
        .collect();

    let mut color: HashMap<String, u8> = HashMap::new();
    let mut loops: Vec<(String, String)> = Vec::new();
    for start in &nodes {
        if color.get(start).copied().unwrap_or(0) != 0 {
            continue;
        }
        color.insert(start.clone(), 1);
        let mut stack: Vec<(String, usize)> = vec![(start.clone(), 0)];
        while let Some((node, idx)) = stack.last().map(|(n, i)| (n.clone(), *i)) {
            let neighbors = adjacency.get(&node).map(|v| v.as_slice()).unwrap_or(&[]);
            if idx < neighbors.len() {
                if let Some(top) = stack.last_mut() {
                    top.1 += 1;
                }
                let next = neighbors[idx].clone();
                match color.get(&next).copied().unwrap_or(0) {
                    0 => {
                        color.insert(next.clone(), 1);
                        stack.push((next, 0));
                    }
                    1 => loops.push((node, next)),
                    _ => {}
                }
            } else {
                color.insert(node, 2);
                stack.pop();
            }
        }
    }
    loops
}
