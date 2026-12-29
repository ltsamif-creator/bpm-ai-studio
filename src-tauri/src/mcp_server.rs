use crate::handlers::convention::ConventionHandlers;
use crate::handlers::fca::FcaHandlers;
use crate::handlers::idef0::Idef0Handlers;
use crate::handlers::kb::KnowledgeHandlers;
use crate::handlers::org::OrgHandlers;
use crate::handlers::process::ProcessHandlers;
use crate::handlers::settings::SettingsHandlers;
use crate::handlers::templates::TemplatesHandlers;
use crate::handlers::{ApiError, AppState};
use serde_json::{json, Value};
use std::sync::Arc;
use tracing::{debug, info};

const PROTOCOL_VERSION: &str = "2025-03-26";
const SERVER_NAME: &str = "bpm-ai-studio";
const SERVER_VERSION: &str = "0.1.0";

/// Преобразует ошибку UI-API (`ApiError`) в JSON-RPC/MCP-ошибку инструмента.
fn api_result_to_mcp(result: Result<Value, ApiError>) -> Result<Value, Value> {
    result.map_err(|error| {
        let code = if error.status.is_client_error() {
            -32602
        } else {
            -32603
        };
        json!({ "code": code, "message": error.message })
    })
}

/// Извлекает строковый идентификатор из аргументов MCP-инструмента.
fn take_id(mut args: Value, key: &str) -> Result<(String, Value), Value> {
    let value = args
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .ok_or_else(|| json!({ "code": -32602, "message": format!("Missing '{}'", key) }))?;
    if let Some(object) = args.as_object_mut() {
        object.remove(key);
    }
    Ok((value, args))
}

