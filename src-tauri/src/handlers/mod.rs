use crate::db::DatabasePool;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::{json, Value};
use std::fmt;

pub mod convention;

// Публичный экспорт констант пресетов для MCP и UI
pub use convention::{PRESET_BALANCED, PRESET_IDEF0, PRESET_QUICK_START, PRESET_STRICT_BPMN};
pub mod fca;
pub mod idef0;
pub mod kb;
pub mod org;
pub mod process;
pub mod registry;
pub mod settings;
pub mod templates;

#[derive(Clone)]
pub struct AppState {
    pub db: DatabasePool,
    pub kb: kb::KnowledgeHandlers,
}

/// Ошибка внутреннего UI API (`/api/*`). Сериализуется в HTTP-статус и `{ "error": "..." }`.
#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub message: String,
}

impl ApiError {
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
        }
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            message: message.into(),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: message.into(),
        }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ApiError {}

impl From<rusqlite::Error> for ApiError {
    fn from(error: rusqlite::Error) -> Self {
        Self::internal(format!("Ошибка базы данных: {}", error))
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(error: serde_json::Error) -> Self {
        Self::internal(format!("Ошибка сериализации JSON: {}", error))
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

/// Разбирает JSON-свойства элемента в объект (пустой объект при некорректном значении).
pub(crate) fn parse_properties(raw: Option<&str>) -> serde_json::Map<String, Value> {
    raw.and_then(|text| serde_json::from_str::<Value>(text).ok())
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default()
}

/// Строковое свойство из JSON-объекта (пустые строки игнорируются).
pub(crate) fn prop_string(props: &serde_json::Map<String, Value>, key: &str) -> Option<String> {
    props
        .get(key)
        .and_then(|value| value.as_str())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// Числовое свойство из JSON-объекта (поддерживает числа и числовые строки).
pub(crate) fn prop_f64(props: &serde_json::Map<String, Value>, key: &str) -> Option<f64> {
    let value = props.get(key)?;
    let number = match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().replace(',', ".").parse::<f64>().ok(),
        _ => None,
    }?;
    if number.is_finite() {
        Some(number)
    } else {
        None
    }
}

/// Является ли тип элемента задачей (для ФСА, реестра и инспектора).
pub(crate) fn is_task_element_type(element_type: &str) -> bool {
    matches!(
        element_type,
        "task" | "userTask" | "serviceTask" | "scriptTask" | "subprocess" | "callActivity"
    )
}
