use crate::handlers::{parse_properties, ApiError, AppState};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde_json::{json, Value};
use tracing::info;
use uuid::Uuid;

pub struct OrgHandlers;

fn unit_from_row(row: &Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": row.get::<_, String>(0)?,
        "name": row.get::<_, String>(1)?,
        "parentId": row.get::<_, Option<String>>(2)?,
        "description": row.get::<_, Option<String>>(3)?,
        "sortOrder": row.get::<_, i64>(4)?,
        "createdAt": row.get::<_, String>(5)?,
        "updatedAt": row.get::<_, String>(6)?,
    }))
}

fn position_from_row(row: &Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": row.get::<_, String>(0)?,
        "unitId": row.get::<_, String>(1)?,
        "name": row.get::<_, String>(2)?,
        "roleCode": row.get::<_, Option<String>>(3)?,
        "ratePerHour": row.get::<_, f64>(4)?,
        "monthlyHours": row.get::<_, f64>(5)?,
        "headcount": row.get::<_, i64>(6)?,
        "description": row.get::<_, Option<String>>(7)?,
        "createdAt": row.get::<_, String>(8)?,
        "updatedAt": row.get::<_, String>(9)?,
    }))
}

fn required_name(args: &Value, field: &str) -> Result<String, ApiError> {
    let name = args
        .get(field)
        .and_then(|value| value.as_str())
        .map(str::trim)
        .unwrap_or("");
    if name.is_empty() {
        return Err(ApiError::bad_request("Укажите название"));
    }
    if name.chars().count() > 200 {
        return Err(ApiError::bad_request(
            "Название не должно превышать 200 символов",
        ));
    }
    Ok(name.to_string())
}

fn optional_text(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(|value| value.as_str())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// Возвращает `Some(Some(parent))` при явном указании родителя, `Some(None)` при очистке
/// (null / пустая строка) и `None`, если поле в запросе отсутствует.
fn parse_parent_field(args: &Value) -> Option<Option<String>> {
    let object = args.as_object()?;
    if !object.contains_key("parentId") {
        return None;
    }
    match object.get("parentId") {
        Some(Value::String(value)) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                Some(None)
            } else {
                Some(Some(trimmed.to_string()))
            }
        }
        _ => Some(None),
    }
}

fn optional_f64(args: &Value, key: &str) -> Option<f64> {
    let value = args.get(key)?;
    let parsed = match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().replace(',', ".").parse::<f64>().ok(),
        _ => None,
    }?;
    if parsed.is_finite() {
        Some(parsed)
    } else {
        None
    }
}

fn unit_exists(conn: &Connection, unit_id: &str) -> rusqlite::Result<bool> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM org_units WHERE id = ?1",
        params![unit_id],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

fn position_exists(conn: &Connection, position_id: &str) -> rusqlite::Result<bool> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM org_positions WHERE id = ?1",
        params![position_id],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

