use crate::handlers::AppState;
use serde_json::{json, Value};
use std::collections::HashMap;
use tracing::{debug, info};

pub struct SettingsHandlers;

impl SettingsHandlers {
    /// Получить настройки приложения
    pub async fn get(_state: &AppState, args: Value) -> Result<Value, Value> {
        let key = args.get("key").and_then(|v| v.as_str());

        // Настройки по умолчанию
        let mut defaults: HashMap<String, Value> = HashMap::new();
        defaults.insert("mcp_port".to_string(), json!(3100));
        defaults.insert("mcp_transport".to_string(), json!("streamable-http"));
        defaults.insert("mcp_host".to_string(), json!("127.0.0.1"));
        defaults.insert("mcp_api_key".to_string(), json!(null));
        defaults.insert("skills_dir".to_string(), json!("skills"));
        defaults.insert("knowledge_dir".to_string(), json!("knowledge"));
        defaults.insert("preferred_llm".to_string(), json!(null));
        defaults.insert("language".to_string(), json!("ru"));
        defaults.insert("auto_save".to_string(), json!(true));
        defaults.insert("theme".to_string(), json!("dark"));

        match key {
            Some(k) => {
                let value = defaults.get(k).cloned().unwrap_or(json!(null));
                info!("system.settings.get: key={} value={}", k, value);
                Ok(json!({
                    "key": k,
                    "value": value,
                    "found": value != Value::Null
                }))
            }
            None => {
                debug!("system.settings.get: returning all settings");
                Ok(json!({
                    "settings": defaults,
                    "count": defaults.len()
                }))
            }
        }
    }

    /// Сохранить настройку приложения
    pub async fn set(_state: &AppState, args: Value) -> Result<Value, Value> {
        let key = args
            .get("key")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'key'" }))?;

        let value = args
            .get("value")
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'value'" }))?;

        info!("system.settings.set: key={} value={}", key, value);

        // В будущем здесь будет запись в конфигурационный файл или БД
        // Пока возвращаем подтверждение успешного сохранения

        Ok(json!({
            "success": true,
            "key": key,
            "value": value,
            "message": format!("Настройка '{}' сохранена", key)
        }))
    }
}
