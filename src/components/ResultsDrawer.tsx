import { truncate } from '../bpmn';
import type { ReactNode } from 'react';
import type { AnalysisResult, ValidationIssue, ValidationResult } from '../types';
import {
  AlertCircleIcon,
  AlertTriangleIcon,
  CheckCircleIcon,
  InfoIcon,
  LightbulbIcon,
  SparklesIcon,
  TargetIcon,
  XIcon,
} from './icons';

export type ResultsTab = 'validation' | 'analysis';

interface ResultsDrawerProps {
  tab: ResultsTab;
  onTabChange: (tab: ResultsTab) => void;
  onClose: () => void;
  validation: ValidationResult | null;
  analysis: AnalysisResult | null;
  hasDiagram: boolean;
  isBusy: boolean;
  stale?: boolean;
  onRunValidation: () => void;
  onRunAnalysis: () => void;
  onFocusElement: (elementId: string) => void;
}

export default function ResultsDrawer({
  tab,
  onTabChange,
  onClose,
  validation,
  analysis,
  hasDiagram,
  isBusy,
  stale = false,
  onRunValidation,
  onRunAnalysis,
  onFocusElement,
}: ResultsDrawerProps) {
  const errorCount = validation?.errors.length ?? 0;
  const warningCount = validation?.warnings.length ?? 0;

  return (
    <section className="results-drawer" aria-label="Результаты проверки и анализа">
      <div className="results-header">
        <div className="results-tabs" role="tablist">
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'validation'}
            className={`results-tab ${tab === 'validation' ? 'is-active' : ''}`}
            onClick={() => onTabChange('validation')}
          >
            <CheckCircleIcon size={15} />
            Проверка
            {validation && (
              <span className={`tab-badge ${validation.valid ? 'ok' : 'error'}`}>
                {validation.valid ? 'ОК' : errorCount + warningCount}
              </span>
            )}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'analysis'}
            className={`results-tab ${tab === 'analysis' ? 'is-active' : ''}`}
            onClick={() => onTabChange('analysis')}
          >
            <SparklesIcon size={15} />
            Анализ CBOK
            {analysis && (
              <span className="tab-badge neutral">
                {analysis.bottlenecks.length +
                  analysis.questions.length +
                  analysis.suggestions.length}
              </span>
            )}
          </button>
        </div>
        <div className="results-actions">
          {tab === 'validation' && (
            <button
              type="button"
              className="btn btn-ghost btn-xs"
              disabled={!hasDiagram || isBusy}
              onClick={onRunValidation}
            >
              Запустить проверку
            </button>
          )}
          {tab === 'analysis' && (
            <button
              type="button"
              className="btn btn-ghost btn-xs"
              disabled={!hasDiagram || isBusy}
              onClick={onRunAnalysis}
            >
              Повторить анализ
            </button>
          )}
          <button type="button" className="icon-btn" onClick={onClose} title="Свернуть панель">
            <XIcon size={16} />
          </button>
        </div>
      </div>

      <div className="results-body">
        {stale && ((tab === 'validation' && validation) || (tab === 'analysis' && analysis)) && (
          <div className="stale-banner">
            <AlertTriangleIcon size={15} />
            Диаграмма изменилась после запуска — результаты могут быть неактуальны. Запустите
            проверку или анализ заново.
          </div>
        )}
        {tab === 'validation' ? (
          <ValidationContent
            validation={validation}
            hasDiagram={hasDiagram}
            isBusy={isBusy}
            onRun={onRunValidation}
            onFocusElement={onFocusElement}
          />
        ) : (
          <AnalysisContent
            analysis={analysis}
            hasDiagram={hasDiagram}
            isBusy={isBusy}
            onRun={onRunAnalysis}
            onFocusElement={onFocusElement}
          />
        )}
      </div>
    </section>
  );
}

