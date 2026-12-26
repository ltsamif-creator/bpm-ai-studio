use crate::handlers::{
    is_task_element_type, parse_properties, prop_f64, prop_string, ApiError, AppState,
};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use tracing::info;

const MONTHLY_NORM_HOURS: f64 = 160.0;
const MAX_DEPTH: usize = 12;

/// Функционально-стоимостной анализ (ФСА / ABC, BPM CBOK глава 7).
pub struct FcaHandlers;

#[derive(Clone)]
struct PositionInfo {
    id: String,
    unit_id: String,
    name: String,
    role_code: Option<String>,
    rate_per_hour: f64,
    headcount: i64,
}

struct Params {
    frequency_month: f64,
    include_children: bool,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            frequency_month: 1.0,
            include_children: true,
        }
    }
}

#[derive(Default, Clone, Copy)]
struct Totals {
    task_count: u64,
    duration: f64,
    cost: f64,
}

#[derive(Default)]
struct PositionAgg {
    position_id: Option<String>,
    position_name: String,
    unit_id: Option<String>,
    unit_name: String,
    rate_per_hour: f64,
    headcount: i64,
    task_count: u64,
    duration: f64,
    cost: f64,
}

#[derive(Default)]
struct UnitAgg {
    unit_id: Option<String>,
    unit_name: String,
    task_count: u64,
    duration: f64,
    cost: f64,
}

#[derive(Default, Clone, Copy)]
struct ValueAgg {
    task_count: u64,
    duration: f64,
    cost: f64,
}

struct TaskCtx<'a> {
    diagram_id: &'a str,
    diagram_name: &'a str,
    element_id: &'a str,
    element_name: &'a str,
}

fn round2(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    (value * 100.0).round() / 100.0
}

fn round4(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    (value * 10_000.0).round() / 10_000.0
}

