import { useEffect, useState } from 'react';
import {
  elementTypeLabel,
  getElementMeta,
  isGatewayType,
  isTaskType,
  truncate,
} from '../bpmn';
import type { DiagramElement, DiagramFlow } from '../stores/diagram';
import type { AnalysisResult, ValidationResult } from '../types';
import {
  ArrowRightIcon,
  CheckCircleIcon,
  CopyIcon,
  DuplicateIcon,
  LightbulbIcon,
  PaletteIcon,
  TrashIcon,
} from './icons';

export type ElementPatch = Partial<
  Pick<DiagramElement, 'name' | 'x' | 'y' | 'width' | 'height' | 'properties'>
>;

interface PropertiesPanelProps {
  diagramName: string;
  diagramId: string | null;
  elements: DiagramElement[];
  flows: DiagramFlow[];
  selectedElementId: string | null;
  selectedFlowId: string | null;
  validation: ValidationResult | null;
  analysis: AnalysisResult | null;
  onUpdateElement: (id: string, patch: ElementPatch) => void;
  onDeleteElement: (element: DiagramElement) => void;
  onDuplicateElement: (element: DiagramElement) => void;
  onSelectElement: (id: string | null) => void;
  onSelectFlow: (id: string | null) => void;
  onSeedStarter: () => void;
}

export default function PropertiesPanel({
  diagramName,
  diagramId,
  elements,
  flows,
  selectedElementId,
  selectedFlowId,
  validation,
  analysis,
  onUpdateElement,
  onDeleteElement,
  onDuplicateElement,
  onSelectElement,
  onSelectFlow,
  onSeedStarter,
}: PropertiesPanelProps) {
  const element = selectedElementId
    ? elements.find((item) => item.id === selectedElementId) || null
    : null;
  const flow = selectedFlowId ? flows.find((item) => item.id === selectedFlowId) || null : null;

  return (
    <div className="inspector">
      <div className="panel-heading">
        <span className="panel-heading-title">Инспектор</span>
        {element && <span className="panel-heading-hint">{elementTypeLabel(element.elementType)}</span>}
        {flow && !element && <span className="panel-heading-hint">Поток</span>}
        {!element && !flow && <span className="panel-heading-hint">Обзор</span>}
      </div>

      <div className="inspector-scroll">
        {element ? (
          <ElementEditor
            key={element.id}
            element={element}
            elements={elements}
            flows={flows}
            diagramId={diagramId}
            onUpdate={onUpdateElement}
            onDelete={() => onDeleteElement(element)}
            onDuplicate={() => onDuplicateElement(element)}
            onSelectFlow={(id) => {
              onSelectElement(null);
              onSelectFlow(id);
            }}
          />
        ) : flow ? (
          <FlowView
            flow={flow}
            elements={elements}
            onBack={() => onSelectFlow(null)}
            onSelectElement={(id) => {
              onSelectFlow(null);
              onSelectElement(id);
            }}
          />
        ) : (
          <DiagramOverview
            diagramName={diagramName}
            diagramId={diagramId}
            elements={elements}
            flows={flows}
            validation={validation}
            analysis={analysis}
            onSeedStarter={onSeedStarter}
          />
        )}
      </div>
    </div>
  );
}

/* ------------------------------ Редактор элемента --------------------------- */

