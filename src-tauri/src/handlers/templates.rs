use crate::bpmn_engine::parser::parse_bpmn_xml;
use crate::handlers::process::ProcessHandlers;
use crate::handlers::AppState;
use chrono::Utc;
use rusqlite::params;
use serde_json::{json, Value};
use tracing::info;
use uuid::Uuid;

pub struct TemplatesHandlers;

impl TemplatesHandlers {
    /// Список доступных шаблонов процессов
    pub async fn list(_state: &AppState, _args: Value) -> Result<Value, Value> {
        let templates = vec![
            json!({
                "id": "scor_supply_chain",
                "name": "SCOR — Цепочка поставок",
                "description": "Эталонная модель SCOR (Supply Chain Operations Reference) для управления цепочками поставок: Plan, Source, Make, Deliver, Return, Enable."
            }),
            json!({
                "id": "apqc_pcf",
                "name": "APQC PCF — Процессная классификационная рамка",
                "description": "Референсная модель APQC Process Classification Framework для классификации бизнес-процессов по отраслям."
            }),
            json!({
                "id": "porter_value_chain",
                "name": "Цепочка создания ценности Портера",
                "description": "Модель цепочки создания ценности Майкла Портера: первичные и вспомогательные действия."
            }),
            json!({
                "id": "si_poc",
                "name": "SIPOC — Поставщики, Входы, Процесс, Выходы, Потребители",
                "description": "Шаблон SIPOC для быстрого определения границ процесса и ключевых участников."
            }),
            json!({
                "id": "order_to_cash",
                "name": "Order-to-Cash (O2C)",
                "description": "Процесс от заказа клиента до получения оплаты: приём заказа, обработка, отгрузка, выставление счёта, платёж."
            }),
            json!({
                "id": "procure_to_pay",
                "name": "Procure-to-Pay (P2P)",
                "description": "Процесс от закупки до оплаты: идентификация потребности, выбор поставщика, заказ, приёмка, счёт, оплата."
            }),
        ];

        info!("templates.list: возвращено {} шаблонов", templates.len());

        Ok(json!({
            "templates": templates,
            "count": templates.len()
        }))
    }

