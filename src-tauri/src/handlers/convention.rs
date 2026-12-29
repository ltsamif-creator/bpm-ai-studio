//! Модуль «Соглашение о моделировании» (Modeling Convention).
//!
//! Хранит проектное соглашение (правила именования, нотации, структуры,
//! оргструктуры, ФСА, компоновки и инварианты «Неутомимого аналитика»),
//! справочник пресетов и проверяет диаграмму на соответствие соглашению.

use crate::handlers::ApiError;
use crate::handlers::AppState;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

pub const PRESET_QUICK_START: &str = "quick_start";
pub const PRESET_BALANCED: &str = "balanced";
pub const PRESET_STRICT_BPMN: &str = "strict_bpmn";
pub const PRESET_IDEF0: &str = "idef0";

/// Уровень строгости проверки соглашения.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    #[default]
    Warning,
    Info,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NamingParams {
    pub language: String,
    pub process_pattern: String,
    pub task_pattern: String,
    pub event_pattern: String,
    pub gateway_pattern: String,
}

impl Default for NamingParams {
    fn default() -> Self {
        Self {
            language: "ru".to_string(),
            process_pattern: "^.*$".to_string(),
            task_pattern: "^.*$".to_string(),
            event_pattern: "^.*$".to_string(),
            gateway_pattern: "^.*$".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NotationParams {
    pub require_start_event: bool,
    pub require_end_event: bool,
    pub allowed_gateway_types: Vec<String>,
    pub forbidden_elements: Vec<String>,
}

impl Default for NotationParams {
    fn default() -> Self {
        Self {
            require_start_event: true,
            require_end_event: true,
            allowed_gateway_types: vec!["XOR".to_string(), "AND".to_string()],
            forbidden_elements: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StructureParams {
    pub max_decomposition_depth: i32,
    pub require_call_activity: bool,
    pub lane_required: bool,
}

impl Default for StructureParams {
    fn default() -> Self {
        Self {
            max_decomposition_depth: 5,
            require_call_activity: false,
            lane_required: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OrgParams {
    pub lane_must_reference_position: bool,
    pub forbid_unnamed_roles: bool,
}

impl Default for OrgParams {
    fn default() -> Self {
        Self {
            lane_must_reference_position: true,
            forbid_unnamed_roles: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FsaParams {
    pub require_function_formula: bool,
    pub require_functional_type: bool,
    pub require_significance: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LayoutParams {
    pub flow_direction: String,
    pub snap_to_grid: bool,
}

impl Default for LayoutParams {
    fn default() -> Self {
        Self {
            flow_direction: "left-to-right".to_string(),
            snap_to_grid: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InvariantsParams {
    pub enforce_competency_logic: bool,
    pub enforce_transferred_information: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ConventionParams {
    pub naming: NamingParams,
    pub notation: NotationParams,
    pub structure: StructureParams,
    pub org: OrgParams,
    pub fsa: FsaParams,
    pub layout: LayoutParams,
    pub invariants: InvariantsParams,
    pub strictness: Severity,
}

impl Default for ConventionParams {
    fn default() -> Self {
        Self {
            naming: NamingParams::default(),
            notation: NotationParams::default(),
            structure: StructureParams::default(),
            org: OrgParams::default(),
            fsa: FsaParams::default(),
            layout: LayoutParams::default(),
            invariants: InvariantsParams::default(),
            strictness: Severity::Warning,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelingConvention {
    pub id: i64,
    pub project_id: i64,
    pub name: String,
    pub description: Option<String>,
    pub is_active: bool,
    pub params: ConventionParams,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConventionPreset {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub description: Option<String>,
    pub params: ConventionParams,
}

/// Справочник обработчиков соглашения о моделировании. Методы синхронные,
/// используют соединение из `AppState` (как `OrgHandlers` и `FcaHandlers`).
pub struct ConventionHandlers;

/// Встроенные пресеты соглашения.
pub fn builtin_presets() -> Vec<ConventionPreset> {
    vec![
        ConventionPreset {
            id: 0,
            code: PRESET_QUICK_START.to_string(),
            name: "Быстрый старт".to_string(),
            description: Some(
                "Минимальные правила для быстрого черновика BPMN без избыточных требований"
                    .to_string(),
            ),
            params: ConventionParams {
                naming: NamingParams::default(),
                notation: NotationParams {
                    require_start_event: true,
                    require_end_event: true,
                    allowed_gateway_types: vec!["XOR".to_string()],
                    forbidden_elements: Vec::new(),
                },
                structure: StructureParams {
                    max_decomposition_depth: 3,
                    require_call_activity: false,
                    lane_required: false,
                },
                org: OrgParams {
                    lane_must_reference_position: false,
                    forbid_unnamed_roles: false,
                },
                fsa: FsaParams {
                    require_function_formula: false,
                    require_functional_type: false,
                    require_significance: false,
                },
                layout: LayoutParams {
                    flow_direction: "left-to-right".to_string(),
                    snap_to_grid: false,
                },
                invariants: InvariantsParams {
                    enforce_competency_logic: false,
                    enforce_transferred_information: false,
                },
                strictness: Severity::Info,
            },
        },
        ConventionPreset {
            id: 0,
            code: PRESET_BALANCED.to_string(),
            name: "Сбалансированное".to_string(),
            description: Some(
                "Баланс между гибкостью и стандартизацией: дорожки, базовые шлюзы, сетка"
                    .to_string(),
            ),
            params: ConventionParams {
                naming: NamingParams::default(),
                notation: NotationParams::default(),
                structure: StructureParams::default(),
                org: OrgParams::default(),
                fsa: FsaParams::default(),
                layout: LayoutParams::default(),
                invariants: InvariantsParams::default(),
                strictness: Severity::Warning,
            },
        },
        ConventionPreset {
            id: 0,
            code: PRESET_STRICT_BPMN.to_string(),
            name: "Строгий BPMN".to_string(),
            description: Some(
                "Полные правила BPMN 2.0, требования ФСА и инварианты «Неутомимого аналитика»"
                    .to_string(),
            ),
            params: ConventionParams {
                naming: NamingParams {
                    language: "ru".to_string(),
                    process_pattern: "^.*$".to_string(),
                    task_pattern: "^.*$".to_string(),
                    event_pattern: "^.*$".to_string(),
                    gateway_pattern: "^.*$".to_string(),
                },
                notation: NotationParams {
                    require_start_event: true,
                    require_end_event: true,
                    allowed_gateway_types: vec![
                        "XOR".to_string(),
                        "AND".to_string(),
                        "OR".to_string(),
                        "EventBased".to_string(),
                    ],
                    forbidden_elements: Vec::new(),
                },
                structure: StructureParams {
                    max_decomposition_depth: 10,
                    require_call_activity: true,
                    lane_required: true,
                },
                org: OrgParams {
                    lane_must_reference_position: true,
                    forbid_unnamed_roles: true,
                },
                fsa: FsaParams {
                    require_function_formula: true,
                    require_functional_type: true,
                    require_significance: true,
                },
                layout: LayoutParams {
                    flow_direction: "left-to-right".to_string(),
                    snap_to_grid: true,
                },
                invariants: InvariantsParams {
                    enforce_competency_logic: true,
                    enforce_transferred_information: true,
                },
                strictness: Severity::Error,
            },
        },
        ConventionPreset {
            id: 0,
            code: PRESET_IDEF0.to_string(),
            name: "IDEF0".to_string(),
            description: Some(
                "Структурированная нотация IDEF0 для системного анализа: вертикальный поток, ФСА"
                    .to_string(),
            ),
            params: ConventionParams {
                naming: NamingParams::default(),
                notation: NotationParams {
                    require_start_event: false,
                    require_end_event: false,
                    allowed_gateway_types: vec!["XOR".to_string(), "AND".to_string()],
                    forbidden_elements: Vec::new(),
                },
                structure: StructureParams {
                    max_decomposition_depth: 8,
                    require_call_activity: false,
                    lane_required: false,
                },
                org: OrgParams {
                    lane_must_reference_position: false,
                    forbid_unnamed_roles: false,
                },
                fsa: FsaParams {
                    require_function_formula: true,
                    require_functional_type: true,
                    require_significance: true,
                },
                layout: LayoutParams {
                    flow_direction: "vertical".to_string(),
                    snap_to_grid: false,
                },
                invariants: InvariantsParams {
                    enforce_competency_logic: false,
                    enforce_transferred_information: false,
                },
                strictness: Severity::Warning,
            },
        },
    ]
}

/// Параметры по умолчанию (сбалансированный пресет).
pub fn default_params() -> ConventionParams {
    builtin_presets()
        .into_iter()
        .find(|p| p.code == PRESET_BALANCED)
        .map(|p| p.params)
        .unwrap_or_default()
}

fn parse_params(raw: &str) -> ConventionParams {
    serde_json::from_str::<ConventionParams>(raw).unwrap_or_else(|_| default_params())
}

fn ensure_presets(conn: &Connection) -> Result<(), ApiError> {
    for preset in builtin_presets() {
        let params_json = serde_json::to_string(&preset.params)
            .map_err(|e| ApiError::internal(format!("Ошибка сериализации пресета: {}", e)))?;
        conn.execute(
            "INSERT OR IGNORE INTO convention_presets (code, name, description, params) VALUES (?1, ?2, ?3, ?4)",
            params! [preset.code, preset.name, preset.description, params_json],
        )
        .map_err(|e| ApiError::internal(format!("Ошибка сохранения пресета: {}", e)))?;
    }
    Ok(())
}

fn read_convention_row(conn: &Connection) -> Result<Option<ModelingConvention>, ApiError> {
    let row = conn
        .query_row(
            "SELECT id, project_id, name, description, is_active, params, updated_at
             FROM modeling_convention WHERE is_active = 1 ORDER BY id LIMIT 1",
            [],
            |row| {
                let params_json: String = row.get(5)?;
                Ok(ModelingConvention {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    name: row.get(2)?,
                    description: row.get(3)?,
                    is_active: row.get::<_, i64>(4)? != 0,
                    params: parse_params(&params_json),
                    updated_at: row.get(6).ok(),
                })
            },
        )
        .optional()
        .map_err(|e| ApiError::internal(format!("Ошибка чтения соглашения: {}", e)))?;
    Ok(row)
}

/// Возвращает активное соглашение. При отсутствии создаёт запись со сбалансированным пресетом.
pub fn ensure_convention(conn: &Connection) -> Result<ModelingConvention, ApiError> {
    ensure_presets(conn)?;
    if let Some(convention) = read_convention_row(conn)? {
        return Ok(convention);
    }
    let params = default_params();
    let params_json = serde_json::to_string(&params)
        .map_err(|e| ApiError::internal(format!("Ошибка сериализации соглашения: {}", e)))?;
    conn.execute(
        "INSERT INTO modeling_convention (project_id, name, description, is_active, params, updated_at)
         VALUES (1, 'Соглашение о моделировании', NULL, 1, ?1, datetime('now'))",
        params![params_json],
    )
    .map_err(|e| ApiError::internal(format!("Ошибка создания соглашения: {}", e)))?;
    read_convention_row(conn)?
        .ok_or_else(|| ApiError::internal("Не удалось создать соглашение о моделировании"))
}

/// Параметры активного соглашения без побочной записи в БД (для валидации).
pub fn effective_params(conn: &Connection) -> ConventionParams {
    conn.query_row(
        "SELECT params FROM modeling_convention WHERE is_active = 1 ORDER BY id LIMIT 1",
        [],
        |row| row.get::<_, String>(0),
    )
    .optional()
    .ok()
    .flatten()
    .map(|raw| parse_params(&raw))
    .unwrap_or_else(default_params)
}

fn validate_naming_patterns(params: &ConventionParams) -> Result<(), ApiError> {
    let patterns = [
        ("processPattern", &params.naming.process_pattern),
        ("taskPattern", &params.naming.task_pattern),
        ("eventPattern", &params.naming.event_pattern),
        ("gatewayPattern", &params.naming.gateway_pattern),
    ];
    for (field, pattern) in patterns {
        if pattern.trim().is_empty() {
            continue;
        }
        regex::Regex::new(pattern).map_err(|e| {
            ApiError::bad_request(format!(
                "Некорректное регулярное выражение в поле '{}': {}",
                field, e
            ))
        })?;
    }
    Ok(())
}

fn validate_params(params: &ConventionParams) -> Result<(), ApiError> {
    validate_naming_patterns(params)?;
    if params.structure.max_decomposition_depth < 1 || params.structure.max_decomposition_depth > 50
    {
        return Err(ApiError::bad_request(
            "Глубина декомпозиции должна быть в диапазоне 1–50",
        ));
    }
    let direction = params.layout.flow_direction.as_str();
    if !matches!(direction, "left-to-right" | "top-to-bottom" | "vertical") {
        return Err(ApiError::bad_request(
            "Направление потока должно быть left-to-right, top-to-bottom или vertical",
        ));
    }
    Ok(())
}

fn validate_convention_name(name: &str) -> Result<String, ApiError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(ApiError::bad_request("Укажите название соглашения"));
    }
    if trimmed.chars().count() > 200 {
        return Err(ApiError::bad_request(
            "Название соглашения не должно превышать 200 символов",
        ));
    }
    Ok(trimmed.to_string())
}

impl ConventionHandlers {
    pub fn get(state: &AppState) -> Result<Value, ApiError> {
        let conn = state.db.lock().expect("database pool poisoned");
        let convention = ensure_convention(&conn)?;
        serde_json::to_value(convention)
            .map_err(|e| ApiError::internal(format!("Ошибка сериализации соглашения: {}", e)))
    }

    pub fn list_presets(state: &AppState) -> Result<Value, ApiError> {
        let conn = state.db.lock().expect("database pool poisoned");
        ensure_presets(&conn)?;
        let mut stmt = conn
            .prepare(
                "SELECT id, code, name, description, params FROM convention_presets ORDER BY id",
            )
            .map_err(|e| ApiError::internal(format!("Ошибка чтения пресетов: {}", e)))?;
        let rows = stmt
            .query_map([], |row| {
                let raw: String = row.get(4)?;
                Ok(ConventionPreset {
                    id: row.get(0)?,
                    code: row.get(1)?,
                    name: row.get(2)?,
                    description: row.get(3)?,
                    params: parse_params(&raw),
                })
            })
            .map_err(|e| ApiError::internal(format!("Ошибка чтения пресетов: {}", e)))?;
        let mut presets = Vec::new();
        for row in rows {
            presets.push(
                row.map_err(|e| ApiError::internal(format!("Ошибка чтения пресета: {}", e)))?,
            );
        }
        Ok(json!({
            "presets": presets,
            "count": presets.len()
        }))
    }

    /// Обновляет активное соглашение. Ожидает `{ name?, description?, isActive?, params }`.
    pub fn update(state: &AppState, payload: Value) -> Result<Value, ApiError> {
        let conn = state.db.lock().expect("database pool poisoned");
        let current = ensure_convention(&conn)?;

        let name = match payload.get("name").and_then(Value::as_str) {
            Some(name) => validate_convention_name(name)?,
            None => current.name.clone(),
        };
        let description = match payload.get("description") {
            Some(Value::String(text)) => {
                let trimmed = text.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                }
            }
            Some(Value::Null) | None => current.description.clone(),
            _ => return Err(ApiError::bad_request("description должно быть строкой")),
        };
        let is_active = payload
            .get("isActive")
            .or_else(|| payload.get("is_active"))
            .and_then(Value::as_bool)
            .unwrap_or(current.is_active);

        let params = match payload.get("params") {
            Some(value) if value.is_object() => {
                serde_json::from_value::<ConventionParams>(value.clone()).map_err(|e| {
                    ApiError::bad_request(format!("Некорректные параметры соглашения: {}", e))
                })?
            }
            Some(Value::String(raw)) => {
                serde_json::from_str::<ConventionParams>(raw).map_err(|e| {
                    ApiError::bad_request(format!("Некорректные параметры соглашения: {}", e))
                })?
            }
            Some(Value::Null) | None => current.params.clone(),
            _ => {
                return Err(ApiError::bad_request(
                    "params должно быть объектом параметров соглашения",
                ))
            }
        };
        validate_params(&params)?;
        let params_json = serde_json::to_string(&params)
            .map_err(|e| ApiError::internal(format!("Ошибка сериализации параметров: {}", e)))?;

        conn.execute(
            "UPDATE modeling_convention
             SET name = ?1, description = ?2, is_active = ?3, params = ?4, updated_at = datetime('now')
             WHERE id = ?5",
            params![
                name,
                description,
                if is_active { 1i64 } else { 0i64 },
                params_json,
                current.id
            ],
        )
        .map_err(|e| ApiError::internal(format!("Ошибка обновления соглашения: {}", e)))?;

        let updated = ensure_convention(&conn)?;
        let mut value = serde_json::to_value(updated)
            .map_err(|e| ApiError::internal(format!("Ошибка сериализации соглашения: {}", e)))?;
        if let Some(object) = value.as_object_mut() {
            object.insert("message".to_string(), json!("Соглашение сохранено"));
        }
        Ok(value)
    }

    /// Применяет пресет к активному соглашению. Ожидает `{ code }` или `{ presetId }`.
    pub fn apply_preset(state: &AppState, payload: Value) -> Result<Value, ApiError> {
        let conn = state.db.lock().expect("database pool poisoned");
        ensure_presets(&conn)?;
        let current = ensure_convention(&conn)?;

        let preset = if let Some(code) = payload
            .get("code")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            let preset = conn
                .query_row(
                    "SELECT id, code, name, description, params FROM convention_presets WHERE code = ?1",
                    params![code],
                    |row| {
                        let raw: String = row.get(4)?;
                        Ok(ConventionPreset {
                            id: row.get(0)?,
                            code: row.get(1)?,
                            name: row.get(2)?,
                            description: row.get(3)?,
                            params: parse_params(&raw),
                        })
                    },
                )
                .optional()
                .map_err(|e| ApiError::internal(format!("Ошибка чтения пресета: {}", e)))?;
            preset.ok_or_else(|| ApiError::not_found(format!("Пресет '{}' не найден", code)))?
        } else if let Some(id) = payload.get("presetId").and_then(Value::as_i64) {
            let preset = conn
                .query_row(
                    "SELECT id, code, name, description, params FROM convention_presets WHERE id = ?1",
                    params![id],
                    |row| {
                        let raw: String = row.get(4)?;
                        Ok(ConventionPreset {
                            id: row.get(0)?,
                            code: row.get(1)?,
                            name: row.get(2)?,
                            description: row.get(3)?,
                            params: parse_params(&raw),
                        })
                    },
                )
                .optional()
                .map_err(|e| ApiError::internal(format!("Ошибка чтения пресета: {}", e)))?;
            preset.ok_or_else(|| ApiError::not_found(format!("Пресет с id {} не найден", id)))?
        } else {
            return Err(ApiError::bad_request("Укажите code или presetId пресета"));
        };

        let params_json = serde_json::to_string(&preset.params)
            .map_err(|e| ApiError::internal(format!("Ошибка сериализации параметров: {}", e)))?;
        let name = if current.name.trim().is_empty() {
            "Соглашение о моделировании".to_string()
        } else {
            current.name.clone()
        };
        conn.execute(
            "UPDATE modeling_convention
             SET name = ?1, description = ?2, params = ?3, updated_at = datetime('now')
             WHERE id = ?4",
            params![name, preset.description, params_json, current.id],
        )
        .map_err(|e| ApiError::internal(format!("Ошибка применения пресета: {}", e)))?;

        let updated = ensure_convention(&conn)?;
        let mut value = serde_json::to_value(updated)
            .map_err(|e| ApiError::internal(format!("Ошибка сериализации соглашения: {}", e)))?;
        if let Some(object) = value.as_object_mut() {
            object.insert(
                "message".to_string(),
                json!(format!("Применён пресет «{}»", preset.name)),
            );
            object.insert("presetCode".to_string(), json!(preset.code));
        }
        Ok(value)
    }
}

// ==========================================================================
//              Проверка диаграммы на соответствие соглашению
// ==========================================================================

fn element_type(element: &Value) -> &str {
    element
        .get("elementType")
        .and_then(Value::as_str)
        .unwrap_or("")
}

fn element_name(element: &Value) -> &str {
    element.get("name").and_then(Value::as_str).unwrap_or("")
}

fn element_id(element: &Value) -> &str {
    element.get("id").and_then(Value::as_str).unwrap_or("")
}

fn element_props(element: &Value) -> Map<String, Value> {
    element
        .get("properties")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

fn prop_non_empty(props: &Map<String, Value>, key: &str) -> bool {
    match props.get(key) {
        Some(Value::String(text)) => !text.trim().is_empty(),
        Some(Value::Null) | None => false,
        Some(Value::Number(_)) | Some(Value::Bool(_)) => true,
        Some(_) => false,
    }
}

fn is_task_type(etype: &str) -> bool {
    matches!(
        etype,
        "task" | "userTask" | "serviceTask" | "scriptTask" | "subprocess" | "callActivity"
    )
}

fn is_event_type(etype: &str) -> bool {
    matches!(
        etype,
        "startEvent" | "endEvent" | "intermediateEvent" | "boundaryEvent"
    )
}

fn is_gateway_type(etype: &str) -> bool {
    etype.contains("gateway") || etype == "gateway"
}

fn gateway_kind(etype: &str) -> &'static str {
    match etype {
        "parallelGateway" => "AND",
        "inclusiveGateway" => "OR",
        "eventBasedGateway" => "EventBased",
        _ => "XOR",
    }
}

fn make_violation(
    element: Option<&Value>,
    fallback_type: &str,
    rule: &str,
    message: String,
    severity: &str,
) -> Value {
    json!({
        "source": "convention",
        "rule": rule,
        "elementId": element.map(element_id),
        "elementType": element.map(element_type).unwrap_or(fallback_type),
        "message": message,
        "severity": severity,
    })
}

/// Проверяет диаграмму по активному соглашению. Возвращает список нарушений:
/// `{ source, rule, elementId, elementType, message, severity }`.
/// Уровень строгости правил соглашения берётся из `params.strictness`,
/// нарушения инвариантов «Неутомимого аналитика» всегда имеют `error`,
/// замечания по компоновке — `info`.
pub fn check_diagram(
    conn: &Connection,
    elements: &[Value],
    flows: &[Value],
) -> (String, String, Vec<Value>) {
    let convention_name: String = conn
        .query_row(
            "SELECT name FROM modeling_convention WHERE is_active = 1 ORDER BY id LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .ok()
        .flatten()
        .unwrap_or_else(|| "Соглашение о моделировании".to_string());
    let params = effective_params(conn);
    let base_severity = params.strictness.as_str().to_string();
    let mut violations: Vec<Value> = Vec::new();

    let mut incoming: HashMap<&str, usize> = HashMap::new();
    let mut outgoing: HashMap<&str, usize> = HashMap::new();
    for flow in flows {
        let src = flow.get("sourceId").and_then(Value::as_str).unwrap_or("");
        let tgt = flow.get("targetId").and_then(Value::as_str).unwrap_or("");
        *outgoing.entry(src).or_insert(0) += 1;
        *incoming.entry(tgt).or_insert(0) += 1;
    }
    let ids: Vec<&str> = elements.iter().map(element_id).collect();

    // Именование
    let patterns = [
        ("naming.task", &params.naming.task_pattern),
        ("naming.event", &params.naming.event_pattern),
        ("naming.gateway", &params.naming.gateway_pattern),
    ];
    for (rule, pattern) in patterns {
        if pattern.trim().is_empty() || pattern.trim() == "^.*$" {
            continue;
        }
        let Ok(regex) = regex::Regex::new(pattern) else {
            continue;
        };
        for element in elements {
            let etype = element_type(element);
            let applies = match rule {
                "naming.task" => is_task_type(etype),
                "naming.event" => is_event_type(etype),
                "naming.gateway" => is_gateway_type(etype),
                _ => false,
            };
            if !applies {
                continue;
            }
            let name = element_name(element);
            if !regex.is_match(name) {
                violations.push(make_violation(
                    Some(element),
                    etype,
                    rule,
                    format!(
                        "Имя элемента «{}» не соответствует шаблону соглашения «{}»",
                        name, pattern
                    ),
                    &base_severity,
                ));
            }
        }
    }

    // Нотация: запрещённые элементы
    for element in elements {
        let etype = element_type(element);
        let forbidden = params
            .notation
            .forbidden_elements
            .iter()
            .any(|item| item.eq_ignore_ascii_case(etype));
        if forbidden {
            violations.push(make_violation(
                Some(element),
                etype,
                "notation.forbiddenElements",
                format!(
                    "Элемент «{}» ({}) запрещён соглашением о моделировании",
                    element_name(element),
                    etype
                ),
                &base_severity,
            ));
        }
    }

    // Нотация: допустимые типы шлюзов
    if !params.notation.allowed_gateway_types.is_empty() {
        let allowed: Vec<String> = params
            .notation
            .allowed_gateway_types
            .iter()
            .map(|value| value.trim().to_ascii_lowercase())
            .collect();
        for element in elements {
            let etype = element_type(element);
            if !is_gateway_type(etype) {
                continue;
            }
            let kind = gateway_kind(etype);
            if !allowed
                .iter()
                .any(|item| item == &kind.to_ascii_lowercase())
            {
                violations.push(make_violation(
                    Some(element),
                    etype,
                    "notation.allowedGatewayTypes",
                    format!(
                        "Тип шлюза {} не входит в список допустимых по соглашению",
                        kind
                    ),
                    &base_severity,
                ));
            }
        }
    }

    // Нотация: обязательность start/end
    if params.notation.require_start_event
        && !elements.iter().any(|e| element_type(e) == "startEvent")
    {
        violations.push(make_violation(
            None,
            "process",
            "notation.requireStartEvent",
            "По соглашению процесс должен содержать начальное событие (startEvent)".to_string(),
            &base_severity,
        ));
    }
    if params.notation.require_end_event && !elements.iter().any(|e| element_type(e) == "endEvent")
    {
        violations.push(make_violation(
            None,
            "process",
            "notation.requireEndEvent",
            "По соглашению процесс должен содержать конечное событие (endEvent)".to_string(),
            &base_severity,
        ));
    }

    // Структура: обязательные дорожки
    if params.structure.lane_required
        && !elements
            .iter()
            .any(|e| matches!(element_type(e), "lane" | "pool"))
    {
        violations.push(make_violation(
            None,
            "process",
            "structure.laneRequired",
            "По соглашению процесс должен быть размещён в дорожках/пулах".to_string(),
            &base_severity,
        ));
    }

    // Структура: требование callActivity для крупных процессов
    let task_count = elements
        .iter()
        .filter(|e| is_task_type(element_type(e)))
        .count();
    if params.structure.require_call_activity
        && task_count > 5
        && !elements.iter().any(|e| element_type(e) == "callActivity")
    {
        violations.push(make_violation(
            None,
            "process",
            "structure.requireCallActivity",
            format!(
                "Процесс содержит {} задач — по соглашению рекомендуется декомпозиция через callActivity",
                task_count
            ),
            &base_severity,
        ));
    }

    // Оргструктура: роли задач
    for element in elements {
        let etype = element_type(element);
        if !is_task_type(etype) {
            continue;
        }
        let props = element_props(element);
        let has_role =
            prop_non_empty(&props, "role") || prop_non_empty(&props, "assigneePositionId");
        if params.org.forbid_unnamed_roles && !has_role {
            violations.push(make_violation(
                Some(element),
                etype,
                "org.forbidUnnamedRoles",
                format!(
                    "Задача «{}» не назначена роли или должности",
                    element_name(element)
                ),
                &base_severity,
            ));
        }
    }
    if params.org.lane_must_reference_position {
        for element in elements {
            if element_type(element) != "lane" {
                continue;
            }
            let props = element_props(element);
            if !prop_non_empty(&props, "assigneePositionId") && !prop_non_empty(&props, "role") {
                violations.push(make_violation(
                    Some(element),
                    "lane",
                    "org.laneMustReferencePosition",
                    format!(
                        "Дорожка «{}» не ссылается на должность или роль",
                        element_name(element)
                    ),
                    &base_severity,
                ));
            }
        }
    }

    // ФСА
    for element in elements {
        let etype = element_type(element);
        if !is_task_type(etype) {
            continue;
        }
        let props = element_props(element);
        if params.fsa.require_function_formula && !prop_non_empty(&props, "functionFormula") {
            violations.push(make_violation(
                Some(element),
                etype,
                "fsa.requireFunctionFormula",
                format!(
                    "Для задачи «{}» не задана формула функции (глагол + существительное)",
                    element_name(element)
                ),
                &base_severity,
            ));
        }
        if params.fsa.require_functional_type && !prop_non_empty(&props, "functionalType") {
            violations.push(make_violation(
                Some(element),
                etype,
                "fsa.requireFunctionalType",
                format!(
                    "Для задачи «{}» не указан тип функции (main/auxiliary/excessive/missing)",
                    element_name(element)
                ),
                &base_severity,
            ));
        }
        if params.fsa.require_significance && !prop_non_empty(&props, "significance") {
            violations.push(make_violation(
                Some(element),
                etype,
                "fsa.requireSignificance",
                format!(
                    "Для задачи «{}» не задана значимость функции (0–10)",
                    element_name(element)
                ),
                &base_severity,
            ));
        }
    }

    // Компоновка: привязка к сетке (информационные замечания)
    if params.layout.snap_to_grid {
        for element in elements {
            let etype = element_type(element);
            if matches!(etype, "pool" | "lane" | "annotation" | "group") {
                continue;
            }
            let x = element.get("x").and_then(Value::as_f64).unwrap_or(0.0);
            let y = element.get("y").and_then(Value::as_f64).unwrap_or(0.0);
            if (x % 10.0).abs() > 0.001 || (y % 10.0).abs() > 0.001 {
                violations.push(make_violation(
                    Some(element),
                    etype,
                    "layout.snapToGrid",
                    format!(
                        "Элемент «{}» не выровнен по сетке 10 px",
                        element_name(element)
                    ),
                    "info",
                ));
            }
        }
    }

    // Инварианты «Неутомимого аналитика» — всегда severity = error
    if params.invariants.enforce_competency_logic {
        for element in elements {
            let etype = element_type(element);
            if !is_task_type(etype) {
                continue;
            }
            let props = element_props(element);
            let has_role =
                prop_non_empty(&props, "role") || prop_non_empty(&props, "assigneePositionId");
            if !has_role {
                violations.push(make_violation(
                    Some(element),
                    etype,
                    "invariants.competencyLogic",
                    format!(
                        "Нарушение инварианта компетенций: задача «{}» не назначена роли или должности",
                        element_name(element)
                    ),
                    "error",
                ));
            }
            if let Some(position_id) = props
                .get("assigneePositionId")
                .and_then(Value::as_str)
                .filter(|value| !value.trim().is_empty())
            {
                let exists: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM org_positions WHERE id = ?1",
                        params![position_id],
                        |row| row.get(0),
                    )
                    .unwrap_or(0);
                if exists == 0 {
                    violations.push(make_violation(
                        Some(element),
                        etype,
                        "invariants.competencyLogic",
                        format!(
                            "Нарушение инварианта компетенций: должность '{}' задачи «{}» не найдена в оргструктуре",
                            position_id,
                            element_name(element)
                        ),
                        "error",
                    ));
                }
            }
        }
    }
    if params.invariants.enforce_transferred_information {
        for element in elements {
            let etype = element_type(element);
            if !is_task_type(etype) {
                continue;
            }
            let id = element_id(element);
            let inc = *incoming.get(id).unwrap_or(&0);
            let out = *outgoing.get(id).unwrap_or(&0);
            if inc == 0 || out == 0 {
                violations.push(make_violation(
                    Some(element),
                    etype,
                    "invariants.transferredInformation",
                    format!(
                        "Нарушение инварианта передаваемой информации: цепочка входов/выходов задачи «{}» разорвана",
                        element_name(element)
                    ),
                    "error",
                ));
            }
        }
        for flow in flows {
            let src = flow.get("sourceId").and_then(Value::as_str).unwrap_or("");
            let tgt = flow.get("targetId").and_then(Value::as_str).unwrap_or("");
            if !ids.contains(&src) || !ids.contains(&tgt) {
                violations.push(json!({
                    "source": "convention",
                    "rule": "invariants.transferredInformation",
                    "elementId": flow.get("id").and_then(Value::as_str),
                    "elementType": "sequenceFlow",
                    "message": "Нарушение инварианта передаваемой информации: поток ссылается на несуществующий элемент",
                    "severity": "error",
                }));
            }
        }
    }

    (
        convention_name,
        params.strictness.as_str().to_string(),
        violations,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_presets_cover_required_codes() {
        let codes: Vec<String> = builtin_presets().into_iter().map(|p| p.code).collect();
        assert_eq!(
            codes,
            vec![
                PRESET_QUICK_START,
                PRESET_BALANCED,
                PRESET_STRICT_BPMN,
                PRESET_IDEF0
            ]
        );
    }

    #[test]
    fn default_params_are_balanced() {
        let params = default_params();
        assert_eq!(params.strictness, Severity::Warning);
        assert_eq!(params.allowed_gateway_count(), 2);
    }

    trait GatewayCount {
        fn allowed_gateway_count(&self) -> usize;
    }
    impl GatewayCount for ConventionParams {
        fn allowed_gateway_count(&self) -> usize {
            self.notation.allowed_gateway_types.len()
        }
    }
}
