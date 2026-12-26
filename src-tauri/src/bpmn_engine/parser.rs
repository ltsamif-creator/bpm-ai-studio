//! Парсер и генератор BPMN 2.0 XML на `quick-xml`.
//!
//! Используется для `process.import_xml`, `process.export_xml`,
//! `process.create` (при передаче готового XML) и `templates.apply`.
//! Не зависит от Camunda Engine — только нотация BPMN 2.0.

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct ParsedElement {
    pub id: String,
    pub element_type: String,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub parent_id: Option<String>,
    pub properties: Value,
}

#[derive(Debug, Clone)]
pub struct ParsedFlow {
    pub id: String,
    pub source_id: String,
    pub target_id: String,
    pub flow_type: String,
    pub condition_expression: Option<String>,
    pub waypoints: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, Default)]
pub struct ParsedDiagram {
    pub name: Option<String>,
    pub elements: Vec<ParsedElement>,
    pub flows: Vec<ParsedFlow>,
}

/* ========================================================================== */
/*                                  Парсер                                    */
/* ========================================================================== */

fn local_name(raw: &[u8]) -> &str {
    let s = std::str::from_utf8(raw).unwrap_or("");
    s.rsplit(':').next().unwrap_or(s)
}

fn attrs_map(e: &BytesStart) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for attr in e.attributes().with_checks(false).flatten() {
        let key = local_name(attr.key.as_ref()).to_string();
        let value = attr
            .unescape_value()
            .map(|value| value.into_owned())
            .unwrap_or_else(|_| String::from_utf8_lossy(&attr.value).into_owned());
        map.insert(key, value);
    }
    map
}

fn attr_f64(attrs: &HashMap<String, String>, key: &str) -> Option<f64> {
    attrs.get(key).and_then(|v| v.trim().parse::<f64>().ok())
}

/// Канонический тип элемента для БД и фронтенда.
/// Возвращает `(тип, является ли контейнером-подпроцессом)`.
fn map_element_type(local: &str) -> Option<(&'static str, bool)> {
    match local {
        "startEvent" => Some(("startEvent", false)),
        "endEvent" => Some(("endEvent", false)),
        "intermediateCatchEvent" | "intermediateThrowEvent" | "intermediateEvent" => {
            Some(("intermediateEvent", false))
        }
        "boundaryEvent" => Some(("boundaryEvent", false)),
        "task" | "sendTask" | "receiveTask" | "manualTask" | "businessRuleTask" => {
            Some(("task", false))
        }
        "userTask" => Some(("userTask", false)),
        "serviceTask" => Some(("serviceTask", false)),
        "scriptTask" => Some(("scriptTask", false)),
        "exclusiveGateway" | "gateway" => Some(("exclusiveGateway", false)),
        "parallelGateway" => Some(("parallelGateway", false)),
        "inclusiveGateway" => Some(("inclusiveGateway", false)),
        "eventBasedGateway" | "complexGateway" => Some(("gateway", false)),
        "subProcess" | "transaction" | "adHocSubProcess" => Some(("subprocess", true)),
        "callActivity" => Some(("callActivity", false)),
        "participant" => Some(("pool", false)),
        "lane" => Some(("lane", false)),
        "textAnnotation" => Some(("annotation", false)),
        "group" => Some(("group", false)),
        _ => None,
    }
}

fn default_size(element_type: &str) -> (f64, f64) {
    match element_type {
        "startEvent" | "endEvent" | "intermediateEvent" | "boundaryEvent" => (44.0, 44.0),
        "exclusiveGateway" | "parallelGateway" | "inclusiveGateway" | "gateway" => (56.0, 56.0),
        "subprocess" => (170.0, 92.0),
        "callActivity" => (160.0, 76.0),
        "pool" => (920.0, 260.0),
        "lane" => (920.0, 164.0),
        "annotation" => (184.0, 72.0),
        "group" => (220.0, 140.0),
        _ => (150.0, 70.0),
    }
}

#[derive(Debug, Clone, Copy)]
struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

struct FlowBuilder {
    id: String,
    source_ref: String,
    target_ref: String,
    flow_type: String,
    name: String,
    condition: String,
}

enum Capture {
    Condition,
    FlowNodeRef(String),
    AnnotationText(String),
    Documentation(usize),
}