/// MCP инструменты, доступные агентам
fn mcp_tools() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "process.create",
            description: "Создаёт новый процесс: BPMN 2.0 (по умолчанию) или IDEF0 (контекстная диаграмма A0 с ICOM).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Название процесса" },
                    "type": {
                        "type": "string",
                        "enum": ["bpmn", "idef0"],
                        "default": "bpmn",
                        "description": "Тип диаграммы: BPMN 2.0 или IDEF0"
                    },
                    "bpmn_xml": { "type": "string", "description": "Опциональный существующий BPMN 2.0 XML для импорта (только для type = bpmn)" },
                    "inputs": { "type": "array", "items": { "type": "string" }, "description": "IDEF0 (A0): входы (I)" },
                    "outputs": { "type": "array", "items": { "type": "string" }, "description": "IDEF0 (A0): выходы (O)" },
                    "controls": { "type": "array", "items": { "type": "string" }, "description": "IDEF0 (A0): управление (C)" },
                    "mechanisms": { "type": "array", "items": { "type": "string" }, "description": "IDEF0 (A0): механизмы (M)" }
                },
                "required": []
            }),
        },
        ToolDefinition {
            name: "process.open",
            description: "Открывает существующую диаграмму по diagramId или по пути к файлу (filePath).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "diagramId": { "type": "string", "description": "Идентификатор диаграммы" },
                    "filePath": { "type": "string", "description": "Путь к файлу проекта (альтернатива diagramId)" }
                },
                "required": []
            }),
        },
        ToolDefinition {
            name: "process.save",
            description: "Сохраняет диаграмму в файл (локально).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "diagramId": { "type": "string" },
                    "filePath": { "type": "string", "description": "Путь к файлу для сохранения" }
                },
                "required": ["diagramId"]
            }),
        },
        ToolDefinition {
            name: "process.export_xml",
            description: "Экспортирует текущую диаграмму в BPMN 2.0 XML строку.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "diagramId": { "type": "string" }
                },
                "required": ["diagramId"]
            }),
        },
        ToolDefinition {
            name: "process.import_xml",
            description: "Импортирует BPMN 2.0 XML в новую диаграмму.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "xml": { "type": "string", "description": "BPMN 2.0 XML строка" }
                },
                "required": ["xml"]
            }),
        },
        ToolDefinition {
            name: "process.add_element",
            description: "Добавляет один элемент на холст (в диаграмму).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "diagramId": { "type": "string" },
                    "elementType": {
                        "type": "string",
                        "description": "Тип элемента BPMN 2.0",
                        "enum": ["startEvent", "endEvent", "task", "serviceTask", "userTask", "scriptTask", "gateway", "exclusiveGateway", "parallelGateway", "inclusiveGateway", "intermediateEvent", "boundaryEvent", "subprocess", "callActivity", "pool", "lane", "annotation", "group"]
                    },
                    "name": { "type": "string", "description": "Название элемента" },
                    "x": { "type": "number", "description": "Координата X" },
                    "y": { "type": "number", "description": "Координата Y" },
                    "width": { "type": "number", "description": "Ширина элемента (по умолчанию 100)" },
                    "height": { "type": "number", "description": "Высота элемента (по умолчанию 60)" },
                    "parentId": { "type": "string", "description": "ID родительского элемента (для subprocess, lane)" },
                    "properties": { "type": "object", "description": "BPMN-специфичные атрибуты (conditionExpression, taskType, role и т.д.)" }
                },
                "required": ["diagramId", "elementType", "x", "y"]
            }),
        },
        ToolDefinition {
            name: "process.connect",
            description: "Соединяет два элемента последовательным потоком (sequenceFlow).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "diagramId": { "type": "string" },
                    "sourceId": { "type": "string" },
                    "targetId": { "type": "string" },
                    "flowType": { "type": "string", "enum": ["sequenceFlow", "messageFlow"], "description": "Тип потока (по умолчанию sequenceFlow)" },
                    "conditionExpression": { "type": "string", "description": "Условие перехода (для exclusiveGateway)" },
                    "waypoints": {
                        "type": "array",
                        "description": "Точки изгиба линии",
                        "items": { "type": "object", "properties": { "x": { "type": "number" }, "y": { "type": "number" } } }
                    }
                },
                "required": ["diagramId", "sourceId", "targetId"]
            }),
        },
        ToolDefinition {
            name: "process.update_element",
            description: "Частичное обновление свойств элемента.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "diagramId": { "type": "string" },
                    "elementId": { "type": "string" },
                    "patch": {
                        "type": "object",
                        "description": "Поля для обновления: name, x, y, width, height, properties"
                    }
                },
                "required": ["diagramId", "elementId", "patch"]
            }),
        },
        ToolDefinition {
            name: "process.delete_element",
            description: "Удаляет элемент и все связанные с ним потоки.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "diagramId": { "type": "string" },
                    "elementId": { "type": "string" }
                },
                "required": ["diagramId", "elementId"]
            }),
        },
        ToolDefinition {
            name: "process.clone_element",
            description: "Клонирует элемент с возможностью смещения позиции.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "diagramId": { "type": "string" },
                    "sourceId": { "type": "string" },
                    "name": { "type": "string", "description": "Новое имя клона (опционально)" },
                    "x": { "type": "number", "description": "Координата X клона (по умолчанию source.x + 20)" },
                    "y": { "type": "number", "description": "Координата Y клона (по умолчанию source.y + 20)" },
                    "deep": { "type": "boolean", "description": "Глубокое клонирование (включая вложенные элементы)" }
                },
                "required": ["diagramId", "sourceId"]
            }),
        },
        ToolDefinition {
            name: "process.get_diagram",
            description: "Возвращает полную модель диаграммы (элементы, потоки, пулы, дорожки).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "diagramId": { "type": "string" }
                },
                "required": ["diagramId"]
            }),
        },
        ToolDefinition {
            name: "process.validate",
            description: "Статическая проверка корректности BPMN-диаграммы.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "diagramId": { "type": "string" },
                    "severity": { "type": "string", "enum": ["error", "warning", "all"], "description": "Уровень проверки (по умолчанию all)" }
                },
                "required": ["diagramId"]
            }),
        },
        ToolDefinition {
            name: "process.analyze",
            description: "ИИ-анализ диаграммы: узкие места, уточняющие вопросы, предложения по улучшению (по методологии BPM CBOK).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "diagramId": { "type": "string" },
                    "depth": { "type": "string", "enum": ["basic", "full"], "description": "Глубина анализа (по умолчанию basic)" }
                },
                "required": ["diagramId"]
            }),
        },
        ToolDefinition {
            name: "knowledge_base.search",
            description: "Поиск по статьям базы знаний BPM CBOK (методология, анализ, моделирование, принципы проектирования). Возвращает отрывки статей с оценкой релевантности.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Поисковый запрос (ключевые слова, теги, название статьи)" },
                    "limit": { "type": "number", "description": "Максимальное количество результатов (по умолчанию 5)" }
                },
                "required": ["query"]
            }),
        },
        ToolDefinition {
            name: "idef0.build_a0",
            description: "Создать контекстную диаграмму IDEF0 A0 (ICOM: входы, выходы, управление, механизмы).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "projectId": { "type": "string", "description": "Идентификатор проекта" },
                    "name": { "type": "string", "description": "Название функции A0" },
                    "inputs": { "type": "array", "items": { "type": "string" }, "description": "Список входов" },
                    "outputs": { "type": "array", "items": { "type": "string" }, "description": "Список выходов" },
                    "controls": { "type": "array", "items": { "type": "string" }, "description": "Список элементов управления" },
                    "mechanisms": { "type": "array", "items": { "type": "string" }, "description": "Список механизмов" }
                },
                "required": ["projectId", "name"]
            }),
        },
        ToolDefinition {
            name: "idef0.refine",
            description: "Декомпозировать функцию IDEF0 на дочернюю диаграмму (A0 → A1 → A2 → …).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "parentDiagramId": { "type": "string", "description": "Идентификатор родительской диаграммы" },
                    "functionId": { "type": "string", "description": "Идентификатор функции для декомпозиции" }
                },
                "required": ["parentDiagramId", "functionId"]
            }),
        },
        ToolDefinition {
            name: "idef0.link_to_bpmn",
            description: "Связать функцию IDEF0 с BPMN-процессом.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "functionId": { "type": "string", "description": "Идентификатор функции IDEF0" },
                    "processId": { "type": "string", "description": "Идентификатор BPMN-процесса" }
                },
                "required": ["functionId", "processId"]
            }),
        },
        ToolDefinition {
            name: "templates.list",
            description: "Список доступных шаблонов процессов (SCOR, APQC PCF, цепочка ценности Портера, SIPOC, O2C, P2P).",
            input_schema: json!({
                "type": "object",
                "properties": {}
            }),
        },
        ToolDefinition {
            name: "templates.apply",
            description: "Применить шаблон процесса к проекту (создаёт диаграмму на основе шаблона).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "templateId": { "type": "string", "description": "Идентификатор шаблона" },
                    "projectId": { "type": "string", "description": "Идентификатор проекта" }
                },
                "required": ["templateId", "projectId"]
            }),
        },
        ToolDefinition {
            name: "org.get_structure",
            description: "Возвращает оргструктуру: подразделения и должности со ставками, нормами часов и штатом (для ФСА).",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "required": []
            }),
        },
        ToolDefinition {
            name: "org.create_unit",
            description: "Создаёт подразделение в оргструктуре.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Название подразделения" },
                    "parentId": { "type": "string", "description": "ID родительского подразделения (опционально)" },
                    "description": { "type": "string", "description": "Описание подразделения" }
                },
                "required": ["name"]
            }),
        },
        ToolDefinition {
            name: "org.update_unit",
            description: "Изменяет подразделение оргструктуры: название, родителя или описание.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "ID подразделения" },
                    "name": { "type": "string", "description": "Новое название" },
                    "parentId": { "type": ["string", "null"], "description": "ID родительского подразделения (null — корневое)" },
                    "description": { "type": ["string", "null"], "description": "Описание" }
                },
                "required": ["id"]
            }),
        },
        ToolDefinition {
            name: "org.delete_unit",
            description: "Удаляет пустое подразделение (без дочерних подразделений и должностей).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "ID подразделения" }
                },
                "required": ["id"]
            }),
        },
        ToolDefinition {
            name: "org.create_position",
            description: "Создаёт должность со ставкой (₽/час), нормой часов и штатом для расчёта ФСА.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "unitId": { "type": "string", "description": "ID подразделения" },
                    "name": { "type": "string", "description": "Название должности" },
                    "roleCode": { "type": "string", "description": "Код роли для сопоставления с properties.role задачи" },
                    "ratePerHour": { "type": "number", "description": "Ставка затрат, ₽/час" },
                    "monthlyHours": { "type": "number", "description": "Норма часов в месяц (по умолчанию 160)" },
                    "headcount": { "type": "integer", "description": "Штатных единиц (по умолчанию 1)" },
                    "description": { "type": "string", "description": "Описание должности" }
                },
                "required": ["unitId", "name", "ratePerHour"]
            }),
        },
        ToolDefinition {
            name: "org.update_position",
            description: "Изменяет должность оргструктуры: подразделение, название, код роли, ставку, норму часов, штат, описание.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "ID должности" },
                    "unitId": { "type": "string", "description": "ID подразделения" },
                    "name": { "type": "string", "description": "Название должности" },
                    "roleCode": { "type": ["string", "null"], "description": "Код роли" },
                    "ratePerHour": { "type": "number", "description": "Ставка затрат, ₽/час" },
                    "monthlyHours": { "type": "number", "description": "Норма часов в месяц" },
                    "headcount": { "type": "integer", "description": "Штатных единиц" },
                    "description": { "type": ["string", "null"], "description": "Описание" }
                },
                "required": ["id"]
            }),
        },
        ToolDefinition {
            name: "org.delete_position",
            description: "Удаляет должность и очищает её назначения (assigneePositionId) у задач.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "ID должности" }
                },
                "required": ["id"]
            }),
        },
        ToolDefinition {
            name: "fca.set_params",
            description: "Сохраняет параметры ФСА процесса: частоту запусков в месяц и признак свёртки дочерних процессов.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "diagramId": { "type": "string", "description": "ID диаграммы (процесса)" },
                    "frequencyMonth": { "type": "number", "description": "Частота запусков в месяц (> 0)" },
                    "includeChildren": { "type": "boolean", "description": "Учитывать затраты дочерних процессов (calledDiagramId)" }
                },
                "required": ["diagramId"]
            }),
        },
        ToolDefinition {
            name: "fca.report",
            description: "Функционально-стоимостной анализ (ФСА/ABC, BPM CBOK гл. 7): стоимость и трудоёмкость по задачам, должностям, подразделениям и типам ценности, функциональная модель (functionFormula, functionalType, significance), доли Ci/Fi, коэффициент Ci−Fi, проблемные зоны и рекомендации.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "diagramId": { "type": "string", "description": "ID диаграммы (процесса)" }
                },
                "required": ["diagramId"]
            }),
        },
        ToolDefinition {
            name: "convention.get",
            description: "Возвращает активное соглашение о моделировании проекта: правила именования, нотации, структуры, оргструктуры, ФСА, компоновки и инварианты «Неутомимого аналитика» (params, strictness).",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "required": []
            }),
        },
        ToolDefinition {
            name: "convention.list_presets",
            description: "Возвращает список встроенных пресетов соглашения о моделировании (quick_start, balanced, strict_bpmn, idef0) с их параметрами.",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "required": []
            }),
        },
        ToolDefinition {
            name: "system.settings.get",
            description: "Чтение настроек приложения (порт MCP, язык, директория скилов и т.д.).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "key": { "type": "string", "description": "Ключ настройки (опционально, если не указан — возвращаются все настройки)" }
                },
                "required": []
            }),
        },
        ToolDefinition {
            name: "system.settings.set",
            description: "Запись настройки приложения.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "key": { "type": "string", "description": "Ключ настройки" },
                    "value": { "description": "Значение настройки" }
                },
                "required": ["key", "value"]
            }),
        },
        ToolDefinition {
            name: "system.status",
            description: "Возвращает статус приложения, версию и список открытых диаграмм.",
            input_schema: json!({
                "type": "object",
                "properties": {}
            }),
        },
    ]
}