function ElementEditor({
  element,
  elements,
  flows,
  diagramId,
  onUpdate,
  onDelete,
  onDuplicate,
  onSelectFlow,
}: {
  element: DiagramElement;
  elements: DiagramElement[];
  flows: DiagramFlow[];
  diagramId: string | null;
  onUpdate: (id: string, patch: ElementPatch) => void;
  onDelete: () => void;
  onDuplicate: () => void;
  onSelectFlow: (id: string) => void;
}) {
  const [name, setName] = useState(element.name || '');
  const [role, setRole] = useState(String(element.properties?.role ?? ''));
  const [documentation, setDocumentation] = useState(
    String(element.properties?.documentation ?? '')
  );
  const [posX, setPosX] = useState(String(Math.round(element.x)));
  const [posY, setPosY] = useState(String(Math.round(element.y)));
  const [width, setWidth] = useState(String(Math.round(element.width)));
  const [height, setHeight] = useState(String(Math.round(element.height)));
  const [copied, setCopied] = useState(false);

  useEffect(() => setName(element.name || ''), [element.name]);
  useEffect(() => setRole(String(element.properties?.role ?? '')), [element.properties?.role]);
  useEffect(
    () => setDocumentation(String(element.properties?.documentation ?? '')),
    [element.properties?.documentation]
  );
  useEffect(() => setPosX(String(Math.round(element.x))), [element.x]);
  useEffect(() => setPosY(String(Math.round(element.y))), [element.y]);
  useEffect(() => setWidth(String(Math.round(element.width))), [element.width]);
  useEffect(() => setHeight(String(Math.round(element.height))), [element.height]);

  const connectedFlows = flows.filter(
    (item) => item.sourceId === element.id || item.targetId === element.id
  );
  const showRole = isTaskType(element.elementType);
  const meta = getElementMeta(element.elementType);

  const commitName = () => {
    const next = name.trim();
    if (next !== (element.name || '')) onUpdate(element.id, { name: next });
  };

  const commitProperties = (patch: Record<string, unknown>) => {
    const nextProps = { ...(element.properties || {}), ...patch };
    // Удаляем пустые значения, чтобы не засорять свойства
    for (const key of Object.keys(nextProps)) {
      if (nextProps[key] === '' || nextProps[key] === undefined || nextProps[key] === null) {
        delete nextProps[key];
      }
    }
    onUpdate(element.id, { properties: nextProps });
  };

  const commitNumber = (
    value: string,
    current: number,
    min: number,
    apply: (parsed: number) => void
  ) => {
    const parsed = Number(value.replace(',', '.'));
    if (!Number.isFinite(parsed)) return;
    const clamped = Math.max(min, Math.round(parsed));
    if (clamped !== Math.round(current)) apply(clamped);
  };

  const copyId = async () => {
    try {
      await navigator.clipboard.writeText(element.id);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      // Буфер обмена может быть недоступен в WebView — молча игнорируем
    }
  };

  const elementName = (id: string) =>
    elements.find((item) => item.id === id)?.name || truncate(id, 8);

  return (
    <div className="inspector-content">
      <div className="inspector-hero">
        <span className="inspector-hero-icon">
          <PaletteIcon type={element.elementType} size={34} />
        </span>
        <div className="inspector-hero-text">
          <div className="inspector-hero-title">{elementTypeLabel(element.elementType)}</div>
          <div className="inspector-hero-subtitle">{truncate(meta.description, 64)}</div>
        </div>
      </div>

      <div className="inspector-section">
        <label className="field">
          <span className="field-label">Название</span>
          <input
            className="input"
            type="text"
            value={name}
            placeholder={meta.defaultName || 'Без названия'}
            onChange={(event) => setName(event.target.value)}
            onBlur={commitName}
            onKeyDown={(event) => {
              if (event.key === 'Enter') (event.target as HTMLInputElement).blur();
              if (event.key === 'Escape') {
                setName(element.name || '');
                (event.target as HTMLInputElement).blur();
              }
            }}
          />
        </label>

        {showRole && (
          <label className="field">
            <span className="field-label">Роль / исполнитель</span>
            <input
              className="input"
              type="text"
              value={role}
              placeholder="Например: менеджер продаж"
              onChange={(event) => setRole(event.target.value)}
              onBlur={() => {
                const next = role.trim();
                if (next !== String(element.properties?.role ?? '')) {
                  commitProperties({ role: next });
                }
              }}
              onKeyDown={(event) => {
                if (event.key === 'Enter') (event.target as HTMLInputElement).blur();
              }}
            />
            <span className="field-hint">
              Помогает агенту при анализе: задачи без роли попадают в узкие места.
            </span>
          </label>
        )}

        <label className="field">
          <span className="field-label">Описание</span>
          <textarea
            className="textarea"
            rows={3}
            value={documentation}
            placeholder="Что происходит на этом шаге, какие правила и данные важны"
            onChange={(event) => setDocumentation(event.target.value)}
            onBlur={() => {
              const next = documentation.trim();
              if (next !== String(element.properties?.documentation ?? '')) {
                commitProperties({ documentation: next });
              }
            }}
          />
        </label>
      </div>

      <div className="inspector-section">
        <div className="section-caption">Геометрия</div>
        <div className="field-grid">
          <label className="field">
            <span className="field-label">X</span>
            <input
              className="input"
              type="number"
              value={posX}
              onChange={(event) => setPosX(event.target.value)}
              onBlur={() =>
                commitNumber(posX, element.x, -2000, (value) => onUpdate(element.id, { x: value }))
              }
              onKeyDown={(event) => {
                if (event.key === 'Enter') (event.target as HTMLInputElement).blur();
              }}
            />
          </label>
          <label className="field">
            <span className="field-label">Y</span>
            <input
              className="input"
              type="number"
              value={posY}
              onChange={(event) => setPosY(event.target.value)}
              onBlur={() =>
                commitNumber(posY, element.y, -2000, (value) => onUpdate(element.id, { y: value }))
              }
              onKeyDown={(event) => {
                if (event.key === 'Enter') (event.target as HTMLInputElement).blur();
              }}
            />
          </label>
          <label className="field">
            <span className="field-label">Ширина</span>
            <input
              className="input"
              type="number"
              min={32}
              value={width}
              onChange={(event) => setWidth(event.target.value)}
              onBlur={() =>
                commitNumber(width, element.width, 32, (value) =>
                  onUpdate(element.id, { width: value })
                )
              }
              onKeyDown={(event) => {
                if (event.key === 'Enter') (event.target as HTMLInputElement).blur();
              }}
            />
          </label>
          <label className="field">
            <span className="field-label">Высота</span>
            <input
              className="input"
              type="number"
              min={32}
              value={height}
              onChange={(event) => setHeight(event.target.value)}
              onBlur={() =>
                commitNumber(height, element.height, 32, (value) =>
                  onUpdate(element.id, { height: value })
                )
              }
              onKeyDown={(event) => {
                if (event.key === 'Enter') (event.target as HTMLInputElement).blur();
              }}
            />
          </label>
        </div>
        <button type="button" className="id-chip" onClick={copyId} title="Скопировать ID элемента">
          <span className="id-chip-label">ID</span>
          <span className="id-chip-value">{truncate(element.id, 18)}</span>
          <CopyIcon size={13} />
          {copied && <span className="id-chip-copied">Скопировано</span>}
        </button>
      </div>

      <div className="inspector-section">
        <div className="section-caption">
          Потоки <span className="count-badge">{connectedFlows.length}</span>
        </div>
        {connectedFlows.length === 0 ? (
          <div className="muted-note">
            У элемента пока нет потоков. Включите инструмент «Соединить» на панели холста или
            нажмите <kbd>C</kbd> и укажите целевой элемент.
          </div>
        ) : (
          <div className="flow-list">
            {connectedFlows.map((item) => {
              const outgoing = item.sourceId === element.id;
              const otherId = outgoing ? item.targetId : item.sourceId;
              return (
                <button
                  key={item.id}
                  type="button"
                  className="flow-list-item"
                  onClick={() => onSelectFlow(item.id)}
                  title="Открыть свойства потока"
                >
                  <span className={`flow-dir ${outgoing ? 'out' : 'in'}`}>
                    {outgoing ? '→' : '←'}
                  </span>
                  <span className="flow-list-text">
                    <span className="flow-list-name">
                      {outgoing ? 'Исходящий' : 'Входящий'}: {truncate(elementName(otherId), 22)}
                    </span>
                    {item.conditionExpression && (
                      <span className="flow-list-condition">
                        [{truncate(item.conditionExpression, 28)}]
                      </span>
                    )}
                  </span>
                </button>
              );
            })}
          </div>
        )}
      </div>

      <div className="inspector-actions">
        <button type="button" className="btn btn-secondary btn-sm" onClick={onDuplicate}>
          <DuplicateIcon size={15} />
          Дублировать
        </button>
        <button type="button" className="btn btn-danger-soft btn-sm" onClick={onDelete}>
          <TrashIcon size={15} />
          Удалить
        </button>
      </div>

      {diagramId && (
        <div className="inspector-footnote">
          Изменения автоматически сохраняются в локальной базе данных.
        </div>
      )}
    </div>
  );
}