fn parse_number(value: &Value) -> Option<f64> {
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

fn normalize_value_type(props: &serde_json::Map<String, Value>) -> (String, Option<String>) {
    match prop_string(props, "valueType") {
        None => ("BVA".to_string(), None),
        Some(raw) => {
            let upper = raw.to_ascii_uppercase();
            if matches!(upper.as_str(), "VA" | "BVA" | "NVA") {
                (upper, None)
            } else {
                ("BVA".to_string(), Some(raw))
            }
        }
    }
}

fn load_params(conn: &Connection, diagram_id: &str) -> Result<Params, ApiError> {
    let row = conn
        .query_row(
            "SELECT frequency_month, include_children FROM fca_params WHERE diagram_id = ?1",
            params![diagram_id],
            |row| Ok((row.get::<_, f64>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?;
    Ok(match row {
        Some((frequency_month, include_children)) => Params {
            frequency_month: if frequency_month.is_finite() && frequency_month > 0.0 {
                frequency_month
            } else {
                1.0
            },
            include_children: include_children != 0,
        },
        None => Params::default(),
    })
}

fn diagram_name(conn: &Connection, diagram_id: &str) -> Result<Option<String>, ApiError> {
    Ok(conn
        .query_row(
            "SELECT name FROM diagrams WHERE id = ?1",
            params![diagram_id],
            |row| row.get::<_, String>(0),
        )
        .optional()?)
}

struct ReportBuilder<'a> {
    conn: &'a Connection,
    units: &'a HashMap<String, String>,
    positions: &'a BTreeMap<String, PositionInfo>,
    existing_diagrams: &'a HashSet<String>,
    params: &'a Params,
    tasks: Vec<Value>,
    warnings: Vec<Value>,
    by_process: Vec<Value>,
    by_position: BTreeMap<String, PositionAgg>,
    by_unit: BTreeMap<String, UnitAgg>,
    by_value: BTreeMap<String, ValueAgg>,
    stack: Vec<String>,
    automated_count: u64,
    unassigned_count: u64,
    missing_duration_count: u64,
}

impl<'a> ReportBuilder<'a> {
    fn new(
        conn: &'a Connection,
        units: &'a HashMap<String, String>,
        positions: &'a BTreeMap<String, PositionInfo>,
        existing_diagrams: &'a HashSet<String>,
        params: &'a Params,
    ) -> Self {
        let mut by_value = BTreeMap::new();
        for value_type in ["VA", "BVA", "NVA"] {
            by_value.insert(value_type.to_string(), ValueAgg::default());
        }
        Self {
            conn,
            units,
            positions,
            existing_diagrams,
            params,
            tasks: Vec::new(),
            warnings: Vec::new(),
            by_process: Vec::new(),
            by_position: BTreeMap::new(),
            by_unit: BTreeMap::new(),
            by_value,
            stack: Vec::new(),
            automated_count: 0,
            unassigned_count: 0,
            missing_duration_count: 0,
        }
    }

    fn warn(&mut self, code: &str, message: String, ctx: Option<&TaskCtx<'_>>) {
        let mut warning = json!({
            "code": code,
            "message": message,
        });
        if let (Some(ctx), Some(object)) = (ctx, warning.as_object_mut()) {
            object.insert(
                "elementId".to_string(),
                Value::String(ctx.element_id.to_string()),
            );
            object.insert(
                "elementName".to_string(),
                Value::String(ctx.element_name.to_string()),
            );
            object.insert(
                "diagramId".to_string(),
                Value::String(ctx.diagram_id.to_string()),
            );
            object.insert(
                "processName".to_string(),
                Value::String(ctx.diagram_name.to_string()),
            );
        }
        self.warnings.push(warning);
    }

    fn resolve_position(
        &self,
        assignee_id: Option<&str>,
        role: Option<&str>,
    ) -> (Option<PositionInfo>, bool) {
        let mut unknown_position = false;
        if let Some(id) = assignee_id {
            if let Some(position) = self.positions.get(id) {
                return (Some(position.clone()), false);
            }
            unknown_position = true;
        }
        if let Some(role_text) = role {
            let role_key = role_text.trim().to_lowercase();
            if !role_key.is_empty() {
                if let Some((_, position)) = self.positions.iter().find(|(_, position)| {
                    position
                        .role_code
                        .as_deref()
                        .map(|code| code.trim().to_lowercase() == role_key)
                        .unwrap_or(false)
                }) {
                    return (Some(position.clone()), unknown_position);
                }
                if let Some((_, position)) = self
                    .positions
                    .iter()
                    .find(|(_, position)| position.name.trim().to_lowercase() == role_key)
                {
                    return (Some(position.clone()), unknown_position);
                }
            }
        }
        (None, unknown_position)
    }

    fn visit(&mut self, diagram_id: &str, depth: usize) -> Result<Totals, ApiError> {
        let process_name = match diagram_name(self.conn, diagram_id)? {
            Some(name) => name,
            None => return Ok(Totals::default()),
        };

        self.stack.push(diagram_id.to_string());
        let by_process_index = self.by_process.len();
        self.by_process.push(Value::Null);

        let mut elements: Vec<(String, String, Option<String>, Option<String>)> = Vec::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT id, element_type, name, properties
                 FROM elements
                 WHERE diagram_id = ?1
                 ORDER BY y ASC, x ASC, name COLLATE NOCASE ASC",
            )?;
            let rows = stmt.query_map(params![diagram_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            })?;
            for row in rows {
                elements.push(row?);
            }
        }

        let frequency = self.params.frequency_month;
        let mut direct = Totals::default();
        let mut child_links: Vec<(String, String, String)> = Vec::new();

        for (element_id, element_type, raw_name, raw_props) in elements {
            if !is_task_element_type(&element_type) {
                continue;
            }
            let props = parse_properties(raw_props.as_deref());
            let element_name = raw_name
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| element_type.clone());
            let ctx = TaskCtx {
                diagram_id,
                diagram_name: &process_name,
                element_id: &element_id,
                element_name: &element_name,
            };

            let call_like = matches!(element_type.as_str(), "callActivity" | "subprocess");
            let target_id = if call_like {
                prop_string(&props, "calledDiagramId")
            } else {
                None
            };
            let target_exists = target_id
                .as_deref()
                .map(|target| self.existing_diagrams.contains(target))
                .unwrap_or(false);
            let duration_opt = prop_f64(&props, "durationMin").filter(|value| *value > 0.0);

            if call_like && self.params.include_children {
                if let Some(target) = target_id.as_deref() {
                    if target_exists {
                        child_links.push((
                            target.to_string(),
                            element_id.clone(),
                            element_name.clone(),
                        ));
                        if duration_opt.is_none() {
                            // Составной шаг: стоимость и длительность берутся из дочернего процесса.
                            continue;
                        }
                    } else {
                        self.warn(
                            "missing_called_process",
                            format!(
                                "Вызываемый процесс для шага «{}» не найден в базе",
                                element_name
                            ),
                            Some(&ctx),
                        );
                    }
                } else {
                    self.warn(
                        "missing_called_process",
                        format!(
                            "Для шага «{}» не указан вызываемый процесс (calledDiagramId)",
                            element_name
                        ),
                        Some(&ctx),
                    );
                }
            }

            let mut task_warnings: Vec<&'static str> = Vec::new();

            let duration = match duration_opt {
                Some(value) => value,
                None => {
                    task_warnings.push("missing_duration");
                    self.missing_duration_count += 1;
                    self.warn(
                        "missing_duration",
                        format!(
                            "Не указана длительность задачи «{}» (durationMin)",
                            element_name
                        ),
                        Some(&ctx),
                    );
                    0.0
                }
            };

            let role = prop_string(&props, "role");
            let assignee_id = prop_string(&props, "assigneePositionId");
            let (resolved, unknown_position) =
                self.resolve_position(assignee_id.as_deref(), role.as_deref());
            if unknown_position {
                task_warnings.push("unknown_position");
                let missing_id = assignee_id.as_deref().unwrap_or("");
                self.warn(
                    "unknown_position",
                    format!(
                        "Должность {} для задачи «{}» не найдена в оргструктуре",
                        missing_id, element_name
                    ),
                    Some(&ctx),
                );
            }

            let automated =
                resolved.is_none() && matches!(element_type.as_str(), "serviceTask" | "scriptTask");
            if resolved.is_none() && !automated {
                task_warnings.push("missing_assignee");
                self.unassigned_count += 1;
                self.warn(
                    "missing_assignee",
                    format!(
                        "Для задачи «{}» не назначена должность или роль из оргструктуры",
                        element_name
                    ),
                    Some(&ctx),
                );
            }
            let rate_per_hour = resolved
                .as_ref()
                .map(|position| position.rate_per_hour)
                .unwrap_or(0.0);
            if resolved.is_some() && rate_per_hour <= 0.0 {
                task_warnings.push("zero_rate");
                self.warn(
                    "zero_rate",
                    format!(
                        "Для должности задачи «{}» не задана ставка (ratePerHour = 0)",
                        element_name
                    ),
                    Some(&ctx),
                );
            }

            let (value_type, invalid_value_type) = normalize_value_type(&props);
            if let Some(raw) = invalid_value_type {
                task_warnings.push("invalid_value_type");
                self.warn(
                    "invalid_value_type",
                    format!(
                        "Недопустимый тип ценности «{}» у задачи «{}»; использован BVA",
                        raw, element_name
                    ),
                    Some(&ctx),
                );
            }

            // Функциональная модель ФСА: формулировка функции «глагол + существительное»,
            // классификация (main/auxiliary/excessive/missing) и значимость 0–10.
            let function_formula = prop_string(&props, "functionFormula");
            let explicit_functional_type = prop_string(&props, "functionalType").and_then(|raw| {
                let lower = raw.to_lowercase();
                if matches!(
                    lower.as_str(),
                    "main" | "auxiliary" | "excessive" | "missing"
                ) {
                    Some(lower)
                } else {
                    None
                }
            });
            let functional_type =
                explicit_functional_type
                    .clone()
                    .unwrap_or_else(|| match value_type.as_str() {
                        "VA" => "main".to_string(),
                        "BVA" => "auxiliary".to_string(),
                        _ => "excessive".to_string(),
                    });
            let functional_type_source = if explicit_functional_type.is_some() {
                "explicit"
            } else {
                "derived_from_value_type"
            };
            let significance =
                prop_f64(&props, "significance").filter(|value| (0.0..=10.0).contains(value));

            let cost_per_instance = if automated {
                0.0
            } else {
                duration / 60.0 * rate_per_hour
            };
            if automated {
                self.automated_count += 1;
            }

            let (position_name, unit_id, unit_name, headcount) = match &resolved {
                Some(position) => {
                    let unit_name = self
                        .units
                        .get(&position.unit_id)
                        .cloned()
                        .unwrap_or_else(|| "Без подразделения".to_string());
                    (
                        position.name.clone(),
                        Some(position.unit_id.clone()),
                        unit_name,
                        position.headcount,
                    )
                }
                None if automated => (
                    "Автоматизировано".to_string(),
                    None,
                    "Автоматизировано".to_string(),
                    0,
                ),
                None => (
                    "Не назначено".to_string(),
                    None,
                    "Не назначено".to_string(),
                    0,
                ),
            };

            self.tasks.push(json!({
                "elementId": element_id,
                "diagramId": diagram_id,
                "processName": process_name,
                "elementType": element_type,
                "name": element_name,
                "depth": depth,
                "role": role.unwrap_or_default(),
                "assigneePositionId": resolved.as_ref().map(|position| position.id.clone()),
                "positionName": position_name,
                "unitId": unit_id,
                "unitName": unit_name,
                "durationMin": round2(duration),
                "valueType": value_type,
                "ratePerHour": round2(rate_per_hour),
                "costPerInstance": round2(cost_per_instance),
                "costMonth": round2(cost_per_instance * frequency),
                "automated": automated,
                "functionFormula": function_formula.clone().unwrap_or_else(|| element_name.clone()),
                "functionFormulaProvided": function_formula.is_some(),
                "functionalType": functional_type,
                "functionalTypeSource": functional_type_source,
                "significance": significance.map(round2),
                "warnings": task_warnings,
            }));

            direct.task_count += 1;
            direct.duration += duration;
            direct.cost += cost_per_instance;

            let value_agg = self.by_value.entry(value_type).or_default();
            value_agg.task_count += 1;
            value_agg.duration += duration;
            value_agg.cost += cost_per_instance;

            let position_key = match &resolved {
                Some(position) => position.id.clone(),
                None if automated => "__automated__".to_string(),
                None => "__unassigned__".to_string(),
            };
            let position_agg = self
                .by_position
                .entry(position_key.clone())
                .or_insert_with(|| PositionAgg {
                    position_id: resolved.as_ref().map(|position| position.id.clone()),
                    position_name: position_name.clone(),
                    unit_id: unit_id.clone(),
                    unit_name: unit_name.clone(),
                    rate_per_hour,
                    headcount,
                    task_count: 0,
                    duration: 0.0,
                    cost: 0.0,
                });
            position_agg.task_count += 1;
            position_agg.duration += duration;
            position_agg.cost += cost_per_instance;

            let unit_key = unit_id.clone().unwrap_or_else(|| position_key.clone());
            let unit_agg = self.by_unit.entry(unit_key).or_insert_with(|| UnitAgg {
                unit_id: unit_id.clone(),
                unit_name: unit_name.clone(),
                task_count: 0,
                duration: 0.0,
                cost: 0.0,
            });
            unit_agg.task_count += 1;
            unit_agg.duration += duration;
            unit_agg.cost += cost_per_instance;
        }

        let mut subtree = direct;
        for (target_id, call_element_id, call_element_name) in child_links {
            if self.stack.iter().any(|id| id == &target_id) {
                let target_name =
                    diagram_name(self.conn, &target_id)?.unwrap_or_else(|| target_id.clone());
                let ctx = TaskCtx {
                    diagram_id,
                    diagram_name: &process_name,
                    element_id: &call_element_id,
                    element_name: &call_element_name,
                };
                self.warn(
                    "cycle",
                    format!(
                        "Обнаружен цикл вызовов: процесс «{}» уже присутствует в цепочке",
                        target_name
                    ),
                    Some(&ctx),
                );
                continue;
            }
            if depth >= MAX_DEPTH {
                let ctx = TaskCtx {
                    diagram_id,
                    diagram_name: &process_name,
                    element_id: &call_element_id,
                    element_name: &call_element_name,
                };
                self.warn(
                    "depth_limit",
                    format!(
                        "Достигнута максимальная глубина свёртки ({}) для процесса «{}»",
                        MAX_DEPTH, call_element_name
                    ),
                    Some(&ctx),
                );
                continue;
            }
            let child_totals = self.visit(&target_id, depth + 1)?;
            subtree.task_count += child_totals.task_count;
            subtree.duration += child_totals.duration;
            subtree.cost += child_totals.cost;
        }

        self.stack.pop();
        self.by_process[by_process_index] = json!({
            "diagramId": diagram_id,
            "processName": process_name,
            "depth": depth,
            "taskCount": subtree.task_count,
            "directTaskCount": direct.task_count,
            "durationPerInstanceMin": round2(subtree.duration),
            "durationMonthMin": round2(subtree.duration * frequency),
            "costPerInstance": round2(subtree.cost),
            "costMonth": round2(subtree.cost * frequency),
            "directDurationMin": round2(direct.duration),
            "directCostPerInstance": round2(direct.cost),
        });

        Ok(subtree)
    }

    fn by_position_json(&self) -> Vec<Value> {
        let frequency = self.params.frequency_month;
        let mut items: Vec<Value> = self
            .by_position
            .values()
            .map(|aggregate| {
                json!({
                    "positionId": aggregate.position_id,
                    "positionName": aggregate.position_name,
                    "unitId": aggregate.unit_id,
                    "unitName": aggregate.unit_name,
                    "ratePerHour": round2(aggregate.rate_per_hour),
                    "headcount": aggregate.headcount,
                    "taskCount": aggregate.task_count,
                    "durationPerInstanceMin": round2(aggregate.duration),
                    "durationMonthMin": round2(aggregate.duration * frequency),
                    "costPerInstance": round2(aggregate.cost),
                    "costMonth": round2(aggregate.cost * frequency),
                    "fte": round4(aggregate.duration * frequency / 60.0 / MONTHLY_NORM_HOURS),
                })
            })
            .collect();
        items.sort_by(|left, right| {
            let lc = left.get("costMonth").and_then(Value::as_f64).unwrap_or(0.0);
            let rc = right
                .get("costMonth")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            rc.partial_cmp(&lc)
                .unwrap_or(Ordering::Equal)
                .then_with(|| {
                    let ln = left
                        .get("positionName")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let rn = right
                        .get("positionName")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    ln.cmp(rn)
                })
        });
        items
    }

    fn by_unit_json(&self) -> Vec<Value> {
        let frequency = self.params.frequency_month;
        let mut items: Vec<Value> = self
            .by_unit
            .values()
            .map(|aggregate| {
                json!({
                    "unitId": aggregate.unit_id,
                    "unitName": aggregate.unit_name,
                    "taskCount": aggregate.task_count,
                    "durationPerInstanceMin": round2(aggregate.duration),
                    "durationMonthMin": round2(aggregate.duration * frequency),
                    "costPerInstance": round2(aggregate.cost),
                    "costMonth": round2(aggregate.cost * frequency),
                })
            })
            .collect();
        items.sort_by(|left, right| {
            let lc = left.get("costMonth").and_then(Value::as_f64).unwrap_or(0.0);
            let rc = right
                .get("costMonth")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            rc.partial_cmp(&lc)
                .unwrap_or(Ordering::Equal)
                .then_with(|| {
                    let ln = left.get("unitName").and_then(Value::as_str).unwrap_or("");
                    let rn = right.get("unitName").and_then(Value::as_str).unwrap_or("");
                    ln.cmp(rn)
                })
        });
        items
    }

    fn by_value_json(&self, total: Totals) -> Vec<Value> {
        let frequency = self.params.frequency_month;
        let total_cost = total.cost;
        let total_duration = total.duration;
        let cost_share = |value: f64| {
            if total_cost > 0.0 {
                round4(value / total_cost)
            } else {
                0.0
            }
        };
        let duration_share = |value: f64| {
            if total_duration > 0.0 {
                round4(value / total_duration)
            } else {
                0.0
            }
        };
        let labels = [
            ("VA", "Ценность для клиента"),
            ("BVA", "Ценность для бизнеса"),
            ("NVA", "Потери / не добавляет ценности"),
        ];
        labels
            .iter()
            .map(|(code, label)| {
                let aggregate = self.by_value.get(*code).copied().unwrap_or_default();
                json!({
                    "valueType": code,
                    "label": label,
                    "taskCount": aggregate.task_count,
                    "durationMin": round2(aggregate.duration),
                    "durationMonthMin": round2(aggregate.duration * frequency),
                    "costPerInstance": round2(aggregate.cost),
                    "costMonth": round2(aggregate.cost * frequency),
                    "costShare": cost_share(aggregate.cost),
                    "durationShare": duration_share(aggregate.duration),
                })
            })
            .collect()
    }
}

