import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useDiagramStore, type DiagramElement, type DiagramFlow } from './stores/diagram';
import { mcpClient, MCP_DISPLAY_ENDPOINT } from './mcp_client';
import { getElementMeta, elementTypeLabel } from './bpmn';
import { apiClient, type OrgPosition, type ProcessInfo } from './api';
import Canvas, { type CanvasHandle, type CanvasTool } from './components/Canvas';
import Toolbar from './components/Toolbar';
import PropertiesPanel, { type ElementPatch } from './components/PropertiesPanel';
import StatusBar from './components/StatusBar';
import KnowledgePanel from './components/KnowledgePanel';
import ProcessRegistry from './components/ProcessRegistry';
import OrgStructure from './components/OrgStructure';
import FcaPanel from './components/FcaPanel';
import Idef0Canvas, { Idef0Inspector, Idef0Legend } from './components/Idef0Canvas';
import ConventionsPage from './components/ConventionsPage';
import ResultsDrawer, { type ResultsTab } from './components/ResultsDrawer';
import {
  ConnectModal,
  CreateProcessModal,
  ImportProcessModal,
  TemplatesModal,
  type CreateProcessOptions,
} from './components/Modals';
import type {
  AnalysisResult,
  Idef0Document,
  TemplateInfo,
  ToastMessage,
  ValidationIssue,
  ValidationResult,
} from './types';
import {
  AlertCircleIcon,
  AlertTriangleIcon,
  BookIcon,
  BuildingIcon,
  CalculatorIcon,
  CheckCircleIcon,
  ConnectIcon,
  DownloadIcon,
  FileTextIcon,
  InfoIcon,
  LayersIcon,
  LightbulbIcon,
  LogoIcon,
  PlusIcon,
  RedoIcon,
  SitemapIcon,
  SparklesIcon,
  UndoIcon,
  UploadIcon,
  XIcon,
} from './components/icons';

type ViewMode = 'canvas' | 'knowledge' | 'registry' | 'org' | 'fca' | 'convention';
type ModalKind = 'create' | 'import' | 'templates' | 'connect' | null;

interface PendingConnect {
  sourceId: string;
  targetId: string;
}

interface DiagramSnapshot {
  elements: DiagramElement[];
  flows: DiagramFlow[];
}

interface HistoryEntry {
  label: string;
  snapshot: DiagramSnapshot;
}

interface HistoryState {
  undoCount: number;
  redoCount: number;
  undoLabel: string;
  redoLabel: string;
}

const HISTORY_LIMIT = 10;

interface CallResult {
  ok: boolean;
  data: any;
  error?: string;
}

interface StarterSpec {
  key: 'start' | 'task' | 'end';
  elementType: string;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

const STARTER_SPECS: StarterSpec[] = [
  { key: 'start', elementType: 'startEvent', name: 'Начало', x: 140, y: 200, width: 44, height: 44 },
  {
    key: 'task',
    elementType: 'task',
    name: 'Обработать запрос',
    x: 280,
    y: 184,
    width: 164,
    height: 76,
  },
  { key: 'end', elementType: 'endEvent', name: 'Конец', x: 540, y: 200, width: 44, height: 44 },
];

const STARTER_LINKS: Array<[StarterSpec['key'], StarterSpec['key']]> = [
  ['start', 'task'],
  ['task', 'end'],
];

/* ------------------------- Нормализация ответов API ----------------------- */

function normalizeElements(raw: unknown): DiagramElement[] {
  if (!Array.isArray(raw)) return [];
  const result: DiagramElement[] = [];
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue;
    const data = item as Record<string, unknown>;
    const id = typeof data.id === 'string' ? data.id : '';
    const elementType = typeof data.elementType === 'string' ? data.elementType : '';
    if (!id || !elementType) continue;
    const meta = getElementMeta(elementType);

    let properties: Record<string, unknown> = {};
    if (data.properties && typeof data.properties === 'object' && !Array.isArray(data.properties)) {
      properties = { ...(data.properties as Record<string, unknown>) };
    } else if (typeof data.properties === 'string') {
      try {
        const parsed = JSON.parse(data.properties);
        if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
          properties = parsed as Record<string, unknown>;
        }
      } catch {
        // повреждённые properties игнорируем
      }
    }

    const rawWidth = typeof data.width === 'number' ? data.width : Number(data.width);
    const rawHeight = typeof data.height === 'number' ? data.height : Number(data.height);

    result.push({
      id,
      elementType,
      name: typeof data.name === 'string' ? data.name : '',
      x: typeof data.x === 'number' ? data.x : Number(data.x) || 0,
      y: typeof data.y === 'number' ? data.y : Number(data.y) || 0,
      width: Number.isFinite(rawWidth) && rawWidth > 0 ? rawWidth : meta.width,
      height: Number.isFinite(rawHeight) && rawHeight > 0 ? rawHeight : meta.height,
      parentId: typeof data.parentId === 'string' ? data.parentId : null,
      properties,
    });
  }
  return result;
}

function normalizeFlows(raw: unknown): DiagramFlow[] {
  if (!Array.isArray(raw)) return [];
  const result: DiagramFlow[] = [];
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue;
    const data = item as Record<string, unknown>;
    const id = typeof data.id === 'string' ? data.id : '';
    const sourceId = typeof data.sourceId === 'string' ? data.sourceId : '';
    const targetId = typeof data.targetId === 'string' ? data.targetId : '';
    if (!id || !sourceId || !targetId) continue;

    const waypoints: Array<{ x: number; y: number }> = [];
    if (Array.isArray(data.waypoints)) {
      for (const point of data.waypoints) {
        if (!point || typeof point !== 'object') continue;
        const p = point as Record<string, unknown>;
        const px = typeof p.x === 'number' ? p.x : Number(p.x);
        const py = typeof p.y === 'number' ? p.y : Number(p.y);
        if (Number.isFinite(px) && Number.isFinite(py)) waypoints.push({ x: px, y: py });
      }
    }

    result.push({
      id,
      sourceId,
      targetId,
      flowType: data.flowType === 'messageFlow' ? 'messageFlow' : 'sequenceFlow',
      conditionExpression:
        typeof data.conditionExpression === 'string' && data.conditionExpression.trim()
          ? data.conditionExpression
          : null,
      waypoints,
    });
  }
  return result;
}

function normalizeIdef0Strings(raw: unknown): string[] {
  if (!Array.isArray(raw)) return [];
  return raw
    .map((item) => (typeof item === 'string' ? item.trim() : ''))
    .filter((item) => item.length > 0);
}

function normalizeIdef0(raw: unknown, fallbackName: string): Idef0Document {
  let data: Record<string, unknown> = {};
  if (typeof raw === 'string') {
    try {
      const parsed = JSON.parse(raw);
      if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
        data = parsed as Record<string, unknown>;
      }
    } catch {
      data = {};
    }
  } else if (raw && typeof raw === 'object' && !Array.isArray(raw)) {
    data = { ...(raw as Record<string, unknown>) };
  }
  const name =
    typeof data.name === 'string' && data.name.trim() ? data.name.trim() : fallbackName;
  const type = typeof data.type === 'string' && data.type.trim() ? data.type.trim() : 'A0';
  return {
    ...data,
    name,
    type,
    inputs: normalizeIdef0Strings(data.inputs),
    outputs: normalizeIdef0Strings(data.outputs),
    controls: normalizeIdef0Strings(data.controls),
    mechanisms: normalizeIdef0Strings(data.mechanisms),
  };
}

function normalizeIssues(raw: unknown): ValidationIssue[] {
  if (!Array.isArray(raw)) return [];
  const issues: ValidationIssue[] = [];
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue;
    const data = item as Record<string, unknown>;
    issues.push({
      elementId: typeof data.elementId === 'string' ? data.elementId : null,
      elementType: typeof data.elementType === 'string' ? data.elementType : undefined,
      message: typeof data.message === 'string' ? data.message : 'Замечание валидации',
      severity: typeof data.severity === 'string' ? data.severity : 'error',
      rule: typeof data.rule === 'string' ? data.rule : undefined,
      source: typeof data.source === 'string' ? data.source : undefined,
    });
  }
  return issues;
}

/* ---------------------- Свободное место для нового элемента ----------------- */

function rectsOverlap(
  a: { x: number; y: number; width: number; height: number },
  b: { x: number; y: number; width: number; height: number },
  gap = 18
): boolean {
  return !(
    a.x + a.width + gap <= b.x ||
    b.x + b.width + gap <= a.x ||
    a.y + a.height + gap <= b.y ||
    b.y + b.height + gap <= a.y
  );
}