/* -------------------------------- Просмотр потока ---------------------------- */

function FlowView({
  flow,
  elements,
  onBack,
  onSelectElement,
}: {
  flow: DiagramFlow;
  elements: DiagramElement[];
  onBack: () => void;
  onSelectElement: (id: string) => void;
}) {
  const source = elements.find((item) => item.id === flow.sourceId);
  const target = elements.find((item) => item.id === flow.targetId);

  return (
    <div className="inspector-content">
      <div className="inspector-hero">
        <span className="inspector-hero-icon flow-hero-icon">
          <ArrowRightIcon size={22} />
        </span>
        <div className="inspector-hero-text">
          <div className="inspector-hero-title">Поток управления</div>
          <div className="inspector-hero-subtitle">
            {flow.flowType === 'messageFlow' ? 'Message Flow' : 'Sequence Flow'}
          </div>
        </div>
      </div>

      <div className="inspector-section">
        <div className="section-caption">Соединение</div>
        <div className="endpoint-card">
          <button
            type="button"
            className="endpoint-link"
            onClick={() => onSelectElement(flow.sourceId)}
          >
            <span className="endpoint-caption">Источник</span>
            <span className="endpoint-name">
              {source?.name || elementTypeLabel(source?.elementType || 'task')}
            </span>
          </button>
          <ArrowRightIcon size={16} className="endpoint-arrow" />
          <button
            type="button"
            className="endpoint-link"
            onClick={() => onSelectElement(flow.targetId)}
          >
            <span className="endpoint-caption">Цель</span>
            <span className="endpoint-name">
              {target?.name || elementTypeLabel(target?.elementType || 'task')}
            </span>
          </button>
        </div>
      </div>

      <div className="inspector-section">
        <div className="section-caption">Условие перехода</div>
        {flow.conditionExpression ? (
          <div className="condition-box">{flow.conditionExpression}</div>
        ) : (
          <div className="muted-note">
            Условие не задано. Для исходящих потоков шлюза условие можно указать при создании
            соединения.
          </div>
        )}
        {source && isGatewayType(source.elementType) && !flow.conditionExpression && (
          <div className="muted-note" style={{ marginTop: 8 }}>
            Совет: условия на ветках XOR/OR-шлюза помогают агенту точнее анализировать процесс.
          </div>
        )}
      </div>

      <div className="inspector-section">
        <div className="section-caption">Идентификатор</div>
        <div className="condition-box mono">{flow.id}</div>
      </div>

      <button type="button" className="btn btn-secondary btn-sm" onClick={onBack}>
        ← Вернуться к обзору
      </button>
    </div>
  );
}