    /// Применить шаблон к проекту
    pub async fn apply(state: &AppState, args: Value) -> Result<Value, Value> {
        let template_id = args
            .get("templateId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'templateId'" }))?;

        let project_id = args
            .get("projectId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'projectId'" }))?;

        let diagram_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        let (template_name, template_description, template_xml) =
            Self::get_template_data(template_id);

        // Разбираем XML шаблона заранее, чтобы наполнить диаграмму элементами и потоками
        let parsed = parse_bpmn_xml(&template_xml).map_err(|e| {
            json!({ "code": -32603, "message": format!("Failed to parse template '{}': {}", template_id, e) })
        })?;

        let conn = state.db.lock().expect("database pool poisoned");

        conn.execute(
            "INSERT INTO diagrams (id, project_id, name, type, bpmn_xml, idef0_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                diagram_id,
                project_id,
                template_name,
                "bpmn",
                template_xml,
                None::<String>,
                now,
                now
            ],
        )
        .map_err(|e| json!({ "code": -32603, "message": format!("Failed to insert template diagram: {}", e) }))?;

        let (element_count, flow_count) =
            ProcessHandlers::insert_parsed(&conn, &diagram_id, &parsed)?;

        info!(
            "templates.apply: templateId={} projectId={} diagramId={} elements={} flows={}",
            template_id, project_id, diagram_id, element_count, flow_count
        );

        Ok(json!({
            "diagramId": diagram_id,
            "templateId": template_id,
            "name": template_name,
            "elementCount": element_count,
            "flowCount": flow_count,
            "message": format!("Шаблон '{}' применён к проекту", template_name),
            "description": template_description
        }))
    }

    fn get_template_data(template_id: &str) -> (String, String, String) {
        match template_id {
            "scor_supply_chain" => (
                "SCOR — Цепочка поставок".to_string(),
                "Эталонная модель SCOR (Supply Chain Operations Reference)".to_string(),
                Self::scor_xml(),
            ),
            "apqc_pcf" => (
                "APQC PCF — Процессная классификационная рамка".to_string(),
                "Референсная модель APQC Process Classification Framework".to_string(),
                Self::apqc_xml(),
            ),
            "porter_value_chain" => (
                "Цепочка создания ценности Портера".to_string(),
                "Модель цепочки создания ценности: первичные и вспомогательные действия"
                    .to_string(),
                Self::porter_xml(),
            ),
            "si_poc" => (
                "SIPOC — Поставщики, Входы, Процесс, Выходы, Потребители".to_string(),
                "Шаблон SIPOC для определения границ процесса".to_string(),
                Self::si_poc_xml(),
            ),
            "order_to_cash" => (
                "Order-to-Cash (O2C)".to_string(),
                "Процесс от заказа клиента до получения оплаты".to_string(),
                Self::o2c_xml(),
            ),
            "procure_to_pay" => (
                "Procure-to-Pay (P2P)".to_string(),
                "Процесс от закупки до оплаты".to_string(),
                Self::p2p_xml(),
            ),
            _ => (
                "Неизвестный шаблон".to_string(),
                "Шаблон не найден".to_string(),
                Self::default_xml(),
            ),
        }
    }

    fn scor_xml() -> String {
        r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI"
             xmlns:dc="http://www.omg.org/spec/DD/20100524/DC"
             xmlns:di="http://www.omg.org/spec/DD/20100524/DI"
             id="Definitions_SCOR" targetNamespace="http://bpm.ai.studio"
             exporter="BPM AI Studio" exporterVersion="0.1.0">
  <process id="SCOR_SupplyChain" name="SCOR Supply Chain" isExecutable="false">
    <startEvent id="Start_Plan" name="Plan — Планирование" />
    <task id="Task_Source" name="Source — Источники" />
    <task id="Task_Make" name="Make — Производство" />
    <task id="Task_Deliver" name="Deliver — Поставка" />
    <task id="Task_Return" name="Return — Возврат" />
    <task id="Task_Enable" name="Enable — Включение" />
    <endEvent id="End_SCOR" name="Конец" />
    <sequenceFlow id="Flow_1" sourceRef="Start_Plan" targetRef="Task_Source" />
    <sequenceFlow id="Flow_2" sourceRef="Task_Source" targetRef="Task_Make" />
    <sequenceFlow id="Flow_3" sourceRef="Task_Make" targetRef="Task_Deliver" />
    <sequenceFlow id="Flow_4" sourceRef="Task_Deliver" targetRef="Task_Return" />
    <sequenceFlow id="Flow_5" sourceRef="Task_Return" targetRef="Task_Enable" />
    <sequenceFlow id="Flow_6" sourceRef="Task_Enable" targetRef="End_SCOR" />
  </process>
  <bpmndi:BPMNDiagram id="BPMNDiagram_SCOR">
    <bpmndi:BPMNPlane id="BPMNPlane_SCOR" bpmnElement="SCOR_SupplyChain">
      <bpmndi:BPMNShape id="Start_Plan_di" bpmnElement="Start_Plan">
        <dc:Bounds x="100" y="100" width="36" height="36" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_Source_di" bpmnElement="Task_Source">
        <dc:Bounds x="200" y="100" width="100" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_Make_di" bpmnElement="Task_Make">
        <dc:Bounds x="350" y="100" width="100" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_Deliver_di" bpmnElement="Task_Deliver">
        <dc:Bounds x="500" y="100" width="100" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_Return_di" bpmnElement="Task_Return">
        <dc:Bounds x="650" y="100" width="100" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_Enable_di" bpmnElement="Task_Enable">
        <dc:Bounds x="800" y="100" width="100" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="End_SCOR_di" bpmnElement="End_SCOR">
        <dc:Bounds x="950" y="100" width="36" height="36" />
      </bpmndi:BPMNShape>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
</definitions>"#
            .to_string()
    }

    fn apqc_xml() -> String {
        r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI"
             xmlns:dc="http://www.omg.org/spec/DD/20100524/DC"
             xmlns:di="http://www.omg.org/spec/DD/20100524/DI"
             id="Definitions_APQC" targetNamespace="http://bpm.ai.studio"
             exporter="BPM AI Studio" exporterVersion="0.1.0">
  <process id="APQC_PCF" name="APQC Process Classification Framework" isExecutable="false">
    <startEvent id="Start_APQC" name="Начало" />
    <task id="Task_DevelopVision" name="1. Разработать видение и стратегию" />
    <task id="Task_DevelopProducts" name="2. Разработать продукты и услуги" />
    <task id="Task_MarketProducts" name="3. Вывести продукты на рынок" />
    <task id="Task_DeliverProducts" name="4. Доставить продукты и услуги" />
    <task id="Task_ManageCustomers" name="5. Управлять отношениями с клиентами" />
    <task id="Task_ManageHR" name="6. Управлять человеческими ресурсами" />
    <task id="Task_ManageFinance" name="7. Управлять финансовыми ресурсами" />
    <task id="Task_ManageAssets" name="8. Управлять активами предприятия" />
    <endEvent id="End_APQC" name="Конец" />
    <sequenceFlow id="F1" sourceRef="Start_APQC" targetRef="Task_DevelopVision" />
    <sequenceFlow id="F2" sourceRef="Task_DevelopVision" targetRef="Task_DevelopProducts" />
    <sequenceFlow id="F3" sourceRef="Task_DevelopProducts" targetRef="Task_MarketProducts" />
    <sequenceFlow id="F4" sourceRef="Task_MarketProducts" targetRef="Task_DeliverProducts" />
    <sequenceFlow id="F5" sourceRef="Task_DeliverProducts" targetRef="Task_ManageCustomers" />
    <sequenceFlow id="F6" sourceRef="Task_ManageCustomers" targetRef="Task_ManageHR" />
    <sequenceFlow id="F7" sourceRef="Task_ManageHR" targetRef="Task_ManageFinance" />
    <sequenceFlow id="F8" sourceRef="Task_ManageFinance" targetRef="Task_ManageAssets" />
    <sequenceFlow id="F9" sourceRef="Task_ManageAssets" targetRef="End_APQC" />
  </process>
  <bpmndi:BPMNDiagram id="BPMNDiagram_APQC">
    <bpmndi:BPMNPlane id="BPMNPlane_APQC" bpmnElement="APQC_PCF">
      <bpmndi:BPMNShape id="Start_APQC_di" bpmnElement="Start_APQC">
        <dc:Bounds x="100" y="100" width="36" height="36" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_DevelopVision_di" bpmnElement="Task_DevelopVision">
        <dc:Bounds x="200" y="80" width="180" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_DevelopProducts_di" bpmnElement="Task_DevelopProducts">
        <dc:Bounds x="200" y="180" width="180" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_MarketProducts_di" bpmnElement="Task_MarketProducts">
        <dc:Bounds x="200" y="280" width="180" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_DeliverProducts_di" bpmnElement="Task_DeliverProducts">
        <dc:Bounds x="200" y="380" width="180" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_ManageCustomers_di" bpmnElement="Task_ManageCustomers">
        <dc:Bounds x="200" y="480" width="180" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_ManageHR_di" bpmnElement="Task_ManageHR">
        <dc:Bounds x="200" y="580" width="180" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_ManageFinance_di" bpmnElement="Task_ManageFinance">
        <dc:Bounds x="200" y="680" width="180" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_ManageAssets_di" bpmnElement="Task_ManageAssets">
        <dc:Bounds x="200" y="780" width="180" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="End_APQC_di" bpmnElement="End_APQC">
        <dc:Bounds x="200" y="880" width="36" height="36" />
      </bpmndi:BPMNShape>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
</definitions>"#
            .to_string()
    }

    fn porter_xml() -> String {
        r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI"
             xmlns:dc="http://www.omg.org/spec/DD/20100524/DC"
             xmlns:di="http://www.omg.org/spec/DD/20100524/DI"
             id="Definitions_Porter" targetNamespace="http://bpm.ai.studio"
             exporter="BPM AI Studio" exporterVersion="0.1.0">
  <process id="Porter_ValueChain" name="Цепочка создания ценности Портера" isExecutable="false">
    <startEvent id="Start_Porter" name="Начало" />
    <task id="Task_InboundLogistics" name="Внутризаводская логистика" />
    <task id="Task_Operations" name="Операции" />
    <task id="Task_OutboundLogistics" name="Внезаводская логистика" />
    <task id="Task_MarketingSales" name="Маркетинг и продажи" />
    <task id="Task_Service" name="Сервис" />
    <task id="Task_Procurement" name="Закупки (вспомогательные)" />
    <task id="Task_Technology" name="Технологии (вспомогательные)" />
    <task id="Task_HR" name="Управление персоналом (вспомогательные)" />
    <task id="Task_Infrastructure" name="Инфраструктура (вспомогательные)" />
    <endEvent id="End_Porter" name="Конец" />
    <sequenceFlow id="P1" sourceRef="Start_Porter" targetRef="Task_InboundLogistics" />
    <sequenceFlow id="P2" sourceRef="Task_InboundLogistics" targetRef="Task_Operations" />
    <sequenceFlow id="P3" sourceRef="Task_Operations" targetRef="Task_OutboundLogistics" />
    <sequenceFlow id="P4" sourceRef="Task_OutboundLogistics" targetRef="Task_MarketingSales" />
    <sequenceFlow id="P5" sourceRef="Task_MarketingSales" targetRef="Task_Service" />
    <sequenceFlow id="P6" sourceRef="Task_Service" targetRef="End_Porter" />
  </process>
  <bpmndi:BPMNDiagram id="BPMNDiagram_Porter">
    <bpmndi:BPMNPlane id="BPMNPlane_Porter" bpmnElement="Porter_ValueChain">
      <bpmndi:BPMNShape id="Start_Porter_di" bpmnElement="Start_Porter">
        <dc:Bounds x="100" y="100" width="36" height="36" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_InboundLogistics_di" bpmnElement="Task_InboundLogistics">
        <dc:Bounds x="200" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_Operations_di" bpmnElement="Task_Operations">
        <dc:Bounds x="400" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_OutboundLogistics_di" bpmnElement="Task_OutboundLogistics">
        <dc:Bounds x="600" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_MarketingSales_di" bpmnElement="Task_MarketingSales">
        <dc:Bounds x="800" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_Service_di" bpmnElement="Task_Service">
        <dc:Bounds x="1000" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="End_Porter_di" bpmnElement="End_Porter">
        <dc:Bounds x="1200" y="100" width="36" height="36" />
      </bpmndi:BPMNShape>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
</definitions>"#
            .to_string()
    }

    fn si_poc_xml() -> String {
        r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI"
             xmlns:dc="http://www.omg.org/spec/DD/20100524/DC"
             xmlns:di="http://www.omg.org/spec/DD/20100524/DI"
             id="Definitions_SIPOC" targetNamespace="http://bpm.ai.studio"
             exporter="BPM AI Studio" exporterVersion="0.1.0">
  <process id="SIPOC_Process" name="SIPOC — Поставщики, Входы, Процесс, Выходы, Потребители" isExecutable="false">
    <startEvent id="Start_SIPOC" name="Поставщики (Suppliers)" />
    <task id="Task_Inputs" name="Входы (Inputs)" />
    <task id="Task_Process" name="Процесс (Process)" />
    <task id="Task_Outputs" name="Выходы (Outputs)" />
    <task id="Task_Customers" name="Потребители (Customers)" />
    <endEvent id="End_SIPOC" name="Конец" />
    <sequenceFlow id="S1" sourceRef="Start_SIPOC" targetRef="Task_Inputs" />
    <sequenceFlow id="S2" sourceRef="Task_Inputs" targetRef="Task_Process" />
    <sequenceFlow id="S3" sourceRef="Task_Process" targetRef="Task_Outputs" />
    <sequenceFlow id="S4" sourceRef="Task_Outputs" targetRef="Task_Customers" />
    <sequenceFlow id="S5" sourceRef="Task_Customers" targetRef="End_SIPOC" />
  </process>
  <bpmndi:BPMNDiagram id="BPMNDiagram_SIPOC">
    <bpmndi:BPMNPlane id="BPMNPlane_SIPOC" bpmnElement="SIPOC_Process">
      <bpmndi:BPMNShape id="Start_SIPOC_di" bpmnElement="Start_SIPOC">
        <dc:Bounds x="100" y="100" width="36" height="36" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_Inputs_di" bpmnElement="Task_Inputs">
        <dc:Bounds x="200" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_Process_di" bpmnElement="Task_Process">
        <dc:Bounds x="400" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_Outputs_di" bpmnElement="Task_Outputs">
        <dc:Bounds x="600" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_Customers_di" bpmnElement="Task_Customers">
        <dc:Bounds x="800" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="End_SIPOC_di" bpmnElement="End_SIPOC">
        <dc:Bounds x="1000" y="100" width="36" height="36" />
      </bpmndi:BPMNShape>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
</definitions>"#.to_string()
    }

    fn o2c_xml() -> String {
        r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI"
             xmlns:dc="http://www.omg.org/spec/DD/20100524/DC"
             xmlns:di="http://www.omg.org/spec/DD/20100524/DI"
             id="Definitions_O2C" targetNamespace="http://bpm.ai.studio"
             exporter="BPM AI Studio" exporterVersion="0.1.0">
  <process id="OrderToCash" name="Order-to-Cash (O2C)" isExecutable="false">
    <startEvent id="Start_O2C" name="Приём заказа" />
    <task id="Task_ProcessOrder" name="Обработка заказа" />
    <task id="Task_FulfillOrder" name="Выполнение заказа (отгрузка)" />
    <task id="Task_Invoice" name="Выставление счёта" />
    <task id="Task_ReceivePayment" name="Получение платежа" />
    <endEvent id="End_O2C" name="Оплата получена" />
    <sequenceFlow id="O1" sourceRef="Start_O2C" targetRef="Task_ProcessOrder" />
    <sequenceFlow id="O2" sourceRef="Task_ProcessOrder" targetRef="Task_FulfillOrder" />
    <sequenceFlow id="O3" sourceRef="Task_FulfillOrder" targetRef="Task_Invoice" />
    <sequenceFlow id="O4" sourceRef="Task_Invoice" targetRef="Task_ReceivePayment" />
    <sequenceFlow id="O5" sourceRef="Task_ReceivePayment" targetRef="End_O2C" />
  </process>
  <bpmndi:BPMNDiagram id="BPMNDiagram_O2C">
    <bpmndi:BPMNPlane id="BPMNPlane_O2C" bpmnElement="OrderToCash">
      <bpmndi:BPMNShape id="Start_O2C_di" bpmnElement="Start_O2C">
        <dc:Bounds x="100" y="100" width="36" height="36" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_ProcessOrder_di" bpmnElement="Task_ProcessOrder">
        <dc:Bounds x="200" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_FulfillOrder_di" bpmnElement="Task_FulfillOrder">
        <dc:Bounds x="400" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_Invoice_di" bpmnElement="Task_Invoice">
        <dc:Bounds x="600" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_ReceivePayment_di" bpmnElement="Task_ReceivePayment">
        <dc:Bounds x="800" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="End_O2C_di" bpmnElement="End_O2C">
        <dc:Bounds x="1000" y="100" width="36" height="36" />
      </bpmndi:BPMNShape>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
</definitions>"#
            .to_string()
    }

    fn p2p_xml() -> String {
        r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI"
             xmlns:dc="http://www.omg.org/spec/DD/20100524/DC"
             xmlns:di="http://www.omg.org/spec/DD/20100524/DI"
             id="Definitions_P2P" targetNamespace="http://bpm.ai.studio"
             exporter="BPM AI Studio" exporterVersion="0.1.0">
  <process id="ProcureToPay" name="Procure-to-Pay (P2P)" isExecutable="false">
    <startEvent id="Start_P2P" name="Идентификация потребности" />
    <task id="Task_SelectSupplier" name="Выбор поставщика" />
    <task id="Task_PlaceOrder" name="Оформление заказа" />
    <task id="Task_ReceiveGoods" name="Приёмка товаров/услуг" />
    <task id="Task_ReceiveInvoice" name="Получение счёта" />
    <task id="Task_PayInvoice" name="Оплата счёта" />
    <endEvent id="End_P2P" name="Оплата выполнена" />
    <sequenceFlow id="P1" sourceRef="Start_P2P" targetRef="Task_SelectSupplier" />
    <sequenceFlow id="P2" sourceRef="Task_SelectSupplier" targetRef="Task_PlaceOrder" />
    <sequenceFlow id="P3" sourceRef="Task_PlaceOrder" targetRef="Task_ReceiveGoods" />
    <sequenceFlow id="P4" sourceRef="Task_ReceiveGoods" targetRef="Task_ReceiveInvoice" />
    <sequenceFlow id="P5" sourceRef="Task_ReceiveInvoice" targetRef="Task_PayInvoice" />
    <sequenceFlow id="P6" sourceRef="Task_PayInvoice" targetRef="End_P2P" />
  </process>
  <bpmndi:BPMNDiagram id="BPMNDiagram_P2P">
    <bpmndi:BPMNPlane id="BPMNPlane_P2P" bpmnElement="ProcureToPay">
      <bpmndi:BPMNShape id="Start_P2P_di" bpmnElement="Start_P2P">
        <dc:Bounds x="100" y="100" width="36" height="36" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_SelectSupplier_di" bpmnElement="Task_SelectSupplier">
        <dc:Bounds x="200" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_PlaceOrder_di" bpmnElement="Task_PlaceOrder">
        <dc:Bounds x="400" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_ReceiveGoods_di" bpmnElement="Task_ReceiveGoods">
        <dc:Bounds x="600" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_ReceiveInvoice_di" bpmnElement="Task_ReceiveInvoice">
        <dc:Bounds x="800" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Task_PayInvoice_di" bpmnElement="Task_PayInvoice">
        <dc:Bounds x="1000" y="100" width="140" height="60" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="End_P2P_di" bpmnElement="End_P2P">
        <dc:Bounds x="1200" y="100" width="36" height="36" />
      </bpmndi:BPMNShape>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
</definitions>"#
            .to_string()
    }

    fn default_xml() -> String {
        r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL"
             xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL"
             id="Definitions_Template" targetNamespace="http://bpm.ai.studio"
             exporter="BPM AI Studio" exporterVersion="0.1.0">
  <process id="Template_Process" name="Шаблон" isExecutable="false">
    <startEvent id="Start_Template" name="Начало" />
    <endEvent id="End_Template" name="Конец" />
  </process>
  <bpmndi:BPMNDiagram id="BPMNDiagram_Template">
    <bpmndi:BPMNPlane id="BPMNPlane_Template" bpmnElement="Template_Process">
      <bpmndi:BPMNShape id="Start_Template_di" bpmnElement="Start_Template">
        <dc:Bounds x="100" y="100" width="36" height="36" />
      </bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="End_Template_di" bpmnElement="End_Template">
        <dc:Bounds x="300" y="100" width="36" height="36" />
      </bpmndi:BPMNShape>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
</definitions>"#
            .to_string()
    }
}