/**
 * Ищет свободное место рядом с желаемой точкой, чтобы элементы, добавленные
 * кликами по палитре, не накладывались друг на друга.
 */
function findFreeSpot(
  elements: DiagramElement[],
  desiredX: number,
  desiredY: number,
  width: number,
  height: number
): { x: number; y: number } {
  const obstacles = elements.filter(
    (el) => el.elementType !== 'pool' && el.elementType !== 'lane' && el.elementType !== 'group'
  );
  const step = 46;
  const isFree = (x: number, y: number) => {
    const candidate = { x, y, width, height };
    return !obstacles.some((el) => rectsOverlap(candidate, el));
  };

  if (isFree(desiredX, desiredY)) return { x: desiredX, y: desiredY };

  for (let radius = 1; radius <= 8; radius++) {
    const offsets: Array<[number, number]> = [];
    for (let i = -radius; i <= radius; i++) {
      offsets.push([i, -radius], [i, radius], [radius, i], [-radius, i]);
    }
    for (const [ix, iy] of offsets) {
      const x = desiredX + ix * step;
      const y = desiredY + iy * step;
      if (isFree(x, y)) return { x, y };
    }
  }
  return { x: desiredX + step * 2, y: desiredY + step * 2 };
}

/* ================================== App =================================== */