/* -------------------------------- Обзор диаграммы --------------------------- */

function DiagramOverview({
  diagramName,
  diagramId,
  elements,
  flows,
  validation,
  analysis,
  onSeedStarter,
}: {
  diagramName: string;
  diagramId: string | null;
  elements: DiagramElement[];
  flows: DiagramFlow[];
  validation: ValidationResult | null;
  analysis: AnalysisResult | null;
  onSeedStarter: () => void;
}) {
  if (!diagramId) {
    return (
      <div className="inspector-content">
        <div className="overview-empty">
          <div className="overview-empty-icon">
            <LightbulbIcon size={26} />
          </div>
          <h3>Процесс ещё не создан</h3>
          <p>
            Создайте новый BPMN-процесс или импортируйте существующий <code>.bpmn</code> файл.
            Затем добавляйте элементы из палитры и соединяйте их потоками.
          </p>
          <div className="shortcut-list">
            <ShortcutRow keys="V" label="Выделение и перемещение" />
            <ShortcutRow keys="H" label="Панорама холста" />
            <ShortcutRow keys="C" label="Соединение элементов" />
            <ShortcutRow keys="Del" label="Удалить выбранное" />
            <ShortcutRow keys="Колесо" label="Масштаб холста" />
          </div>
        </div>
      </div>
    );
  }

  const tasks = elements.filter((el) => isTaskType(el.elementType)).length;
  const gateways = elements.filter((el) => isGatewayType(el.elementType)).length;

  return (
    <div className="inspector-content">
      <div className="overview-card">
        <div className="overview-card-caption">Текущий процесс</div>
        <div className="overview-card-title">{diagramName || 'Без названия'}</div>
        <div className="overview-card-id">ID: {diagramId}</div>
      </div>

      <div className="stat-grid">
        <div className="stat-card">
          <span className="stat-value">{elements.length}</span>
          <span className="stat-label">элементов</span>
        </div>
        <div className="stat-card">
          <span className="stat-value">{flows.length}</span>
          <span className="stat-label">потоков</span>
        </div>
        <div className="stat-card">
          <span className="stat-value">{tasks}</span>
          <span className="stat-label">задач</span>
        </div>
        <div className="stat-card">
          <span className="stat-value">{gateways}</span>
          <span className="stat-label">шлюзов</span>
        </div>
      </div>

      <div className="inspector-section">
        <div className="section-caption">Состояние модели</div>
        {validation ? (
          <div className={`status-tile ${validation.valid ? 'ok' : 'error'}`}>
            <CheckCircleIcon size={17} />
            <div>
              <div className="status-tile-title">
                {validation.valid ? 'Валидация пройдена' : 'Найдены замечания'}
              </div>
              <div className="status-tile-sub">
                {validation.errors.length} ошибок · {validation.warnings.length} предупреждений
              </div>
            </div>
          </div>
        ) : (
          <div className="muted-note">
            Валидация ещё не запускалась. Нажмите «Проверка» на верхней панели.
          </div>
        )}
        {analysis ? (
          <div className="status-tile neutral" style={{ marginTop: 8 }}>
            <LightbulbIcon size={17} />
            <div>
              <div className="status-tile-title">Анализ CBOK выполнен</div>
              <div className="status-tile-sub">
                {analysis.bottlenecks.length} узких мест · {analysis.questions.length} вопросов ·{' '}
                {analysis.suggestions.length} предложений
              </div>
            </div>
          </div>
        ) : (
          <div className="muted-note" style={{ marginTop: 8 }}>
            Запустите «Анализ CBOK», чтобы получить узкие места и уточняющие вопросы.
          </div>
        )}
      </div>

      {elements.length === 0 && (
        <div className="inspector-section">
          <div className="section-caption">Быстрый старт</div>
          <p className="muted-note" style={{ marginBottom: 10 }}>
            Диаграмма пуста. Добавьте базовую цепочку «Начало → Задача → Конец» одним нажатием,
            а затем уточните названия и роли.
          </p>
          <button type="button" className="btn btn-accent btn-sm btn-block" onClick={onSeedStarter}>
            ✨ Вставить базовый процесс
          </button>
        </div>
      )}

      <div className="inspector-section">
        <div className="section-caption">Горячие клавиши</div>
        <div className="shortcut-list">
          <ShortcutRow keys="V" label="Выделение и перемещение" />
          <ShortcutRow keys="H" label="Панорама холста" />
          <ShortcutRow keys="C" label="Соединить элементы" />
          <ShortcutRow keys="Delete" label="Удалить элемент" />
          <ShortcutRow keys="Esc" label="Снять выделение / отмена" />
          <ShortcutRow keys="Колесо" label="Масштаб холста" />
        </div>
      </div>

      <div className="inspector-footnote">
        Совет: перетаскивайте элементы палитры прямо на холст. Потяните за маркеры по углам,
        чтобы изменить размер выбранного элемента.
      </div>
    </div>
  );
}

function ShortcutRow({ keys, label }: { keys: string; label: string }) {
  return (
    <div className="shortcut-row">
      <kbd className="kbd">{keys}</kbd>
      <span>{label}</span>
    </div>
  );
}