struct ToolDefinition {
    name: &'static str,
    description: &'static str,
    input_schema: Value,
}

pub struct McpServer {
    state: Arc<AppState>,
}

impl McpServer {
    pub fn new(state: Arc<AppState>) -> Self {
        Self { state }
    }

    pub async fn handle_request(&self, request: Value) -> Value {
        let jsonrpc = request
            .get("jsonrpc")
            .and_then(|v| v.as_str())
            .unwrap_or("2.0");
        let id = request.get("id").cloned();

        let method = match request.get("method").and_then(|v| v.as_str()) {
            Some(m) => m.to_string(),
            None => return self.error_response(id, -32600, "Invalid Request", None),
        };

        let params = request.get("params").cloned().unwrap_or(json!({}));

        let result: Result<Value, Value> = match method.as_str() {
            "initialize" => self.handle_initialize(params),
            "initialized" => {
                // уведомление, не требует ответа
                return json!({});
            }
            "tools/list" => self.handle_tools_list(),
            "tools/call" => self.handle_tools_call(params).await,
            _ => Err(self.make_error(-32601, "Method not found")),
        };

        match result {
            Ok(res) => json!({
                "jsonrpc": jsonrpc,
                "id": id,
                "result": res
            }),
            Err(err) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": err
            }),
        }
    }

    fn handle_initialize(&self, _params: Value) -> Result<Value, Value> {
        info!("MCP initialize called");
        Ok(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {
                "tools": {}
            },
            "serverInfo": {
                "name": SERVER_NAME,
                "version": SERVER_VERSION
            }
        }))
    }

    fn handle_tools_list(&self) -> Result<Value, Value> {
        let tools: Vec<Value> = mcp_tools()
            .iter()
            .map(|t| {
                json!({
                    "name": t.name,
                    "description": t.description,
                    "inputSchema": t.input_schema
                })
            })
            .collect();
        Ok(json!({ "tools": tools }))
    }

    async fn handle_tools_call(&self, params: Value) -> Result<Value, Value> {
        let tool_name = params
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| self.make_error(-32602, "Missing 'name' parameter"))?;

        let arguments = params.get("arguments").cloned().unwrap_or(json!({}));

        debug!("MCP tool call: {} with args: {:?}", tool_name, arguments);

        match tool_name {
            "process.create" => ProcessHandlers::create(&self.state, arguments).await,
            "process.open" => ProcessHandlers::open(&self.state, arguments).await,
            "process.save" => ProcessHandlers::save(&self.state, arguments).await,
            "process.export_xml" => ProcessHandlers::export_xml(&self.state, arguments).await,
            "process.import_xml" => ProcessHandlers::import_xml(&self.state, arguments).await,
            "process.add_element" => ProcessHandlers::add_element(&self.state, arguments).await,
            "process.connect" => ProcessHandlers::connect(&self.state, arguments).await,
            "process.update_element" => {
                ProcessHandlers::update_element(&self.state, arguments).await
            }
            "process.delete_element" => {
                ProcessHandlers::delete_element(&self.state, arguments).await
            }
            "process.clone_element" => ProcessHandlers::clone_element(&self.state, arguments).await,
            "process.get_diagram" => ProcessHandlers::get_diagram(&self.state, arguments).await,
            "process.validate" => ProcessHandlers::validate(&self.state, arguments).await,
            "process.analyze" => ProcessHandlers::analyze(&self.state, arguments).await,
            "knowledge_base.search" => KnowledgeHandlers::search(&self.state.kb, arguments).await,
            "idef0.build_a0" => Idef0Handlers::build_a0(&self.state, arguments).await,
            "idef0.refine" => Idef0Handlers::refine(&self.state, arguments).await,
            "idef0.link_to_bpmn" => Idef0Handlers::link_to_bpmn(&self.state, arguments).await,
            "templates.list" => TemplatesHandlers::list(&self.state, arguments).await,
            "templates.apply" => TemplatesHandlers::apply(&self.state, arguments).await,
            "org.get_structure" => api_result_to_mcp(OrgHandlers::list(&self.state)),
            "org.create_unit" => {
                api_result_to_mcp(OrgHandlers::create_unit(&self.state, arguments))
            }
            "org.update_unit" => match take_id(arguments, "id") {
                Ok((id, payload)) => {
                    api_result_to_mcp(OrgHandlers::update_unit(&self.state, &id, payload))
                }
                Err(error) => Err(error),
            },
            "org.delete_unit" => match take_id(arguments, "id") {
                Ok((id, _)) => api_result_to_mcp(OrgHandlers::delete_unit(&self.state, &id)),
                Err(error) => Err(error),
            },
            "org.create_position" => {
                api_result_to_mcp(OrgHandlers::create_position(&self.state, arguments))
            }
            "org.update_position" => match take_id(arguments, "id") {
                Ok((id, payload)) => {
                    api_result_to_mcp(OrgHandlers::update_position(&self.state, &id, payload))
                }
                Err(error) => Err(error),
            },
            "org.delete_position" => match take_id(arguments, "id") {
                Ok((id, _)) => api_result_to_mcp(OrgHandlers::delete_position(&self.state, &id)),
                Err(error) => Err(error),
            },
            "fca.set_params" => match take_id(arguments, "diagramId") {
                Ok((diagram_id, payload)) => {
                    api_result_to_mcp(FcaHandlers::set_params(&self.state, &diagram_id, payload))
                }
                Err(error) => Err(error),
            },
            "fca.report" => match take_id(arguments, "diagramId") {
                Ok((diagram_id, _)) => {
                    api_result_to_mcp(FcaHandlers::report(&self.state, &diagram_id))
                }
                Err(error) => Err(error),
            },
            "convention.get" => api_result_to_mcp(ConventionHandlers::get(&self.state)),
            "convention.list_presets" => {
                api_result_to_mcp(ConventionHandlers::list_presets(&self.state))
            }
            "system.settings.get" => SettingsHandlers::get(&self.state, arguments).await,
            "system.settings.set" => SettingsHandlers::set(&self.state, arguments).await,
            "system.status" => Ok(self.handle_system_status()),
            _ => Err(self.make_error(-32602, &format!("Unknown tool: {}", tool_name))),
        }
    }

    fn handle_system_status(&self) -> Value {
        // Порт берём из того же окружения, что и при запуске сервера (BPM_PORT),
        // чтобы статус не врал при нестандартном порте.
        let port = std::env::var("BPM_PORT")
            .ok()
            .and_then(|v| v.trim().parse::<u16>().ok())
            .filter(|p| *p > 0)
            .unwrap_or(3100);
        json!({
            "name": SERVER_NAME,
            "version": SERVER_VERSION,
            "protocolVersion": PROTOCOL_VERSION,
            "status": "running",
            "transport": "streamable-http",
            "host": "127.0.0.1",
            "port": port
        })
    }

    fn error_response(
        &self,
        id: Option<Value>,
        code: i32,
        message: &str,
        data: Option<Value>,
    ) -> Value {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {
                "code": code,
                "message": message,
                "data": data
            }
        })
    }

    fn make_error(&self, code: i32, message: &str) -> Value {
        json!({
            "code": code,
            "message": message
        })
    }
}
