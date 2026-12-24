import { useEffect, useRef, useState } from 'react';

interface CanvasProps {
  elements: Array<{
    id: string;
    elementType: string;
    name: string;
    x: number;
    y: number;
    width: number;
    height: number;
    properties?: Record<string, unknown>;
  }>;
  flows: Array<{
    id: string;
    sourceId: string;
    targetId: string;
    flowType: string;
  }>;
  diagramId: string;
  onElementClick?: (id: string) => void;
  onElementDrag?: (id: string, x: number, y: number) => void;
}

export default function Canvas({
  elements,
  flows,
  diagramId,
  onElementClick,
  onElementDrag,
}: CanvasProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const [isDragging, setIsDragging] = useState(false);
  const [dragElementId, setDragElementId] = useState<string | null>(null);
  const [dragStart, setDragStart] = useState({ x: 0, y: 0 });

  useEffect(() => {
    if (!containerRef.current) return;
  }, [elements, flows, diagramId]);

  const handleMouseDown = (e: React.MouseEvent, elementId: string) => {
    e.stopPropagation();
    setIsDragging(true);
    setDragElementId(elementId);
    const element = elements.find((el) => el.id === elementId);
    if (element) {
      setDragStart({ x: e.clientX - element.x, y: e.clientY - element.y });
    }
  };

  const handleMouseUp = () => {
    if (isDragging && dragElementId && onElementDrag) {
      const element = elements.find((el) => el.id === dragElementId);
      if (element) {
        const rect = containerRef.current!.getBoundingClientRect();
        onElementDrag(
          dragElementId,
          dragStart.x + (eClientX.current || 0) - rect.left,
          dragStart.y + (eClientY.current || 0) - rect.top
        );
      }
    }
    setIsDragging(false);
    setDragElementId(null);
  };

  const eClientX = useRef(0);
  const eClientY = useRef(0);

  const handleMouseMove = (e: React.MouseEvent) => {
    eClientX.current = e.clientX;
    eClientY.current = e.clientY;
  };

  return (
    <div
      ref={containerRef}
      className="canvas-container"
      style={{ width: '100%', height: '100%', position: 'relative', overflow: 'auto', background: '#f8fafc' }}
      onMouseMove={handleMouseMove}
      onMouseUp={handleMouseUp}
    >
      <svg
        className="canvas-svg"
        style={{ width: '100%', height: '100%', position: 'absolute', top: 0, left: 0 }}
      >
        {/* Потоки */}
        {flows.map((flow) => {
          const src = elements.find((e) => e.id === flow.sourceId);
          const tgt = elements.find((e) => e.id === flow.targetId);
          if (!src || !tgt) return null;
          return (
            <path
              key={flow.id}
              d={`M ${src.x + src.width / 2} ${src.y + src.height / 2} L ${tgt.x + tgt.width / 2} ${tgt.y + tgt.height / 2}`}
              stroke="#64748b"
              strokeWidth="2"
              fill="none"
              markerEnd="url(#arrowhead)"
            />
          );
        })}

        {/* Элементы */}
        {elements.map((el) => {
          const color = getElementColor(el.elementType);
          const isDraggingNow = isDragging && dragElementId === el.id;
          return (
            <g
              key={el.id}
              transform={`translate(${el.x}, ${el.y})`}
              style={{ cursor: 'pointer' }}
              onMouseDown={(e) => handleMouseDown(e, el.id)}
              onClick={() => onElementClick?.(el.id)}
            >
              <rect
                width={el.width}
                height={el.height}
                fill={color.bg}
                stroke={color.border}
                strokeWidth="2"
                rx={el.elementType === 'startEvent' || el.elementType === 'endEvent' ? 50 : 4}
                opacity={isDraggingNow ? 0.7 : 1}
              />
              {el.elementType === 'startEvent' || el.elementType === 'endEvent' ? (
                <circle
                  cx={el.width / 2}
                  cy={el.height / 2}
                  r={el.elementType === 'startEvent' ? 12 : 10}
                  fill={el.elementType === 'startEvent' ? '#22c55e' : '#ef4444'}
                  stroke="white"
                  strokeWidth="2"
                />
              ) : null}
              <text
                x={el.width / 2}
                y={el.height / 2}
                textAnchor="middle"
                dominantBaseline="middle"
                fill="#1e293b"
                fontSize="12"
                fontFamily="system-ui, sans-serif"
                pointerEvents="none"
              >
                {el.name}
              </text>
            </g>
          );
        })}
      </svg>
      <defs>
        <marker id="arrowhead" markerWidth="10" markerHeight="7" refX="0" refY="3.5" orient="auto">
          <polygon points="0 0, 10 3.5, 0 7" fill="#64748b" />
        </marker>
      </defs>
    </div>
  );
}

function getElementColor(type: string) {
  const colors: Record<string, { bg: string; border: string }> = {
    startEvent: { bg: '#dcfce7', border: '#16a34a' },
    endEvent: { bg: '#fee2e2', border: '#dc2626' },
    task: { bg: '#dbeafe', border: '#2563eb' },
    serviceTask: { bg: '#e0e7ff', border: '#4f46e5' },
    userTask: { bg: '#fce7f3', border: '#db2777' },
    scriptTask: { bg: '#f0fdf4', border: '#15803d' },
    exclusiveGateway: { bg: '#fffbeb', border: '#d97706' },
    parallelGateway: { bg: '#fffbeb', border: '#d97706' },
    inclusiveGateway: { bg: '#fffbeb', border: '#d97706' },
    intermediateEvent: { bg: '#fef3c7', border: '#d97706' },
    boundaryEvent: { bg: '#fef3c7', border: '#d97706' },
    subprocess: { bg: '#f3f4f6', border: '#6b7280' },
    callActivity: { bg: '#f3f4f6', border: '#6b7280' },
    pool: { bg: '#ffffff', border: '#94a3b8' },
    lane: { bg: '#f1f5f9', border: '#94a3b8' },
    annotation: { bg: '#fef9c3', border: '#ca8a04' },
    group: { bg: '#f8fafc', border: '#cbd5e1' },
    gateway: { bg: '#fffbeb', border: '#d97706' },
  };
  return colors[type] || colors.task;
}