function ValidationContent({
  validation,
  hasDiagram,
  isBusy,
  onRun,
  onFocusElement,
}: {
  validation: ValidationResult | null;
  hasDiagram: boolean;
  isBusy: boolean;
  onRun: () => void;
  onFocusElement: (id: string) => void;
}) {
  if (!validation) {
    return (
      <div className="results-placeholder">
        <div className="results-placeholder-icon">
          <CheckCircleIcon size={24} />
        </div>
        <div>
          <div className="results-placeholder-title">Статическая проверка BPMN-диаграммы</div>
          <div className="results-placeholder-text">
            Проверим наличие начального и конечного событий, связность элементов, потоки у
            шлюзов и тупиковые ветви.
          </div>
        </div>
        <button
          type="button"
          className="btn btn-primary btn-sm"
          disabled={!hasDiagram || isBusy}
          onClick={onRun}
        >
          Проверить диаграмму
        </button>
      </div>
    );
  }

  const infoIssues = (validation.conventions ?? []).filter(
    (issue) => issue.severity === 'info'
  );
  const conventionViolations = validation.conventions ?? [];
  const total = validation.errors.length + validation.warnings.length + infoIssues.length;

  return (
    <div className="results-content">
      <div className={`result-banner ${validation.valid ? 'ok' : 'error'}`}>
        {validation.valid ? <CheckCircleIcon size={18} /> : <AlertCircleIcon size={18} />}
        <div>
          <div className="result-banner-title">
            {validation.valid
              ? 'Диаграмма корректна по базовым правилам BPMN'
              : `Обнаружено замечаний: ${total}`}
          </div>
          <div className="result-banner-sub">
            Ошибок: {validation.errors.length} · Предупреждений: {validation.warnings.length}
            {infoIssues.length > 0 ? ` · Информационных: ${infoIssues.length}` : ''}
          </div>
        </div>
      </div>

      {validation.convention && (
        <div className="convention-result-meta">
          <span className="convention-result-name">
            Соглашение: {validation.convention.name}
          </span>
          <span className={`convention-severity-chip is-${validation.convention.strictness}`}>
            строгость: {severityText(validation.convention.strictness)}
          </span>
          <span className="convention-result-count">
            нарушений соглашения: {conventionViolations.length}
          </span>
        </div>
      )}

      {total === 0 && (
        <div className="results-empty-row">
          Все проверки пройдены: start/end события на месте, изолированных элементов и тупиков
          нет, нарушения соглашения о моделировании отсутствуют.
        </div>
      )}

      <div className="issue-columns">
        <IssueGroup
          title="Ошибки"
          tone="error"
          issues={validation.errors}
          emptyText="Ошибок не найдено"
          onFocusElement={onFocusElement}
        />
        <IssueGroup
          title="Предупреждения"
          tone="warning"
          issues={validation.warnings}
          emptyText="Предупреждений нет"
          onFocusElement={onFocusElement}
        />
        <IssueGroup
          title="Информация (соглашение)"
          tone="info"
          issues={infoIssues}
          emptyText="Информационных замечаний нет"
          onFocusElement={onFocusElement}
        />
      </div>
    </div>
  );
}

function severityText(severity: string): string {
  if (severity === 'error') return 'ошибка';
  if (severity === 'warning') return 'предупреждение';
  if (severity === 'info') return 'информация';
  return severity || '—';
}

