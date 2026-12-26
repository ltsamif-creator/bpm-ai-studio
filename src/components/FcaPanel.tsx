import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  apiClient,
  type FcaReport,
  type ProcessInfo,
} from '../api';
import type { ToastMessage } from '../types';
import {
  AlertCircleIcon,
  AlertTriangleIcon,
  ArrowRightIcon,
  BuildingIcon,
  CalculatorIcon,
  CheckCircleIcon,
  RefreshIcon,
  SitemapIcon,
} from './icons';

interface FcaPanelProps {
  currentDiagramId: string | null;
  refreshKey: number;
  onOpenProcess: (diagramId: string) => void | Promise<void>;
  onOpenOrg: () => void;
  onNotify: (kind: ToastMessage['kind'], message: string, title?: string) => void;
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : 'Неизвестная ошибка';
}

function formatMoney(value: number): string {
  return new Intl.NumberFormat('ru-RU', {
    style: 'currency',
    currency: 'RUB',
    maximumFractionDigits: 0,
  }).format(Number.isFinite(value) ? value : 0);
}

function formatMoneyCompact(value: number): string {
  return new Intl.NumberFormat('ru-RU', {
    style: 'currency',
    currency: 'RUB',
    maximumFractionDigits: 2,
  }).format(Number.isFinite(value) ? value : 0);
}

function formatNumber(value: number, digits = 1): string {
  return new Intl.NumberFormat('ru-RU', {
    maximumFractionDigits: digits,
  }).format(Number.isFinite(value) ? value : 0);
}

function formatPercent(share: number): string {
  return `${formatNumber((Number.isFinite(share) ? share : 0) * 100, 1)} %`;
}

const WARNING_LABELS: Record<string, string> = {
  missing_duration: 'Нет длительности',
  missing_assignee: 'Не назначен исполнитель',
  unknown_position: 'Должность не найдена',
  zero_rate: 'Нулевая ставка',
  invalid_value_type: 'Некорректный тип ценности',
  missing_called_process: 'Не указан вызываемый процесс',
  cycle: 'Цикл вызовов',
  depth_limit: 'Превышена глубина вызовов',
};

const FUNCTIONAL_TYPE_LABELS: Record<string, string> = {
  main: 'Главная',
  auxiliary: 'Вспомогательная',
  excessive: 'Избыточная',
  missing: 'Недостающая',
};

const DIAGNOSIS_LABELS: Record<string, string> = {
  overpriced: 'Переоценена по стоимости',
  underfunded: 'Недофинансирована',
  balanced: 'Баланс',
  excessive: 'Избыточная',
  missing: 'Недостающая',
  insufficient_data: 'Нужна оценка значимости',
};

const DIAGNOSIS_TAG: Record<string, string> = {
  overpriced: 'tag-danger',
  underfunded: 'tag-indigo',
  balanced: 'tag-success',
  excessive: 'tag-danger',
  missing: 'tag-neutral',
  insufficient_data: 'tag-neutral',
};

