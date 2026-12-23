use serde::{Serialize, Deserialize};
use uuid::Uuid;

/// Базовый элемент диаграммы
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagramElement {
    pub id: String,
    pub element_type: ElementType,
    pub name: Option<String>,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub parent_id: Option<String>,
    pub properties: serde_json::Value,
}

impl DiagramElement {
    pub fn new(element_type: ElementType, name: Option<String>, x: f64, y: f64) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            element_type,
            name,
            x,
            y,
            width: 100.0,
            height: 60.0,
            parent_id: None,
            properties: serde_json::json!({}),
        }
    }
}

/// Типы элементов BPMN 2.0
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum ElementType {
    StartEvent,
    EndEvent,
    Task,
    ServiceTask,
    UserTask,
    ScriptTask,
    Gateway,
    ExclusiveGateway,
    ParallelGateway,
    InclusiveGateway,
    IntermediateEvent,
    BoundaryEvent,
    SubProcess,
    CallActivity,
    Pool,
    Lane,
    Annotation,
    Group,
}

/// Поток (SequenceFlow / MessageFlow)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Flow {
    pub id: String,
    pub source_id: String,
    pub target_id: String,
    pub flow_type: FlowType,
    pub condition_expression: Option<String>,
    pub waypoints: Vec<Waypoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum FlowType {
    SequenceFlow,
    MessageFlow,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Waypoint {
    pub x: f64,
    pub y: f64,
}

/// Диаграмма (BPMN или IDEF0)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagram {
    pub id: String,
    pub name: String,
    pub diagram_type: DiagramType,
    pub elements: Vec<DiagramElement>,
    pub flows: Vec<Flow>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum DiagramType {
    Bpmn,
    Idef0,
    Epc,
    Vsm,
    SiPoc,
}

/// Проект
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub path: String,
    pub skills_dir: Option<String>,
    pub methodology_file: Option<String>,
    pub lifecycle_stage: LifecycleStage,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LifecycleStage {
    StrategyAlignment,
    Design,
    Planning,
    Implementation,
    Evaluation,
}

impl Default for LifecycleStage {
    fn default() -> Self {
        Self::StrategyAlignment
    }
}