fn functional_recommendation(
    diagnosis: &str,
    name: &str,
    coefficient: Option<f64>,
    cost: f64,
    frequency: f64,
) -> String {
    match diagnosis {
        "overpriced" => format!(
            "«{}»: стоимость превышает значимость на {:.1} п.п. — снизить затраты (автоматизация, устранение дублирования, пересмотр способа реализации).",
            name,
            coefficient.unwrap_or(0.0) * 100.0
        ),
        "underfunded" => format!(
            "«{}»: значимость превышает стоимость на {:.1} п.п. — функция недофинансирована; улучшить качество и надёжность реализации.",
            name,
            -coefficient.unwrap_or(0.0) * 100.0
        ),
        "excessive" => format!(
            "«{}»: избыточная функция (стоимость {:.2} ₽/экз., {:.2} ₽/мес) — кандидат на устранение или сокращение объёма.",
            name,
            cost,
            cost * frequency
        ),
        "missing" => format!(
            "«{}»: недостающая функция — рассмотреть добавление шага/носителя функции.",
            name
        ),
        "insufficient_data" => format!(
            "«{}»: оцените значимость функции по шкале 0–10 (свойство significance), чтобы рассчитать Fi и коэффициент Ci − Fi.",
            name
        ),
        _ => String::new(),
    }
}