/// Разобрать BPMN 2.0 XML в элементы и потоки.
pub fn parse_bpmn_xml(xml: &str) -> Result<ParsedDiagram, String> {
    let mut reader = Reader::from_str(xml);
    reader.trim_text(false);

    let mut elements: Vec<ParsedElement> = Vec::new();
    let mut element_index: HashMap<String, usize> = HashMap::new();
    let mut flows: Vec<ParsedFlow> = Vec::new();
    let mut process_name: Option<String> = None;

    let mut shapes: HashMap<String, Bounds> = HashMap::new();
    let mut edges: HashMap<String, Vec<(f64, f64)>> = HashMap::new();

    let mut tag_stack: Vec<String> = Vec::new();
    let mut container_stack: Vec<String> = Vec::new();
    let mut annotation_stack: Vec<String> = Vec::new();
    let mut lane_stack: Vec<String> = Vec::new();
    let mut lane_members: HashMap<String, Vec<String>> = HashMap::new();

    let mut current_shape: Option<String> = None;
    let mut current_edge: Option<String> = None;
    let mut flow_builder: Option<FlowBuilder> = None;
    let mut flow_seq: usize = 0;
    let mut capture: Option<Capture> = None;
    let mut capture_buf = String::new();
    let mut saw_definitions = false;

    let make_element = |local: &str,
                        attrs: &HashMap<String, String>,
                        elements: &mut Vec<ParsedElement>,
                        element_index: &mut HashMap<String, usize>,
                        container_stack: &[String]|
     -> Option<String> {
        let (element_type, _) = map_element_type(local)?;
        let id = attrs.get("id").cloned().unwrap_or_default();
        if id.is_empty() {
            return None;
        }
        if let Some(existing) = element_index.get(&id) {
            return Some(elements[*existing].id.clone());
        }

        let name = attrs.get("name").cloned().unwrap_or_default();
        let (width, height) = default_size(element_type);

        let mut props = Map::new();
        match element_type {
            "boundaryEvent" => {
                if let Some(attached) = attrs.get("attachedToRef") {
                    props.insert("attachedToRef".to_string(), json!(attached));
                }
            }
            "callActivity" => {
                if let Some(called) = attrs.get("calledElement") {
                    props.insert("calledElement".to_string(), json!(called));
                }
            }
            "pool" => {
                if let Some(process_ref) = attrs.get("processRef") {
                    props.insert("processRef".to_string(), json!(process_ref));
                }
            }
            _ => {}
        }
        if let Some(parent) = container_stack.last() {
            if element_type != "boundaryEvent" {
                props.insert("parentId".to_string(), json!(parent));
            }
        }

        let parent_id = if element_type == "pool" || element_type == "lane" {
            None
        } else {
            container_stack.last().cloned()
        };

        let idx = elements.len();
        elements.push(ParsedElement {
            id: id.clone(),
            element_type: element_type.to_string(),
            name,
            x: 0.0,
            y: 0.0,
            width,
            height,
            parent_id,
            properties: Value::Object(props),
        });
        element_index.insert(id.clone(), idx);
        Some(id)
    };

    let finalize_flow =
        |builder: &mut Option<FlowBuilder>, flows: &mut Vec<ParsedFlow>, flow_seq: &mut usize| {
            if let Some(mut flow) = builder.take() {
                let cond = flow.condition.trim().to_string();
                let condition_expression = if !cond.is_empty() {
                    Some(cond)
                } else {
                    let label = flow.name.trim().to_string();
                    if label.is_empty() {
                        None
                    } else {
                        Some(label)
                    }
                };
                if flow.id.trim().is_empty() {
                    flow.id = format!("Flow_{}", *flow_seq + 1);
                }
                *flow_seq += 1;
                if flow.source_ref.is_empty() || flow.target_ref.is_empty() {
                    return;
                }
                flows.push(ParsedFlow {
                    id: flow.id,
                    source_id: flow.source_ref,
                    target_id: flow.target_ref,
                    flow_type: flow.flow_type,
                    condition_expression,
                    waypoints: Vec::new(),
                });
            }
        };

    let mut handle_start = |local: &str,
                            attrs: &HashMap<String, String>,
                            is_empty: bool,
                            elements: &mut Vec<ParsedElement>,
                            element_index: &mut HashMap<String, usize>,
                            container_stack: &mut Vec<String>,
                            annotation_stack: &mut Vec<String>,
                            lane_stack: &mut Vec<String>,
                            lane_members: &mut HashMap<String, Vec<String>>,
                            current_shape: &mut Option<String>,
                            current_edge: &mut Option<String>,
                            flow_builder: &mut Option<FlowBuilder>,
                            flows: &mut Vec<ParsedFlow>,
                            flow_seq: &mut usize,
                            capture: &mut Option<Capture>,
                            capture_buf: &mut String|
     -> Result<(), String> {
        match local {
            "definitions" => {
                saw_definitions = true;
                return Ok(());
            }
            "process" => {
                if process_name.is_none() {
                    if let Some(name) = attrs.get("name") {
                        if !name.trim().is_empty() {
                            process_name = Some(name.trim().to_string());
                        }
                    }
                }
                return Ok(());
            }
            "BPMNShape" => {
                *current_shape = attrs.get("bpmnElement").cloned();
                return Ok(());
            }
            "BPMNEdge" => {
                *current_edge = attrs.get("bpmnElement").cloned();
                return Ok(());
            }
            "Bounds" => {
                if let Some(shape_ref) = current_shape.clone() {
                    let x = attr_f64(attrs, "x").unwrap_or(0.0);
                    let y = attr_f64(attrs, "y").unwrap_or(0.0);
                    let width = attr_f64(attrs, "width").unwrap_or(0.0);
                    let height = attr_f64(attrs, "height").unwrap_or(0.0);
                    if width > 0.0 && height > 0.0 {
                        shapes.insert(
                            shape_ref,
                            Bounds {
                                x,
                                y,
                                width,
                                height,
                            },
                        );
                    }
                }
                return Ok(());
            }
            "waypoint" => {
                if let Some(edge_ref) = current_edge.clone() {
                    if let (Some(x), Some(y)) = (attr_f64(attrs, "x"), attr_f64(attrs, "y")) {
                        edges.entry(edge_ref).or_default().push((x, y));
                    }
                }
                return Ok(());
            }
            "sequenceFlow" | "messageFlow" => {
                let id = attrs.get("id").cloned().unwrap_or_default();
                let builder = FlowBuilder {
                    id,
                    source_ref: attrs.get("sourceRef").cloned().unwrap_or_default(),
                    target_ref: attrs.get("targetRef").cloned().unwrap_or_default(),
                    flow_type: if local == "messageFlow" {
                        "messageFlow".to_string()
                    } else {
                        "sequenceFlow".to_string()
                    },
                    name: attrs.get("name").cloned().unwrap_or_default(),
                    condition: String::new(),
                };
                if is_empty {
                    let mut temp = Some(builder);
                    finalize_flow(&mut temp, flows, flow_seq);
                } else {
                    *flow_builder = Some(builder);
                }
                return Ok(());
            }
            "conditionExpression" => {
                if !is_empty && flow_builder.is_some() {
                    capture_buf.clear();
                    *capture = Some(Capture::Condition);
                }
                return Ok(());
            }
            "lane" => {
                if let Some(id) =
                    make_element(local, attrs, elements, element_index, container_stack)
                {
                    lane_members.entry(id.clone()).or_default();
                    if !is_empty {
                        lane_stack.push(id);
                    }
                }
                return Ok(());
            }
            "flowNodeRef" => {
                if !is_empty {
                    if let Some(lane_id) = lane_stack.last().cloned() {
                        capture_buf.clear();
                        *capture = Some(Capture::FlowNodeRef(lane_id));
                    }
                }
                return Ok(());
            }
            "text" => {
                if !is_empty {
                    if let Some(annotation_id) = annotation_stack.last().cloned() {
                        capture_buf.clear();
                        *capture = Some(Capture::AnnotationText(annotation_id));
                    }
                }
                return Ok(());
            }
            "documentation" => {
                if !is_empty {
                    if let Some(idx) = elements.len().checked_sub(1) {
                        // Документация относится к последнему открытому элементу BPMN
                        capture_buf.clear();
                        *capture = Some(Capture::Documentation(idx));
                    }
                }
                return Ok(());
            }
            _ => {}
        }

        if let Some((element_type, is_container)) = map_element_type(local) {
            let created = make_element(local, attrs, elements, element_index, container_stack);
            if is_empty {
                return Ok(());
            }
            if let Some(id) = created {
                if element_type == "annotation" {
                    annotation_stack.push(id);
                } else if is_container {
                    container_stack.push(id);
                }
            }
            return Ok(());
        }

        Ok(())
    };

    loop {
        let event = reader
            .read_event()
            .map_err(|e| format!("XML parse error: {}", e))?;

        match event {
            Event::Start(e) => {
                let local = local_name(e.name().as_ref()).to_string();
                let attrs = attrs_map(&e);
                handle_start(
                    &local,
                    &attrs,
                    false,
                    &mut elements,
                    &mut element_index,
                    &mut container_stack,
                    &mut annotation_stack,
                    &mut lane_stack,
                    &mut lane_members,
                    &mut current_shape,
                    &mut current_edge,
                    &mut flow_builder,
                    &mut flows,
                    &mut flow_seq,
                    &mut capture,
                    &mut capture_buf,
                )?;
                tag_stack.push(local);
            }
            Event::Empty(e) => {
                let local = local_name(e.name().as_ref()).to_string();
                let attrs = attrs_map(&e);
                handle_start(
                    &local,
                    &attrs,
                    true,
                    &mut elements,
                    &mut element_index,
                    &mut container_stack,
                    &mut annotation_stack,
                    &mut lane_stack,
                    &mut lane_members,
                    &mut current_shape,
                    &mut current_edge,
                    &mut flow_builder,
                    &mut flows,
                    &mut flow_seq,
                    &mut capture,
                    &mut capture_buf,
                )?;
            }
            Event::End(e) => {
                let local = local_name(e.name().as_ref()).to_string();
                match local.as_str() {
                    "conditionExpression" => {
                        if matches!(capture, Some(Capture::Condition)) {
                            if let Some(ref mut builder) = flow_builder {
                                builder.condition.push_str(&capture_buf);
                            }
                            capture = None;
                            capture_buf.clear();
                        }
                    }
                    "flowNodeRef" => {
                        if let Some(Capture::FlowNodeRef(lane_id)) = capture.take() {
                            let member = capture_buf.trim().to_string();
                            if !member.is_empty() {
                                lane_members.entry(lane_id).or_default().push(member);
                            }
                            capture_buf.clear();
                        }
                    }
                    "text" => {
                        if let Some(Capture::AnnotationText(annotation_id)) = capture.take() {
                            let text = capture_buf.trim().to_string();
                            if !text.is_empty() {
                                if let Some(idx) = element_index.get(&annotation_id) {
                                    if elements[*idx].name.trim().is_empty() {
                                        elements[*idx].name = text;
                                    }
                                }
                            }
                            capture_buf.clear();
                        }
                    }
                    "documentation" => {
                        if let Some(Capture::Documentation(idx)) = capture.take() {
                            let text = capture_buf.trim().to_string();
                            if !text.is_empty() && idx < elements.len() {
                                if let Value::Object(ref mut props) = elements[idx].properties {
                                    props.insert("documentation".to_string(), json!(text));
                                }
                            }
                            capture_buf.clear();
                        }
                    }
                    "sequenceFlow" | "messageFlow" => {
                        finalize_flow(&mut flow_builder, &mut flows, &mut flow_seq);
                    }
                    "BPMNShape" => {
                        current_shape = None;
                    }
                    "BPMNEdge" => {
                        current_edge = None;
                    }
                    "lane" => {
                        lane_stack.pop();
                    }
                    "textAnnotation" => {
                        annotation_stack.pop();
                    }
                    _ => {
                        if let Some((_, is_container)) = map_element_type(&local) {
                            if is_container {
                                container_stack.pop();
                            }
                        }
                    }
                }
                tag_stack.pop();
            }
            Event::Text(e) => {
                if capture.is_some() {
                    if let Ok(text) = e.unescape() {
                        capture_buf.push_str(&text);
                    }
                }
            }
            Event::CData(e) => {
                if capture.is_some() {
                    let raw = e.into_inner();
                    capture_buf.push_str(&String::from_utf8_lossy(&raw));
                }
            }
            Event::Eof => break,
            // DTD/DOCTYPE в BPMN 2.0 не нужны и открывают путь для XML-инъекций
            // и «billion laughs»; отклоняем документ с таким объявлением.
            Event::DocType(_) => {
                return Err(
                    "DOCTYPE не поддерживается: BPMN 2.0 XML должен быть без DTD".to_string(),
                )
            }
            _ => {}
        }
    }

    if !saw_definitions {
        return Err("XML не содержит корневой элемент <definitions>".to_string());
    }
    if !tag_stack.is_empty() {
        return Err(format!(
            "Некорректный XML: не закрыты теги {}",
            tag_stack.join(", ")
        ));
    }

    // Наследование дорожек: элементы, привязанные к lane через flowNodeRef
    for (lane_id, members) in &lane_members {
        if !element_index.contains_key(lane_id) {
            continue;
        }
        for member in members {
            if let Some(idx) = element_index.get(member) {
                if elements[*idx].parent_id.is_none() {
                    elements[*idx].parent_id = Some(lane_id.clone());
                }
            }
        }
    }

    // Координаты из BPMN DI или автоматическая раскладка
    let mut auto_idx = 0usize;
    let mut lane_idx = 0usize;
    let mut pool_idx = 0usize;
    for element in &mut elements {
        if let Some(bounds) = shapes.get(&element.id) {
            element.x = bounds.x;
            element.y = bounds.y;
            if bounds.width > 0.0 {
                element.width = bounds.width;
            }
            if bounds.height > 0.0 {
                element.height = bounds.height;
            }
            continue;
        }
        match element.element_type.as_str() {
            "pool" => {
                element.x = 40.0 + (pool_idx as f64) * 24.0;
                element.y = 40.0 + (pool_idx as f64) * 24.0;
                pool_idx += 1;
            }
            "lane" => {
                element.x = 60.0;
                element.y = 60.0 + (lane_idx as f64) * 164.0;
                lane_idx += 1;
            }
            _ => {
                let col = auto_idx % 5;
                let row = auto_idx / 5;
                element.x = 90.0 + (col as f64) * 190.0;
                element.y = 100.0 + (row as f64) * 120.0;
                auto_idx += 1;
            }
        }
    }

    // Маршрутные точки потоков из BPMNEdge
    for flow in &mut flows {
        if let Some(points) = edges.get(&flow.id) {
            flow.waypoints = points.clone();
        }
    }

    Ok(ParsedDiagram {
        name: process_name,
        elements,
        flows,
    })
}

