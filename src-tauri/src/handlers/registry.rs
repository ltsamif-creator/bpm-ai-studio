use crate::handlers::{is_task_element_type, parse_properties, prop_string, ApiError, AppState};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use tracing::info;
use uuid::Uuid;

/// Реестр процессов, иерархия вызовов и операции со структурой процессов.
pub struct RegistryHandlers;

struct DiagramRow {
    id: String,
    project_id: String,
    name: String,
    diagram_type: String,
    created_at: String,
    updated_at: String,
}

fn validate_name(args: &Value) -> Result<String, ApiError> {
    let name = args
        .get("name")
        .and_then(|value| value.as_str())
        .map(str::trim)
        .unwrap_or("");
    if name.is_empty() {
        return Err(ApiError::bad_request("Укажите название процесса"));
    }
    if name.chars().count() > 200 {
        return Err(ApiError::bad_request(
            "Название процесса не должно превышать 200 символов",
        ));
    }
    Ok(name.to_string())
}

/// Связи «родительский процесс → дочерний процесс», извлечённые из элементов
/// `callActivity`/`subprocess` со свойством `properties.calledDiagramId`.
pub(crate) fn process_links(conn: &Connection) -> Result<Vec<(String, String)>, ApiError> {
    let mut stmt = conn.prepare(
        "SELECT diagram_id, properties FROM elements
         WHERE element_type IN ('callActivity', 'subprocess')
           AND properties IS NOT NULL
           AND properties LIKE '%calledDiagramId%'",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;

    let mut links = Vec::new();
    for row in rows {
        let (diagram_id, raw_props) = row?;
        let props = parse_properties(Some(&raw_props));
        if let Some(target) = prop_string(&props, "calledDiagramId") {
            links.push((diagram_id, target));
        }
    }
    Ok(links)
}

fn is_reachable(links: &[(String, String)], from: &str, target: &str) -> bool {
    let mut visited: HashSet<&str> = HashSet::new();
    let mut queue: VecDeque<&str> = VecDeque::new();
    queue.push_back(from);
    while let Some(node) = queue.pop_front() {
        if node == target {
            return true;
        }
        if !visited.insert(node) {
            continue;
        }
        for (parent, child) in links {
            if parent == node {
                queue.push_back(child);
            }
        }
    }
    false
}

fn diagram_exists(conn: &Connection, diagram_id: &str) -> Result<bool, ApiError> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM diagrams WHERE id = ?1",
        params![diagram_id],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

/// Подбирает координаты для нового callActivity в правой части диаграммы.
fn placement_for_call(conn: &Connection, parent_id: &str) -> Result<(f64, f64), ApiError> {
    let mut stmt = conn
        .prepare("SELECT x, y, width, height, element_type FROM elements WHERE diagram_id = ?1")?;
    let rows = stmt.query_map(params![parent_id], |row| {
        Ok((
            row.get::<_, f64>(0)?,
            row.get::<_, f64>(1)?,
            row.get::<_, f64>(2)?,
            row.get::<_, f64>(3)?,
            row.get::<_, String>(4)?,
        ))
    })?;

    let mut max_right = f64::NEG_INFINITY;
    let mut anchor_y = 184.0;
    let mut count = 0usize;
    for row in rows {
        let (x, y, width, height, element_type) = row?;
        count += 1;
        if matches!(element_type.as_str(), "pool" | "lane" | "group") {
            continue;
        }
        let right = x + width;
        if right > max_right {
            max_right = right;
            anchor_y = y + (height - 76.0) / 2.0;
        }
    }

    if count == 0 || !max_right.is_finite() {
        return Ok((280.0, 184.0));
    }
    Ok(((max_right + 70.0).max(60.0), anchor_y.max(40.0)))
}

fn insert_call_element(
    conn: &Connection,
    parent_id: &str,
    child_id: &str,
    child_name: &str,
) -> Result<String, ApiError> {
    let (x, y) = placement_for_call(conn, parent_id)?;
    let element_id = Uuid::new_v4().to_string();
    let properties = json!({
        "calledDiagramId": child_id,
        "documentation": format!("Вызов процесса «{}»", child_name),
    });
    conn.execute(
        "INSERT INTO elements
            (id, diagram_id, element_type, name, x, y, width, height, parent_id, properties)
         VALUES (?1, ?2, 'callActivity', ?3, ?4, ?5, 164, 76, NULL, ?6)",
        params![
            element_id,
            parent_id,
            child_name,
            x,
            y,
            properties.to_string()
        ],
    )?;
    Ok(element_id)
}

impl RegistryHandlers {
    /// Список всех процессов с количественными характеристиками и связями вызовов.
    pub fn list(state: &AppState) -> Result<Value, ApiError> {
        let conn = state
            .db
            .lock()
            .map_err(|_| ApiError::internal("Не удалось получить доступ к базе данных"))?;

        let mut diagrams: Vec<DiagramRow> = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT id, project_id, name, type, created_at, updated_at
                 FROM diagrams
                 ORDER BY updated_at DESC, name COLLATE NOCASE ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(DiagramRow {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    name: row.get(2)?,
                    diagram_type: row.get(3)?,
                    created_at: row.get(4)?,
                    updated_at: row.get(5)?,
                })
            })?;
            for row in rows {
                diagrams.push(row?);
            }
        }

        let known: HashSet<String> = diagrams.iter().map(|diagram| diagram.id.clone()).collect();

        // Счётчики элементов: (всего, задачи, callActivity)
        let mut counts: HashMap<String, (i64, i64, i64)> = HashMap::new();
        let mut parent_ids: HashMap<String, BTreeSet<String>> = HashMap::new();
        let mut child_sets: HashMap<String, BTreeSet<String>> = HashMap::new();
        let mut edges: Vec<Value> = Vec::new();

        {
            let mut stmt = conn
                .prepare("SELECT id, diagram_id, element_type, name, properties FROM elements")?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                ))
            })?;
            for row in rows {
                let (element_id, diagram_id, element_type, name, raw_props) = row?;
                let entry = counts.entry(diagram_id.clone()).or_insert((0, 0, 0));
                entry.0 += 1;
                if is_task_element_type(&element_type) {
                    entry.1 += 1;
                }
                if element_type == "callActivity" {
                    entry.2 += 1;
                }

                if matches!(element_type.as_str(), "callActivity" | "subprocess") {
                    let props = parse_properties(raw_props.as_deref());
                    if let Some(target) = prop_string(&props, "calledDiagramId") {
                        if known.contains(&target) && target != diagram_id {
                            edges.push(json!({
                                "parentDiagramId": diagram_id,
                                "childDiagramId": target,
                                "elementId": element_id,
                                "elementName": name.unwrap_or_default(),
                                "elementType": element_type,
                            }));
                            parent_ids
                                .entry(target.clone())
                                .or_default()
                                .insert(diagram_id.clone());
                            child_sets
                                .entry(diagram_id.clone())
                                .or_default()
                                .insert(target);
                        }
                    }
                }
            }
        }

        let mut flow_counts: HashMap<String, i64> = HashMap::new();
        {
            let mut stmt =
                conn.prepare("SELECT diagram_id, COUNT(*) FROM flows GROUP BY diagram_id")?;
            let rows = stmt.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })?;
            for row in rows {
                let (diagram_id, count) = row?;
                flow_counts.insert(diagram_id, count);
            }
        }

        let processes: Vec<Value> = diagrams
            .iter()
            .map(|diagram| {
                let (element_count, task_count, call_count) =
                    counts.get(&diagram.id).copied().unwrap_or((0, 0, 0));
                let parents: Vec<String> = parent_ids
                    .get(&diagram.id)
                    .map(|set| set.iter().cloned().collect())
                    .unwrap_or_default();
                let child_count = child_sets
                    .get(&diagram.id)
                    .map(|set| set.len())
                    .unwrap_or(0);
                json!({
                    "diagramId": diagram.id,
                    "processId": diagram.project_id,
                    "name": diagram.name,
                    "type": diagram.diagram_type,
                    "elementCount": element_count,
                    "flowCount": flow_counts.get(&diagram.id).copied().unwrap_or(0),
                    "taskCount": task_count,
                    "callActivityCount": call_count,
                    "parentIds": parents,
                    "childCount": child_count,
                    "createdAt": diagram.created_at,
                    "updatedAt": diagram.updated_at,
                })
            })
            .collect();

        Ok(json!({
            "processes": processes,
            "edges": edges,
            "count": processes.len(),
        }))
    }

    pub fn rename(state: &AppState, diagram_id: &str, args: Value) -> Result<Value, ApiError> {
        let name = validate_name(&args)?;
        let conn = state
            .db
            .lock()
            .map_err(|_| ApiError::internal("Не удалось получить доступ к базе данных"))?;

        if !diagram_exists(&conn, diagram_id)? {
            return Err(ApiError::not_found(format!(
                "Процесс {} не найден",
                diagram_id
            )));
        }

        let idef0_json: Option<Option<String>> = conn
            .query_row(
                "SELECT idef0_json FROM diagrams WHERE id = ?1 AND type = 'idef0'",
                params![diagram_id],
                |row| row.get(0),
            )
            .optional()?;
        let now = Utc::now().to_rfc3339();
        match idef0_json
            .flatten()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        {
            Some(Value::Object(mut doc)) => {
                doc.insert("name".to_string(), json!(name));
                conn.execute(
                    "UPDATE diagrams SET name = ?1, idef0_json = ?2, updated_at = ?3 WHERE id = ?4",
                    params![name, Value::Object(doc).to_string(), now, diagram_id],
                )?;
            }
            _ => {
                conn.execute(
                    "UPDATE diagrams SET name = ?1, updated_at = ?2 WHERE id = ?3",
                    params![name, now, diagram_id],
                )?;
            }
        }
        info!("registry.rename: diagramId={} name='{}'", diagram_id, name);

        Ok(json!({
            "success": true,
            "diagramId": diagram_id,
            "name": name,
            "message": format!("Процесс переименован в «{}»", name),
        }))
    }

    pub fn delete(state: &AppState, diagram_id: &str) -> Result<Value, ApiError> {
        let conn = state
            .db
            .lock()
            .map_err(|_| ApiError::internal("Не удалось получить доступ к базе данных"))?;

        let project_id: Option<String> = conn
            .query_row(
                "SELECT project_id FROM diagrams WHERE id = ?1",
                params![diagram_id],
                |row| row.get(0),
            )
            .optional()?;
        let project_id = project_id
            .ok_or_else(|| ApiError::not_found(format!("Процесс {} не найден", diagram_id)))?;

        // Очищаем ссылки calledDiagramId в других процессах.
        let mut referencing: Vec<(String, String)> = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT id, properties FROM elements
                 WHERE diagram_id <> ?1
                   AND properties IS NOT NULL
                   AND properties LIKE '%calledDiagramId%'",
            )?;
            let rows = stmt.query_map(params![diagram_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            for row in rows {
                referencing.push(row?);
            }
        }
        let now = Utc::now().to_rfc3339();
        let mut cleared = 0usize;
        for (element_id, raw_props) in referencing {
            let mut props = parse_properties(Some(&raw_props));
            let points_to_deleted = props
                .get("calledDiagramId")
                .and_then(|value| value.as_str())
                .map(|value| value == diagram_id)
                .unwrap_or(false);
            if !points_to_deleted {
                continue;
            }
            props.remove("calledDiagramId");
            conn.execute(
                "UPDATE elements SET properties = ?1, updated_at = ?2 WHERE id = ?3",
                params![Value::Object(props).to_string(), now, element_id],
            )?;
            cleared += 1;
        }

        conn.execute(
            "DELETE FROM flows WHERE diagram_id = ?1",
            params![diagram_id],
        )?;
        conn.execute(
            "DELETE FROM elements WHERE diagram_id = ?1",
            params![diagram_id],
        )?;
        conn.execute(
            "DELETE FROM analysis_reports WHERE diagram_id = ?1",
            params![diagram_id],
        )?;
        conn.execute(
            "DELETE FROM fca_params WHERE diagram_id = ?1",
            params![diagram_id],
        )?;
        conn.execute("DELETE FROM diagrams WHERE id = ?1", params![diagram_id])?;
        conn.execute(
            "DELETE FROM projects
             WHERE id = ?1
               AND NOT EXISTS (SELECT 1 FROM diagrams WHERE project_id = ?1)",
            params![project_id],
        )?;

        info!(
            "registry.delete: diagramId={} clearedCalls={}",
            diagram_id, cleared
        );
        Ok(json!({
            "success": true,
            "diagramId": diagram_id,
            "clearedCalls": cleared,
            "message": "Процесс удалён",
        }))
    }

    /// Включает существующий или новый процесс в структуру родителя как callActivity.
    pub fn add_child(state: &AppState, parent_id: &str, args: Value) -> Result<Value, ApiError> {
        let conn = state
            .db
            .lock()
            .map_err(|_| ApiError::internal("Не удалось получить доступ к базе данных"))?;

        let parent_name: Option<String> = conn
            .query_row(
                "SELECT name FROM diagrams WHERE id = ?1",
                params![parent_id],
                |row| row.get(0),
            )
            .optional()?;
        let parent_name = parent_name.ok_or_else(|| {
            ApiError::not_found(format!("Родительский процесс {} не найден", parent_id))
        })?;

        let requested_child = args
            .get("childDiagramId")
            .and_then(|value| value.as_str())
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let requested_name = args
            .get("name")
            .and_then(|value| value.as_str())
            .map(str::trim)
            .filter(|value| !value.is_empty());

        if requested_child.is_none() && requested_name.is_none() {
            return Err(ApiError::bad_request(
                "Укажите childDiagramId или name для дочернего процесса",
            ));
        }

        let links = process_links(&conn)?;
        let (child_id, child_name, created) = if let Some(child_id) = requested_child {
            let child_name: Option<String> = conn
                .query_row(
                    "SELECT name FROM diagrams WHERE id = ?1",
                    params![child_id],
                    |row| row.get(0),
                )
                .optional()?;
            let child_name = child_name.ok_or_else(|| {
                ApiError::not_found(format!("Дочерний процесс {} не найден", child_id))
            })?;

            if child_id == parent_id {
                return Err(ApiError::conflict(
                    "Процесс не может быть дочерним по отношению к самому себе",
                ));
            }
            if links
                .iter()
                .any(|(parent, child)| parent == parent_id && child == child_id)
            {
                return Err(ApiError::conflict(format!(
                    "Процесс «{}» уже включён в структуру родителя",
                    child_name
                )));
            }
            if is_reachable(&links, child_id, parent_id) {
                return Err(ApiError::conflict(
                    "Нельзя создать цикл вызовов: дочерний процесс уже содержит родительский",
                ));
            }
            (child_id.to_string(), child_name, false)
        } else {
            let name = validate_name(&args)?;
            let now = Utc::now().to_rfc3339();
            let child_id = Uuid::new_v4().to_string();
            let project_id = Uuid::new_v4().to_string();
            conn.execute(
                "INSERT INTO projects
                    (id, name, path, skills_dir, methodology_file, lifecycle_stage,
                     created_at, updated_at)
                 VALUES (?1, ?2, '', NULL, NULL, 'strategy_alignment', ?3, ?3)",
                params![project_id, name, now],
            )?;
            conn.execute(
                "INSERT INTO diagrams
                    (id, project_id, name, type, bpmn_xml, idef0_json, created_at, updated_at)
                 VALUES (?1, ?2, ?3, 'bpmn', NULL, NULL, ?4, ?4)",
                params![child_id, project_id, name, now],
            )?;
            (child_id, name, true)
        };

        let element_id = insert_call_element(&conn, parent_id, &child_id, &child_name)?;
        info!(
            "registry.add_child: parent={} child={} element={} created={}",
            parent_id, child_id, element_id, created
        );

        Ok(json!({
            "success": true,
            "parentDiagramId": parent_id,
            "childDiagramId": child_id,
            "elementId": element_id,
            "childName": child_name,
            "created": created,
            "parentName": parent_name,
            "message": if created {
                format!("Процесс «{}» создан и включён в структуру", child_name)
            } else {
                format!("Процесс «{}» включён в структуру", child_name)
            },
        }))
    }

    /// Полностью заменяет состав диаграммы (элементы и потоки) снимком состояния.
    /// Используется механизмом отмены/повтора действий (Ctrl+Z / Ctrl+Y) в интерфейсе.
    /// Сохраняет исходные id элементов и потоков, свойства, геометрию и условия.
    pub fn restore_content(
        state: &AppState,
        diagram_id: &str,
        args: Value,
    ) -> Result<Value, ApiError> {
        let diagram_id = diagram_id.trim();
        if diagram_id.is_empty() {
            return Err(ApiError::bad_request("Не указан идентификатор процесса"));
        }
        let elements = args
            .get("elements")
            .and_then(Value::as_array)
            .ok_or_else(|| ApiError::bad_request("Поле elements должно быть массивом"))?;
        let flows = args
            .get("flows")
            .and_then(Value::as_array)
            .ok_or_else(|| ApiError::bad_request("Поле flows должно быть массивом"))?;

        struct RestoreElement {
            id: String,
            element_type: String,
            name: String,
            x: f64,
            y: f64,
            width: f64,
            height: f64,
            parent_id: Option<String>,
            properties: String,
        }
        struct RestoreFlow {
            id: String,
            source_id: String,
            target_id: String,
            flow_type: String,
            condition_expression: Option<String>,
            waypoints: String,
        }

        let required_text =
            |item: &Value, key: &str, index: usize, entity: &str| -> Result<String, ApiError> {
                item.get(key)
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_string)
                    .ok_or_else(|| {
                        ApiError::bad_request(format!(
                            "{} #{}: не указано поле {}",
                            entity,
                            index + 1,
                            key
                        ))
                    })
            };
        let required_number =
            |item: &Value, key: &str, index: usize, entity: &str| -> Result<f64, ApiError> {
                item.get(key).and_then(Value::as_f64).ok_or_else(|| {
                    ApiError::bad_request(format!(
                        "{} #{}: поле {} должно быть числом",
                        entity,
                        index + 1,
                        key
                    ))
                })
            };

        let mut element_ids: HashSet<String> = HashSet::new();
        let mut parsed_elements = Vec::with_capacity(elements.len());
        for (index, item) in elements.iter().enumerate() {
            let id = required_text(item, "id", index, "Элемент")?;
            if !element_ids.insert(id.clone()) {
                return Err(ApiError::bad_request(format!(
                    "Элемент #{}: повторяющийся id {}",
                    index + 1,
                    id
                )));
            }
            let element_type = required_text(item, "elementType", index, "Элемент")?;
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let x = required_number(item, "x", index, "Элемент")?;
            let y = required_number(item, "y", index, "Элемент")?;
            let width = required_number(item, "width", index, "Элемент")?;
            let height = required_number(item, "height", index, "Элемент")?;
            if width <= 0.0 || height <= 0.0 {
                return Err(ApiError::bad_request(format!(
                    "Элемент «{}»: ширина и высота должны быть больше нуля",
                    name
                )));
            }
            let parent_id = item
                .get("parentId")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string);
            let properties = item.get("properties").cloned().unwrap_or_else(|| json!({}));
            if !properties.is_object() {
                return Err(ApiError::bad_request(format!(
                    "Элемент «{}»: properties должен быть объектом",
                    name
                )));
            }
            parsed_elements.push(RestoreElement {
                id,
                element_type,
                name,
                x,
                y,
                width,
                height,
                parent_id,
                properties: properties.to_string(),
            });
        }

        let mut flow_ids: HashSet<String> = HashSet::new();
        let mut parsed_flows = Vec::with_capacity(flows.len());
        for (index, item) in flows.iter().enumerate() {
            let id = required_text(item, "id", index, "Поток")?;
            if !flow_ids.insert(id.clone()) {
                return Err(ApiError::bad_request(format!(
                    "Поток #{}: повторяющийся id {}",
                    index + 1,
                    id
                )));
            }
            let source_id = required_text(item, "sourceId", index, "Поток")?;
            let target_id = required_text(item, "targetId", index, "Поток")?;
            if !element_ids.contains(&source_id) || !element_ids.contains(&target_id) {
                return Err(ApiError::bad_request(format!(
                    "Поток #{} ссылается на отсутствующий элемент",
                    index + 1
                )));
            }
            let flow_type = item
                .get("flowType")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .unwrap_or("sequenceFlow")
                .to_string();
            let condition_expression = item
                .get("conditionExpression")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string);
            let waypoints = item
                .get("waypoints")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            parsed_flows.push(RestoreFlow {
                id,
                source_id,
                target_id,
                flow_type,
                condition_expression,
                waypoints: json!(waypoints).to_string(),
            });
        }

        let mut conn = state
            .db
            .lock()
            .map_err(|_| ApiError::internal("Не удалось получить доступ к базе данных"))?;
        let exists: Option<String> = conn
            .query_row(
                "SELECT id FROM diagrams WHERE id = ?1",
                params![diagram_id],
                |row| row.get(0),
            )
            .optional()?;
        if exists.is_none() {
            return Err(ApiError::not_found(format!(
                "Процесс {} не найден",
                diagram_id
            )));
        }

        let now = Utc::now().to_rfc3339();
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM flows WHERE diagram_id = ?1",
            params![diagram_id],
        )?;
        tx.execute(
            "DELETE FROM elements WHERE diagram_id = ?1",
            params![diagram_id],
        )?;
        for element in &parsed_elements {
            tx.execute(
                "INSERT INTO elements
                    (id, diagram_id, element_type, name, x, y, width, height, parent_id, properties, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    element.id,
                    diagram_id,
                    element.element_type,
                    element.name,
                    element.x,
                    element.y,
                    element.width,
                    element.height,
                    element.parent_id,
                    element.properties,
                    now
                ],
            )?;
        }
        for flow in &parsed_flows {
            tx.execute(
                "INSERT INTO flows
                    (id, diagram_id, source_id, target_id, flow_type, condition_expression, waypoints)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    flow.id,
                    diagram_id,
                    flow.source_id,
                    flow.target_id,
                    flow.flow_type,
                    flow.condition_expression,
                    flow.waypoints
                ],
            )?;
        }
        tx.execute(
            "UPDATE diagrams SET updated_at = ?1 WHERE id = ?2",
            params![now, diagram_id],
        )?;
        tx.commit()?;

        info!(
            "registry.restore_content: diagramId={} elements={} flows={}",
            diagram_id,
            parsed_elements.len(),
            parsed_flows.len()
        );
        Ok(json!({
            "success": true,
            "diagramId": diagram_id,
            "elementCount": parsed_elements.len(),
            "flowCount": parsed_flows.len(),
            "message": "Содержимое процесса восстановлено",
        }))
    }
}
