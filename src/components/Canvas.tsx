import {
  forwardRef,
  useCallback,
  useEffect,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
  type DragEvent as ReactDragEvent,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from 'react';
import {
  ELEMENT_DND_MIME,
  elementLayer,
  getElementMeta,
  isContainerType,
  isEventType,
  isGatewayType,
  parseElementDragPayload,
  wrapText,
} from '../bpmn';
import type { DiagramElement, DiagramFlow } from '../stores/diagram';
import {
  ConnectIcon,
  CursorIcon,
  FitIcon,
  HandIcon,
  ZoomInIcon,
  ZoomOutIcon,
} from './icons';

export type CanvasTool = 'select' | 'hand' | 'connect';

export interface CanvasHandle {
  getCenterWorld: () => { x: number; y: number };
  fitToContent: () => void;
  zoomIn: () => void;
  zoomOut: () => void;
  focusElement: (id: string) => void;
}

export interface ElementMove {
  id: string;
  x: number;
  y: number;
}

interface CanvasProps {
  elements: DiagramElement[];
  flows: DiagramFlow[];
  diagramId: string;
  tool: CanvasTool;
  selectedElementIds: string[];
  selectedFlowId: string | null;
  connectSourceId: string | null;
  onToolChange: (tool: CanvasTool) => void;
  onSelectElement: (id: string | null, additive?: boolean) => void;
  onSelectElements: (ids: string[]) => void;
  onSelectFlow: (id: string | null) => void;
  onMoveElements: (moves: ElementMove[]) => void;
  onResizeElement: (
    id: string,
    patch: { x: number; y: number; width: number; height: number }
  ) => void;
  onDropElement: (type: string, x: number, y: number) => void;
  onConnectPick: (id: string) => void;
  onCancelConnect: () => void;
}

interface Viewport {
  x: number;
  y: number;
  zoom: number;
}

interface DragPreview {
  id: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

interface MoveMember {
  id: string;
  origX: number;
  origY: number;
}

interface MarqueeRect {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

type Interaction =
  | {
      kind: 'pan';
      startClientX: number;
      startClientY: number;
      originX: number;
      originY: number;
      deselectOnClick: boolean;
    }
  | {
      kind: 'marquee';
      startClientX: number;
      startClientY: number;
      startWorldX: number;
      startWorldY: number;
      additive: boolean;
      initialIds: string[];
    }
  | {
      kind: 'move';
      id: string;
      startClientX: number;
      startClientY: number;
      origX: number;
      origY: number;
      members: MoveMember[];
      collapseOnClick: boolean;
    }
  | {
      kind: 'resize';
      id: string;
      handle: string;
      startClientX: number;
      startClientY: number;
      origX: number;
      origY: number;
      origW: number;
      origH: number;
    };

const MIN_ZOOM = 0.25;
const MAX_ZOOM = 2.5;
const RESIZE_HANDLES = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'] as const;

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

function isSquareShape(type: string): boolean {
  return isEventType(type) || isGatewayType(type);
}

function normalizeRect(x1: number, y1: number, x2: number, y2: number): MarqueeRect {
  return {
    x1: Math.min(x1, x2),
    y1: Math.min(y1, y2),
    x2: Math.max(x1, x2),
    y2: Math.max(y1, y2),
  };
}

function getSelectionRadius(type: string, w: number, h: number): number {
  if (isEventType(type)) return Math.min(w, h) / 2 + 7;
  if (isGatewayType(type)) return 10;
  if (isContainerType(type) || type === 'group') return 4;
  if (type === 'annotation' || type === 'textAnnotation') return 10;
  return 14;
}

const Canvas = forwardRef<CanvasHandle, CanvasProps>(function Canvas(
  {
    elements,
    flows,
    diagramId,
    tool,
    selectedElementIds,
    selectedFlowId,
    connectSourceId,
    onToolChange,
    onSelectElement,
    onSelectElements,
    onSelectFlow,
    onMoveElements,
    onResizeElement,
    onDropElement,
    onConnectPick,
    onCancelConnect,
  },
  ref
) {
  const containerRef = useRef<HTMLDivElement>(null);
  const [viewport, setViewport] = useState<Viewport>({ x: 120, y: 90, zoom: 1 });
  const viewportRef = useRef(viewport);
  const [interaction, setInteraction] = useState<Interaction | null>(null);
  const interactionRef = useRef<Interaction | null>(null);
  const [dragPreviews, setDragPreviews] = useState<DragPreview[] | null>(null);
  const dragPreviewsRef = useRef<DragPreview[] | null>(null);
  const [marqueeRect, setMarqueeRect] = useState<MarqueeRect | null>(null);
  const [isPanning, setIsPanning] = useState(false);
  const [dropActive, setDropActive] = useState(false);
  const [hoverWorld, setHoverWorld] = useState<{ x: number; y: number } | null>(null);
  const fittedForDiagram = useRef<string>('');
  const previousDiagram = useRef<string>('');

  const elementsRef = useRef(elements);
  elementsRef.current = elements;
  const selectedIdsRef = useRef(selectedElementIds);
  selectedIdsRef.current = selectedElementIds;

  const applyViewport = useCallback((next: Viewport) => {
    viewportRef.current = next;
    setViewport(next);
  }, []);

  const clientToWorld = useCallback((clientX: number, clientY: number) => {
    const rect = containerRef.current?.getBoundingClientRect();
    const vp = viewportRef.current;
    if (!rect) return { x: 0, y: 0 };
    return {
      x: (clientX - rect.left - vp.x) / vp.zoom,
      y: (clientY - rect.top - vp.y) / vp.zoom,
    };
  }, []);

  /* ----------------------------- Масштаб/панорама ----------------------------- */

  const fitToContent = useCallback(() => {
    const el = containerRef.current;
    if (!el) return;
    const all = elementsRef.current;
    const width = el.clientWidth;
    const height = el.clientHeight;
    if (width === 0 || height === 0) return;

    if (all.length === 0) {
      applyViewport({ x: 140, y: 110, zoom: 1 });
      return;
    }

    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    for (const item of all) {
      minX = Math.min(minX, item.x);
      minY = Math.min(minY, item.y);
      maxX = Math.max(maxX, item.x + Math.max(item.width, 1));
      maxY = Math.max(maxY, item.y + Math.max(item.height, 1));
    }

    const bboxW = Math.max(maxX - minX, 120);
    const bboxH = Math.max(maxY - minY, 80);
    const padding = 96;
    const zoom = clamp(
      Math.min((width - padding * 2) / bboxW, (height - padding * 2) / bboxH, 1.15),
      0.3,
      1.4
    );
    const x = (width - bboxW * zoom) / 2 - minX * zoom;
    const y = (height - bboxH * zoom) / 2 - minY * zoom;
    applyViewport({ x, y, zoom });
  }, [applyViewport]);

  const focusElement = useCallback(
    (id: string) => {
      const el = containerRef.current;
      const item = elementsRef.current.find((e) => e.id === id);
      if (!el || !item) return;
      const vp = viewportRef.current;
      const zoom = clamp(Math.max(vp.zoom, 0.9), 0.5, 1.4);
      const cx = item.x + item.width / 2;
      const cy = item.y + item.height / 2;
      applyViewport({
        zoom,
        x: el.clientWidth / 2 - cx * zoom,
        y: el.clientHeight / 2 - cy * zoom,
      });
    },
    [applyViewport]
  );

  const zoomAtCenter = useCallback(
    (factor: number) => {
      const el = containerRef.current;
      if (!el) return;
      const vp = viewportRef.current;
      const px = el.clientWidth / 2;
      const py = el.clientHeight / 2;
      const nextZoom = clamp(vp.zoom * factor, MIN_ZOOM, MAX_ZOOM);
      const wx = (px - vp.x) / vp.zoom;
      const wy = (py - vp.y) / vp.zoom;
      applyViewport({
        zoom: nextZoom,
        x: px - wx * nextZoom,
        y: py - wy * nextZoom,
      });
    },
    [applyViewport]
  );

  useImperativeHandle(
    ref,
    () => ({
      getCenterWorld: () => {
        const el = containerRef.current;
        const vp = viewportRef.current;
        if (!el) return { x: 300, y: 220 };
        return {
          x: (el.clientWidth / 2 - vp.x) / vp.zoom,
          y: (el.clientHeight / 2 - vp.y) / vp.zoom,
        };
      },
      fitToContent,
      zoomIn: () => zoomAtCenter(1.2),
      zoomOut: () => zoomAtCenter(1 / 1.2),
      focusElement,
    }),
    [fitToContent, focusElement, zoomAtCenter]
  );

  // При смене диаграммы — сброс/автоподгонка вида
  useEffect(() => {
    if (previousDiagram.current === diagramId) return;
    previousDiagram.current = diagramId;
    fittedForDiagram.current = '';
    if (!diagramId) {
      applyViewport({ x: 120, y: 90, zoom: 1 });
    } else {
      applyViewport({ x: 140, y: 110, zoom: 1 });
    }
  }, [diagramId, applyViewport]);

  useEffect(() => {
    if (!diagramId || elements.length === 0) return;
    if (fittedForDiagram.current === diagramId) return;
    fittedForDiagram.current = diagramId;
    const raf = requestAnimationFrame(() => fitToContent());
    return () => cancelAnimationFrame(raf);
  }, [diagramId, elements.length, fitToContent]);

  // Масштабирование колесом мыши (непассивный слушатель)
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const onWheel = (event: WheelEvent) => {
      event.preventDefault();
      const rect = el.getBoundingClientRect();
      const vp = viewportRef.current;
      const factor = Math.exp(-event.deltaY * 0.0015);
      const nextZoom = clamp(vp.zoom * factor, MIN_ZOOM, MAX_ZOOM);
      if (nextZoom === vp.zoom) return;
      const px = event.clientX - rect.left;
      const py = event.clientY - rect.top;
      const wx = (px - vp.x) / vp.zoom;
      const wy = (py - vp.y) / vp.zoom;
      applyViewport({
        zoom: nextZoom,
        x: px - wx * nextZoom,
        y: py - wy * nextZoom,
      });
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => el.removeEventListener('wheel', onWheel);
  }, [applyViewport]);

  /* ------------------------------ Перетаскивание ------------------------------ */

  useEffect(() => {
    interactionRef.current = interaction;
    if (!interaction) return;

    let moved = false;

    const handleMove = (event: PointerEvent) => {
      const current = interactionRef.current;
      if (!current) return;
      const vp = viewportRef.current;
      const dxClient = event.clientX - current.startClientX;
      const dyClient = event.clientY - current.startClientY;

      if (current.kind === 'pan') {
        if (!moved && Math.abs(dxClient) + Math.abs(dyClient) < 3) return;
        moved = true;
        applyViewport({ ...vp, x: current.originX + dxClient, y: current.originY + dyClient });
        return;
      }

      const dx = dxClient / vp.zoom;
      const dy = dyClient / vp.zoom;

      if (current.kind === 'marquee') {
        if (!moved && Math.hypot(dxClient, dyClient) < 3) return;
        moved = true;
        const rect = containerRef.current?.getBoundingClientRect();
        if (!rect) return;
        const endX = (event.clientX - rect.left - vp.x) / vp.zoom;
        const endY = (event.clientY - rect.top - vp.y) / vp.zoom;
        setMarqueeRect(normalizeRect(current.startWorldX, current.startWorldY, endX, endY));
        return;
      }

      if (current.kind === 'move') {
        if (!moved && Math.hypot(dxClient, dyClient) < 3) return;
        moved = true;
        const previews: DragPreview[] = current.members.map((member) => ({
          id: member.id,
          x: Math.round(member.origX + dx),
          y: Math.round(member.origY + dy),
          width: 0,
          height: 0,
        }));
        dragPreviewsRef.current = previews;
        setDragPreviews(previews);
        return;
      }

      if (current.kind === 'resize') {
        moved = true;
        const item = elementsRef.current.find((e) => e.id === current.id);
        if (!item) return;
        const square = isSquareShape(item.elementType);
        const meta = getElementMeta(item.elementType);
        const minW = square ? 32 : Math.min(meta.width, 100);
        const minH = square ? 32 : Math.min(meta.height, 52);
        let x = current.origX;
        let y = current.origY;
        let width = current.origW;
        let height = current.origH;
        const h = current.handle;

        if (h.includes('e')) width = Math.max(minW, current.origW + dx);
        if (h.includes('s')) height = Math.max(minH, current.origH + dy);
        if (h.includes('w')) {
          width = Math.max(minW, current.origW - dx);
          x = current.origX + (current.origW - width);
        }
        if (h.includes('n')) {
          height = Math.max(minH, current.origH - dy);
          y = current.origY + (current.origH - height);
        }

        // События и шлюзы сохраняют квадратные пропорции (круг/ромб),
        // остальные элементы (задачи, контейнеры, артефакты) масштабируются свободно.
        if (square) {
          const size = Math.max(width, height, 32);
          if (h.includes('w')) x = current.origX + current.origW - size;
          else if (!h.includes('e')) x = current.origX + (current.origW - size) / 2;
          if (h.includes('n')) y = current.origY + current.origH - size;
          else if (!h.includes('s')) y = current.origY + (current.origH - size) / 2;
          width = size;
          height = size;
        }

        const preview: DragPreview = {
          id: current.id,
          x: Math.round(x),
          y: Math.round(y),
          width: Math.round(width),
          height: Math.round(height),
        };
        dragPreviewsRef.current = [preview];
        setDragPreviews([preview]);
      }
    };

    const handleUp = (event: PointerEvent) => {
      const current = interactionRef.current;
      interactionRef.current = null;
      setInteraction(null);

      if (!current) return;
      const vp = viewportRef.current;
      const dxClient = event.clientX - current.startClientX;
      const dyClient = event.clientY - current.startClientY;
      const dx = dxClient / vp.zoom;
      const dy = dyClient / vp.zoom;

      if (current.kind === 'pan') {
        setIsPanning(false);
        if (!moved && current.deselectOnClick) {
          if (tool === 'select') {
            onSelectElement(null);
            onSelectFlow(null);
          } else if (tool === 'connect') {
            onCancelConnect();
          }
        }
        return;
      }

      if (current.kind === 'marquee') {
        setMarqueeRect(null);
        if (!moved) {
          if (!current.additive) {
            onSelectElement(null);
            onSelectFlow(null);
          }
          return;
        }
        const rect = containerRef.current?.getBoundingClientRect();
        if (!rect) return;
        const endX = (event.clientX - rect.left - vp.x) / vp.zoom;
        const endY = (event.clientY - rect.top - vp.y) / vp.zoom;
        const box = normalizeRect(current.startWorldX, current.startWorldY, endX, endY);
        const hits = elementsRef.current
          .filter(
            (item) =>
              !(
                item.x > box.x2 ||
                item.x + item.width < box.x1 ||
                item.y > box.y2 ||
                item.y + item.height < box.y1
              )
          )
          .map((item) => item.id);
        const nextIds = current.additive
          ? Array.from(new Set([...current.initialIds, ...hits]))
          : hits;
        onSelectElements(nextIds);
        if (nextIds.length > 0) onSelectFlow(null);
        return;
      }

      if (current.kind === 'move') {
        dragPreviewsRef.current = null;
        setDragPreviews(null);
        if (!moved) {
          if (current.collapseOnClick) onSelectElement(current.id);
          return;
        }
        const moves = current.members.map((member) => ({
          id: member.id,
          x: Math.round(member.origX + dx),
          y: Math.round(member.origY + dy),
        }));
        onMoveElements(moves);
        return;
      }

      if (current.kind === 'resize') {
        const previews = dragPreviewsRef.current;
        dragPreviewsRef.current = null;
        setDragPreviews(null);
        const preview = previews?.[0];
        if (!moved || !preview) return;
        onResizeElement(current.id, {
          x: preview.x,
          y: preview.y,
          width: Math.max(preview.width, 1),
          height: Math.max(preview.height, 1),
        });
      }
    };

    window.addEventListener('pointermove', handleMove);
    window.addEventListener('pointerup', handleUp);
    window.addEventListener('pointercancel', handleUp);
    return () => {
      window.removeEventListener('pointermove', handleMove);
      window.removeEventListener('pointerup', handleUp);
      window.removeEventListener('pointercancel', handleUp);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [interaction]);

  /* --------------------------------- События --------------------------------- */

  const startPan = (event: ReactPointerEvent) => {
    if (event.button !== 0 && event.button !== 1) return;
    event.preventDefault();
    const vp = viewportRef.current;
    setIsPanning(event.button === 0);
    setInteraction({
      kind: 'pan',
      startClientX: event.clientX,
      startClientY: event.clientY,
      originX: vp.x,
      originY: vp.y,
      deselectOnClick: event.button === 0,
    });
  };

  const handleBackgroundPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    const target = event.target as Element;
    if (target.closest('[data-element-id], [data-flow-id], .canvas-toolbar, button')) {
      return;
    }
    if (event.button === 1 || tool === 'hand' || tool === 'connect') {
      startPan(event);
      return;
    }
    if (event.button === 0 && tool === 'select') {
      // Рамка выделения на пустом месте холста (Shift/Ctrl — добавить к выделению).
      event.preventDefault();
      const world = clientToWorld(event.clientX, event.clientY);
      setMarqueeRect(null);
      setInteraction({
        kind: 'marquee',
        startClientX: event.clientX,
        startClientY: event.clientY,
        startWorldX: world.x,
        startWorldY: world.y,
        additive: event.shiftKey || event.ctrlKey || event.metaKey,
        initialIds: selectedIdsRef.current,
      });
    }
  };

  const handleElementPointerDown = (
    event: ReactPointerEvent<SVGGElement>,
    element: DiagramElement
  ) => {
    if (event.button !== 0 && event.button !== 1) return;
    event.stopPropagation();
    if (tool === 'hand') return;

    if (tool === 'connect') {
      event.preventDefault();
      onConnectPick(element.id);
      return;
    }

    if (event.button !== 0) return;
    event.preventDefault();

    // Shift/Ctrl/Cmd + клик — добавить или исключить элемент из выделения.
    if (event.shiftKey || event.ctrlKey || event.metaKey) {
      onSelectElement(element.id, true);
      onSelectFlow(null);
      return;
    }

    const currentIds = selectedIdsRef.current;
    const alreadySelected = currentIds.includes(element.id);
    const memberIds = alreadySelected && currentIds.length > 1 ? currentIds : [element.id];
    if (!alreadySelected || currentIds.length === 1) {
      onSelectElement(element.id);
    }
    onSelectFlow(null);

    const members = memberIds
      .map((id) => {
        const item = elementsRef.current.find((candidate) => candidate.id === id);
        return item ? { id: item.id, origX: item.x, origY: item.y } : null;
      })
      .filter((item): item is MoveMember => item !== null);

    setInteraction({
      kind: 'move',
      id: element.id,
      startClientX: event.clientX,
      startClientY: event.clientY,
      origX: element.x,
      origY: element.y,
      members,
      collapseOnClick: alreadySelected && currentIds.length > 1,
    });
  };

  const handleResizePointerDown = (
    event: ReactPointerEvent<SVGRectElement>,
    element: DiagramElement,
    handle: string
  ) => {
    if (event.button !== 0) return;
    event.stopPropagation();
    event.preventDefault();
    onSelectElement(element.id);
    onSelectFlow(null);
    setInteraction({
      kind: 'resize',
      id: element.id,
      handle,
      startClientX: event.clientX,
      startClientY: event.clientY,
      origX: element.x,
      origY: element.y,
      origW: element.width,
      origH: element.height,
    });
  };

  const handleFlowPointerDown = (
    event: ReactPointerEvent<SVGGElement>,
    flow: DiagramFlow
  ) => {
    if (tool !== 'select') return;
    event.stopPropagation();
    event.preventDefault();
    onSelectFlow(flow.id);
    onSelectElement(null);
  };

  /* ------------------------------ Drag & Drop ------------------------------- */

  const acceptsElementDrag = (dataTransfer: DataTransfer): boolean => {
    const types = Array.from(dataTransfer.types || []);
    return types.some((type) => {
      const normalized = type.toLowerCase();
      return normalized === ELEMENT_DND_MIME || normalized === 'text/plain' || normalized === 'text';
    });
  };

  const handleDragEnter = (event: ReactDragEvent<HTMLDivElement>) => {
    if (!acceptsElementDrag(event.dataTransfer)) return;
    event.preventDefault();
    if (!dropActive) setDropActive(true);
  };

  const handleDragOver = (event: ReactDragEvent<HTMLDivElement>) => {
    if (!acceptsElementDrag(event.dataTransfer)) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = 'copy';
    if (!dropActive) setDropActive(true);
  };

  const handleDragLeave = (event: ReactDragEvent<HTMLDivElement>) => {
    const related = event.relatedTarget as Node | null;
    if (!related || !containerRef.current?.contains(related)) {
      setDropActive(false);
    }
  };

  const handleDrop = (event: ReactDragEvent<HTMLDivElement>) => {
    if (!acceptsElementDrag(event.dataTransfer)) return;
    event.preventDefault();
    event.stopPropagation();
    setDropActive(false);
    const customType = event.dataTransfer.getData(ELEMENT_DND_MIME);
    const plainType = event.dataTransfer.getData('text/plain');
    const type = parseElementDragPayload(customType) || parseElementDragPayload(plainType);
    if (!type) return;
    const point = clientToWorld(event.clientX, event.clientY);
    onDropElement(type, Math.round(point.x), Math.round(point.y));
  };

  const handlePointerMoveHover = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (tool === 'connect' && connectSourceId) {
      setHoverWorld(clientToWorld(event.clientX, event.clientY));
    } else if (hoverWorld) {
      setHoverWorld(null);
    }
  };

  /* ------------------------------- Геометрия --------------------------------- */

  const displayElements = useMemo(() => {
    if (!dragPreviews || dragPreviews.length === 0) return elements;
    const previewById = new Map(dragPreviews.map((preview) => [preview.id, preview]));
    return elements.map((el) => {
      const preview = previewById.get(el.id);
      if (!preview) return el;
      return {
        ...el,
        x: preview.x,
        y: preview.y,
        width: preview.width || el.width,
        height: preview.height || el.height,
      };
    });
  }, [elements, dragPreviews]);

  const elementById = useMemo(() => {
    const map = new Map<string, DiagramElement>();
    for (const el of displayElements) map.set(el.id, el);
    return map;
  }, [displayElements]);

  const sortedElements = useMemo(() => {
    return displayElements
      .map((el, index) => ({ el, index }))
      .sort((a, b) => {
        const layerDiff = elementLayer(a.el.elementType) - elementLayer(b.el.elementType);
        return layerDiff !== 0 ? layerDiff : a.index - b.index;
      })
      .map((entry) => entry.el);
  }, [displayElements]);

  const containerElements = sortedElements.filter((el) => elementLayer(el.elementType) <= 2);
  const nodeElements = sortedElements.filter((el) => elementLayer(el.elementType) > 2);

  const selectedElements = selectedElementIds
    .map((id) => elementById.get(id))
    .filter((element): element is DiagramElement => Boolean(element));
  const singleSelected = selectedElements.length === 1 ? selectedElements[0] : null;
  const connectSource = connectSourceId ? elementById.get(connectSourceId) || null : null;

  const handleFitClick = () => fitToContent();

  const worldClass = `canvas-world tool-${tool}`;

  return (
    <div
      ref={containerRef}
      className={`canvas-container tool-${tool} ${isPanning ? 'is-panning' : ''} ${
        dropActive ? 'is-drop-target' : ''
      }`}
      style={{
        backgroundImage: 'radial-gradient(circle, #cfd6e4 1.15px, transparent 1.15px)',
        backgroundSize: `${24 * viewport.zoom}px ${24 * viewport.zoom}px`,
        backgroundPosition: `${viewport.x}px ${viewport.y}px`,
      }}
      onPointerDown={handleBackgroundPointerDown}
      onPointerMove={handlePointerMoveHover}
      onDragEnter={handleDragEnter}
      onDragOver={handleDragOver}
      onDragLeave={handleDragLeave}
      onDrop={handleDrop}
    >
      <svg className="canvas-svg" width="100%" height="100%" role="application" aria-label="Холст BPMN-диаграммы">
        <defs>
          <marker
            id="arrow-default"
            viewBox="0 0 10 10"
            refX="8.5"
            refY="5"
            markerWidth="7"
            markerHeight="7"
            orient="auto-start-reverse"
          >
            <path d="M 0 0.6 L 10 5 L 0 9.4 z" fill="#64748b" />
          </marker>
          <marker
            id="arrow-selected"
            viewBox="0 0 10 10"
            refX="8.5"
            refY="5"
            markerWidth="7"
            markerHeight="7"
            orient="auto-start-reverse"
          >
            <path d="M 0 0.6 L 10 5 L 0 9.4 z" fill="#4f46e5" />
          </marker>
          <marker
            id="arrow-preview"
            viewBox="0 0 10 10"
            refX="8.5"
            refY="5"
            markerWidth="7"
            markerHeight="7"
            orient="auto-start-reverse"
          >
            <path d="M 0 0.6 L 10 5 L 0 9.4 z" fill="#4f46e5" />
          </marker>
        </defs>

        <g className={worldClass} transform={`translate(${viewport.x}, ${viewport.y}) scale(${viewport.zoom})`}>
          {/* Контейнеры: пулы, дорожки, группы */}
          <g className="layer-containers">
            {containerElements.map((el) => (
              <ElementNode
                key={el.id}
                element={el}
                tool={tool}
                onPointerDown={handleElementPointerDown}
              />
            ))}
          </g>

          {/* Потоки */}
          <g className="layer-flows">
            {flows.map((flow) => {
              const source = elementById.get(flow.sourceId);
              const target = elementById.get(flow.targetId);
              if (!source || !target) return null;
              const geometry = getFlowGeometry(source, target, flow);
              const selected = flow.id === selectedFlowId;
              const isMessage = flow.flowType === 'messageFlow';
              const stroke = selected ? '#4f46e5' : '#64748b';
              return (
                <g
                  key={flow.id}
                  data-flow-id={flow.id}
                  className={`flow-group ${selected ? 'is-selected' : ''}`}
                  onPointerDown={(event) => handleFlowPointerDown(event, flow)}
                >
                  {selected && (
                    <path
                      d={geometry.d}
                      fill="none"
                      stroke="#4f46e5"
                      strokeOpacity="0.16"
                      strokeWidth="10"
                      strokeLinecap="round"
                    />
                  )}
                  <path
                    d={geometry.d}
                    fill="none"
                    stroke={stroke}
                    strokeWidth={selected ? 2.4 : 1.8}
                    strokeLinecap="round"
                    strokeDasharray={isMessage ? '7 5' : undefined}
                    markerEnd={`url(#${selected ? 'arrow-selected' : 'arrow-default'})`}
                  />
                  {/* Широкая невидимая зона для клика */}
                  <path d={geometry.d} fill="none" stroke="transparent" strokeWidth="14" className="flow-hit" />
                  {flow.conditionExpression ? (
                    <FlowLabel
                      x={geometry.label.x}
                      y={geometry.label.y}
                      text={flow.conditionExpression}
                      selected={selected}
                    />
                  ) : null}
                </g>
              );
            })}
          </g>

          {/* Узлы: события, задачи, шлюзы, артефакты */}
          <g className="layer-nodes">
            {nodeElements.map((el) => (
              <ElementNode
                key={el.id}
                element={el}
                tool={tool}
                onPointerDown={handleElementPointerDown}
              />
            ))}
          </g>

          {/* Слой выделения, рамки множественного выбора и ручек изменения размера */}
          <g className="layer-overlay">
            {selectedElements.map((element) =>
              singleSelected && element.id === singleSelected.id ? (
                <SelectionOverlay
                  key={element.id}
                  element={element}
                  zoom={viewport.zoom}
                  showHandles={tool === 'select'}
                  onResizePointerDown={handleResizePointerDown}
                />
              ) : (
                <SelectionOutline key={element.id} element={element} zoom={viewport.zoom} />
              )
            )}
            {connectSource &&
              connectSource.id !== singleSelected?.id &&
              !selectedElementIds.includes(connectSource.id) && (
                <SelectionOutline element={connectSource} zoom={viewport.zoom} variant="connect" />
              )}
            {tool === 'connect' && connectSource && hoverWorld && (
              <ConnectPreview
                source={connectSource}
                target={hoverWorld}
                validTarget={!isSamePoint(connectSource, hoverWorld)}
              />
            )}
            {marqueeRect && (
              <rect
                className="marquee-rect"
                x={marqueeRect.x1}
                y={marqueeRect.y1}
                width={Math.max(1, marqueeRect.x2 - marqueeRect.x1)}
                height={Math.max(1, marqueeRect.y2 - marqueeRect.y1)}
                fill="rgba(79, 70, 229, 0.08)"
                stroke="#4f46e5"
                strokeWidth={1.5 / viewport.zoom}
                strokeDasharray={`${5 / viewport.zoom} ${4 / viewport.zoom}`}
                pointerEvents="none"
              />
            )}
          </g>
        </g>
      </svg>

      {/* Плавающая панель инструментов холста */}
      <div className="canvas-toolbar" onPointerDown={(event) => event.stopPropagation()}>
        <div className="tool-group" role="group" aria-label="Инструменты холста">
          <ToolButton
            active={tool === 'select'}
            title="Выделение и перемещение (V): Shift+клик или рамка на пустом месте — несколько элементов"
            onClick={() => onToolChange('select')}
          >
            <CursorIcon size={17} />
          </ToolButton>
          <ToolButton
            active={tool === 'hand'}
            title="Панорама холста (H)"
            onClick={() => onToolChange('hand')}
          >
            <HandIcon size={17} />
          </ToolButton>
          <ToolButton
            active={tool === 'connect'}
            title="Соединить элементы потоком (C)"
            onClick={() => onToolChange(tool === 'connect' ? 'select' : 'connect')}
          >
            <ConnectIcon size={17} />
          </ToolButton>
        </div>
        <div className="tool-divider" />
        <div className="tool-group">
          <ToolButton title="Уменьшить масштаб" onClick={() => zoomAtCenter(1 / 1.2)}>
            <ZoomOutIcon size={17} />
          </ToolButton>
          <button
            type="button"
            className="zoom-readout"
            title="Сбросить масштаб до 100%"
            onClick={() => zoomAtCenter(1 / viewport.zoom)}
          >
            {Math.round(viewport.zoom * 100)}%
          </button>
          <ToolButton title="Увеличить масштаб" onClick={() => zoomAtCenter(1.2)}>
            <ZoomInIcon size={17} />
          </ToolButton>
          <ToolButton title="Показать всю диаграмму" onClick={handleFitClick}>
            <FitIcon size={17} />
          </ToolButton>
        </div>
      </div>

      {/* Подсказка режима соединения */}
      {tool === 'connect' && (
        <div className="connect-hint" onPointerDown={(event) => event.stopPropagation()}>
          <span className="connect-hint-dot" />
          {connectSourceId
            ? 'Выберите целевой элемент, куда ведёт поток'
            : 'Режим соединения: выберите исходный элемент'}
          <button
            type="button"
            className="connect-hint-cancel"
            onClick={onCancelConnect}
            title="Отменить (Esc)"
          >
            Esc
          </button>
        </div>
      )}
    </div>
  );
});

export default Canvas;

/* ========================================================================== */
/*                            Вспомогательные части                            */
/* ========================================================================== */

function ToolButton({
  active = false,
  title,
  onClick,
  children,
}: {
  active?: boolean;
  title: string;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      className={`canvas-tool-btn ${active ? 'is-active' : ''}`}
      title={title}
      onClick={onClick}
    >
      {children}
    </button>
  );
}

interface ElementNodeProps {
  element: DiagramElement;
  tool: CanvasTool;
  onPointerDown: (event: ReactPointerEvent<SVGGElement>, element: DiagramElement) => void;
}

function ElementNode({ element, tool, onPointerDown }: ElementNodeProps) {
  const { elementType, x, y, width, height, name } = element;
  const interactive = tool !== 'hand';
  const style = { cursor: tool === 'connect' ? 'crosshair' : tool === 'hand' ? 'grab' : 'pointer' };

  return (
    <g
      data-element-id={element.id}
      data-element-type={elementType}
      transform={`translate(${x}, ${y})`}
      style={style}
      pointerEvents={tool === 'hand' ? 'none' : undefined}
      onPointerDown={(event) => onPointerDown(event, element)}
    >
      {elementType === 'pool' || elementType === 'lane' ? (
        <ContainerShape type={elementType} width={width} height={height} name={name} interactive={interactive} />
      ) : elementType === 'group' ? (
        <GroupShape width={width} height={height} name={name} interactive={interactive} />
      ) : elementType === 'annotation' || elementType === 'textAnnotation' ? (
        <AnnotationShape width={width} height={height} name={name} />
      ) : isEventType(elementType) ? (
        <EventShape type={elementType} width={width} height={height} name={name} />
      ) : isGatewayType(elementType) ? (
        <GatewayShape type={elementType} width={width} height={height} name={name} />
      ) : (
        <TaskShape type={elementType} width={width} height={height} name={name} />
      )}
    </g>
  );
}

/* ------------------------------- Фигуры BPMN ------------------------------- */

function EventShape({
  type,
  width,
  height,
  name,
}: {
  type: string;
  width: number;
  height: number;
  name: string;
}) {
  const cx = width / 2;
  const cy = height / 2;
  const r = Math.max(10, Math.min(width, height) / 2 - 2);
  const isStart = type === 'startEvent';
  const isEnd = type === 'endEvent';
  const stroke = isStart ? '#059669' : isEnd ? '#dc2626' : '#d97706';
  const fill = isStart ? '#ecfdf5' : isEnd ? '#fef2f2' : '#fffbeb';
  const lines = wrapText(name, Math.max(12, Math.floor(Math.max(width, 78) / 7)), 2);

  return (
    <>
      <circle
        cx={cx}
        cy={cy}
        r={r}
        fill={fill}
        stroke={stroke}
        strokeWidth={isEnd ? 3.6 : 2}
      />
      {!isStart && !isEnd && <circle cx={cx} cy={cy} r={Math.max(4, r - 5)} fill="none" stroke={stroke} strokeWidth="1.5" />}
      {type === 'boundaryEvent' && (
        <path
          d={`M ${cx - 4.5} ${cy - 4.5} l 9 9 m 0 -9 l -9 9`}
          stroke={stroke}
          strokeWidth="1.5"
          strokeLinecap="round"
        />
      )}
      {lines.length > 0 && (
        <text
          x={cx}
          y={height + 16}
          textAnchor="middle"
          fontSize="12"
          fontWeight="500"
          fill="#334155"
          pointerEvents="none"
        >
          {lines.map((line, idx) => (
            <tspan key={idx} x={cx} dy={idx === 0 ? 0 : 14}>
              {line}
            </tspan>
          ))}
        </text>
      )}
    </>
  );
}

function GatewayShape({
  type,
  width,
  height,
  name,
}: {
  type: string;
  width: number;
  height: number;
  name: string;
}) {
  const cx = width / 2;
  const cy = height / 2;
  const rx = width / 2 - 2;
  const ry = height / 2 - 2;
  const stroke = '#d97706';
  const fill = '#fffbeb';
  const lines = wrapText(name, 22, 2);

  return (
    <>
      <polygon
        points={`${cx},${cy - ry} ${cx + rx},${cy} ${cx},${cy + ry} ${cx - rx},${cy}`}
        fill={fill}
        stroke={stroke}
        strokeWidth="1.8"
        strokeLinejoin="round"
      />
      {type === 'parallelGateway' ? (
        <path
          d={`M ${cx - 7} ${cy} h 14 M ${cx} ${cy - 7} v 14`}
          stroke="#b45309"
          strokeWidth="2.2"
          strokeLinecap="round"
        />
      ) : type === 'inclusiveGateway' ? (
        <circle cx={cx} cy={cy} r="6" fill="none" stroke="#b45309" strokeWidth="2" />
      ) : (
        <path
          d={`M ${cx - 5.5} ${cy - 5.5} l 11 11 m 0 -11 l -11 11`}
          stroke="#b45309"
          strokeWidth="2.2"
          strokeLinecap="round"
        />
      )}
      {lines.length > 0 && (
        <text
          x={cx}
          y={height + 15}
          textAnchor="middle"
          fontSize="11.5"
          fontWeight="500"
          fill="#475569"
          pointerEvents="none"
        >
          {lines.map((line, idx) => (
            <tspan key={idx} x={cx} dy={idx === 0 ? 0 : 13}>
              {line}
            </tspan>
          ))}
        </text>
      )}
    </>
  );
}

function TaskShape({
  type,
  width,
  height,
  name,
}: {
  type: string;
  width: number;
  height: number;
  name: string;
}) {
  const isSub = type === 'subprocess';
  const isCall = type === 'callActivity';
  const border = isCall ? '#1d4ed8' : '#94a3b8';
  const borderWidth = isCall ? 2.6 : 1.5;
  const badge = taskBadgeColor(type);
  const maxChars = Math.max(8, Math.floor((width - 44) / 7.1));
  const lines = wrapText(name, maxChars, 3);
  const lineHeight = 16;
  const total = lines.length * lineHeight;
  const centerY = height / 2 + (isSub ? -5 : 0);
  const firstDy = centerY - total / 2 + lineHeight * 0.72;

  return (
    <>
      <rect
        x={0}
        y={0}
        width={width}
        height={height}
        rx={12}
        fill="#ffffff"
        stroke={border}
        strokeWidth={borderWidth}
      />
      {/* Левая акцентная полоска типа задачи */}
      <rect x={1} y={1} width={4.5} height={height - 2} rx={2} fill={badge} opacity={0.85} />
      <TaskGlyph type={type} x={14} y={10} color={badge} />
      {isSub && (
        <g transform={`translate(${width / 2 - 6}, ${height - 12})`}>
          <rect width={12} height={12} rx={2.2} fill="#ffffff" stroke={border} strokeWidth="1.2" />
          <path d="M 6 3 v 6 M 3 6 h 6" stroke={border} strokeWidth="1.4" strokeLinecap="round" />
        </g>
      )}
      {lines.length > 0 && (
        <text
          x={width / 2 + 4}
          y={firstDy}
          textAnchor="middle"
          fontSize="13"
          fontWeight="500"
          fill="#1e293b"
          pointerEvents="none"
        >
          {lines.map((line, idx) => (
            <tspan key={idx} x={width / 2 + 4} dy={idx === 0 ? 0 : lineHeight}>
              {line}
            </tspan>
          ))}
        </text>
      )}
    </>
  );
}

function taskBadgeColor(type: string): string {
  switch (type) {
    case 'userTask':
      return '#2563eb';
    case 'serviceTask':
      return '#4f46e5';
    case 'scriptTask':
      return '#0d9488';
    case 'subprocess':
      return '#0f766e';
    case 'callActivity':
      return '#1d4ed8';
    default:
      return '#3b82f6';
  }
}

function TaskGlyph({
  type,
  x,
  y,
  color,
}: {
  type: string;
  x: number;
  y: number;
  color: string;
}) {
  return (
    <g transform={`translate(${x}, ${y})`} pointerEvents="none">
      {type === 'userTask' ? (
        <>
          <circle cx="7" cy="4.5" r="2.6" fill={color} />
          <path d="M 1.8 12.5 c 0.5 -3.2 2.4 -4.6 5.2 -4.6 s 4.7 1.4 5.2 4.6" fill={color} />
        </>
      ) : type === 'serviceTask' ? (
        <>
          <circle cx="7" cy="7" r="3.6" fill="none" stroke={color} strokeWidth="1.7" />
          <path
            d="M 7 1.2 v 1.8 M 7 11 v 1.8 M 1.2 7 h 1.8 M 11 7 h 1.8 M 2.9 2.9 l 1.3 1.3 M 9.8 9.8 l 1.3 1.3 M 11.1 2.9 l -1.3 1.3 M 4.2 9.8 l -1.3 1.3"
            stroke={color}
            strokeWidth="1.4"
            strokeLinecap="round"
          />
        </>
      ) : type === 'scriptTask' ? (
        <text
          x="7"
          y="9.6"
          textAnchor="middle"
          fontSize="8.5"
          fontWeight="700"
          fontFamily="Consolas, monospace"
          fill={color}
        >
          {'</>'}
        </text>
      ) : type === 'callActivity' ? (
        <path d="M 3.5 2 L 11 7 L 3.5 12 Z" fill={color} />
      ) : type === 'subprocess' ? (
        <>
          <rect x="1" y="1.5" width="12" height="11" rx="2.2" fill="none" stroke={color} strokeWidth="1.5" />
          <path d="M 4 5 h 6 M 4 8 h 4" stroke={color} strokeWidth="1.3" strokeLinecap="round" />
        </>
      ) : (
        <>
          <rect x="1.5" y="1.5" width="11" height="11" rx="2.4" fill="none" stroke={color} strokeWidth="1.6" />
          <path d="m 4.4 7.3 1.9 1.9 3.4 -3.9" fill="none" stroke={color} strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
        </>
      )}
    </g>
  );
}

function ContainerShape({
  type,
  width,
  height,
  name,
  interactive,
}: {
  type: string;
  width: number;
  height: number;
  name: string;
  interactive: boolean;
}) {
  const headerWidth = type === 'pool' ? 34 : 28;
  const lines = wrapText(name, Math.max(6, Math.floor((height - 20) / 7.2)), 3);
  const firstLineY = -((lines.length - 1) * 14) / 2 + 4;

  return (
    <>
      <rect
        x={0}
        y={0}
        width={width}
        height={height}
        rx={type === 'pool' ? 6 : 3}
        fill={type === 'pool' ? '#ffffff' : '#fbfcfe'}
        stroke="#94a3b8"
        strokeWidth="1.5"
        pointerEvents="none"
      />
      <rect
        x={0}
        y={0}
        width={headerWidth}
        height={height}
        rx={type === 'pool' ? 6 : 3}
        fill={type === 'pool' ? '#e8edf6' : '#eef2f8'}
        stroke="#94a3b8"
        strokeWidth="1.5"
        style={{ cursor: interactive ? 'pointer' : 'grab' }}
      />
      <text
        fontSize="12"
        fontWeight="600"
        fill="#475569"
        textAnchor="middle"
        transform={`translate(${headerWidth / 2}, ${height / 2}) rotate(-90)`}
        pointerEvents="none"
      >
        {lines.map((line, idx) => (
          <tspan key={idx} x={0} y={firstLineY + idx * 14}>
            {line}
          </tspan>
        ))}
      </text>
      {/* Кликабельная рамка контейнера (не перекрывает содержимое) */}
      <rect
        x={0}
        y={0}
        width={width}
        height={height}
        rx={type === 'pool' ? 6 : 3}
        fill="none"
        stroke="transparent"
        strokeWidth="6"
        style={{ cursor: interactive ? 'pointer' : 'grab' }}
      />
    </>
  );
}

function GroupShape({
  width,
  height,
  name,
  interactive,
}: {
  width: number;
  height: number;
  name: string;
  interactive: boolean;
}) {
  return (
    <>
      <rect
        x={0}
        y={0}
        width={width}
        height={height}
        rx={14}
        fill="#f8fafc"
        fillOpacity="0.55"
        stroke="#94a3b8"
        strokeWidth="1.6"
        strokeDasharray="7 5"
        pointerEvents="none"
      />
      <rect
        x={0}
        y={0}
        width={width}
        height={height}
        rx={14}
        fill="none"
        stroke="transparent"
        strokeWidth="6"
        style={{ cursor: interactive ? 'pointer' : 'grab' }}
      />
      {name && (
        <text x={14} y={22} fontSize="12.5" fontWeight="600" fill="#64748b" pointerEvents="none">
          {wrapText(name, Math.max(10, Math.floor((width - 28) / 7)), 1)[0] || ''}
        </text>
      )}
    </>
  );
}

function AnnotationShape({
  width,
  height,
  name,
}: {
  width: number;
  height: number;
  name: string;
}) {
  const lines = wrapText(name, Math.max(10, Math.floor((width - 34) / 6.8)), 4);
  return (
    <>
      <path
        d={`M 18 7 H 8 V ${height - 7} H 18`}
        fill="none"
        stroke="#ca8a04"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <rect x={0} y={0} width={width} height={height} fill="transparent" />
      {lines.map((line, idx) => (
        <text
          key={idx}
          x={26}
          y={20 + idx * 16}
          fontSize="12"
          fill="#713f12"
          pointerEvents="none"
        >
          {line}
        </text>
      ))}
    </>
  );
}

/* --------------------------- Выделение и ручки ----------------------------- */

function SelectionOutline({
  element,
  zoom,
  variant = 'selected',
}: {
  element: DiagramElement;
  zoom: number;
  variant?: 'selected' | 'connect';
}) {
  const pad = 6;
  const rx = getSelectionRadius(element.elementType, element.width, element.height);
  const stroke = variant === 'connect' ? '#0ea5e9' : '#4f46e5';
  return (
    <rect
      x={element.x - pad}
      y={element.y - pad}
      width={element.width + pad * 2}
      height={element.height + pad * 2}
      rx={rx}
      fill="none"
      stroke={stroke}
      strokeWidth={2 / zoom}
      strokeDasharray={variant === 'connect' ? `${6 / zoom} ${4 / zoom}` : undefined}
      pointerEvents="none"
    />
  );
}

function SelectionOverlay({
  element,
  zoom,
  showHandles,
  onResizePointerDown,
}: {
  element: DiagramElement;
  zoom: number;
  showHandles: boolean;
  onResizePointerDown: (
    event: ReactPointerEvent<SVGRectElement>,
    element: DiagramElement,
    handle: string
  ) => void;
}) {
  const pad = 6;
  const handleSize = 9 / zoom;
  const half = handleSize / 2;
  const left = element.x - pad;
  const top = element.y - pad;
  const right = element.x + element.width + pad;
  const bottom = element.y + element.height + pad;
  const midX = (left + right) / 2;
  const midY = (top + bottom) / 2;

  const positions: Record<string, { x: number; y: number; cursor: string }> = {
    nw: { x: left, y: top, cursor: 'nwse-resize' },
    n: { x: midX, y: top, cursor: 'ns-resize' },
    ne: { x: right, y: top, cursor: 'nesw-resize' },
    e: { x: right, y: midY, cursor: 'ew-resize' },
    se: { x: right, y: bottom, cursor: 'nwse-resize' },
    s: { x: midX, y: bottom, cursor: 'ns-resize' },
    sw: { x: left, y: bottom, cursor: 'nesw-resize' },
    w: { x: left, y: midY, cursor: 'ew-resize' },
  };

  return (
    <>
      <SelectionOutline element={element} zoom={zoom} />
      {showHandles &&
        RESIZE_HANDLES.map((handle) => {
          const pos = positions[handle];
          return (
            <rect
              key={handle}
              data-handle={handle}
              x={pos.x - half}
              y={pos.y - half}
              width={handleSize}
              height={handleSize}
              rx={2 / zoom}
              fill="#ffffff"
              stroke="#4f46e5"
              strokeWidth={1.6 / zoom}
              style={{ cursor: pos.cursor, pointerEvents: 'all' }}
              onPointerDown={(event) => onResizePointerDown(event, element, handle)}
            />
          );
        })}
    </>
  );
}

function ConnectPreview({
  source,
  target,
  validTarget,
}: {
  source: DiagramElement;
  target: { x: number; y: number };
  validTarget: boolean;
}) {
  const sx = source.x + source.width / 2;
  const sy = source.y + source.height / 2;
  const dx = target.x - sx;
  const dy = target.y - sy;
  const bend = Math.max(30, Math.min(120, Math.hypot(dx, dy) * 0.35));
  const d =
    Math.abs(dx) >= Math.abs(dy)
      ? `M ${source.x + (dx >= 0 ? source.width : 0)} ${sy} C ${
          source.x + (dx >= 0 ? source.width : 0) + (dx >= 0 ? bend : -bend)
        } ${sy}, ${target.x - (dx >= 0 ? bend : -bend)} ${target.y}, ${target.x} ${target.y}`
      : `M ${sx} ${source.y + (dy >= 0 ? source.height : 0)} C ${sx} ${
          source.y + (dy >= 0 ? source.height : 0) + (dy >= 0 ? bend : -bend)
        }, ${target.x} ${target.y - (dy >= 0 ? bend : -bend)}, ${target.x} ${target.y}`;

  return (
    <path
      d={d}
      fill="none"
      stroke={validTarget ? '#4f46e5' : '#94a3b8'}
      strokeWidth="2"
      strokeDasharray="6 5"
      strokeLinecap="round"
      markerEnd="url(#arrow-preview)"
      pointerEvents="none"
    />
  );
}

/* --------------------------------- Потоки ---------------------------------- */

interface FlowGeometry {
  d: string;
  label: { x: number; y: number };
}

function getFlowGeometry(
  source: DiagramElement,
  target: DiagramElement,
  flow: DiagramFlow
): FlowGeometry {
  // Сохранённые точки изгиба (из импортированного BPMN)
  if (flow.waypoints && flow.waypoints.length >= 2) {
    const pts = flow.waypoints;
    const d = pts
      .map((point, index) => `${index === 0 ? 'M' : 'L'} ${point.x} ${point.y}`)
      .join(' ');
    const midIndex = Math.max(0, Math.floor((pts.length - 1) / 2));
    const a = pts[midIndex];
    const b = pts[Math.min(pts.length - 1, midIndex + 1)];
    return { d, label: { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 } };
  }

  const sCx = source.x + source.width / 2;
  const sCy = source.y + source.height / 2;
  const tCx = target.x + target.width / 2;
  const tCy = target.y + target.height / 2;
  const dx = tCx - sCx;
  const dy = tCy - sCy;

  if (Math.abs(dx) >= Math.abs(dy)) {
    const dir = dx >= 0 ? 1 : -1;
    const sx = source.x + (dir > 0 ? source.width : 0);
    const sy = sCy;
    const tx = target.x + (dir > 0 ? 0 : target.width);
    const ty = tCy;
    const bend = Math.max(40, Math.abs(tx - sx) * 0.45);
    const c1x = sx + dir * bend;
    const c2x = tx - dir * bend;
    const d = `M ${sx} ${sy} C ${c1x} ${sy}, ${c2x} ${ty}, ${tx} ${ty}`;
    return {
      d,
      label: {
        x: (sx + 3 * c1x + 3 * c2x + tx) / 8,
        y: (sy + 3 * sy + 3 * ty + ty) / 8,
      },
    };
  }

  const dir = dy >= 0 ? 1 : -1;
  const sx = sCx;
  const sy = source.y + (dir > 0 ? source.height : 0);
  const tx = tCx;
  const ty = target.y + (dir > 0 ? 0 : target.height);
  const bend = Math.max(40, Math.abs(ty - sy) * 0.45);
  const c1y = sy + dir * bend;
  const c2y = ty - dir * bend;
  const d = `M ${sx} ${sy} C ${sx} ${c1y}, ${tx} ${c2y}, ${tx} ${ty}`;
  return {
    d,
    label: {
      x: (sx + 3 * sx + 3 * tx + tx) / 8,
      y: (sy + 3 * c1y + 3 * c2y + ty) / 8,
    },
  };
}

function FlowLabel({
  x,
  y,
  text,
  selected,
}: {
  x: number;
  y: number;
  text: string;
  selected: boolean;
}) {
  const display = text.length > 34 ? `${text.slice(0, 33)}…` : text;
  const width = Math.max(26, display.length * 6.1 + 14);
  return (
    <g pointerEvents="none" transform={`translate(${x}, ${y})`}>
      <rect
        x={-width / 2}
        y={-10}
        width={width}
        height={20}
        rx={6}
        fill="#ffffff"
        stroke={selected ? '#a5b4fc' : '#e2e8f0'}
        strokeWidth="1"
      />
      <text
        x={0}
        y={0.5}
        textAnchor="middle"
        dominantBaseline="middle"
        fontSize="11"
        fontWeight="500"
        fill={selected ? '#4338ca' : '#475569'}
      >
        {display}
      </text>
    </g>
  );
}

function isSamePoint(el: DiagramElement, point: { x: number; y: number }): boolean {
  return (
    point.x >= el.x &&
    point.x <= el.x + el.width &&
    point.y >= el.y &&
    point.y <= el.y + el.height
  );
}