/// Функциональная часть ФСА (BPM CBOK гл. 7, теория ФСА):
/// Ci — доля затрат функции, Fi — доля значимости, коэффициент = Ci − Fi.
/// Диагностика: overpriced (Ci > Fi + 5 п.п.), underfunded (Ci < Fi − 5 п.п.),
/// excessive (избыточная функция / значимость 0), missing (недостающая функция),
/// insufficient_data (значимость не оценена), balanced (баланс).
fn build_functional_analysis(tasks: &mut [Value], total_cost: f64, frequency: f64) -> Value {
    let total_significance: f64 = tasks
        .iter()
        .filter_map(|task| task.get("significance").and_then(Value::as_f64))
        .sum();

    let mut by_type: BTreeMap<&'static str, u64> = BTreeMap::new();
    for key in ["main", "auxiliary", "excessive", "missing"] {
        by_type.insert(key, 0);
    }

    let mut explicit_formula_count = 0u64;
    let mut missing_formula_tasks: Vec<Value> = Vec::new();
    let mut significance_assessed_count = 0u64;
    let mut overpriced_count = 0u64;
    let mut underfunded_count = 0u64;
    let mut balanced_count = 0u64;
    let mut insufficient_data_count = 0u64;
    let mut excessive_count = 0u64;
    let mut missing_count = 0u64;
    let mut excessive_cost = 0.0;
    let mut problem_zones: Vec<Value> = Vec::new();
    let mut recommendations: Vec<String> = Vec::new();

    for task in tasks.iter_mut() {
        let name = task
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let element_id = task
            .get("elementId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let formula_provided = task
            .get("functionFormulaProvided")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let formula = task
            .get("functionFormula")
            .and_then(Value::as_str)
            .unwrap_or(&name)
            .to_string();
        let raw_type = task
            .get("functionalType")
            .and_then(Value::as_str)
            .unwrap_or("auxiliary")
            .to_string();
        let type_key = match raw_type.as_str() {
            "main" => "main",
            "excessive" => "excessive",
            "missing" => "missing",
            _ => "auxiliary",
        };
        *by_type.entry(type_key).or_insert(0) += 1;

        if formula_provided {
            explicit_formula_count += 1;
        } else {
            missing_formula_tasks
                .push(json!({ "elementId": element_id.clone(), "name": name.clone() }));
        }

        let significance = task.get("significance").and_then(Value::as_f64);
        let cost = task
            .get("costPerInstance")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let cost_share = if total_cost > 0.0 {
            cost / total_cost
        } else {
            0.0
        };

        let (significance_share, coefficient, diagnosis) = if raw_type == "missing" {
            (None, None, "missing")
        } else if let Some(sig) = significance {
            significance_assessed_count += 1;
            let fi = if total_significance > 0.0 {
                sig / total_significance
            } else {
                0.0
            };
            let coeff = cost_share - fi;
            let diag = if raw_type == "excessive" || sig <= 0.0 {
                "excessive"
            } else if coeff > 0.05 {
                "overpriced"
            } else if coeff < -0.05 {
                "underfunded"
            } else {
                "balanced"
            };
            (Some(fi), Some(coeff), diag)
        } else if raw_type == "excessive" {
            (None, None, "excessive")
        } else {
            (None, None, "insufficient_data")
        };

        match diagnosis {
            "overpriced" => overpriced_count += 1,
            "underfunded" => underfunded_count += 1,
            "balanced" => balanced_count += 1,
            "insufficient_data" => insufficient_data_count += 1,
            "excessive" => {
                excessive_count += 1;
                excessive_cost += cost;
            }
            "missing" => missing_count += 1,
            _ => {}
        }

        let recommendation =
            functional_recommendation(diagnosis, &name, coefficient, cost, frequency);

        if let Some(object) = task.as_object_mut() {
            object.insert("costShare".to_string(), json!(round4(cost_share)));
            object.insert(
                "significanceShare".to_string(),
                json!(significance_share.map(round4)),
            );
            object.insert("coefficient".to_string(), json!(coefficient.map(round4)));
            object.insert(
                "coefficientPercent".to_string(),
                json!(coefficient.map(|value| round2(value * 100.0))),
            );
            object.insert("diagnosis".to_string(), json!(diagnosis));
            if diagnosis != "balanced" {
                object.insert(
                    "functionalRecommendation".to_string(),
                    json!(recommendation.clone()),
                );
            }
        }

        if diagnosis != "balanced" {
            problem_zones.push(json!({
                "elementId": element_id.clone(),
                "name": name.clone(),
                "functionFormula": formula.clone(),
                "functionalType": raw_type,
                "significance": significance.map(round2),
                "costPerInstance": round2(cost),
                "costMonth": round2(cost * frequency),
                "costShare": round4(cost_share),
                "significanceShare": significance_share.map(round4),
                "coefficient": coefficient.map(round4),
                "coefficientPercent": coefficient.map(|value| round2(value * 100.0)),
                "diagnosis": diagnosis,
                "recommendation": recommendation,
            }));
            if recommendations.len() < 40 {
                recommendations.push(recommendation);
            }
        }
        if !formula_provided && recommendations.len() < 40 {
            recommendations.push(format!(
                "«{}»: сформулируйте функцию по правилу «глагол + существительное» и укажите в свойстве functionFormula (сейчас используется название шага).",
                name
            ));
        }
    }

    json!({
        "theory": "ФСА: Ценность = Функция / Стоимость; Ci — доля затрат функции, Fi — доля значимости; коэффициент = Ci − Fi (порог ±5 п.п.)",
        "functionCount": tasks.len(),
        "explicitFormulaCount": explicit_formula_count,
        "missingFormulaCount": missing_formula_tasks.len(),
        "missingFormulaTasks": missing_formula_tasks,
        "significanceAssessedCount": significance_assessed_count,
        "totalSignificance": round2(total_significance),
        "byType": by_type,
        "overpricedCount": overpriced_count,
        "underfundedCount": underfunded_count,
        "balancedCount": balanced_count,
        "insufficientDataCount": insufficient_data_count,
        "excessiveCount": excessive_count,
        "missingFunctionCount": missing_count,
        "excessiveCostPerInstance": round2(excessive_cost),
        "excessiveCostMonth": round2(excessive_cost * frequency),
        "problemZoneCount": problem_zones.len(),
        "problemZones": problem_zones,
        "recommendations": recommendations,
    })
}

impl FcaHandlers {
    pub fn set_params(state: &AppState, diagram_id: &str, args: Value) -> Result<Value, ApiError> {
        let conn = state
            .db
            .lock()
            .map_err(|_| ApiError::internal("Не удалось получить доступ к базе данных"))?;

        let process_name = diagram_name(&conn, diagram_id)?
            .ok_or_else(|| ApiError::not_found(format!("Процесс {} не найден", diagram_id)))?;
        let current = load_params(&conn, diagram_id)?;

        let has_frequency = args.get("frequencyMonth").is_some();
        let has_children = args.get("includeChildren").is_some();
        if !has_frequency && !has_children {
            return Err(ApiError::bad_request(
                "Укажите frequencyMonth и/или includeChildren",
            ));
        }

        let frequency_month = if has_frequency {
            let raw = args.get("frequencyMonth").cloned().unwrap_or(Value::Null);
            let parsed = parse_number(&raw).ok_or_else(|| {
                ApiError::bad_request("Частота запусков в месяц должна быть числом")
            })?;
            if parsed <= 0.0 || parsed > 1_000_000.0 {
                return Err(ApiError::bad_request(
                    "Частота запусков в месяц должна быть больше 0 и не больше 1 000 000",
                ));
            }
            parsed
        } else {
            current.frequency_month
        };

        let include_children = if has_children {
            args.get("includeChildren")
                .and_then(|value| value.as_bool())
                .ok_or_else(|| {
                    ApiError::bad_request("Признак includeChildren должен быть true или false")
                })?
        } else {
            current.include_children
        };

        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO fca_params (diagram_id, frequency_month, include_children, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(diagram_id) DO UPDATE SET
                frequency_month = excluded.frequency_month,
                include_children = excluded.include_children,
                updated_at = excluded.updated_at",
            params![
                diagram_id,
                frequency_month,
                i64::from(include_children),
                now
            ],
        )?;

        info!(
            "fca.set_params: diagramId={} frequencyMonth={} includeChildren={}",
            diagram_id, frequency_month, include_children
        );

        Ok(json!({
            "success": true,
            "params": {
                "diagramId": diagram_id,
                "frequencyMonth": round2(frequency_month),
                "includeChildren": include_children,
            },
            "message": format!("Параметры ФСА для процесса «{}» сохранены", process_name),
        }))
    }

    pub fn report(state: &AppState, diagram_id: &str) -> Result<Value, ApiError> {
        let diagram_id = diagram_id.trim();
        if diagram_id.is_empty() {
            return Err(ApiError::bad_request("Не указан diagramId"));
        }

        let conn = state
            .db
            .lock()
            .map_err(|_| ApiError::internal("Не удалось получить доступ к базе данных"))?;

        let root_name = diagram_name(&conn, diagram_id)?
            .ok_or_else(|| ApiError::not_found(format!("Процесс {} не найден", diagram_id)))?;
        let params = load_params(&conn, diagram_id)?;

        let mut units: HashMap<String, String> = HashMap::new();
        {
            let mut stmt = conn.prepare("SELECT id, name FROM org_units")?;
            let rows = stmt.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            for row in rows {
                let (id, name) = row?;
                units.insert(id, name);
            }
        }

        let mut positions: BTreeMap<String, PositionInfo> = BTreeMap::new();
        {
            let mut stmt = conn.prepare(
                "SELECT id, unit_id, name, role_code, rate_per_hour, headcount
                 FROM org_positions",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(PositionInfo {
                    id: row.get(0)?,
                    unit_id: row.get(1)?,
                    name: row.get(2)?,
                    role_code: row.get(3)?,
                    rate_per_hour: row.get(4)?,
                    headcount: row.get(5)?,
                })
            })?;
            for row in rows {
                let position = row?;
                positions.insert(position.id.clone(), position);
            }
        }

        let mut existing_diagrams: HashSet<String> = HashSet::new();
        {
            let mut stmt = conn.prepare("SELECT id FROM diagrams")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
            for row in rows {
                existing_diagrams.insert(row?);
            }
        }

        let mut builder =
            ReportBuilder::new(&conn, &units, &positions, &existing_diagrams, &params);
        let total = builder.visit(diagram_id, 0)?;

        let frequency = params.frequency_month;
        let duration_month = total.duration * frequency;
        let cost_month = total.cost * frequency;
        let share = |value: f64, base: f64| {
            if base > 0.0 {
                round4(value / base)
            } else {
                0.0
            }
        };
        let va_cost = builder
            .by_value
            .get("VA")
            .map(|value| value.cost)
            .unwrap_or(0.0);
        let bva_cost = builder
            .by_value
            .get("BVA")
            .map(|value| value.cost)
            .unwrap_or(0.0);
        let nva_cost = builder
            .by_value
            .get("NVA")
            .map(|value| value.cost)
            .unwrap_or(0.0);
        let va_duration = builder
            .by_value
            .get("VA")
            .map(|value| value.duration)
            .unwrap_or(0.0);
        let bva_duration = builder
            .by_value
            .get("BVA")
            .map(|value| value.duration)
            .unwrap_or(0.0);
        let nva_duration = builder
            .by_value
            .get("NVA")
            .map(|value| value.duration)
            .unwrap_or(0.0);

        let summary = json!({
            "diagramId": diagram_id,
            "processName": root_name.clone(),
            "frequencyMonth": round2(frequency),
            "includeChildren": params.include_children,
            "taskCount": total.task_count,
            "durationPerInstanceMin": round2(total.duration),
            "durationPerInstanceHours": round2(total.duration / 60.0),
            "durationMonthMin": round2(duration_month),
            "durationMonthHours": round2(duration_month / 60.0),
            "laborCostPerInstance": round2(total.cost),
            "laborCostMonth": round2(cost_month),
            "fte": round4(duration_month / 60.0 / MONTHLY_NORM_HOURS),
            "monthlyNormHours": MONTHLY_NORM_HOURS,
            "vaShare": share(va_cost, total.cost),
            "bvaShare": share(bva_cost, total.cost),
            "nvaShare": share(nva_cost, total.cost),
            "vaDurationShare": share(va_duration, total.duration),
            "bvaDurationShare": share(bva_duration, total.duration),
            "nvaDurationShare": share(nva_duration, total.duration),
            "automatedTaskCount": builder.automated_count,
            "unassignedTaskCount": builder.unassigned_count,
            "missingDurationTaskCount": builder.missing_duration_count,
            "warningCount": builder.warnings.len(),
        });

        let by_position = builder.by_position_json();
        let by_unit = builder.by_unit_json();
        let by_value = builder.by_value_json(total);
        let by_process = std::mem::take(&mut builder.by_process);
        let mut tasks = std::mem::take(&mut builder.tasks);
        let warnings = std::mem::take(&mut builder.warnings);
        let functional = build_functional_analysis(&mut tasks, total.cost, frequency);

        let report = json!({
            "diagramId": diagram_id,
            "processName": root_name,
            "params": {
                "diagramId": diagram_id,
                "frequencyMonth": round2(frequency),
                "includeChildren": params.include_children,
            },
            "summary": summary,
            "functional": functional,
            "tasks": tasks,
            "byPosition": by_position,
            "byUnit": by_unit,
            "byValue": by_value,
            "byProcess": by_process,
            "warnings": warnings,
        });

        Ok(report)
    }
}