fn would_create_unit_cycle(
    conn: &Connection,
    unit_id: &str,
    new_parent_id: &str,
) -> rusqlite::Result<bool> {
    let mut current = Some(new_parent_id.to_string());
    let mut steps = 0usize;
    while let Some(id) = current {
        if id == unit_id {
            return Ok(true);
        }
        steps += 1;
        if steps > 2000 {
            return Ok(true);
        }
        current = conn
            .query_row(
                "SELECT parent_id FROM org_units WHERE id = ?1",
                params![id],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten();
    }
    Ok(false)
}

fn load_position(conn: &Connection, position_id: &str) -> Result<Value, ApiError> {
    let position = conn
        .query_row(
            "SELECT id, unit_id, name, role_code, rate_per_hour, monthly_hours, headcount,
                    description, created_at, updated_at
             FROM org_positions WHERE id = ?1",
            params![position_id],
            position_from_row,
        )
        .optional()?;
    position.ok_or_else(|| ApiError::not_found(format!("Должность {} не найдена", position_id)))
}

fn load_unit(conn: &Connection, unit_id: &str) -> Result<Value, ApiError> {
    let unit = conn
        .query_row(
            "SELECT id, name, parent_id, description, sort_order, created_at, updated_at
             FROM org_units WHERE id = ?1",
            params![unit_id],
            unit_from_row,
        )
        .optional()?;
    unit.ok_or_else(|| ApiError::not_found(format!("Подразделение {} не найдено", unit_id)))
}

impl OrgHandlers {
    /// Возвращает подразделения и должности организации.
    pub fn list(state: &AppState) -> Result<Value, ApiError> {
        let conn = state
            .db
            .lock()
            .map_err(|_| ApiError::internal("Не удалось получить доступ к базе данных"))?;

        let mut units = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT id, name, parent_id, description, sort_order, created_at, updated_at
                 FROM org_units
                 ORDER BY sort_order ASC, name COLLATE NOCASE ASC",
            )?;
            let rows = stmt.query_map([], unit_from_row)?;
            for row in rows {
                units.push(row?);
            }
        }

        let mut positions = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT id, unit_id, name, role_code, rate_per_hour, monthly_hours, headcount,
                        description, created_at, updated_at
                 FROM org_positions
                 ORDER BY name COLLATE NOCASE ASC",
            )?;
            let rows = stmt.query_map([], position_from_row)?;
            for row in rows {
                positions.push(row?);
            }
        }

        Ok(json!({
            "units": units,
            "positions": positions,
            "unitCount": units.len(),
            "positionCount": positions.len()
        }))
    }

    pub fn create_unit(state: &AppState, args: Value) -> Result<Value, ApiError> {
        let name = required_name(&args, "name")?;
        let parent_id = parse_parent_field(&args).flatten();
        let description = optional_text(&args, "description");

        let conn = state
            .db
            .lock()
            .map_err(|_| ApiError::internal("Не удалось получить доступ к базе данных"))?;

        if let Some(parent) = &parent_id {
            if !unit_exists(&conn, parent)? {
                return Err(ApiError::bad_request(format!(
                    "Родительское подразделение {} не найдено",
                    parent
                )));
            }
        }

        let sort_order = match args.get("sortOrder").and_then(|value| value.as_i64()) {
            Some(value) => value,
            None => conn.query_row(
                "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM org_units",
                [],
                |row| row.get::<_, i64>(0),
            )?,
        };

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO org_units (id, name, parent_id, description, sort_order, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, name, parent_id, description, sort_order, now, now],
        )?;

        info!("org.create_unit: id={} name='{}'", id, name);
        Ok(json!({
            "success": true,
            "unit": load_unit(&conn, &id)?,
            "message": format!("Подразделение «{}» создано", name)
        }))
    }

    pub fn update_unit(state: &AppState, unit_id: &str, args: Value) -> Result<Value, ApiError> {
        let conn = state
            .db
            .lock()
            .map_err(|_| ApiError::internal("Не удалось получить доступ к базе данных"))?;

        let existing = conn
            .query_row(
                "SELECT name, parent_id, description, sort_order FROM org_units WHERE id = ?1",
                params![unit_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, i64>(3)?,
                    ))
                },
            )
            .optional()?;
        let (old_name, old_parent, old_description, old_sort) = existing
            .ok_or_else(|| ApiError::not_found(format!("Подразделение {} не найдено", unit_id)))?;

        let name = if args.get("name").is_some() {
            required_name(&args, "name")?
        } else {
            old_name
        };

        let parent_id = match parse_parent_field(&args) {
            Some(Some(parent)) => {
                if parent == unit_id {
                    return Err(ApiError::bad_request(
                        "Подразделение не может быть родителем само себе",
                    ));
                }
                if !unit_exists(&conn, &parent)? {
                    return Err(ApiError::bad_request(format!(
                        "Родительское подразделение {} не найдено",
                        parent
                    )));
                }
                if would_create_unit_cycle(&conn, unit_id, &parent)? {
                    return Err(ApiError::bad_request(
                        "Нельзя переместить подразделение внутрь своего дочернего подразделения",
                    ));
                }
                Some(parent)
            }
            Some(None) => None,
            None => old_parent,
        };

        let description = if args.get("description").is_some() {
            optional_text(&args, "description")
        } else {
            old_description
        };

        let sort_order = args
            .get("sortOrder")
            .and_then(|value| value.as_i64())
            .unwrap_or(old_sort);

        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE org_units
             SET name = ?1, parent_id = ?2, description = ?3, sort_order = ?4, updated_at = ?5
             WHERE id = ?6",
            params![name, parent_id, description, sort_order, now, unit_id],
        )?;

        Ok(json!({
            "success": true,
            "unit": load_unit(&conn, unit_id)?,
            "message": "Подразделение обновлено"
        }))
    }

    pub fn delete_unit(state: &AppState, unit_id: &str) -> Result<Value, ApiError> {
        let conn = state
            .db
            .lock()
            .map_err(|_| ApiError::internal("Не удалось получить доступ к базе данных"))?;

        if !unit_exists(&conn, unit_id)? {
            return Err(ApiError::not_found(format!(
                "Подразделение {} не найдено",
                unit_id
            )));
        }

        let children: i64 = conn.query_row(
            "SELECT COUNT(*) FROM org_units WHERE parent_id = ?1",
            params![unit_id],
            |row| row.get(0),
        )?;
        if children > 0 {
            return Err(ApiError::conflict(
                "Сначала удалите или переместите дочерние подразделения",
            ));
        }

        let positions: i64 = conn.query_row(
            "SELECT COUNT(*) FROM org_positions WHERE unit_id = ?1",
            params![unit_id],
            |row| row.get(0),
        )?;
        if positions > 0 {
            return Err(ApiError::conflict(
                "Сначала удалите должности этого подразделения",
            ));
        }

        conn.execute("DELETE FROM org_units WHERE id = ?1", params![unit_id])?;
        info!("org.delete_unit: id={}", unit_id);
        Ok(json!({ "success": true, "message": "Подразделение удалено" }))
    }

    pub fn create_position(state: &AppState, args: Value) -> Result<Value, ApiError> {
        let unit_id = args
            .get("unitId")
            .and_then(|value| value.as_str())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| ApiError::bad_request("Укажите подразделение (unitId)"))?
            .to_string();
        let name = required_name(&args, "name")?;
        let role_code = optional_text(&args, "roleCode");
        let rate_per_hour = optional_f64(&args, "ratePerHour").unwrap_or(0.0);
        if rate_per_hour < 0.0 {
            return Err(ApiError::bad_request("Ставка не может быть отрицательной"));
        }
        let monthly_hours = optional_f64(&args, "monthlyHours").unwrap_or(160.0);
        if monthly_hours <= 0.0 {
            return Err(ApiError::bad_request(
                "Норма часов в месяц должна быть больше нуля",
            ));
        }
        let headcount = args
            .get("headcount")
            .and_then(|value| {
                value
                    .as_i64()
                    .or_else(|| value.as_f64().map(|number| number.round() as i64))
            })
            .unwrap_or(1);
        if headcount < 1 {
            return Err(ApiError::bad_request(
                "Количество штатных единиц должно быть не меньше 1",
            ));
        }
        let description = optional_text(&args, "description");

        let conn = state
            .db
            .lock()
            .map_err(|_| ApiError::internal("Не удалось получить доступ к базе данных"))?;

        if !unit_exists(&conn, &unit_id)? {
            return Err(ApiError::bad_request(format!(
                "Подразделение {} не найдено",
                unit_id
            )));
        }

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO org_positions
                (id, unit_id, name, role_code, rate_per_hour, monthly_hours, headcount,
                 description, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                id,
                unit_id,
                name,
                role_code,
                rate_per_hour,
                monthly_hours,
                headcount,
                description,
                now,
                now
            ],
        )?;

        info!(
            "org.create_position: id={} name='{}' rate={}",
            id, name, rate_per_hour
        );
        Ok(json!({
            "success": true,
            "position": load_position(&conn, &id)?,
            "message": format!("Должность «{}» создана", name)
        }))
    }

    pub fn update_position(
        state: &AppState,
        position_id: &str,
        args: Value,
    ) -> Result<Value, ApiError> {
        let conn = state
            .db
            .lock()
            .map_err(|_| ApiError::internal("Не удалось получить доступ к базе данных"))?;

        let existing = conn
            .query_row(
                "SELECT unit_id, name, role_code, rate_per_hour, monthly_hours, headcount, description
                 FROM org_positions WHERE id = ?1",
                params![position_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, f64>(3)?,
                        row.get::<_, f64>(4)?,
                        row.get::<_, i64>(5)?,
                        row.get::<_, Option<String>>(6)?,
                    ))
                },
            )
            .optional()?;
        let (old_unit, old_name, old_code, old_rate, old_hours, old_headcount, old_desc) = existing
            .ok_or_else(|| ApiError::not_found(format!("Должность {} не найдена", position_id)))?;

        let unit_id = match args.get("unitId").and_then(|value| value.as_str()) {
            Some(value) if !value.trim().is_empty() => value.trim().to_string(),
            _ => old_unit,
        };
        if !unit_exists(&conn, &unit_id)? {
            return Err(ApiError::bad_request(format!(
                "Подразделение {} не найдено",
                unit_id
            )));
        }

        let name = if args.get("name").is_some() {
            required_name(&args, "name")?
        } else {
            old_name
        };

        let role_code = if args.get("roleCode").is_some() {
            optional_text(&args, "roleCode")
        } else {
            old_code
        };

        let rate_per_hour = match optional_f64(&args, "ratePerHour") {
            Some(value) => {
                if value < 0.0 {
                    return Err(ApiError::bad_request("Ставка не может быть отрицательной"));
                }
                value
            }
            None => old_rate,
        };

        let monthly_hours = match optional_f64(&args, "monthlyHours") {
            Some(value) => {
                if value <= 0.0 {
                    return Err(ApiError::bad_request(
                        "Норма часов в месяц должна быть больше нуля",
                    ));
                }
                value
            }
            None => old_hours,
        };

        let headcount = match args.get("headcount") {
            Some(value) => {
                let parsed = value
                    .as_i64()
                    .or_else(|| value.as_f64().map(|number| number.round() as i64));
                match parsed {
                    Some(number) if number >= 1 => number,
                    _ => {
                        return Err(ApiError::bad_request(
                            "Количество штатных единиц должно быть не меньше 1",
                        ))
                    }
                }
            }
            None => old_headcount,
        };

        let description = if args.get("description").is_some() {
            optional_text(&args, "description")
        } else {
            old_desc
        };

        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE org_positions
             SET unit_id = ?1, name = ?2, role_code = ?3, rate_per_hour = ?4,
                 monthly_hours = ?5, headcount = ?6, description = ?7, updated_at = ?8
             WHERE id = ?9",
            params![
                unit_id,
                name,
                role_code,
                rate_per_hour,
                monthly_hours,
                headcount,
                description,
                now,
                position_id
            ],
        )?;

        Ok(json!({
            "success": true,
            "position": load_position(&conn, position_id)?,
            "message": "Должность обновлена"
        }))
    }

    pub fn delete_position(state: &AppState, position_id: &str) -> Result<Value, ApiError> {
        let conn = state
            .db
            .lock()
            .map_err(|_| ApiError::internal("Не удалось получить доступ к базе данных"))?;

        if !position_exists(&conn, position_id)? {
            return Err(ApiError::not_found(format!(
                "Должность {} не найдена",
                position_id
            )));
        }

        // Очищаем ссылки assigneePositionId у элементов, сохраняя текстовую роль.
        let mut assignments: Vec<(String, String)> = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT id, properties FROM elements
                 WHERE properties IS NOT NULL AND properties LIKE '%assigneePositionId%'",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            for row in rows {
                assignments.push(row?);
            }
        }

        let mut cleared = 0usize;
        let now = Utc::now().to_rfc3339();
        for (element_id, raw_props) in assignments {
            let mut props = parse_properties(Some(&raw_props));
            let references = props
                .get("assigneePositionId")
                .and_then(|value| value.as_str())
                .map(|value| value == position_id)
                .unwrap_or(false);
            if !references {
                continue;
            }
            props.remove("assigneePositionId");
            conn.execute(
                "UPDATE elements SET properties = ?1, updated_at = ?2 WHERE id = ?3",
                params![Value::Object(props).to_string(), now, element_id],
            )?;
            cleared += 1;
        }

        conn.execute(
            "DELETE FROM org_positions WHERE id = ?1",
            params![position_id],
        )?;
        info!(
            "org.delete_position: id={} clearedAssignments={}",
            position_id, cleared
        );
        Ok(json!({
            "success": true,
            "clearedAssignments": cleared,
            "message": "Должность удалена"
        }))
    }
}