/* ========================================================================== */
/*                                 Генератор                                  */
/* ========================================================================== */

fn escape_xml(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn sanitize_id(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '.' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        out.push_str("id");
    }
    if !out
        .chars()
        .next()
        .map(|c| c.is_ascii_alphabetic() || c == '_')
        .unwrap_or(false)
    {
        out.insert(0, '_');
    }
    out
}

fn bpmn_ref(prefix: &str, id: &str) -> String {
    format!("{}_{}", prefix, sanitize_id(id))
}

fn value_str<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(|v| v.as_str()).unwrap_or("")
}

fn value_num(value: &Value, key: &str, fallback: f64) -> f64 {
    value.get(key).and_then(|v| v.as_f64()).unwrap_or(fallback)
}

fn bpmn_tag_for(element_type: &str) -> Option<&'static str> {
    match element_type {
        "startEvent" => Some("startEvent"),
        "endEvent" => Some("endEvent"),
        "intermediateEvent" => Some("intermediateCatchEvent"),
        "boundaryEvent" => Some("boundaryEvent"),
        "task" => Some("task"),
        "userTask" => Some("userTask"),
        "serviceTask" => Some("serviceTask"),
        "scriptTask" => Some("scriptTask"),
        "gateway" | "exclusiveGateway" => Some("exclusiveGateway"),
        "parallelGateway" => Some("parallelGateway"),
        "inclusiveGateway" => Some("inclusiveGateway"),
        "subprocess" => Some("subProcess"),
        "callActivity" => Some("callActivity"),
        _ => None,
    }
}

