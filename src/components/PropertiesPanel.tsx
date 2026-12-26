import { useEffect, useState } from 'react';
import {
  elementTypeLabel,
  getElementMeta,
  isGatewayType,
  isTaskType,
  truncate,
} from '../bpmn';
import type { DiagramElement, DiagramFlow } from '../stores/diagram';
import type { OrgPosition, ProcessInfo } from '../api';
import type { AnalysisResult, ValidationResult } from '../types';
import {
  ArrowRightIcon,
  CheckCircleIcon,
  CopyIcon,
  DuplicateIcon,
  LayersIcon,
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
  selectedElementIds: string[];
  selectedFlowId: string | null;
  validation: ValidationResult | null;
  analysis: AnalysisResult | null;
  orgPositions: OrgPosition[];
  processes: ProcessInfo[];
  onUpdateElement: (id: string, patch: ElementPatch) => void;
  onDeleteElement: (element: DiagramElement) => void;
  onDeleteElements: (elements: DiagramElement[]) => void;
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
  selectedElementIds,
  selectedFlowId,
  validation,
  analysis,
  orgPositions,
  processes,
  onUpdateElement,
  onDeleteElement,
  onDeleteElements,
  onDuplicateElement,
  onSelectElement,
  onSelectFlow,
  onSeedStarter,
}: PropertiesPanelProps) {
  const selectedElements = elements.filter((item) => selectedElementIds.includes(item.id));
  const element = selectedElements.length === 1 ? selectedElements[0] : null;
  const multiSelection = selectedElements.length > 1 ? selectedElements : null;
  const flow = selectedFlowId ? flows.find((item) => item.id === selectedFlowId) || null : null;

  return (
    <div className="inspector">
      <div className="panel-heading">
        <span className="panel-heading-title">Инспектор</span>
        {element && <span className="panel-heading-hint">{elementTypeLabel(element.elementType)}</span>}
        {multiSelection && (
          <span className="panel-heading-hint">Выбрано: {multiSelection.length}</span>
        )}
        {flow && !element && !multiSelection && <span className="panel-heading-hint">Поток</span>}
        {!element && !multiSelection && !flow && (
          <span className="panel-heading-hint">Обзор</span>
        )}
      </div>

      <div className="inspector-scroll">
        {multiSelection ? (
          <MultiSelectionView
            elements={multiSelection}
            onSelectElement={(id) => onSelectElement(id)}
            onDelete={() => onDeleteElements(multiSelection)}
          />
        ) : element ? (
          <ElementEditor
            key={element.id}
            element={element}
            elements={elements}
            flows={flows}
            diagramId={diagramId}
            orgPositions={orgPositions}
            processes={processes}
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

/* ------------------------------ Множественное выделение --------------------- */

function MultiSelectionView({
  elements,
  onSelectElement,
  onDelete,
}: {
  elements: DiagramElement[];
  onSelectElement: (id: string) => void;
  onDelete: () => void;
}) {
  return (
    <>
      <div className="inspector-hero">
        <div className="inspector-hero-icon">
          <LayersIcon size={18} />
        </div>
        <div className="inspector-hero-text">
          <div className="inspector-hero-title">Выбрано элементов: {elements.length}</div>
          <div className="inspector-hero-subtitle">
            Потяните любой выделенный элемент, чтобы переместить всю группу. Shift+клик добавляет или
            исключает элемент, а рамка на пустом месте холста выделяет несколько элементов сразу.
          </div>
        </div>
      </div>

      <div className="inspector-section">
        <div className="section-caption">Состав выделения</div>
        <div className="multi-select-list">
          {elements.map((item) => (
            <button
              key={item.id}
              type="button"
              className="multi-select-item"
              onClick={() => onSelectElement(item.id)}
              title="Оставить выбранным только этот элемент"
            >
              <span className="multi-select-item-name">
                {item.name || elementTypeLabel(item.elementType)}
              </span>
              <span className="multi-select-item-type">{elementTypeLabel(item.elementType)}</span>
            </button>
          ))}
        </div>
      </div>

      <div className="inspector-section">
        <div className="section-caption">Действия с группой</div>
        <button type="button" className="btn btn-danger-soft btn-sm" onClick={onDelete}>
          <TrashIcon size={15} />
          Удалить выбранные ({elements.length})
        </button>
        <span className="field-hint">
          Клавиша Delete также удаляет все выбранные элементы вместе со связанными потоками.
        </span>
      </div>
    </>
  );
}

/* ------------------------------ Редактор элемента --------------------------- */

function ElementEditor({
  element,
  elements,
  flows,
  diagramId,
  orgPositions,
  processes,
  onUpdate,
  onDelete,
  onDuplicate,
  onSelectFlow,
}: {
  element: DiagramElement;
  elements: DiagramElement[];
  flows: DiagramFlow[];
  diagramId: string | null;
  orgPositions: OrgPosition[];
  processes: ProcessInfo[];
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
  const [durationMin, setDurationMin] = useState(
    element.properties?.durationMin !== undefined && element.properties?.durationMin !== null
      ? String(element.properties.durationMin)
      : ''
  );
  const [valueType, setValueType] = useState(String(element.properties?.valueType ?? ''));
  const [functionFormula, setFunctionFormula] = useState(
    String(element.properties?.functionFormula ?? '')
  );
  const [functionalType, setFunctionalType] = useState(
    String(element.properties?.functionalType ?? '')
  );
  const [significance, setSignificance] = useState(
    element.properties?.significance !== undefined && element.properties?.significance !== null
      ? String(element.properties.significance)
      : ''
  );
  const [positionId, setPositionId] = useState(
    String(element.properties?.assigneePositionId ?? '')
  );
  const [calledDiagramId, setCalledDiagramId] = useState(
    String(element.properties?.calledDiagramId ?? '')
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
  useEffect(() => {
    const raw = element.properties?.durationMin;
    setDurationMin(raw !== undefined && raw !== null ? String(raw) : '');
  }, [element.properties?.durationMin]);
  useEffect(
    () => setValueType(String(element.properties?.valueType ?? '')),
    [element.properties?.valueType]
  );
  useEffect(
    () => setFunctionFormula(String(element.properties?.functionFormula ?? '')),
    [element.properties?.functionFormula]
  );
  useEffect(
    () => setFunctionalType(String(element.properties?.functionalType ?? '')),
    [element.properties?.functionalType]
  );
  useEffect(() => {
    const raw = element.properties?.significance;
    setSignificance(raw !== undefined && raw !== null ? String(raw) : '');
  }, [element.properties?.significance]);
  useEffect(
    () => setPositionId(String(element.properties?.assigneePositionId ?? '')),
    [element.properties?.assigneePositionId]
  );
  useEffect(
    () => setCalledDiagramId(String(element.properties?.calledDiagramId ?? '')),
    [element.properties?.calledDiagramId]
  );
  useEffect(() => setPosX(String(Math.round(element.x))), [element.x]);
  useEffect(() => setPosY(String(Math.round(element.y))), [element.y]);
  useEffect(() => setWidth(String(Math.round(element.width))), [element.width]);
  useEffect(() => setHeight(String(Math.round(element.height))), [element.height]);

  const connectedFlows = flows.filter(
    (item) => item.sourceId === element.id || item.targetId === element.id
  );
  const showRole = isTaskType(element.elementType);
  const showFca = isTaskType(element.elementType);
  const isCallLike =
    element.elementType === 'callActivity' || element.elementType === 'subprocess';
  const meta = getElementMeta(element.elementType);

  const callCandidates = processes.filter((process) => process.diagramId !== diagramId);
  const knownPosition = orgPositions.some((position) => position.id === positionId);
  const knownCalled = callCandidates.some((process) => process.diagramId === calledDiagramId);
  const currentDuration =
    element.properties?.durationMin !== undefined && element.properties?.durationMin !== null
      ? Number(element.properties.durationMin)
      : NaN;
  const currentSignificance =
    element.properties?.significance !== undefined && element.properties?.significance !== null
      ? Number(element.properties.significance)
      : NaN;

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

  const commitDuration = () => {
    const raw = durationMin.trim().replace(',', '.');
    if (!raw) {
      if (!Number.isNaN(currentDuration)) commitProperties({ durationMin: '' });
      return;
    }
    const parsed = Number(raw);
    if (!Number.isFinite(parsed) || parsed <= 0) {
      setDurationMin(Number.isFinite(currentDuration) && currentDuration > 0 ? String(currentDuration) : '');
      return;
    }
    const next = Math.round(parsed * 100) / 100;
    if (next !== currentDuration) commitProperties({ durationMin: next });
    setDurationMin(String(next));
  };

  const commitFunctionFormula = () => {
    const next = functionFormula.trim();
    if (next !== String(element.properties?.functionFormula ?? '')) {
      commitProperties({ functionFormula: next });
    }
  };

  const commitSignificance = () => {
    const raw = significance.trim().replace(',', '.');
    if (!raw) {
      if (!Number.isNaN(currentSignificance)) commitProperties({ significance: '' });
      return;
    }
    const parsed = Number(raw);
    if (!Number.isFinite(parsed) || parsed < 0 || parsed > 10) {
      setSignificance(
        Number.isFinite(currentSignificance) ? String(currentSignificance) : ''
      );
      return;
    }
    const next = Math.round(parsed * 10) / 10;
    if (next !== currentSignificance) commitProperties({ significance: next });
    setSignificance(String(next));
  };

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

      {showFca && (
        <div className="inspector-section">
          <div className="section-caption">ФСА и оргструктура</div>
          <div className="field-grid">
            <label className="field">
              <span className="field-label">Длительность, мин</span>
              <input
                className="input"
                type="number"
                min={0}
                step="0.5"
                value={durationMin}
                placeholder="Например, 15"
                onChange={(event) => setDurationMin(event.target.value)}
                onBlur={commitDuration}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') (event.target as HTMLInputElement).blur();
                }}
              />
            </label>
            <label className="field">
              <span className="field-label">Тип ценности</span>
              <select
                className="select"
                value={valueType}
                onChange={(event) => {
                  const next = event.target.value;
                  setValueType(next);
                  commitProperties({ valueType: next });
                }}
              >
                <option value="">BVA (по умолчанию)</option>
                <option value="VA">VA — ценность для клиента</option>
                <option value="BVA">BVA — ценность для бизнеса</option>
                <option value="NVA">NVA — потери</option>
              </select>
            </label>
          </div>

          <label className="field">
            <span className="field-label">Формула функции (глагол + существительное)</span>
            <input
              className="input"
              type="text"
              maxLength={160}
              value={functionFormula}
              placeholder="Например, «Оформляет заказ»"
              onChange={(event) => setFunctionFormula(event.target.value)}
              onBlur={commitFunctionFormula}
              onKeyDown={(event) => {
                if (event.key === 'Enter') (event.target as HTMLInputElement).blur();
              }}
            />
            <span className="field-hint">
              Функция формулируется в настоящем времени: глагол + существительное, без названий
              шагов и деталей. Используется в функциональном анализе ФСА.
            </span>
          </label>

          <div className="field-grid">
            <label className="field">
              <span className="field-label">Тип функции (ФСА)</span>
              <select
                className="select"
                value={functionalType}
                onChange={(event) => {
                  const next = event.target.value;
                  setFunctionalType(next);
                  commitProperties({ functionalType: next });
                }}
              >
                <option value="">Авто по типу ценности</option>
                <option value="main">Главная (main)</option>
                <option value="auxiliary">Вспомогательная (auxiliary)</option>
                <option value="excessive">Избыточная (excessive)</option>
                <option value="missing">Недостающая (missing)</option>
              </select>
            </label>
            <label className="field">
              <span className="field-label">Значимость (0–10)</span>
              <input
                className="input"
                type="number"
                min={0}
                max={10}
                step="0.5"
                value={significance}
                placeholder="Например, 8"
                onChange={(event) => setSignificance(event.target.value)}
                onBlur={commitSignificance}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') (event.target as HTMLInputElement).blur();
                }}
              />
            </label>
          </div>
          <span className="field-hint">
            Значимость функции оценивается по шкале 0–10 (экспертно, опросом потребителя или
            парными сравнениями). Без неё ФСА не рассчитает Fi и коэффициент Ci − Fi.
          </span>

          <label className="field">
            <span className="field-label">Должность (ставка)</span>
            <select
              className="select"
              value={positionId}
              onChange={(event) => {
                const next = event.target.value;
                setPositionId(next);
                commitProperties({ assigneePositionId: next });
              }}
            >
              <option value="">Не назначена — по роли или автоматически</option>
              {positionId && !knownPosition && (
                <option value={positionId}>Должность не найдена ({truncate(positionId, 8)})</option>
              )}
              {orgPositions.map((position) => (
                <option key={position.id} value={position.id}>
                  {position.name}
                  {position.roleCode ? ` · ${position.roleCode}` : ''} —{' '}
                  {position.ratePerHour.toLocaleString('ru-RU')} ₽/ч
                </option>
              ))}
            </select>
            <span className="field-hint">
              Если должность не выбрана, ФСА сопоставит роль с кодом или названием должности.
              Сервисные и скрипт-задачи без должности считаются автоматизированными.
              {orgPositions.length === 0 && ' Добавьте должности в разделе «Оргструктура».'}
            </span>
          </label>

          {isCallLike && (
            <label className="field">
              <span className="field-label">Вызываемый процесс</span>
              <select
                className="select"
                value={calledDiagramId}
                onChange={(event) => {
                  const next = event.target.value;
                  setCalledDiagramId(next);
                  commitProperties({ calledDiagramId: next });
                }}
              >
                <option value="">Не выбран</option>
                {calledDiagramId && !knownCalled && calledDiagramId !== diagramId && (
                  <option value={calledDiagramId}>
                    Процесс не найден ({truncate(calledDiagramId, 8)})
                  </option>
                )}
                {callCandidates.map((process) => (
                  <option key={process.diagramId} value={process.diagramId}>
                    {process.name}
                  </option>
                ))}
              </select>
              <span className="field-hint">
                Связывает процессы в сложную структуру: вызов появится в реестре процессов, а
                затраты дочернего процесса войдут в ФСА родителя.
              </span>
            </label>
          )}
        </div>
      )}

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
          <ShortcutRow keys="Shift+клик" label="Добавить элемент к выделению" />
          <ShortcutRow keys="Рамка" label="Выделить несколько элементов" />
          <ShortcutRow keys="Delete" label="Удалить выбранные элементы" />
          <ShortcutRow keys="Ctrl+Z" label="Отменить действие (до 10)" />
          <ShortcutRow keys="Ctrl+Y" label="Повторить действие" />
          <ShortcutRow keys="Esc" label="Снять выделение / отмена" />
          <ShortcutRow keys="Колесо" label="Масштаб холста" />
        </div>
      </div>

      <div className="inspector-footnote">
        Совет: перетаскивайте элементы палитры прямо на холст. Потяните за любой из маркеров, чтобы
        изменить размер элемента (шлюзы и события сохраняют квадратные пропорции). Несколько
        элементов выделяются Shift+кликом или рамкой на пустом месте холста и перемещаются вместе.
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