export default function App() {
  const [isConnected, setIsConnected] = useState(false);
  const [isChecking, setIsChecking] = useState(true);
  const [viewMode, setViewMode] = useState<ViewMode>('canvas');
  const [tool, setTool] = useState<CanvasTool>('select');
  const [selectedElementIds, setSelectedElementIds] = useState<string[]>([]);
  const [selectedFlowId, setSelectedFlowId] = useState<string | null>(null);
  const [connectSourceId, setConnectSourceId] = useState<string | null>(null);
  const [pendingConnect, setPendingConnect] = useState<PendingConnect | null>(null);
  const [modal, setModal] = useState<ModalKind>(null);
  const [resultsOpen, setResultsOpen] = useState(false);
  const [resultsTab, setResultsTab] = useState<ResultsTab>('validation');
  const [validation, setValidation] = useState<ValidationResult | null>(null);
  const [analysis, setAnalysis] = useState<AnalysisResult | null>(null);
  const [stale, setStale] = useState(false);
  const [toasts, setToasts] = useState<ToastMessage[]>([]);
  const [busyCount, setBusyCount] = useState(0);
  const [templates, setTemplates] = useState<TemplateInfo[]>([]);
  const [templatesLoading, setTemplatesLoading] = useState(false);
  const [templatesError, setTemplatesError] = useState<string | null>(null);
  const [orgPositions, setOrgPositions] = useState<OrgPosition[]>([]);
  const [processes, setProcesses] = useState<ProcessInfo[]>([]);
  const [dataVersion, setDataVersion] = useState(0);

  const canvasRef = useRef<CanvasHandle>(null);
  const toastSeq = useRef(0);
  const restoredRef = useRef(false);

  const {
    diagramId,
    processId,
    name,
    diagramType,
    elements,
    flows,
    idef0,
    setDiagram,
    setIdef0,
    setContent,
    addElement,
    updateElement,
    deleteElement,
    addFlow,
    clearDiagram,
  } = useDiagramStore();

  const isBusy = busyCount > 0;

  const undoStackRef = useRef<HistoryEntry[]>([]);
  const redoStackRef = useRef<HistoryEntry[]>([]);
  const historyBusyRef = useRef(false);
  const [historyState, setHistoryState] = useState<HistoryState>({
    undoCount: 0,
    redoCount: 0,
    undoLabel: '',
    redoLabel: '',
  });
  const elementsRef = useRef(elements);
  elementsRef.current = elements;
  const flowsRef = useRef(flows);
  flowsRef.current = flows;

  /* ---------------------------- Уведомления ------------------------------- */

  const pushToast = useCallback(
    (kind: ToastMessage['kind'], message: string, title?: string) => {
      toastSeq.current += 1;
      const id = toastSeq.current;
      setToasts((prev) => [...prev.slice(-3), { id, kind, message, title }]);
      window.setTimeout(
        () => setToasts((prev) => prev.filter((toast) => toast.id !== id)),
        kind === 'error' ? 6500 : 4200
      );
    },
    []
  );

  /* ----------------------------- MCP-вызовы ------------------------------- */

  const call = useCallback(
    async (
      toolName: string,
      args: Record<string, unknown>,
      options: { silent?: boolean } = {}
    ): Promise<CallResult> => {
      setBusyCount((count) => count + 1);
      try {
        const response = await mcpClient.callTool<any>(toolName, args);
        if (response.success) {
          return { ok: true, data: response.data };
        }
        const message = response.error?.message || `Ошибка вызова ${toolName}`;
        if (!options.silent) pushToast('error', message);
        return { ok: false, data: null, error: message };
      } catch (error) {
        const message = error instanceof Error ? error.message : 'Неизвестная ошибка';
        setIsConnected(false);
        if (!options.silent) pushToast('error', message);
        return { ok: false, data: null, error: message };
      } finally {
        setBusyCount((count) => Math.max(0, count - 1));
      }
    },
    [pushToast]
  );

  /* ------------------------ История действий (Undo/Redo) -------------------- */

  const captureSnapshot = useCallback(
    (): DiagramSnapshot => ({
      elements: elementsRef.current.map((element) => ({
        ...element,
        properties: { ...element.properties },
      })),
      flows: flowsRef.current.map((flow) => ({
        ...flow,
        waypoints: flow.waypoints ? flow.waypoints.map((point) => ({ ...point })) : undefined,
      })),
    }),
    []
  );

  const cloneSnapshot = useCallback(
    (snapshot: DiagramSnapshot): DiagramSnapshot => ({
      elements: snapshot.elements.map((element) => ({
        ...element,
        properties: { ...element.properties },
      })),
      flows: snapshot.flows.map((flow) => ({
        ...flow,
        waypoints: flow.waypoints ? flow.waypoints.map((point) => ({ ...point })) : undefined,
      })),
    }),
    []
  );

  const syncHistoryState = useCallback(() => {
    setHistoryState({
      undoCount: undoStackRef.current.length,
      redoCount: redoStackRef.current.length,
      undoLabel: undoStackRef.current[undoStackRef.current.length - 1]?.label ?? '',
      redoLabel: redoStackRef.current[redoStackRef.current.length - 1]?.label ?? '',
    });
  }, []);

  const resetHistory = useCallback(() => {
    undoStackRef.current = [];
    redoStackRef.current = [];
    syncHistoryState();
  }, [syncHistoryState]);

  const pushHistory = useCallback(
    (label: string, snapshot: DiagramSnapshot) => {
      undoStackRef.current = [...undoStackRef.current, { label, snapshot }].slice(-HISTORY_LIMIT);
      redoStackRef.current = [];
      syncHistoryState();
    },
    [syncHistoryState]
  );

  const applySnapshot = useCallback(
    async (snapshot: DiagramSnapshot, rollback: DiagramSnapshot): Promise<boolean> => {
      if (!diagramId) return false;
      const copy = cloneSnapshot(snapshot);
      setContent(copy.elements, copy.flows);
      setSelectedElementIds([]);
      setSelectedFlowId(null);
      setConnectSourceId(null);
      setPendingConnect(null);
      setStale(true);
      try {
        await apiClient.restoreDiagramContent(diagramId, {
          elements: snapshot.elements,
          flows: snapshot.flows,
        });
        return true;
      } catch (error) {
        const back = cloneSnapshot(rollback);
        setContent(back.elements, back.flows);
        pushToast(
          'error',
          `Не удалось сохранить изменение на сервере: ${
            error instanceof Error ? error.message : 'неизвестная ошибка'
          }`,
          'История действий'
        );
        return false;
      }
    },
    [diagramId, cloneSnapshot, setContent, pushToast]
  );

  const handleUndo = useCallback(async () => {
    if (!diagramId || historyBusyRef.current) return;
    const entry = undoStackRef.current[undoStackRef.current.length - 1];
    if (!entry) {
      pushToast('info', 'Отменять нечего — история действий пуста', 'Ctrl+Z');
      return;
    }
    historyBusyRef.current = true;
    const current = captureSnapshot();
    undoStackRef.current = undoStackRef.current.slice(0, -1);
    redoStackRef.current = [...redoStackRef.current, { label: entry.label, snapshot: current }].slice(
      -HISTORY_LIMIT
    );
    syncHistoryState();
    const ok = await applySnapshot(entry.snapshot, current);
    if (!ok) {
      undoStackRef.current = [...undoStackRef.current, entry].slice(-HISTORY_LIMIT);
      redoStackRef.current = redoStackRef.current.slice(0, -1);
      syncHistoryState();
    } else {
      pushToast('info', `Отменено действие: ${entry.label}`, 'Ctrl+Z');
    }
    historyBusyRef.current = false;
  }, [diagramId, captureSnapshot, syncHistoryState, applySnapshot, pushToast]);

  const handleRedo = useCallback(async () => {
    if (!diagramId || historyBusyRef.current) return;
    const entry = redoStackRef.current[redoStackRef.current.length - 1];
    if (!entry) return;
    historyBusyRef.current = true;
    const current = captureSnapshot();
    redoStackRef.current = redoStackRef.current.slice(0, -1);
    undoStackRef.current = [...undoStackRef.current, { label: entry.label, snapshot: current }].slice(
      -HISTORY_LIMIT
    );
    syncHistoryState();
    const ok = await applySnapshot(entry.snapshot, current);
    if (!ok) {
      redoStackRef.current = [...redoStackRef.current, entry].slice(-HISTORY_LIMIT);
      undoStackRef.current = undoStackRef.current.slice(0, -1);
      syncHistoryState();
    } else {
      pushToast('info', `Повторено действие: ${entry.label}`, 'Ctrl+Y');
    }
    historyBusyRef.current = false;
  }, [diagramId, captureSnapshot, syncHistoryState, applySnapshot, pushToast]);

  /* ------------------------------ Загрузка -------------------------------- */

  const checkConnection = useCallback(async (): Promise<boolean> => {
    setIsChecking(true);
    try {
      const ok = await mcpClient.healthCheck();
      setIsConnected(ok);
      return ok;
    } catch {
      setIsConnected(false);
      return false;
    } finally {
      setIsChecking(false);
    }
  }, []);

  const openDiagramById = useCallback(
    async (id: string): Promise<boolean> => {
      const res = await call('process.open', { diagramId: id });
      if (!res.ok || !res.data) return false;
      const data = res.data;
      const openedType = typeof data.type === 'string' && data.type ? data.type : 'bpmn';
      const openedName =
        typeof data.name === 'string' && data.name ? data.name : 'Процесс';
      setDiagram(
        typeof data.diagramId === 'string' && data.diagramId ? data.diagramId : id,
        typeof data.processId === 'string' ? data.processId : '',
        openedName,
        normalizeElements(data.elements),
        normalizeFlows(data.flows),
        openedType,
        openedType === 'idef0' ? normalizeIdef0(data.idef0Json, openedName) : null
      );
      setSelectedElementIds([]);
      setSelectedFlowId(null);
      setConnectSourceId(null);
      setPendingConnect(null);
      setValidation(null);
      setAnalysis(null);
      setStale(false);
      setResultsOpen(false);
      setTool('select');
      resetHistory();
      return true;
    },
    [call, setDiagram, resetHistory]
  );

  // Справочники для инспектора (должности) и навигации по процессам.
  // Эндпоинты /api/* появились в v0.1.0+ и могут отсутствовать на старом сервере —
  // ошибки игнорируем, чтобы редактор продолжал работать.
  const refreshReferenceData = useCallback(async (): Promise<ProcessInfo[] | null> => {
    try {
      const [orgData, registryData] = await Promise.all([
        apiClient.fetchOrg(),
        apiClient.fetchProcesses(),
      ]);
      setOrgPositions(orgData.positions);
      setProcesses(registryData.processes);
      setDataVersion((value) => value + 1);
      return registryData.processes;
    } catch {
      return null;
    }
  }, []);

  useEffect(() => {
    if (isConnected) void refreshReferenceData();
  }, [isConnected, refreshReferenceData]);

  const handleDataChanged = useCallback(async () => {
    const list = await refreshReferenceData();
    if (list && diagramId && !list.some((item) => item.diagramId === diagramId)) {
      clearDiagram();
      setSelectedElementIds([]);
      setSelectedFlowId(null);
      setConnectSourceId(null);
      setPendingConnect(null);
      setValidation(null);
      setAnalysis(null);
      setResultsOpen(false);
      setStale(false);
      resetHistory();
      pushToast('info', 'Текущий процесс был удалён из реестра');
    }
  }, [refreshReferenceData, diagramId, clearDiagram, resetHistory, pushToast]);

  const handleOpenProcess = useCallback(
    async (id: string) => {
      const opened = await openDiagramById(id);
      if (!opened) return;
      setViewMode('canvas');
      window.setTimeout(() => canvasRef.current?.fitToContent(), 80);
    },
    [openDiagramById]
  );

  // Восстановление последней диаграммы после запуска приложения
  useEffect(() => {
    if (restoredRef.current) return;
    restoredRef.current = true;
    void (async () => {
      const ok = await checkConnection();
      if (!ok) return;
      if (!diagramId) return;
      const res = await mcpClient.callTool<any>('process.open', { diagramId });
      if (res.success && res.data) {
        const data = res.data;
        const openedType = typeof data.type === 'string' && data.type ? data.type : 'bpmn';
        const openedName =
          typeof data.name === 'string' && data.name ? data.name : 'Процесс';
        setDiagram(
          typeof data.diagramId === 'string' && data.diagramId ? data.diagramId : diagramId,
          typeof data.processId === 'string' ? data.processId : '',
          openedName,
          normalizeElements(data.elements),
          normalizeFlows(data.flows),
          openedType,
          openedType === 'idef0' ? normalizeIdef0(data.idef0Json, openedName) : null
        );
      } else {
        clearDiagram();
      }
    })();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  /* ------------------------------ Выделение ------------------------------- */

  const handleSelectElement = useCallback((id: string | null, additive = false) => {
    if (id === null) {
      setSelectedElementIds([]);
      return;
    }
    setSelectedElementIds((current) => {
      if (!additive) return [id];
      return current.includes(id) ? current.filter((item) => item !== id) : [...current, id];
    });
    setSelectedFlowId(null);
  }, []);

  const handleSelectElements = useCallback((ids: string[]) => {
    setSelectedElementIds(ids);
    if (ids.length > 0) setSelectedFlowId(null);
  }, []);

  const handleSelectFlow = useCallback((id: string | null) => {
    setSelectedFlowId(id);
    if (id) setSelectedElementIds([]);
  }, []);

  const handleToolChange = useCallback((next: CanvasTool) => {
    setTool(next);
    if (next !== 'connect') setConnectSourceId(null);
  }, []);

  /* --------------------------- Создание процесса -------------------------- */

  const seedStarterChain = useCallback(
    async (targetDiagramId: string) => {
      const createdElements: DiagramElement[] = [];
      const createdFlows: DiagramFlow[] = [];
      const ids: Partial<Record<StarterSpec['key'], string>> = {};

      for (const spec of STARTER_SPECS) {
        const res = await call('process.add_element', {
          diagramId: targetDiagramId,
          elementType: spec.elementType,
          name: spec.name,
          x: spec.x,
          y: spec.y,
          width: spec.width,
          height: spec.height,
        });
        const newId = typeof res.data?.elementId === 'string' ? res.data.elementId : '';
        if (res.ok && newId) {
          ids[spec.key] = newId;
          createdElements.push({
            id: newId,
            elementType: spec.elementType,
            name: spec.name,
            x: spec.x,
            y: spec.y,
            width: spec.width,
            height: spec.height,
            parentId: null,
            properties: {},
          });
        }
      }

      for (const [from, to] of STARTER_LINKS) {
        const sourceId = ids[from];
        const targetId = ids[to];
        if (!sourceId || !targetId) continue;
        const res = await call('process.connect', {
          diagramId: targetDiagramId,
          sourceId,
          targetId,
          flowType: 'sequenceFlow',
        });
        const flowId = typeof res.data?.flowId === 'string' ? res.data.flowId : '';
        if (res.ok && flowId) {
          createdFlows.push({
            id: flowId,
            sourceId,
            targetId,
            flowType: 'sequenceFlow',
            conditionExpression: null,
            waypoints: [],
          });
        }
      }

      return { elements: createdElements, flows: createdFlows };
    },
    [call]
  );

  const handleCreateProcess = useCallback(
    async (procName: string, options: CreateProcessOptions): Promise<boolean> => {
      if (options.type === 'idef0') {
        const res = await call('process.create', {
          name: procName,
          type: 'idef0',
          inputs: options.inputs,
          outputs: options.outputs,
          controls: options.controls,
          mechanisms: options.mechanisms,
        });
        const newDiagramId = typeof res.data?.diagramId === 'string' ? res.data.diagramId : '';
        if (!res.ok || !newDiagramId) return false;
        const newProcessId = typeof res.data?.processId === 'string' ? res.data.processId : '';
        const idef0Doc = normalizeIdef0(res.data?.idef0Json, procName);
        const docName = idef0Doc.name || procName;

        setDiagram(newDiagramId, newProcessId, docName, [], [], 'idef0', idef0Doc);
        setSelectedElementIds([]);
        setSelectedFlowId(null);
        setConnectSourceId(null);
        setPendingConnect(null);
        setValidation(null);
        setAnalysis(null);
        setStale(false);
        setResultsOpen(false);
        setTool('select');
        setViewMode('canvas');
        resetHistory();
        pushToast(
          'success',
          `IDEF0-диаграмма «${docName}» создана и сохранена локально`,
          'Готово'
        );
        void refreshReferenceData();
        return true;
      }

      const res = await call('process.create', { name: procName, type: 'bpmn' });
      const newDiagramId = typeof res.data?.diagramId === 'string' ? res.data.diagramId : '';
      if (!res.ok || !newDiagramId) return false;
      const newProcessId = typeof res.data?.processId === 'string' ? res.data.processId : '';

      let newElements: DiagramElement[] = [];
      let newFlows: DiagramFlow[] = [];
      if (options.starter === 'chain') {
        const seeded = await seedStarterChain(newDiagramId);
        newElements = seeded.elements;
        newFlows = seeded.flows;
      }

      setDiagram(newDiagramId, newProcessId, procName, newElements, newFlows, 'bpmn', null);
      const taskElement = newElements.find((el) => el.elementType === 'task') || newElements[0];
      setSelectedElementIds(taskElement ? [taskElement.id] : []);
      setSelectedFlowId(null);
      setConnectSourceId(null);
      setPendingConnect(null);
      setValidation(null);
      setAnalysis(null);
      setStale(false);
      setResultsOpen(false);
      setTool('select');
      setViewMode('canvas');
      resetHistory();
      pushToast('success', `Процесс «${procName}» создан и сохранён локально`, 'Готово');
      void refreshReferenceData();
      return true;
    },
    [call, seedStarterChain, setDiagram, resetHistory, pushToast, refreshReferenceData]
  );

  const handleSaveIdef0 = useCallback(
    async (next: Idef0Document): Promise<boolean> => {
      if (!diagramId) return false;
      try {
        const result = await apiClient.saveIdef0(diagramId, {
          name: next.name,
          inputs: next.inputs,
          outputs: next.outputs,
          controls: next.controls,
          mechanisms: next.mechanisms,
        });
        const saved = normalizeIdef0(result.idef0Json, result.name || next.name);
        const savedName = result.name || saved.name;
        setIdef0(saved, savedName);
        pushToast('success', result.message || 'IDEF0-диаграмма сохранена', 'IDEF0');
        void refreshReferenceData();
        return true;
      } catch (error) {
        pushToast(
          'error',
          error instanceof Error ? error.message : 'Неизвестная ошибка',
          'IDEF0'
        );
        return false;
      }
    },
    [diagramId, setIdef0, pushToast, refreshReferenceData]
  );

  const handleSeedStarter = useCallback(async () => {
    if (!diagramId || diagramType !== 'bpmn') return;
    const snapshot = captureSnapshot();
    const seeded = await seedStarterChain(diagramId);
    if (seeded.elements.length === 0) return;
    for (const element of seeded.elements) addElement(element);
    for (const flow of seeded.flows) addFlow(flow);
    const taskElement = seeded.elements.find((el) => el.elementType === 'task') || seeded.elements[0];
    setSelectedElementIds(taskElement ? [taskElement.id] : []);
    setSelectedFlowId(null);
    setTool('select');
    setStale(true);
    pushHistory('Базовая цепочка', snapshot);
    requestAnimationFrame(() => canvasRef.current?.fitToContent());
    pushToast('success', 'Базовая цепочка «Начало → Задача → Конец» добавлена на холст');
  }, [
    diagramId,
    diagramType,
    captureSnapshot,
    seedStarterChain,
    addElement,
    addFlow,
    pushHistory,
    pushToast,
  ]);

  /* ------------------------------- Импорт XML ----------------------------- */

  const handleImportXml = useCallback(
    async (xml: string): Promise<boolean> => {
      const res = await call('process.import_xml', { xml });
      const importedId = typeof res.data?.diagramId === 'string' ? res.data.diagramId : '';
      if (!res.ok || !importedId) return false;
      const opened = await openDiagramById(importedId);
      if (!opened) return false;
      setViewMode('canvas');
      const elCount = Number(res.data?.elementCount) || 0;
      const flCount = Number(res.data?.flowCount) || 0;
      pushToast(
        'success',
        `Импортировано элементов: ${elCount}, потоков: ${flCount}`,
        'BPMN 2.0 XML'
      );
      void refreshReferenceData();
      return true;
    },
    [call, openDiagramById, pushToast, refreshReferenceData]
  );

  /* ------------------------------- Шаблоны -------------------------------- */

  const loadTemplates = useCallback(async () => {
    setTemplatesLoading(true);
    setTemplatesError(null);
    const res = await call('templates.list', {}, { silent: true });
    if (res.ok && Array.isArray(res.data?.templates)) {
      setTemplates(res.data.templates as TemplateInfo[]);
    } else {
      setTemplatesError(res.error || 'Не удалось загрузить список шаблонов');
    }
    setTemplatesLoading(false);
  }, [call]);

  const openTemplatesModal = useCallback(() => {
    setModal('templates');
    void loadTemplates();
  }, [loadTemplates]);

  const handleApplyTemplate = useCallback(
    async (templateId: string): Promise<boolean> => {
      if (!processId) {
        pushToast('warning', 'Сначала создайте процесс — шаблон применяется к его проекту');
        return false;
      }
      const res = await call('templates.apply', { templateId, projectId: processId });
      const newDiagramId = typeof res.data?.diagramId === 'string' ? res.data.diagramId : '';
      if (!res.ok || !newDiagramId) return false;
      const opened = await openDiagramById(newDiagramId);
      if (!opened) return false;
      setViewMode('canvas');
      setModal(null);
      pushToast('success', res.data?.message || 'Шаблон применён', 'Шаблоны процессов');
      void refreshReferenceData();
      return true;
    },
    [processId, call, openDiagramById, pushToast, refreshReferenceData]
  );

  /* ------------------------------ Элементы -------------------------------- */

  const handleAddElementAt = useCallback(
    async (type: string, x: number, y: number) => {
      if (!diagramId) return;
      const snapshot = captureSnapshot();
      const meta = getElementMeta(type);
      const width = meta.width;
      const height = meta.height;
      const res = await call('process.add_element', {
        diagramId,
        elementType: type,
        name: meta.defaultName,
        x,
        y,
        width,
        height,
      });
      const newId = typeof res.data?.elementId === 'string' ? res.data.elementId : '';
      if (!res.ok || !newId) return;
      addElement({
        id: newId,
        elementType: type,
        name: meta.defaultName,
        x,
        y,
        width,
        height,
        parentId: null,
        properties: {},
      });
      setSelectedElementIds([newId]);
      setSelectedFlowId(null);
      setConnectSourceId(null);
      setTool('select');
      setStale(true);
      pushHistory('Добавление элемента', snapshot);
    },
    [diagramId, captureSnapshot, call, addElement, pushHistory]
  );

  const handlePaletteAdd = useCallback(
    (type: string) => {
      if (!diagramId) return;
      const meta = getElementMeta(type);
      const center = canvasRef.current?.getCenterWorld() ?? { x: 360, y: 220 };
      const spot = findFreeSpot(
        elements,
        Math.round(center.x - meta.width / 2),
        Math.round(center.y - meta.height / 2),
        meta.width,
        meta.height
      );
      void handleAddElementAt(type, Math.round(spot.x), Math.round(spot.y));
    },
    [diagramId, elements, handleAddElementAt]
  );

  const handleDropElement = useCallback(
    (type: string, worldX: number, worldY: number) => {
      const meta = getElementMeta(type);
      void handleAddElementAt(
        type,
        Math.round(worldX - meta.width / 2),
        Math.round(worldY - meta.height / 2)
      );
    },
    [handleAddElementAt]
  );

  const handleUpdateElement = useCallback(
    async (id: string, patch: ElementPatch) => {
      if (!diagramId) return;
      const previous = elements.find((element) => element.id === id);
      if (!previous) return;
      const snapshot = captureSnapshot();
      updateElement(id, patch);
      setStale(true);
      const res = await call(
        'process.update_element',
        { diagramId, elementId: id, patch },
        { silent: true }
      );
      if (!res.ok) {
        updateElement(id, {
          name: previous.name,
          x: previous.x,
          y: previous.y,
          width: previous.width,
          height: previous.height,
          properties: previous.properties,
        });
        pushToast('error', res.error || 'Не удалось сохранить изменения');
      } else {
        pushHistory('Изменение элемента', snapshot);
      }
    },
    [diagramId, elements, captureSnapshot, updateElement, call, pushHistory, pushToast]
  );

  const handleMoveElements = useCallback(
    async (moves: Array<{ id: string; x: number; y: number }>) => {
      if (!diagramId) return;
      const changed = moves
        .map((move) => {
          const previous = elements.find((element) => element.id === move.id);
          return previous && (previous.x !== move.x || previous.y !== move.y)
            ? { ...move, previousX: previous.x, previousY: previous.y }
            : null;
        })
        .filter((move): move is NonNullable<typeof move> => move !== null);
      if (changed.length === 0) return;
      const snapshot = captureSnapshot();

      for (const move of changed) updateElement(move.id, { x: move.x, y: move.y });
      setStale(true);

      const results = await Promise.all(
        changed.map((move) =>
          call(
            'process.update_element',
            { diagramId, elementId: move.id, patch: { x: move.x, y: move.y } },
            { silent: true }
          )
        )
      );

      let firstError: string | null = null;
      let succeeded = 0;
      results.forEach((res, index) => {
        if (res.ok) {
          succeeded += 1;
          return;
        }
        const move = changed[index];
        updateElement(move.id, { x: move.previousX, y: move.previousY });
        if (!firstError) firstError = res.error || null;
      });
      if (succeeded > 0) {
        pushHistory(changed.length > 1 ? 'Перемещение группы' : 'Перемещение элемента', snapshot);
      }
      if (firstError) {
        pushToast(
          'error',
          changed.length > 1
            ? `Не удалось переместить часть элементов: ${firstError}`
            : firstError || 'Не удалось переместить элемент'
        );
      }
    },
    [diagramId, elements, captureSnapshot, updateElement, call, pushHistory, pushToast]
  );

  const handleResizeElement = useCallback(
    async (id: string, patch: { x: number; y: number; width: number; height: number }) => {
      if (!diagramId) return;
      const previous = elements.find((element) => element.id === id);
      if (!previous) return;
      const snapshot = captureSnapshot();
      updateElement(id, patch);
      setStale(true);
      const res = await call(
        'process.update_element',
        { diagramId, elementId: id, patch },
        { silent: true }
      );
      if (!res.ok) {
        updateElement(id, {
          x: previous.x,
          y: previous.y,
          width: previous.width,
          height: previous.height,
        });
        pushToast('error', res.error || 'Не удалось изменить размер элемента');
      } else {
        pushHistory('Изменение размера', snapshot);
      }
    },
    [diagramId, elements, captureSnapshot, updateElement, call, pushHistory, pushToast]
  );

  const handleDuplicateElement = useCallback(
    async (element: DiagramElement) => {
      if (!diagramId) return;
      const snapshot = captureSnapshot();
      const meta = getElementMeta(element.elementType);
      const x = Math.round(element.x + 28);
      const y = Math.round(element.y + 28);
      const baseName = element.name || meta.defaultName || 'Элемент';
      const newName = `${baseName} (копия)`.slice(0, 120);
      const res = await call('process.clone_element', {
        diagramId,
        sourceId: element.id,
        name: newName,
        x,
        y,
      });
      const newId = typeof res.data?.elementId === 'string' ? res.data.elementId : '';
      if (!res.ok || !newId) return;
      addElement({ ...element, id: newId, name: newName, x, y, properties: { ...element.properties } });
      setSelectedElementIds([newId]);
      setSelectedFlowId(null);
      setTool('select');
      setStale(true);
      pushHistory('Дублирование элемента', snapshot);
      pushToast('success', `Создана копия элемента «${baseName}»`);
    },
    [diagramId, captureSnapshot, call, addElement, pushHistory, pushToast]
  );

  const handleDeleteElements = useCallback(
    async (targets: DiagramElement[]) => {
      if (!diagramId || targets.length === 0) return;
      const snapshot = captureSnapshot();
      const results = await Promise.all(
        targets.map((element) =>
          call('process.delete_element', { diagramId, elementId: element.id })
        )
      );
      const deleted = targets.filter((_, index) => results[index].ok);
      if (deleted.length === 0) return;
      for (const element of deleted) deleteElement(element.id);

      const deletedIds = new Set(deleted.map((element) => element.id));
      setSelectedElementIds((current) => current.filter((id) => !deletedIds.has(id)));
      const removedFlowIds = new Set(
        flows
          .filter((flow) => deletedIds.has(flow.sourceId) || deletedIds.has(flow.targetId))
          .map((flow) => flow.id)
      );
      if (selectedFlowId && removedFlowIds.has(selectedFlowId)) {
        setSelectedFlowId(null);
      }
      setConnectSourceId((current) => (current && deletedIds.has(current) ? null : current));
      setPendingConnect((current) =>
        current && (deletedIds.has(current.sourceId) || deletedIds.has(current.targetId))
          ? null
          : current
      );
      setStale(true);
      pushHistory(
        deleted.length === 1 ? 'Удаление элемента' : `Удаление элементов (${deleted.length})`,
        snapshot
      );

      if (deleted.length === 1) {
        const element = deleted[0];
        const label = element.name || elementTypeLabel(element.elementType);
        const relatedCount = flows.filter(
          (flow) => flow.sourceId === element.id || flow.targetId === element.id
        ).length;
        pushToast(
          'info',
          relatedCount > 0
            ? `Элемент «${label}» удалён вместе со связанными потоками (${relatedCount})`
            : `Элемент «${label}» удалён`
        );
      } else {
        pushToast(
          'info',
          `Удалено элементов: ${deleted.length}, связанных потоков: ${removedFlowIds.size}`
        );
      }
    },
    [diagramId, flows, selectedFlowId, captureSnapshot, call, deleteElement, pushHistory, pushToast]
  );

  const handleDeleteElement = useCallback(
    async (element: DiagramElement) => {
      await handleDeleteElements([element]);
    },
    [handleDeleteElements]
  );

  /* ------------------------------- Потоки --------------------------------- */

  const handleConnectPick = useCallback(
    (id: string) => {
      if (!connectSourceId) {
        setConnectSourceId(id);
        return;
      }
      if (connectSourceId === id) return;
      const source = elements.find((element) => element.id === connectSourceId);
      const target = elements.find((element) => element.id === id);
      if (!source || !target) {
        setConnectSourceId(null);
        return;
      }
      setPendingConnect({ sourceId: source.id, targetId: target.id });
      setModal('connect');
    },
    [connectSourceId, elements]
  );

  const connectPair = useMemo(() => {
    if (!pendingConnect) return null;
    const source = elements.find((element) => element.id === pendingConnect.sourceId);
    const target = elements.find((element) => element.id === pendingConnect.targetId);
    return source && target ? { source, target } : null;
  }, [pendingConnect, elements]);

  const handleConnectSubmit = useCallback(
    async (flowType: 'sequenceFlow' | 'messageFlow', condition: string): Promise<boolean> => {
      if (!diagramId || !pendingConnect) return false;
      const { sourceId, targetId } = pendingConnect;
      const duplicate = flows.some(
        (flow) => flow.sourceId === sourceId && flow.targetId === targetId && flow.flowType === flowType
      );
      if (duplicate) {
        pushToast('warning', 'Такой поток уже существует — выберите другой тип или элементы');
        return false;
      }
      const snapshot = captureSnapshot();
      const payload: Record<string, unknown> = { diagramId, sourceId, targetId, flowType };
      if (condition) payload.conditionExpression = condition;
      const res = await call('process.connect', payload);
      const flowId = typeof res.data?.flowId === 'string' ? res.data.flowId : '';
      if (!res.ok || !flowId) return false;

      const flow: DiagramFlow = {
        id: flowId,
        sourceId,
        targetId,
        flowType,
        conditionExpression: condition || null,
        waypoints: [],
      };
      addFlow(flow);
      setSelectedFlowId(flowId);
      setSelectedElementIds([]);
      setConnectSourceId(null);
      setPendingConnect(null);
      setTool('select');
      setStale(true);
      pushHistory('Создание потока', snapshot);
      pushToast('success', condition ? `Поток создан с условием: ${condition}` : 'Поток создан');
      return true;
    },
    [diagramId, pendingConnect, flows, captureSnapshot, call, addFlow, pushHistory, pushToast]
  );

  /* ----------------------- Проверка и анализ CBOK ------------------------- */

  const handleValidate = useCallback(async (): Promise<ValidationResult | null> => {
    if (!diagramId) return null;
    if (diagramType !== 'bpmn') {
      pushToast(
        'info',
        'Статическая проверка BPMN доступна только для диаграмм BPMN 2.0',
        'Проверка'
      );
      return null;
    }
    const res = await call('process.validate', { diagramId, severity: 'all' });
    if (!res.ok) return null;
    const data = res.data || {};
    const result: ValidationResult = {
      valid: Boolean(data.valid),
      errors: normalizeIssues(data.errors),
      warnings: normalizeIssues(data.warnings),
      conventions: normalizeIssues(data.conventions),
      convention:
        data.convention && typeof data.convention === 'object'
          ? {
              name: String(data.convention.name ?? ''),
              strictness: String(data.convention.strictness ?? ''),
            }
          : null,
    };
    setValidation(result);
    setResultsTab('validation');
    setResultsOpen(true);
    setStale(false);
    if (result.valid) {
      pushToast(
        'success',
        result.warnings.length > 0
          ? `Ошибок нет, предупреждений: ${result.warnings.length}`
          : 'Ошибок и предупреждений не найдено',
        'Проверка BPMN'
      );
    } else {
      pushToast(
        'warning',
        `Ошибок: ${result.errors.length}, предупреждений: ${result.warnings.length}`,
        'Проверка BPMN'
      );
    }
    return result;
  }, [diagramId, diagramType, call, pushToast]);

  const handleAnalyze = useCallback(async () => {
    if (!diagramId) return;
    if (diagramType !== 'bpmn') {
      pushToast(
        'info',
        'Анализ BPM CBOK доступен только для диаграмм BPMN 2.0',
        'Анализ CBOK'
      );
      return;
    }
    const res = await call('process.analyze', { diagramId, depth: 'full' });
    if (!res.ok) return;
    const data = res.data || {};
    const result: AnalysisResult = {
      bottlenecks: Array.isArray(data.bottlenecks) ? data.bottlenecks : [],
      questions: Array.isArray(data.questions) ? data.questions : [],
      suggestions: Array.isArray(data.suggestions) ? data.suggestions : [],
      metrics: data.metrics && typeof data.metrics === 'object' ? data.metrics : {},
      reportId: typeof data.reportId === 'string' ? data.reportId : undefined,
    };
    setAnalysis(result);
    setResultsTab('analysis');
    setResultsOpen(true);
    setStale(false);
    pushToast(
      'info',
      `Узких мест: ${result.bottlenecks.length}, вопросов: ${result.questions.length}, предложений: ${result.suggestions.length}`,
      'Анализ BPM CBOK'
    );
  }, [diagramId, diagramType, call, pushToast]);

  const handleFocusElement = useCallback(
    (id: string) => {
      const element = elements.find((item) => item.id === id);
      if (!element) {
        pushToast('info', 'Элемент не найден на текущей диаграмме — возможно, он был удалён');
        return;
      }
      setViewMode('canvas');
      setSelectedElementIds([id]);
      setSelectedFlowId(null);
      setTool('select');
      setConnectSourceId(null);
      requestAnimationFrame(() => canvasRef.current?.focusElement(id));
    },
    [elements, pushToast]
  );

  /* -------------------------------- Экспорт ------------------------------- */

  const handleExportXml = useCallback(async () => {
    if (!diagramId) return;
    if (diagramType !== 'bpmn') {
      pushToast(
        'info',
        'Экспорт BPMN 2.0 XML доступен только для диаграмм BPMN 2.0',
        'Экспорт'
      );
      return;
    }
    const res = await call('process.export_xml', { diagramId });
    if (!res.ok) return;
    const xml = typeof res.data?.xml === 'string' ? res.data.xml : '';
    if (!xml) {
      pushToast('error', 'Сервер вернул пустой XML');
      return;
    }
    const blob = new Blob([xml], { type: 'application/xml;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    const safeName = (name || 'process').replace(/[\\/:*?"<>|]+/g, '_').trim() || 'process';
    link.href = url;
    link.download = `${safeName}.bpmn`;
    document.body.appendChild(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(url);
    pushToast('success', `Файл ${safeName}.bpmn сохранён в загрузки`, 'Экспорт BPMN 2.0');
  }, [diagramId, diagramType, name, call, pushToast]);

  /* --------------------------- Горячие клавиши ---------------------------- */

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (modal) return; // модальные окна обрабатывают Esc сами
      const target = event.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable)
      ) {
        return;
      }
      if (viewMode !== 'canvas') return;

      const lowerKey = event.key.toLowerCase();
      if ((event.ctrlKey || event.metaKey) && !event.altKey) {
        if (lowerKey === 'z' && !event.shiftKey) {
          event.preventDefault();
          void handleUndo();
          return;
        }
        if (lowerKey === 'y' || (lowerKey === 'z' && event.shiftKey)) {
          event.preventDefault();
          void handleRedo();
          return;
        }
      }

      if (event.key === 'Escape') {
        if (connectSourceId) {
          setConnectSourceId(null);
        } else if (tool === 'connect') {
          setTool('select');
        } else {
          setSelectedElementIds([]);
          setSelectedFlowId(null);
        }
        return;
      }

      if (event.key === 'Delete' || event.key === 'Backspace') {
        if (selectedElementIds.length > 0) {
          const targets = elements.filter((item) => selectedElementIds.includes(item.id));
          if (targets.length > 0) {
            event.preventDefault();
            void handleDeleteElements(targets);
          }
        } else if (selectedFlowId) {
          event.preventDefault();
          pushToast(
            'info',
            'Поток нельзя удалить отдельно: выберите элемент, чтобы удалить его вместе с потоками',
            'Удаление'
          );
        }
        return;
      }

      if (event.ctrlKey || event.metaKey || event.altKey) return;

      switch (event.key.toLowerCase()) {
        case 'v':
          setTool('select');
          setConnectSourceId(null);
          break;
        case 'h':
          setTool('hand');
          setConnectSourceId(null);
          break;
        case 'c':
          setTool('connect');
          setConnectSourceId(null);
          break;
        case 'f':
          canvasRef.current?.fitToContent();
          break;
        default:
          break;
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [
    modal,
    viewMode,
    tool,
    connectSourceId,
    selectedElementIds,
    selectedFlowId,
    elements,
    handleDeleteElements,
    handleUndo,
    handleRedo,
    pushToast,
  ]);

  /* -------------------------------- Render -------------------------------- */

  const isIdef0 = diagramType === 'idef0';
  const idef0Document = isIdef0
    ? idef0 ?? normalizeIdef0(null, name || 'Функция')
    : null;
  const selectedElements = elements.filter((element) => selectedElementIds.includes(element.id));
  const selectedLabel =
    selectedElements.length > 1
      ? `Выбрано: ${selectedElements.length}`
      : selectedElements.length === 1
        ? selectedElements[0].name || elementTypeLabel(selectedElements[0].elementType)
        : selectedFlowId
          ? 'Поток'
          : null;

  return (
    <div className="app">
      <header className="app-header">
        <div className="header-brand">
          <span className="brand-mark">
            <LogoIcon size={34} />
          </span>
          <div className="brand-text">
            <div className="brand-title">BPM AI Studio</div>
            <div className="brand-subtitle">BPMN 2.0 · IDEF0 · BPM CBOK · локальный ИИ-контур</div>
          </div>
        </div>

        <div className="header-doc">
          {diagramId ? (
            <button
              type="button"
              className="doc-chip doc-chip-button"
              onClick={() => setViewMode('registry')}
              title={`ID диаграммы: ${diagramId}. Нажмите, чтобы открыть реестр процессов`}
            >
              <span className="doc-chip-dot" />
              <span className="doc-chip-name">{name || 'Без названия'}</span>
              <span className="doc-chip-id">{diagramId.slice(0, 8)}</span>
            </button>
          ) : (
            <div className="doc-chip is-empty">Процесс не выбран</div>
          )}
        </div>

        <div className="header-actions">
          <button
            type="button"
            className="btn btn-primary btn-sm"
            onClick={() => setModal('create')}
            disabled={!isConnected || isBusy}
            title="Создать новый процесс: BPMN 2.0 или IDEF0"
          >
            <PlusIcon size={15} />
            Создать
          </button>
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={() => setModal('import')}
            disabled={!isConnected || isBusy}
            title="Импортировать BPMN 2.0 XML"
          >
            <UploadIcon size={15} />
            Импорт
          </button>
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={openTemplatesModal}
            disabled={!isConnected || isBusy || diagramType === 'idef0'}
            title={
              diagramType === 'idef0'
                ? 'Шаблоны BPMN доступны для BPMN-процессов'
                : 'Шаблоны процессов: SCOR, APQC PCF, Портер, SIPOC, O2C, P2P'
            }
          >
            <LayersIcon size={15} />
            Шаблоны
          </button>

          <span className="header-divider" />

          <button
            type="button"
            className="icon-btn"
            onClick={() => {
              void handleUndo();
            }}
            disabled={
              !diagramId ||
              historyState.undoCount === 0 ||
              viewMode !== 'canvas' ||
              diagramType !== 'bpmn'
            }
            title={
              historyState.undoCount > 0
                ? `Отменить: ${historyState.undoLabel} (Ctrl+Z). В истории: ${historyState.undoCount}`
                : 'Отменить действие (Ctrl+Z)'
            }
            aria-label="Отменить действие"
          >
            <UndoIcon size={16} />
          </button>
          <button
            type="button"
            className="icon-btn"
            onClick={() => {
              void handleRedo();
            }}
            disabled={
              !diagramId ||
              historyState.redoCount === 0 ||
              viewMode !== 'canvas' ||
              diagramType !== 'bpmn'
            }
            title={
              historyState.redoCount > 0
                ? `Повторить: ${historyState.redoLabel} (Ctrl+Y)`
                : 'Повторить действие (Ctrl+Y)'
            }
            aria-label="Повторить действие"
          >
            <RedoIcon size={16} />
          </button>

          <span className="header-divider" />

          <button
            type="button"
            className={`btn btn-secondary btn-sm ${validation ? 'has-result' : ''}`}
            onClick={() => {
              void handleValidate();
            }}
            disabled={!diagramId || isBusy || viewMode !== 'canvas' || diagramType !== 'bpmn'}
            title={
              diagramType === 'idef0'
                ? 'Статическая проверка доступна только для BPMN 2.0'
                : 'Статическая проверка диаграммы BPMN'
            }
          >
            <CheckCircleIcon size={15} />
            Проверка
          </button>
          <button
            type="button"
            className={`btn btn-secondary btn-sm ${analysis ? 'has-result' : ''}`}
            onClick={() => {
              void handleAnalyze();
            }}
            disabled={!diagramId || isBusy || viewMode !== 'canvas' || diagramType !== 'bpmn'}
            title={
              diagramType === 'idef0'
                ? 'Анализ CBOK доступен только для BPMN 2.0'
                : 'Анализ процесса по методологии BPM CBOK'
            }
          >
            <SparklesIcon size={15} />
            Анализ CBOK
          </button>
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={() => {
              void handleExportXml();
            }}
            disabled={!diagramId || isBusy || diagramType !== 'bpmn'}
            title={
              diagramType === 'idef0'
                ? 'Экспорт BPMN 2.0 XML доступен только для BPMN-диаграмм'
                : 'Экспорт диаграммы в BPMN 2.0 XML'
            }
          >
            <DownloadIcon size={15} />
            Экспорт XML
          </button>

        </div>
      </header>

      <nav className="app-nav" aria-label="Разделы приложения">
        <div className="app-nav-tabs">
          <button
            type="button"
            className={`app-nav-tab ${viewMode === 'canvas' ? 'is-active' : ''}`}
            onClick={() => setViewMode('canvas')}
            title="Визуальный редактор BPMN 2.0"
          >
            <LayersIcon size={15} />
            Холст
          </button>
          <button
            type="button"
            className={`app-nav-tab ${viewMode === 'registry' ? 'is-active' : ''}`}
            onClick={() => setViewMode('registry')}
            title="Реестр процессов и структура вызовов"
          >
            <SitemapIcon size={15} />
            Реестр процессов
            {processes.length > 0 && <span className="app-nav-count">{processes.length}</span>}
          </button>
          <button
            type="button"
            className={`app-nav-tab ${viewMode === 'org' ? 'is-active' : ''}`}
            onClick={() => setViewMode('org')}
            title="Оргструктура: подразделения, должности, ставки"
          >
            <BuildingIcon size={15} />
            Оргструктура
          </button>
          <button
            type="button"
            className={`app-nav-tab ${viewMode === 'fca' ? 'is-active' : ''}`}
            onClick={() => setViewMode('fca')}
            title="Функционально-стоимостной анализ (ABC, BPM CBOK глава 7)"
          >
            <CalculatorIcon size={15} />
            ФСА
          </button>
          <button
            type="button"
            className={`app-nav-tab ${viewMode === 'convention' ? 'is-active' : ''}`}
            onClick={() => setViewMode('convention')}
            title="Соглашение о моделировании: правила именования, нотации, структуры, ФСА и инварианты"
          >
            <FileTextIcon size={15} />
            Соглашение о моделировании
          </button>
          <button
            type="button"
            className={`app-nav-tab ${viewMode === 'knowledge' ? 'is-active' : ''}`}
            onClick={() => setViewMode('knowledge')}
            title="База знаний BPM CBOK"
          >
            <BookIcon size={15} />
            База знаний
          </button>
        </div>
        <div className="app-nav-spacer" />
        {processes.length > 0 && (
          <label className="app-nav-switcher" title="Быстрое переключение процесса">
            <span className="app-nav-switcher-label">Процесс</span>
            <select
              className="select app-nav-select"
              value={diagramId && processes.some((p) => p.diagramId === diagramId) ? diagramId : ''}
              onChange={(event) => {
                const nextId = event.target.value;
                if (nextId) void handleOpenProcess(nextId);
              }}
            >
              {(!diagramId || !processes.some((p) => p.diagramId === diagramId)) && (
                <option value="">
                  {diagramId ? 'Текущий процесс не в реестре' : 'Выберите процесс…'}
                </option>
              )}
              {processes.map((process) => (
                <option key={process.diagramId} value={process.diagramId}>
                  {process.name}
                  {process.type === 'idef0' ? ' · IDEF0' : ''}
                </option>
              ))}
            </select>
          </label>
        )}
      </nav>

      {viewMode === 'knowledge' ? (
        <div className="app-body knowledge-body">
          <KnowledgePanel />
        </div>
      ) : viewMode === 'registry' ? (
        <div className="app-body view-body">
          <ProcessRegistry
            currentDiagramId={diagramId}
            onOpenProcess={handleOpenProcess}
            onCreateProcess={() => setModal('create')}
            onChanged={handleDataChanged}
            onNotify={pushToast}
          />
        </div>
      ) : viewMode === 'org' ? (
        <div className="app-body view-body">
          <OrgStructure onChanged={handleDataChanged} onNotify={pushToast} />
        </div>
      ) : viewMode === 'fca' ? (
        <div className="app-body view-body">
          <FcaPanel
            currentDiagramId={diagramId}
            refreshKey={dataVersion}
            onOpenProcess={handleOpenProcess}
            onOpenOrg={() => setViewMode('org')}
            onNotify={pushToast}
          />
        </div>
      ) : viewMode === 'convention' ? (
        <div className="app-body view-body">
          <ConventionsPage onChanged={handleDataChanged} onNotify={pushToast} />
        </div>
      ) : (
        <div className="app-body editor-layout">
          <aside className="sidebar palette-sidebar">
            {isIdef0 && diagramId ? (
              <Idef0Legend />
            ) : (
              <Toolbar disabled={!diagramId} onAddElement={handlePaletteAdd} />
            )}
          </aside>

          <main className="workspace">
            {diagramId ? (
              isIdef0 && idef0Document ? (
                <Idef0Canvas
                  document={idef0Document}
                  diagramId={diagramId}
                  diagramName={name}
                />
              ) : (
                <>
                  <Canvas
                    ref={canvasRef}
                    elements={elements}
                    flows={flows}
                    diagramId={diagramId}
                    tool={tool}
                    selectedElementIds={selectedElementIds}
                    selectedFlowId={selectedFlowId}
                    connectSourceId={connectSourceId}
                    onToolChange={handleToolChange}
                    onSelectElement={handleSelectElement}
                    onSelectElements={handleSelectElements}
                    onSelectFlow={handleSelectFlow}
                    onMoveElements={handleMoveElements}
                    onResizeElement={handleResizeElement}
                    onDropElement={handleDropElement}
                    onConnectPick={handleConnectPick}
                    onCancelConnect={() => setConnectSourceId(null)}
                  />

                  {resultsOpen && (
                    <ResultsDrawer
                      tab={resultsTab}
                      onTabChange={setResultsTab}
                      onClose={() => setResultsOpen(false)}
                      validation={validation}
                      analysis={analysis}
                      hasDiagram={Boolean(diagramId)}
                      isBusy={isBusy}
                      stale={stale}
                      onRunValidation={() => {
                        void handleValidate();
                      }}
                      onRunAnalysis={() => {
                        void handleAnalyze();
                      }}
                      onFocusElement={handleFocusElement}
                    />
                  )}
                </>
              )
            ) : (
              <EmptyWorkspace
                connected={isConnected}
                checking={isChecking}
                onCreate={() => setModal('create')}
                onImport={() => setModal('import')}
                onTemplates={openTemplatesModal}
                onKnowledge={() => setViewMode('knowledge')}
                onRecheck={() => {
                  void checkConnection();
                }}
              />
            )}
          </main>

          <aside className="sidebar properties-sidebar">
            {isIdef0 && diagramId && idef0Document ? (
              <Idef0Inspector
                document={idef0Document}
                diagramId={diagramId}
                diagramName={name}
                onSave={handleSaveIdef0}
              />
            ) : (
              <PropertiesPanel
                diagramName={name}
                diagramId={diagramId}
                elements={elements}
                flows={flows}
                selectedElementIds={selectedElementIds}
                selectedFlowId={selectedFlowId}
                validation={validation}
                analysis={analysis}
                orgPositions={orgPositions}
                processes={processes}
                onUpdateElement={handleUpdateElement}
                onDeleteElement={(element) => {
                  void handleDeleteElement(element);
                }}
                onDeleteElements={(targets) => {
                  void handleDeleteElements(targets);
                }}
                onDuplicateElement={(element) => {
                  void handleDuplicateElement(element);
                }}
                onSelectElement={handleSelectElement}
                onSelectFlow={handleSelectFlow}
                onSeedStarter={() => {
                  void handleSeedStarter();
                }}
              />
            )}
          </aside>
        </div>
      )}

      <footer className="app-footer">
        <StatusBar
          isConnected={isConnected}
          isChecking={isChecking}
          diagramName={name}
          diagramId={diagramId}
          diagramType={diagramType}
          elementCount={elements.length}
          flowCount={flows.length}
          selectedLabel={isIdef0 ? null : selectedLabel}
          stale={!isIdef0 && stale && Boolean(validation || analysis)}
          onRecheck={() => {
            void checkConnection();
          }}
        />
      </footer>

      {/* ------------------------------ Модальные окна ------------------------ */}

      {modal === 'create' && (
        <CreateProcessModal onClose={() => setModal(null)} onCreate={handleCreateProcess} />
      )}
      {modal === 'import' && (
        <ImportProcessModal onClose={() => setModal(null)} onImport={handleImportXml} />
      )}
      {modal === 'templates' && (
        <TemplatesModal
          templates={templates}
          loading={templatesLoading}
          error={templatesError}
          hasProcess={Boolean(processId)}
          busy={isBusy}
          onRefresh={() => {
            void loadTemplates();
          }}
          onApply={handleApplyTemplate}
          onClose={() => setModal(null)}
        />
      )}
      {modal === 'connect' && connectPair && (
        <ConnectModal
          source={connectPair.source}
          target={connectPair.target}
          onClose={() => {
            setModal(null);
            setPendingConnect(null);
          }}
          onSubmit={handleConnectSubmit}
        />
      )}

      {/* ------------------------------- Уведомления -------------------------- */}

      <div className="toast-stack" aria-live="polite">
        {toasts.map((toast) => {
          const Icon =
            toast.kind === 'success'
              ? CheckCircleIcon
              : toast.kind === 'error'
                ? AlertCircleIcon
                : toast.kind === 'warning'
                  ? AlertTriangleIcon
                  : InfoIcon;
          return (
            <div key={toast.id} className={`toast toast-${toast.kind}`} role="status">
              <span className="toast-icon">
                <Icon size={17} />
              </span>
              <div className="toast-body">
                {toast.title && <div className="toast-title">{toast.title}</div>}
                <div className="toast-message">{toast.message}</div>
              </div>
              <button
                type="button"
                className="toast-close"
                onClick={() => setToasts((prev) => prev.filter((item) => item.id !== toast.id))}
                title="Закрыть уведомление"
              >
                <XIcon size={14} />
              </button>
            </div>
          );
        })}
      </div>
    </div>
  );
}

/* ---------------------------- Экран приветствия --------------------------- */

interface EmptyWorkspaceProps {
  connected: boolean;
  checking: boolean;
  onCreate: () => void;
  onImport: () => void;
  onTemplates: () => void;
  onKnowledge: () => void;
  onRecheck: () => void;
}

function EmptyWorkspace({
  connected,
  checking,
  onCreate,
  onImport,
  onTemplates,
  onKnowledge,
  onRecheck,
}: EmptyWorkspaceProps) {
  return (
    <div className="welcome">
      <div className="welcome-panel">
        <div className="welcome-kicker">
          <SparklesIcon size={14} />
          Рабочее пространство процесса
        </div>
        <h1 className="welcome-title">Проектируйте процессы, понятные людям и ИИ-агентам</h1>
        <p className="welcome-text">
          BPM AI Studio объединяет визуальный редактор BPMN 2.0 и IDEF0, методологию BPM CBOK и
          встроенный MCP-сервер. Создайте процесс нужного типа, проверьте его на ошибки, получите
          узкие места и уточняющие вопросы — всё локально, без облака.
        </p>

          <div className="welcome-actions">
          <button type="button" className="btn btn-primary" onClick={onCreate} disabled={!connected}>
            <PlusIcon size={16} />
            Создать процесс
          </button>
          <button type="button" className="btn btn-secondary" onClick={onImport} disabled={!connected}>
            <UploadIcon size={16} />
            Импортировать BPMN
          </button>
          <button
            type="button"
            className="btn btn-ghost"
            onClick={onTemplates}
            disabled={!connected}
          >
            <LayersIcon size={16} />
            Шаблоны
          </button>
        </div>

        {!connected && (
          <div className="welcome-offline">
            {checking ? (
              <>
                <InfoIcon size={15} />
                Проверяем соединение с локальным MCP-сервером…
              </>
            ) : (
              <>
                <AlertCircleIcon size={15} />
                MCP-сервер недоступен. Запустите приложение или повторите проверку.
                <button type="button" className="link-btn" onClick={onRecheck}>
                  Проверить снова
                </button>
              </>
            )}
          </div>
        )}

        <div className="welcome-features">
          <div className="welcome-feature">
            <span className="welcome-feature-icon indigo">
              <LayersIcon size={19} />
            </span>
            <div className="welcome-feature-title">Визуальный BPMN 2.0 и IDEF0</div>
            <div className="welcome-feature-text">
              BPMN: события, задачи, шлюзы, пулы и дорожки. IDEF0: контекстная диаграмма A0 со
              стрелками ICOM. Тип диаграммы выбирается при создании процесса.
            </div>
          </div>
          <div className="welcome-feature">
            <span className="welcome-feature-icon amber">
              <LightbulbIcon size={19} />
            </span>
            <div className="welcome-feature-title">Проверка и анализ CBOK</div>
            <div className="welcome-feature-text">
              Статическая валидация диаграммы, поиск узких мест, корневые причины и уточняющие
              вопросы к аналитику.
            </div>
          </div>
          <div className="welcome-feature">
            <span className="welcome-feature-icon emerald">
              <ConnectIcon size={19} />
            </span>
            <div className="welcome-feature-title">MCP для ваших агентов</div>
            <div className="welcome-feature-text">
              33 инструмента на <code>{MCP_DISPLAY_ENDPOINT}</code>: подключайте Claude, Cursor,
              OpenCode или собственного агента.
            </div>
          </div>
          <div className="welcome-feature">
            <span className="welcome-feature-icon violet">
              <SparklesIcon size={19} />
            </span>
            <div className="welcome-feature-title">Инициатива «Неутомимый аналитик»</div>
            <div className="welcome-feature-text">
              Агенты перебирают варианты процесса, сокращая потери времени при сохранении
              компетенций и передачи информации.
            </div>
          </div>
        </div>

        <div className="welcome-knowledge">
          <BookIcon size={16} />
          <span>
            Впервые здесь? Откройте{' '}
            <button type="button" className="link-btn" onClick={onKnowledge}>
              базу знаний BPM CBOK
            </button>{' '}
            — 13 статей с правилами моделирования, анализа, ФСА и инициативой «Неутомимый
            аналитик».
          </span>
        </div>
      </div>
    </div>
  );
}