function IssueGroup({
  title,
  tone,
  issues,
  emptyText,
  onFocusElement,
}: {
  title: string;
  tone: 'error' | 'warning' | 'info';
  issues: ValidationIssue[];
  emptyText: string;
  onFocusElement: (id: string) => void;
}) {
  return (
    <div className="issue-group">
      <div className="issue-group-title">
        <span className={`issue-dot ${tone}`} />
        {title}
        <span className="count-badge">{issues.length}</span>
      </div>
      {issues.length === 0 ? (
        <div className="issue-empty">{emptyText}</div>
      ) : (
        <div className="issue-list">
          {issues.map((issue, index) => {
            const clickable = Boolean(issue.elementId);
            return (
              <button
                key={`${issue.elementId || 'process'}-${index}`}
                type="button"
                className={`issue-card ${tone} ${clickable ? 'is-clickable' : ''}`}
                disabled={!clickable}
                onClick={() => issue.elementId && onFocusElement(issue.elementId)}
                title={clickable ? 'Показать элемент на холсте' : undefined}
              >
                <span className="issue-card-icon">
                  {tone === 'error' ? (
                    <AlertCircleIcon size={16} />
                  ) : tone === 'warning' ? (
                    <AlertTriangleIcon size={16} />
                  ) : (
                    <InfoIcon size={16} />
                  )}
                </span>
                <span className="issue-card-body">
                  <span className="issue-card-message">{issue.message}</span>
                  {(issue.elementType || issue.source === 'convention') && (
                    <span className="issue-card-meta">
                      {issue.source === 'convention' ? 'соглашение' : ''}
                      {issue.source === 'convention' && issue.elementType ? ' · ' : ''}
                      {issue.elementType ?? ''}
                      {issue.elementId ? ` · ${truncate(issue.elementId, 14)}` : ''}
                    </span>
                  )}
                </span>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}

function AnalysisContent({
  analysis,
  hasDiagram,
  isBusy,
  onRun,
  onFocusElement,
}: {
  analysis: AnalysisResult | null;
  hasDiagram: boolean;
  isBusy: boolean;
  onRun: () => void;
  onFocusElement: (id: string) => void;
}) {
  if (!analysis) {
    return (
      <div className="results-placeholder">
        <div className="results-placeholder-icon analysis">
          <SparklesIcon size={24} />
        </div>
        <div>
          <div className="results-placeholder-title">Анализ процесса по методологии BPM CBOK</div>
          <div className="results-placeholder-text">
            Найдём узкие места, задачи без владельца, сформируем уточняющие вопросы к аналитику и
            предложения по улучшению процесса.
          </div>
        </div>
        <button
          type="button"
          className="btn btn-primary btn-sm"
          disabled={!hasDiagram || isBusy}
          onClick={onRun}
        >
          Запустить анализ
        </button>
      </div>
    );
  }

  const metrics = analysis.metrics;

  return (
    <div className="results-content">
      <div className="analysis-summary">
        <SummaryChip icon={<TargetIcon size={15} />} value={analysis.bottlenecks.length} label="узких мест" tone="amber" />
        <SummaryChip icon={<LightbulbIcon size={15} />} value={analysis.questions.length} label="вопросов аналитику" tone="indigo" />
        <SummaryChip icon={<SparklesIcon size={15} />} value={analysis.suggestions.length} label="предложений" tone="emerald" />
        {analysis.reportId && (
          <div className="analysis-report-id" title="Отчёт сохранён в процессном репозитории (SQLite)">
            Отчёт сохранён · {truncate(analysis.reportId, 8)}
          </div>
        )}
      </div>

      <div className="analysis-grid">
        <div className="analysis-column">
          <div className="analysis-column-title">
            <span className="issue-dot warning" />
            Узкие места
          </div>
          {analysis.bottlenecks.length === 0 ? (
            <div className="issue-empty">
              Узких мест не обнаружено. Добавьте задачи и связи, чтобы анализ был информативнее.
            </div>
          ) : (
            <div className="analysis-cards">
              {analysis.bottlenecks.map((item, index) => (
                <button
                  key={`${item.elementId || 'b'}-${index}`}
                  type="button"
                  className={`analysis-card ${item.elementId ? 'is-clickable' : ''}`}
                  disabled={!item.elementId}
                  onClick={() => item.elementId && onFocusElement(item.elementId)}
                >
                  <div className="analysis-card-head">
                    <span className={`severity-chip ${item.severity}`}>
                      {severityLabel(item.severity)}
                    </span>
                    {item.elementId && (
                      <span className="analysis-card-link">Показать на холсте →</span>
                    )}
                  </div>
                  <div className="analysis-card-text">{item.description}</div>
                  {item.rootCause && (
                    <div className="analysis-card-note">Причина: {item.rootCause}</div>
                  )}
                </button>
              ))}
            </div>
          )}
        </div>

        <div className="analysis-column">
          <div className="analysis-column-title">
            <span className="issue-dot info" />
            Уточняющие вопросы
          </div>
          <div className="analysis-cards">
            {analysis.questions.map((item, index) => (
              <div key={item.id || index} className="analysis-card static">
                <div className="question-row">
                  <span className="question-number">{index + 1}</span>
                  <div>
                    <div className="analysis-card-text">{item.question}</div>
                    {item.context && <div className="analysis-card-note">{item.context}</div>}
                  </div>
                </div>
              </div>
            ))}
          </div>
        </div>

        <div className="analysis-column">
          <div className="analysis-column-title">
            <span className="issue-dot success" />
            Предложения по улучшению
          </div>
          <div className="analysis-cards">
            {analysis.suggestions.map((item, index) => (
              <div key={`${item.type || 's'}-${index}`} className="analysis-card static">
                <div className="analysis-card-text">{item.description}</div>
                {item.principle && (
                  <div className="analysis-card-note">Принцип: {item.principle}</div>
                )}
              </div>
            ))}
          </div>
        </div>

        <div className="analysis-column">
          <div className="analysis-column-title">
            <span className="issue-dot neutral" />
            Оси эффективности (CBOK, глава 7)
          </div>
          <div className="metric-grid">
            <MetricTile label="Время" hint="длительность цикла" value={metrics?.timeAxis} />
            <MetricTile label="Стоимость" hint="затраты на процесс" value={metrics?.costAxis} />
            <MetricTile
              label="Пропускная способность"
              hint="объём за период"
              value={metrics?.throughputAxis}
            />
            <MetricTile label="Качество" hint="доля ошибок / брака" value={metrics?.qualityAxis} />
          </div>
          <div className="metric-note">
            Числовые значения метрик задаются в процессном репозитории или через агента; после
            заполнения они появятся в отчёте анализа.
          </div>
        </div>
      </div>
    </div>
  );
}

function SummaryChip({
  icon,
  value,
  label,
  tone,
}: {
  icon: ReactNode;
  value: number;
  label: string;
  tone: 'amber' | 'indigo' | 'emerald';
}) {
  return (
    <div className={`summary-chip ${tone}`}>
      <span className="summary-chip-icon">{icon}</span>
      <strong>{value}</strong>
      <span>{label}</span>
    </div>
  );
}

function MetricTile({
  label,
  hint,
  value,
}: {
  label: string;
  hint: string;
  value?: number | null;
}) {
  return (
    <div className="metric-tile">
      <div className="metric-tile-label">{label}</div>
      <div className={`metric-tile-value ${value === null || value === undefined ? 'is-empty' : ''}`}>
        {value === null || value === undefined ? '—' : value}
      </div>
      <div className="metric-tile-hint">{hint}</div>
    </div>
  );
}

function severityLabel(severity: string): string {
  if (severity === 'high') return 'высокая';
  if (severity === 'medium') return 'средняя';
  if (severity === 'low') return 'низкая';
  return severity;
}