export default function FcaPanel({
  currentDiagramId,
  refreshKey,
  onOpenProcess,
  onOpenOrg,
  onNotify,
}: FcaPanelProps) {
  const [processes, setProcesses] = useState<ProcessInfo[]>([]);
  const [processesLoading, setProcessesLoading] = useState(true);
  const [selectedId, setSelectedId] = useState<string>(currentDiagramId ?? '');
  const [report, setReport] = useState<FcaReport | null>(null);
  const [reportLoading, setReportLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [frequency, setFrequency] = useState('1');
  const [includeChildren, setIncludeChildren] = useState(true);
  const [taskQuery, setTaskQuery] = useState('');
  const [showAllTasks, setShowAllTasks] = useState(false);

  const loadProcesses = useCallback(async () => {
    setProcessesLoading(true);
    try {
      const data = await apiClient.fetchProcesses();
      setProcesses(data.processes);
      setSelectedId((previous) => {
        if (previous && data.processes.some((item) => item.diagramId === previous)) {
          return previous;
        }
        if (
          currentDiagramId &&
          data.processes.some((item) => item.diagramId === currentDiagramId)
        ) {
          return currentDiagramId;
        }
        return data.processes[0]?.diagramId ?? '';
      });
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setProcessesLoading(false);
    }
  }, [currentDiagramId]);

  useEffect(() => {
    void loadProcesses();
  }, [loadProcesses, refreshKey]);

  useEffect(() => {
    if (currentDiagramId && processes.some((item) => item.diagramId === currentDiagramId)) {
      setSelectedId(currentDiagramId);
    }
  }, [currentDiagramId, processes]);

  const loadReport = useCallback(async (diagramId: string) => {
    if (!diagramId) {
      setReport(null);
      return;
    }
    setReportLoading(true);
    setError(null);
    try {
      const data = await apiClient.fetchFcaReport(diagramId);
      setReport(data);
      setFrequency(String(data.params.frequencyMonth));
      setIncludeChildren(data.params.includeChildren);
    } catch (err) {
      setError(errorMessage(err));
      setReport(null);
    } finally {
      setReportLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadReport(selectedId);
  }, [selectedId, loadReport]);

  const selectedProcess = useMemo(
    () => processes.find((item) => item.diagramId === selectedId) ?? null,
    [processes, selectedId]
  );

  const handleSaveParams = async () => {
    if (!selectedId) return;
    const parsedFrequency = Number(frequency.replace(',', '.'));
    if (!Number.isFinite(parsedFrequency) || parsedFrequency <= 0) {
      onNotify('warning', 'Частота запусков должна быть числом больше нуля', 'ФСА');
      return;
    }
    setSaving(true);
    try {
      const result = await apiClient.saveFcaParams(selectedId, {
        frequencyMonth: parsedFrequency,
        includeChildren,
      });
      onNotify('success', result.message, 'ФСА');
      await loadReport(selectedId);
    } catch (err) {
      onNotify('error', errorMessage(err), 'ФСА');
    } finally {
      setSaving(false);
    }
  };

  const tasks = report?.tasks ?? [];
  const filteredTasks = useMemo(() => {
    const needle = taskQuery.trim().toLowerCase();
    const list = needle
      ? tasks.filter(
          (task) =>
            task.name.toLowerCase().includes(needle) ||
            task.processName.toLowerCase().includes(needle) ||
            task.positionName.toLowerCase().includes(needle) ||
            task.role.toLowerCase().includes(needle)
        )
      : tasks;
    return showAllTasks ? list : list.slice(0, 25);
  }, [tasks, taskQuery, showAllTasks]);

  const summary = report?.summary;
  const hasWarnings = (report?.warnings.length ?? 0) > 0;

  return (
    <div className="fca-view">
      <div className="view-header">
        <div className="view-header-text">
          <div className="view-kicker">
            <CalculatorIcon size={14} />
            BPM CBOK · глава 7 · ABC / функционально-стоимостной анализ
          </div>
          <h1 className="view-title">Функционально-стоимостной анализ</h1>
          <p className="view-subtitle">
            Стоимость и трудоёмкость процесса по должностям, подразделениям и типам ценности
            (VA / BVA / NVA). Учитывает дочерние процессы, длительности задач и ставки из
            оргструктуры.
          </p>
        </div>
        <div className="view-header-actions">
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={() => {
              void loadProcesses();
              if (selectedId) void loadReport(selectedId);
            }}
            disabled={processesLoading || reportLoading || saving}
          >
            <RefreshIcon size={15} />
            Пересчитать
          </button>
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={onOpenOrg}
            title="Перейти к оргструктуре и ставкам"
          >
            <BuildingIcon size={15} />
            Оргструктура и ставки
          </button>
        </div>
      </div>

      {error && (
        <div className="view-banner is-error">
          <AlertCircleIcon size={16} />
          <span>{error}</span>
          {selectedId && (
            <button
              type="button"
              className="link-btn"
              onClick={() => {
                void loadReport(selectedId);
              }}
            >
              Повторить
            </button>
          )}
        </div>
      )}

      {!processesLoading && processes.length === 0 ? (
        <div className="fca-empty">
          <div className="fca-empty-icon">
            <CalculatorIcon size={28} />
          </div>
          <h2>Пока нет процессов для расчёта</h2>
          <p>
            Создайте процесс на холсте, задайте длительность и тип ценности задач, а затем
            добавьте подразделения, должности и ставки в оргструктуре.
          </p>
          <button type="button" className="btn btn-secondary btn-sm" onClick={onOpenOrg}>
            <BuildingIcon size={15} />
            Открыть оргструктуру
          </button>
        </div>
      ) : (
        <>
          <section className="fca-controls">
            <label className="field fca-process-select">
              <span className="field-label">Процесс для расчёта</span>
              <select
                className="select"
                value={selectedId}
                onChange={(event) => setSelectedId(event.target.value)}
                disabled={processesLoading}
              >
                {processes.length === 0 && <option value="">Загрузка…</option>}
                {processes.map((process) => (
                  <option key={process.diagramId} value={process.diagramId}>
                    {process.name}
                    {process.childCount > 0 ? ` · вызовов: ${process.childCount}` : ''}
                  </option>
                ))}
              </select>
            </label>

            <label className="field fca-frequency-field">
              <span className="field-label">Запусков в месяц</span>
              <input
                className="input"
                type="number"
                min={0.01}
                step="0.01"
                value={frequency}
                onChange={(event) => setFrequency(event.target.value)}
                disabled={!selectedId || reportLoading}
              />
            </label>

            <label className="fca-checkbox-field" title="Свёртка затрат дочерних процессов по Call Activity">
              <input
                type="checkbox"
                checked={includeChildren}
                onChange={(event) => setIncludeChildren(event.target.checked)}
                disabled={!selectedId || reportLoading}
              />
              <span>
                Учитывать дочерние процессы
                <span className="field-hint">
                  Свёртка по иерархии вызовов (calledDiagramId)
                </span>
              </span>
            </label>

            <div className="fca-controls-actions">
              <button
                type="button"
                className="btn btn-primary btn-sm"
                onClick={() => {
                  void handleSaveParams();
                }}
                disabled={!selectedId || saving || reportLoading}
              >
                <CheckCircleIcon size={15} />
                {saving ? 'Сохранение…' : 'Сохранить и пересчитать'}
              </button>
              {selectedProcess && (
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={() => {
                    void onOpenProcess(selectedProcess.diagramId);
                  }}
                  title="Открыть процесс на холсте"
                >
                  <ArrowRightIcon size={15} />
                  Открыть процесс
                </button>
              )}
            </div>
          </section>

          {reportLoading && !report && (
            <div className="fca-empty">
              <div className="fca-empty-icon">
                <CalculatorIcon size={28} className="spin" />
              </div>
              <h2>Считаем стоимость процесса…</h2>
            </div>
          )}

          {report && summary && (
            <div className={`fca-content ${reportLoading ? 'is-refreshing' : ''}`}>
              <section className="fca-summary-grid">
                <div className="fca-kpi">
                  <span className="fca-kpi-label">Трудоёмкость на экземпляр</span>
                  <span className="fca-kpi-value">
                    {formatNumber(summary.durationPerInstanceMin, 1)}
                    <span className="fca-kpi-unit"> мин</span>
                  </span>
                  <span className="fca-kpi-sub">
                    {formatNumber(summary.durationPerInstanceHours, 2)} ч · в месяц{' '}
                    {formatNumber(summary.durationMonthHours, 1)} ч
                  </span>
                </div>
                <div className="fca-kpi is-primary">
                  <span className="fca-kpi-label">Стоимость на экземпляр</span>
                  <span className="fca-kpi-value">{formatMoney(summary.laborCostPerInstance)}</span>
                  <span className="fca-kpi-sub">
                    в месяц: {formatMoney(summary.laborCostMonth)} · частота{' '}
                    {formatNumber(summary.frequencyMonth, 2)}/мес
                  </span>
                </div>
                <div className="fca-kpi">
                  <span className="fca-kpi-label">Нагрузка (FTE)</span>
                  <span className="fca-kpi-value">{formatNumber(summary.fte, 2)}</span>
                  <span className="fca-kpi-sub">
                    при норме {formatNumber(summary.monthlyNormHours, 0)} ч/мес
                  </span>
                </div>
                <div className="fca-kpi">
                  <span className="fca-kpi-label">Задач в расчёте</span>
                  <span className="fca-kpi-value">{summary.taskCount}</span>
                  <span className="fca-kpi-sub">
                    автоматизировано: {summary.automatedTaskCount} · не назначено:{' '}
                    {summary.unassignedTaskCount}
                  </span>
                </div>
              </section>

              <section className="fca-panel">
                <div className="fca-panel-head">
                  <div className="fca-panel-title">Структура ценности (ABC)</div>
                  <div className="fca-panel-hint">Доли затрат и длительности по типам ценности</div>
                </div>
                <div className="fca-value-bars">
                  {report.byValue.map((item) => (
                    <div key={item.valueType} className="fca-value-row">
                      <div className="fca-value-head">
                        <span className={`fca-value-badge is-${item.valueType.toLowerCase()}`}>
                          {item.valueType}
                        </span>
                        <span className="fca-value-label">{item.label}</span>
                        <span className="fca-value-numbers">
                          {formatMoney(item.costPerInstance)} · {formatNumber(item.durationMin, 1)}{' '}
                          мин · {item.taskCount} задач
                        </span>
                      </div>
                      <div className="fca-bar-track" title={`Доля затрат: ${formatPercent(item.costShare)}`}>
                        <div
                          className={`fca-bar-fill is-${item.valueType.toLowerCase()}`}
                          style={{ width: `${Math.min(100, Math.max(0, item.costShare * 100))}%` }}
                        />
                      </div>
                      <div className="fca-bar-legend">
                        <span>доля затрат: {formatPercent(item.costShare)}</span>
                        <span>доля времени: {formatPercent(item.durationShare)}</span>
                        <span>в месяц: {formatMoney(item.costMonth)}</span>
                      </div>
                    </div>
                  ))}
                </div>
                <div className="fca-share-summary">
                  <span className="tag tag-success">VA {formatPercent(summary.vaShare)}</span>
                  <span className="tag tag-indigo">BVA {formatPercent(summary.bvaShare)}</span>
                  <span className="tag tag-danger">NVA {formatPercent(summary.nvaShare)}</span>
                  <span className="field-hint">
                    Цель бережливого процесса — снижать NVA (ожидание, передачи, переделки) и
                    удерживать VA.
                  </span>
                </div>
              </section>

              {report.functional && (
                <section className="fca-panel fca-functional">
                  <div className="fca-panel-head">
                    <div className="fca-panel-title">
                      <CalculatorIcon size={16} />
                      Функциональный анализ ФСА{' '}
                      <span className="count-badge">
                        {report.functional.problemZoneCount}
                      </span>
                    </div>
                    <div className="fca-panel-hint">
                      Ценность = Функция / Стоимость · Ci — доля затрат, Fi — доля значимости,
                      коэффициент = Ci − Fi (порог ±5 п.п.)
                    </div>
                  </div>
                  <div className="fca-functional-summary">
                    <span className="tag tag-indigo">
                      Функций: {report.functional.functionCount}
                    </span>
                    <span className="tag tag-success">
                      Формул «глагол + существительное»: {report.functional.explicitFormulaCount}/
                      {report.functional.functionCount}
                    </span>
                    <span className="tag tag-neutral">
                      Значимость оценена: {report.functional.significanceAssessedCount}/
                      {report.functional.functionCount}
                    </span>
                    <span className="tag tag-danger">
                      Переоценено: {report.functional.overpricedCount}
                    </span>
                    <span className="tag tag-neutral">
                      Недофинансировано: {report.functional.underfundedCount}
                    </span>
                    <span className="tag tag-neutral">
                      Избыточных: {report.functional.excessiveCount}
                    </span>
                    {report.functional.missingFunctionCount > 0 && (
                      <span className="tag tag-neutral">
                        Недостающих: {report.functional.missingFunctionCount}
                      </span>
                    )}
                    {report.functional.insufficientDataCount > 0 && (
                      <span className="tag tag-neutral">
                        Без оценки значимости: {report.functional.insufficientDataCount}
                      </span>
                    )}
                  </div>

                  {report.functional.problemZones.length > 0 ? (
                    <div className="fca-table-wrap">
                      <table className="fca-table">
                        <thead>
                          <tr>
                            <th>Функция</th>
                            <th>Тип</th>
                            <th className="num">Значимость</th>
                            <th className="num">Ci, %</th>
                            <th className="num">Fi, %</th>
                            <th className="num">Ci − Fi, п.п.</th>
                            <th>Диагноз</th>
                            <th>Рекомендация</th>
                          </tr>
                        </thead>
                        <tbody>
                          {report.functional.problemZones.map((zone) => (
                            <tr key={`${zone.elementId}-${zone.diagnosis}`}>
                              <td>
                                <span className="fca-cell-strong">{zone.functionFormula}</span>
                                {zone.functionFormula !== zone.name && (
                                  <span className="fca-cell-sub">шаг: {zone.name}</span>
                                )}
                              </td>
                              <td>
                                {FUNCTIONAL_TYPE_LABELS[zone.functionalType] ??
                                  zone.functionalType}
                              </td>
                              <td className="num">
                                {zone.significance !== null
                                  ? formatNumber(zone.significance, 0)
                                  : '—'}
                              </td>
                              <td className="num">{formatPercent(zone.costShare)}</td>
                              <td className="num">
                                {zone.significanceShare !== null
                                  ? formatPercent(zone.significanceShare)
                                  : '—'}
                              </td>
                              <td className="num">
                                {zone.coefficientPercent !== null
                                  ? `${zone.coefficientPercent > 0 ? '+' : ''}${formatNumber(
                                      zone.coefficientPercent,
                                      1
                                    )}`
                                  : '—'}
                              </td>
                              <td>
                                <span
                                  className={`tag ${
                                    DIAGNOSIS_TAG[zone.diagnosis] ?? 'tag-neutral'
                                  }`}
                                >
                                  {DIAGNOSIS_LABELS[zone.diagnosis] ?? zone.diagnosis}
                                </span>
                              </td>
                              <td>{zone.recommendation}</td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  ) : (
                    <div className="fca-footnote">
                      <AlertTriangleIcon size={15} />
                      <span>
                        {report.functional.functionCount === 0
                          ? 'В расчёте нет задач-носителей функций.'
                          : 'Проблемных зон не выявлено: все оценённые функции сбалансированы (|Ci − Fi| ≤ 5 п.п.).'}
                      </span>
                    </div>
                  )}

                  {report.functional.missingFormulaCount > 0 && (
                    <div className="fca-footnote">
                      <AlertTriangleIcon size={15} />
                      <span>
                        Без формулы «глагол + существительное»:{' '}
                        {report.functional.missingFormulaTasks
                          .map((item) => `«${item.name}»`)
                          .join(', ')}
                        . Укажите свойство functionFormula в инспекторе задачи или через
                        process.update_element.
                      </span>
                    </div>
                  )}
                </section>
              )}

              {hasWarnings && (
                <section className="fca-panel fca-warnings">
                  <div className="fca-panel-head">
                    <div className="fca-panel-title">
                      <AlertTriangleIcon size={16} />
                      Предупреждения расчёта <span className="count-badge">{report.warnings.length}</span>
                    </div>
                    <div className="fca-panel-hint">
                      Задачи с предупреждениями учтены с нулевой стоимостью или значением по
                      умолчанию
                    </div>
                  </div>
                  <div className="fca-warning-list">
                    {report.warnings.map((warning, index) => (
                      <div key={`${warning.code}-${warning.elementId ?? index}-${index}`} className="fca-warning-item">
                        <span className="fca-warning-code">
                          {WARNING_LABELS[warning.code] ?? warning.code}
                        </span>
                        <span className="fca-warning-text">{warning.message}</span>
                        {warning.processName && (
                          <span className="fca-warning-context">{warning.processName}</span>
                        )}
                      </div>
                    ))}
                  </div>
                </section>
              )}

              <div className="fca-tables-grid">
                <section className="fca-panel fca-table-panel">
                  <div className="fca-panel-head">
                    <div className="fca-panel-title">
                      <BuildingIcon size={16} />
                      По должностям <span className="count-badge">{report.byPosition.length}</span>
                    </div>
                  </div>
                  <div className="fca-table-wrap">
                    <table className="fca-table">
                      <thead>
                        <tr>
                          <th>Должность</th>
                          <th>Подразделение</th>
                          <th className="num">Ставка</th>
                          <th className="num">Задач</th>
                          <th className="num">Мин/экз.</th>
                          <th className="num">₽/мес</th>
                          <th className="num">FTE</th>
                        </tr>
                      </thead>
                      <tbody>
                        {report.byPosition.map((item) => (
                          <tr key={item.positionId ?? item.positionName}>
                            <td>
                              <span className="fca-cell-strong">{item.positionName}</span>
                              {item.headcount > 0 && (
                                <span className="fca-cell-sub">штат: {item.headcount}</span>
                              )}
                            </td>
                            <td>{item.unitName}</td>
                            <td className="num">{formatMoneyCompact(item.ratePerHour)}</td>
                            <td className="num">{item.taskCount}</td>
                            <td className="num">{formatNumber(item.durationPerInstanceMin, 1)}</td>
                            <td className="num">{formatMoney(item.costMonth)}</td>
                            <td className="num">{formatNumber(item.fte, 2)}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </section>

                <section className="fca-panel fca-table-panel">
                  <div className="fca-panel-head">
                    <div className="fca-panel-title">
                      <SitemapIcon size={16} />
                      По подразделениям <span className="count-badge">{report.byUnit.length}</span>
                    </div>
                  </div>
                  <div className="fca-table-wrap">
                    <table className="fca-table">
                      <thead>
                        <tr>
                          <th>Подразделение</th>
                          <th className="num">Задач</th>
                          <th className="num">Мин/экз.</th>
                          <th className="num">₽/экз.</th>
                          <th className="num">₽/мес</th>
                        </tr>
                      </thead>
                      <tbody>
                        {report.byUnit.map((item) => (
                          <tr key={item.unitId ?? item.unitName}>
                            <td>
                              <span className="fca-cell-strong">{item.unitName}</span>
                            </td>
                            <td className="num">{item.taskCount}</td>
                            <td className="num">{formatNumber(item.durationPerInstanceMin, 1)}</td>
                            <td className="num">{formatMoney(item.costPerInstance)}</td>
                            <td className="num">{formatMoney(item.costMonth)}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </section>
              </div>

              <section className="fca-panel fca-table-panel">
                <div className="fca-panel-head">
                  <div className="fca-panel-title">
                    <SitemapIcon size={16} />
                    По иерархии процессов <span className="count-badge">{report.byProcess.length}</span>
                  </div>
                  <div className="fca-panel-hint">
                    С учётом свёртки дочерних процессов: {summary.includeChildren ? 'включена' : 'выключена'}
                  </div>
                </div>
                <div className="fca-table-wrap">
                  <table className="fca-table">
                    <thead>
                      <tr>
                        <th>Процесс</th>
                        <th className="num">Уровень</th>
                        <th className="num">Задач</th>
                        <th className="num">Собств. мин</th>
                        <th className="num">Мин/экз.</th>
                        <th className="num">₽/экз.</th>
                        <th className="num">₽/мес</th>
                      </tr>
                    </thead>
                    <tbody>
                      {report.byProcess.map((item) => (
                        <tr key={`${item.diagramId}-${item.depth}`}>
                          <td>
                            <span
                              className="fca-cell-strong"
                              style={{ paddingLeft: item.depth * 16 }}
                            >
                              {item.depth > 0 ? '└ ' : ''}
                              {item.processName}
                            </span>
                            <span className="fca-cell-sub">
                              задач собственных: {item.directTaskCount}
                            </span>
                          </td>
                          <td className="num">{item.depth}</td>
                          <td className="num">{item.taskCount}</td>
                          <td className="num">{formatNumber(item.directDurationMin, 1)}</td>
                          <td className="num">{formatNumber(item.durationPerInstanceMin, 1)}</td>
                          <td className="num">{formatMoney(item.costPerInstance)}</td>
                          <td className="num">{formatMoney(item.costMonth)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </section>

              <section className="fca-panel fca-table-panel">
                <div className="fca-panel-head">
                  <div className="fca-panel-title">
                    <CalculatorIcon size={16} />
                    Задачи процесса <span className="count-badge">{report.tasks.length}</span>
                  </div>
                  <div className="fca-task-tools">
                    <input
                      className="input fca-task-search"
                      type="search"
                      placeholder="Фильтр по задаче, процессу, должности…"
                      value={taskQuery}
                      onChange={(event) => setTaskQuery(event.target.value)}
                    />
                  </div>
                </div>
                {tasks.length === 0 ? (
                  <div className="registry-empty">
                    В процессе и его дочерних процессах нет задач. Добавьте задачи на холст и
                    укажите длительность и тип ценности в инспекторе.
                  </div>
                ) : (
                  <>
                    <div className="fca-table-wrap">
                      <table className="fca-table">
                        <thead>
                          <tr>
                            <th>Задача</th>
                            <th>Процесс</th>
                            <th>Должность / роль</th>
                            <th>Тип</th>
                            <th className="num">Мин</th>
                            <th className="num">₽/экз.</th>
                            <th className="num">₽/мес</th>
                          </tr>
                        </thead>
                        <tbody>
                          {filteredTasks.map((task) => (
                            <tr key={`${task.diagramId}-${task.elementId}`}>
                              <td>
                                <span className="fca-cell-strong">{task.name}</span>
                                {task.functionFormula && task.functionFormula !== task.name && (
                                  <span className="fca-cell-sub">
                                    функция: {task.functionFormula}
                                  </span>
                                )}
                                {task.diagnosis && task.diagnosis !== 'balanced' && (
                                  <span className="fca-cell-warn">
                                    {DIAGNOSIS_LABELS[task.diagnosis] ?? task.diagnosis}
                                    {task.coefficientPercent !== undefined &&
                                    task.coefficientPercent !== null
                                      ? ` · Ci − Fi: ${
                                          task.coefficientPercent > 0 ? '+' : ''
                                        }${formatNumber(task.coefficientPercent, 1)} п.п.`
                                      : ''}
                                  </span>
                                )}
                                {task.warnings.length > 0 && (
                                  <span className="fca-cell-warn">
                                    {task.warnings
                                      .map((code) => WARNING_LABELS[code] ?? code)
                                      .join(' · ')}
                                  </span>
                                )}
                              </td>
                              <td>
                                {task.depth > 0 ? '└ ' : ''}
                                {task.processName}
                              </td>
                              <td>
                                <span>{task.positionName}</span>
                                {task.role && task.role !== task.positionName && (
                                  <span className="fca-cell-sub">роль: {task.role}</span>
                                )}
                              </td>
                              <td>
                                <span className={`fca-value-badge is-${task.valueType.toLowerCase()}`}>
                                  {task.valueType}
                                </span>
                              </td>
                              <td className="num">{formatNumber(task.durationMin, 1)}</td>
                              <td className="num">{formatMoneyCompact(task.costPerInstance)}</td>
                              <td className="num">{formatMoney(task.costMonth)}</td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                    <div className="fca-table-footer">
                      <span className="field-hint">
                        Показано {filteredTasks.length} из {tasks.length}
                      </span>
                      {tasks.length > 25 && !taskQuery.trim() && (
                        <button
                          type="button"
                          className="link-btn"
                          onClick={() => setShowAllTasks((value) => !value)}
                        >
                          {showAllTasks ? 'Свернуть список' : 'Показать все задачи'}
                        </button>
                      )}
                    </div>
                  </>
                )}
              </section>

              <div className="fca-footnote">
                <AlertTriangleIcon size={14} />
                <span>
                  Расчёт основан на длительности задач (durationMin), ставках должностей
                  (ratePerHour) и частоте запусков. Результат — оценка для анализа, а не данные
                  бухгалтерского учёта. Незаданные параметры отмечены в предупреждениях.
                </span>
              </div>
            </div>
          )}
        </>
      )}
    </div>
  );
}