fn fmt_num(value: f64) -> String {
    if value.fract().abs() < 1e-9 {
        format!("{}", value.round() as i64)
    } else {
        format!("{:.2}", value)
    }
}

/// Сгенерировать полноценный BPMN 2.0 XML из элементов и потоков диаграммы.
pub fn generate_bpmn_xml(
    process_key: &str,
    process_name: &str,
    elements: &[Value],
    flows: &[Value],
) -> String {
    let mut xml = String::new();
    let process_id = bpmn_ref("Process", process_key);
    let definitions_id = bpmn_ref("Definitions", process_key);

    let mut element_by_id: HashMap<&str, &Value> = HashMap::new();
    for element in elements {
        let id = value_str(element, "id");
        if !id.is_empty() {
            element_by_id.insert(id, element);
        }
    }

    let mut bpmn_ids: HashMap<String, String> = HashMap::new();
    for element in elements {
        let id = value_str(element, "id");
        if id.is_empty() {
            continue;
        }
        let etype = value_str(element, "elementType");
        let prefix = match etype {
            "pool" => "Pool",
            "lane" => "Lane",
            "annotation" => "Annotation",
            "group" => "Group",
            _ => "Element",
        };
        bpmn_ids.insert(id.to_string(), bpmn_ref(prefix, id));
    }

    let pools: Vec<&Value> = elements
        .iter()
        .filter(|e| value_str(e, "elementType") == "pool")
        .collect();
    let lanes: Vec<&Value> = elements
        .iter()
        .filter(|e| value_str(e, "elementType") == "lane")
        .collect();
    let annotations: Vec<&Value> = elements
        .iter()
        .filter(|e| value_str(e, "elementType") == "annotation")
        .collect();
    let groups: Vec<&Value> = elements
        .iter()
        .filter(|e| value_str(e, "elementType") == "group")
        .collect();
    let flow_nodes: Vec<&Value> = elements
        .iter()
        .filter(|e| bpmn_tag_for(value_str(e, "elementType")).is_some())
        .collect();
    let sequence_flows: Vec<&Value> = flows
        .iter()
        .filter(|f| value_str(f, "flowType") != "messageFlow")
        .collect();
    let message_flows: Vec<&Value> = flows
        .iter()
        .filter(|f| value_str(f, "flowType") == "messageFlow")
        .collect();

    let collaboration_id = bpmn_ref("Collab", process_key);
    let has_collaboration = !pools.is_empty() || !message_flows.is_empty();

    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str(&format!(
        "<definitions xmlns=\"http://www.omg.org/spec/BPMN/20100524/MODEL\"\n             xmlns:bpmn=\"http://www.omg.org/spec/BPMN/20100524/MODEL\"\n             xmlns:bpmndi=\"http://www.omg.org/spec/BPMN/20100524/DI\"\n             xmlns:dc=\"http://www.omg.org/spec/DD/20100524/DC\"\n             xmlns:di=\"http://www.omg.org/spec/DD/20100524/DI\"\n             xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"\n             id=\"{}\" targetNamespace=\"http://bpm.ai.studio\"\n             exporter=\"BPM AI Studio\" exporterVersion=\"0.1.0\">\n",
        escape_xml(&definitions_id)
    ));

    // Коллаборация: пулы и messageFlow
    if has_collaboration {
        xml.push_str(&format!(
            "  <collaboration id=\"{}\">\n",
            escape_xml(&collaboration_id)
        ));
        for pool in &pools {
            let id = value_str(pool, "id");
            let name = value_str(pool, "name");
            let bpmn_id = bpmn_ids.get(id).cloned().unwrap_or_default();
            xml.push_str(&format!(
                "    <participant id=\"{}\" name=\"{}\" processRef=\"{}\" />\n",
                escape_xml(&bpmn_id),
                escape_xml(name),
                escape_xml(&process_id)
            ));
        }
        for flow in &message_flows {
            let fid = value_str(flow, "id");
            let source = value_str(flow, "sourceId");
            let target = value_str(flow, "targetId");
            let (Some(source_ref), Some(target_ref)) = (bpmn_ids.get(source), bpmn_ids.get(target))
            else {
                continue;
            };
            xml.push_str(&format!(
                "    <messageFlow id=\"{}\" sourceRef=\"{}\" targetRef=\"{}\" />\n",
                escape_xml(&bpmn_ref("Flow", fid)),
                escape_xml(source_ref),
                escape_xml(target_ref)
            ));
        }
        xml.push_str("  </collaboration>\n");
    }

    // Процесс
    xml.push_str(&format!(
        "  <process id=\"{}\" name=\"{}\" isExecutable=\"false\">\n",
        escape_xml(&process_id),
        escape_xml(process_name)
    ));

    // Дорожки
    if !lanes.is_empty() {
        xml.push_str(&format!(
            "    <laneSet id=\"LaneSet_{}\">\n",
            escape_xml(&sanitize_id(process_key))
        ));
        for lane in &lanes {
            let lane_db_id = value_str(lane, "id");
            let lane_bpmn_id = bpmn_ids.get(lane_db_id).cloned().unwrap_or_default();
            let name = value_str(lane, "name");
            xml.push_str(&format!(
                "      <lane id=\"{}\" name=\"{}\">\n",
                escape_xml(&lane_bpmn_id),
                escape_xml(name)
            ));
            for node in &flow_nodes {
                if value_str(node, "parentId") == lane_db_id {
                    let node_id = value_str(node, "id");
                    let node_bpmn_id = bpmn_ids.get(node_id).cloned().unwrap_or_default();
                    xml.push_str(&format!(
                        "        <flowNodeRef>{}</flowNodeRef>\n",
                        escape_xml(&node_bpmn_id)
                    ));
                }
            }
            xml.push_str("      </lane>\n");
        }
        xml.push_str("    </laneSet>\n");
    }

    // Узлы процесса
    for node in &flow_nodes {
        let id = value_str(node, "id");
        let element_type = value_str(node, "elementType");
        let Some(tag) = bpmn_tag_for(element_type) else {
            continue;
        };
        let bpmn_id = bpmn_ids.get(id).cloned().unwrap_or_default();
        let name = value_str(node, "name");
        let mut attrs = format!(
            "id=\"{}\" name=\"{}\"",
            escape_xml(&bpmn_id),
            escape_xml(name)
        );
        let props = node.get("properties");
        if element_type == "boundaryEvent" {
            if let Some(attached) = props
                .and_then(|p| p.get("attachedToRef"))
                .and_then(|v| v.as_str())
            {
                let attached_ref = bpmn_ids
                    .get(attached)
                    .cloned()
                    .unwrap_or_else(|| bpmn_ref("Element", attached));
                attrs.push_str(&format!(" attachedToRef=\"{}\"", escape_xml(&attached_ref)));
            }
        }
        if element_type == "callActivity" {
            if let Some(called) = props
                .and_then(|p| p.get("calledElement"))
                .and_then(|v| v.as_str())
            {
                attrs.push_str(&format!(" calledElement=\"{}\"", escape_xml(called)));
            }
        }
        let documentation = props
            .and_then(|p| p.get("documentation"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if documentation.trim().is_empty() {
            xml.push_str(&format!("    <{} {} />\n", tag, attrs));
        } else {
            xml.push_str(&format!("    <{} {}>\n", tag, attrs));
            xml.push_str(&format!(
                "      <documentation>{}</documentation>\n",
                escape_xml(documentation)
            ));
            xml.push_str(&format!("    </{}>\n", tag));
        }
    }

    // Потоки управления
    for flow in &sequence_flows {
        let fid = value_str(flow, "id");
        let source = value_str(flow, "sourceId");
        let target = value_str(flow, "targetId");
        let (Some(source_ref), Some(target_ref)) = (bpmn_ids.get(source), bpmn_ids.get(target))
        else {
            continue;
        };
        let condition = value_str(flow, "conditionExpression").trim();
        let flow_bpmn_id = bpmn_ref("Flow", fid);
        if condition.is_empty() {
            xml.push_str(&format!(
                "    <sequenceFlow id=\"{}\" sourceRef=\"{}\" targetRef=\"{}\" />\n",
                escape_xml(&flow_bpmn_id),
                escape_xml(source_ref),
                escape_xml(target_ref)
            ));
        } else {
            xml.push_str(&format!(
                "    <sequenceFlow id=\"{}\" sourceRef=\"{}\" targetRef=\"{}\">\n",
                escape_xml(&flow_bpmn_id),
                escape_xml(source_ref),
                escape_xml(target_ref)
            ));
            xml.push_str(&format!(
                "      <conditionExpression xsi:type=\"bpmn:tFormalExpression\">{}</conditionExpression>\n",
                escape_xml(condition)
            ));
            xml.push_str("    </sequenceFlow>\n");
        }
    }

    // Артефакты
    for annotation in &annotations {
        let id = value_str(annotation, "id");
        let bpmn_id = bpmn_ids.get(id).cloned().unwrap_or_default();
        let text = value_str(annotation, "name");
        xml.push_str(&format!(
            "    <textAnnotation id=\"{}\">\n      <text>{}</text>\n    </textAnnotation>\n",
            escape_xml(&bpmn_id),
            escape_xml(text)
        ));
    }
    for group in &groups {
        let id = value_str(group, "id");
        let bpmn_id = bpmn_ids.get(id).cloned().unwrap_or_default();
        let name = value_str(group, "name");
        xml.push_str(&format!(
            "    <group id=\"{}\">\n      <documentation>{}</documentation>\n    </group>\n",
            escape_xml(&bpmn_id),
            escape_xml(name)
        ));
    }

    xml.push_str("  </process>\n");

    // BPMN DI
    let plane_target = if has_collaboration {
        collaboration_id.as_str()
    } else {
        process_id.as_str()
    };
    xml.push_str(&format!(
        "  <bpmndi:BPMNDiagram id=\"BPMNDiagram_{}\">\n    <bpmndi:BPMNPlane id=\"BPMNPlane_{}\" bpmnElement=\"{}\">\n",
        escape_xml(&sanitize_id(process_key)),
        escape_xml(&sanitize_id(process_key)),
        escape_xml(plane_target)
    ));

    for element in elements {
        let id = value_str(element, "id");
        let Some(bpmn_id) = bpmn_ids.get(id) else {
            continue;
        };
        let x = value_num(element, "x", 0.0);
        let y = value_num(element, "y", 0.0);
        let width = value_num(element, "width", 100.0).max(1.0);
        let height = value_num(element, "height", 60.0).max(1.0);
        let shape_id = format!("{}_di", bpmn_id);
        xml.push_str(&format!(
            "      <bpmndi:BPMNShape id=\"{}\" bpmnElement=\"{}\">\n        <dc:Bounds x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" />\n      </bpmndi:BPMNShape>\n",
            escape_xml(&shape_id),
            escape_xml(bpmn_id),
            fmt_num(x),
            fmt_num(y),
            fmt_num(width),
            fmt_num(height)
        ));
    }

    for flow in flows {
        let fid = value_str(flow, "id");
        let source = value_str(flow, "sourceId");
        let target = value_str(flow, "targetId");
        if !bpmn_ids.contains_key(source) || !bpmn_ids.contains_key(target) {
            continue;
        }
        let flow_bpmn_id = bpmn_ref("Flow", fid);
        let mut points: Vec<(f64, f64)> = Vec::new();
        if let Some(stored) = flow.get("waypoints").and_then(|v| v.as_array()) {
            for point in stored {
                if let (Some(x), Some(y)) = (
                    point.get("x").and_then(|v| v.as_f64()),
                    point.get("y").and_then(|v| v.as_f64()),
                ) {
                    points.push((x, y));
                }
            }
        }
        if points.len() < 2 {
            if let (Some(source_el), Some(target_el)) = (
                element_by_id.get(source).copied(),
                element_by_id.get(target).copied(),
            ) {
                let (sx, sy) = (
                    value_num(source_el, "x", 0.0),
                    value_num(source_el, "y", 0.0),
                );
                let (sw, sh) = (
                    value_num(source_el, "width", 100.0),
                    value_num(source_el, "height", 60.0),
                );
                let (tx, ty) = (
                    value_num(target_el, "x", 0.0),
                    value_num(target_el, "y", 0.0),
                );
                let (_, th) = (
                    value_num(target_el, "width", 100.0),
                    value_num(target_el, "height", 60.0),
                );
                let start = (sx + sw, sy + sh / 2.0);
                let end = (tx, ty + th / 2.0);
                if tx >= sx + sw {
                    points = vec![start, end];
                } else {
                    let mid_y = sy.max(ty) + sh.max(th) + 28.0;
                    points = vec![
                        start,
                        (start.0 + 18.0, start.1),
                        (start.0 + 18.0, mid_y),
                        (end.0 - 18.0, mid_y),
                        (end.0 - 18.0, end.1),
                        end,
                    ];
                }
            }
        }
        if points.len() < 2 {
            continue;
        }
        let edge_id = format!("{}_di", flow_bpmn_id);
        xml.push_str(&format!(
            "      <bpmndi:BPMNEdge id=\"{}\" bpmnElement=\"{}\">\n",
            escape_xml(&edge_id),
            escape_xml(&flow_bpmn_id)
        ));
        for (x, y) in points {
            xml.push_str(&format!(
                "        <di:waypoint x=\"{}\" y=\"{}\" />\n",
                fmt_num(x),
                fmt_num(y)
            ));
        }
        xml.push_str("      </bpmndi:BPMNEdge>\n");
    }

    xml.push_str("    </bpmndi:BPMNPlane>\n  </bpmndi:BPMNDiagram>\n</definitions>\n");
    xml
}

/// Удобный помощник: элементы из `ParsedDiagram` в JSON-формате БД (без ремаппинга ID).
pub fn parsed_to_json(diagram: &ParsedDiagram) -> Value {
    let elements: Vec<Value> = diagram
        .elements
        .iter()
        .map(|element| {
            json!({
                "id": element.id,
                "elementType": element.element_type,
                "name": element.name,
                "x": element.x,
                "y": element.y,
                "width": element.width,
                "height": element.height,
                "parentId": element.parent_id,
                "properties": element.properties
            })
        })
        .collect();
    let flows: Vec<Value> = diagram
        .flows
        .iter()
        .map(|flow| {
            json!({
                "id": flow.id,
                "sourceId": flow.source_id,
                "targetId": flow.target_id,
                "flowType": flow.flow_type,
                "conditionExpression": flow.condition_expression,
                "waypoints": flow.waypoints.iter().map(|(x, y)| json!({ "x": x, "y": y })).collect::<Vec<_>>()
            })
        })
        .collect();
    json!({ "elements": elements, "flows": flows })
}

/* ========================================================================== */
/*                                   Тесты                                    */
/* ========================================================================== */

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL"
                  xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI"
                  xmlns:dc="http://www.omg.org/spec/DD/20100524/DC"
                  xmlns:di="http://www.omg.org/spec/DD/20100524/DI"
                  id="Defs_1">
  <bpmn:process id="Proc_1" name="Обработка заявки">
    <bpmn:startEvent id="start_1" name="Заявка получена" />
    <bpmn:userTask id="task_1" name="Проверить заявку" />
    <bpmn:exclusiveGateway id="gw_1" name="Одобрено?" />
    <bpmn:serviceTask id="task_2" name="Зарегистрировать" />
    <bpmn:endEvent id="end_1" name="Готово" />
    <bpmn:sequenceFlow id="f1" sourceRef="start_1" targetRef="task_1" />
    <bpmn:sequenceFlow id="f2" sourceRef="task_1" targetRef="gw_1" />
    <bpmn:sequenceFlow id="f3" sourceRef="gw_1" targetRef="task_2">
      <bpmn:conditionExpression xsi:type="bpmn:tFormalExpression">${одобрено}</bpmn:conditionExpression>
    </bpmn:sequenceFlow>
    <bpmn:sequenceFlow id="f4" sourceRef="task_2" targetRef="end_1" />
  </bpmn:process>
  <bpmndi:BPMNDiagram id="D1">
    <bpmndi:BPMNPlane id="P1" bpmnElement="Proc_1">
      <bpmndi:BPMNShape id="start_1_di" bpmnElement="start_1">
        <dc:Bounds x="80" y="120" width="36" height="36" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="task_1_di" bpmnElement="task_1">
        <dc:Bounds x="180" y="100" width="140" height="70" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNEdge id="f1_di" bpmnElement="f1">
        <di:waypoint x="116" y="138" />
        <di:waypoint x="180" y="135" />
      </bpmndi:BPMNEdge>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
</bpmn:definitions>"#;

    #[test]
    fn parses_namespaced_bpmn_with_di_and_conditions() {
        let parsed = parse_bpmn_xml(SAMPLE).expect("sample must parse");
        assert_eq!(parsed.name.as_deref(), Some("Обработка заявки"));
        assert_eq!(parsed.elements.len(), 5);
        assert_eq!(parsed.flows.len(), 4);

        let start = parsed.elements.iter().find(|e| e.id == "start_1").unwrap();
        assert_eq!(start.element_type, "startEvent");
        assert_eq!(start.name, "Заявка получена");
        assert_eq!(start.x, 80.0);
        assert_eq!(start.width, 36.0);

        let gateway = parsed.elements.iter().find(|e| e.id == "gw_1").unwrap();
        assert_eq!(gateway.element_type, "exclusiveGateway");
        // Нет DI-фигуры — координаты назначены автоматической раскладкой
        assert!(gateway.x >= 0.0 && gateway.y >= 0.0);

        let conditional = parsed.flows.iter().find(|f| f.id == "f3").unwrap();
        assert_eq!(
            conditional.condition_expression.as_deref(),
            Some("${одобрено}")
        );
        let f1 = parsed.flows.iter().find(|f| f.id == "f1").unwrap();
        assert_eq!(f1.waypoints, vec![(116.0, 138.0), (180.0, 135.0)]);
    }

    #[test]
    fn rejects_doctype_declarations() {
        let xml = r#"<?xml version="1.0"?>
<!DOCTYPE foo [<!ENTITY xxe SYSTEM "file:///c:/windows/win.ini">]>
<definitions><process id="p"><task id="t" name="&xxe;"/></process></definitions>"#;
        let result = parse_bpmn_xml(xml);
        assert!(result.is_err(), "DOCTYPE must be rejected");
    }

    #[test]
    fn rejects_non_bpmn_xml() {
        let result = parse_bpmn_xml("<root><item /></root>");
        assert!(result.is_err());
        let malformed = parse_bpmn_xml("<definitions><process>");
        assert!(malformed.is_err());
    }

    #[test]
    fn generates_and_reparses_bpmn_roundtrip() {
        let elements = vec![
            json!({ "id": "e1", "elementType": "startEvent", "name": "Начало", "x": 100.0, "y": 100.0, "width": 44.0, "height": 44.0, "parentId": null, "properties": {} }),
            json!({ "id": "e2", "elementType": "userTask", "name": "Согласовать <заявку> & всё", "x": 220.0, "y": 84.0, "width": 164.0, "height": 76.0, "parentId": null, "properties": { "role": "Менеджер", "documentation": "Проверить детали" } }),
            json!({ "id": "e3", "elementType": "endEvent", "name": "Конец", "x": 460.0, "y": 100.0, "width": 44.0, "height": 44.0, "parentId": null, "properties": {} }),
        ];
        let flows = vec![
            json!({ "id": "f1", "sourceId": "e1", "targetId": "e2", "flowType": "sequenceFlow", "conditionExpression": null, "waypoints": [] }),
            json!({ "id": "f2", "sourceId": "e2", "targetId": "e3", "flowType": "sequenceFlow", "conditionExpression": "заявка одобрена", "waypoints": [] }),
        ];

        let xml = generate_bpmn_xml("proc-1", "Тестовый процесс", &elements, &flows);
        assert!(xml.contains("<definitions"));
        assert!(xml.contains("userTask"));
        assert!(xml.contains("conditionExpression"));
        assert!(xml.contains("&lt;заявку&gt; &amp; всё"));

        let parsed = parse_bpmn_xml(&xml).expect("generated XML must parse");
        assert_eq!(parsed.name.as_deref(), Some("Тестовый процесс"));
        assert_eq!(parsed.elements.len(), 3);
        assert_eq!(parsed.flows.len(), 2);
        let task = parsed
            .elements
            .iter()
            .find(|e| e.element_type == "userTask")
            .unwrap();
        assert_eq!(task.name, "Согласовать <заявку> & всё");
        assert_eq!(task.x, 220.0);
        assert_eq!(
            task.properties
                .get("documentation")
                .and_then(|v| v.as_str()),
            Some("Проверить детали")
        );
        let conditional = parsed
            .flows
            .iter()
            .find(|f| f.condition_expression.is_some())
            .unwrap();
        assert_eq!(
            conditional.condition_expression.as_deref(),
            Some("заявка одобрена")
        );
        assert!(conditional.waypoints.len() >= 2);
    }
}
