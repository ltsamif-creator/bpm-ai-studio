import { useEffect, useMemo, useState } from 'react';
import type { Idef0Document } from '../types';
import { BoxIcon } from './icons';

const VIEW_WIDTH = 1200;
const VIEW_HEIGHT = 760;
const FUNCTION_BOX = { x: 420, y: 260, width: 360, height: 200 };

function spread(count: number, start: number, end: number): number[] {
  if (count <= 0) return [];
  if (count === 1) return [(start + end) / 2];
  const step = (end - start) / (count - 1);
  return Array.from({ length: count }, (_, index) => start + step * index);
}

function truncateLabel(value: string, maxLength: number): string {
  const trimmed = value.trim();
  if (trimmed.length <= maxLength) return trimmed;
  return `${trimmed.slice(0, maxLength - 1)}…`;
}

interface Idef0CanvasProps {
  document: Idef0Document;
  diagramId: string;
  diagramName: string;
}

export default function Idef0Canvas({ document, diagramId, diagramName }: Idef0CanvasProps) {
  const box = FUNCTION_BOX;
  const functionName = (document.name || diagramName || 'Функция').trim();
  const nodeType = document.type || 'A0';

  const inputPositions = spread(document.inputs.length, box.y + 30, box.y + box.height - 30);
  const outputPositions = spread(document.outputs.length, box.y + 30, box.y + box.height - 30);
  const controlPositions = spread(document.controls.length, box.x + 46, box.x + box.width - 46);
  const mechanismPositions = spread(
    document.mechanisms.length,
    box.x + 46,
    box.x + box.width - 46
  );

  const functionFontSize = functionName.length > 60 ? 18 : functionName.length > 36 ? 20 : 24;

  return (
    <div className="idef0-canvas-wrap">
      <svg
        className="idef0-canvas-svg"
        viewBox={`0 0 ${VIEW_WIDTH} ${VIEW_HEIGHT}`}
        role="img"
        aria-label={`Контекстная диаграмма IDEF0 ${nodeType}: ${functionName}`}
        data-diagram-id={diagramId}
      >
        <defs>
          <marker
            id="idef0-arrow-i"
            viewBox="0 0 10 10"
            refX="9"
            refY="5"
            markerWidth="8"
            markerHeight="8"
            orient="auto-start-reverse"
          >
            <path d="M 0 0 L 10 5 L 0 10 z" fill="#2563eb" />
          </marker>
          <marker
            id="idef0-arrow-c"
            viewBox="0 0 10 10"
            refX="9"
            refY="5"
            markerWidth="8"
            markerHeight="8"
            orient="auto-start-reverse"
          >
            <path d="M 0 0 L 10 5 L 0 10 z" fill="#b45309" />
          </marker>
          <marker
            id="idef0-arrow-o"
            viewBox="0 0 10 10"
            refX="9"
            refY="5"
            markerWidth="8"
            markerHeight="8"
            orient="auto-start-reverse"
          >
            <path d="M 0 0 L 10 5 L 0 10 z" fill="#047857" />
          </marker>
          <marker
            id="idef0-arrow-m"
            viewBox="0 0 10 10"
            refX="9"
            refY="5"
            markerWidth="8"
            markerHeight="8"
            orient="auto-start-reverse"
          >
            <path d="M 0 0 L 10 5 L 0 10 z" fill="#6d28d9" />
          </marker>
          <pattern id="idef0-grid" width="24" height="24" patternUnits="userSpaceOnUse">
            <path d="M 24 0 L 0 0 0 24" fill="none" stroke="#e2e8f0" strokeWidth="0.8" />
          </pattern>
        </defs>

        <rect width={VIEW_WIDTH} height={VIEW_HEIGHT} fill="#f8fafc" />
        <rect width={VIEW_WIDTH} height={VIEW_HEIGHT} fill="url(#idef0-grid)" />

        <text x="28" y="34" className="idef0-canvas-caption">
          IDEF0 · {nodeType} · {diagramName}
        </text>

        {/* Управление (сверху вниз в функциональный блок) */}
        {document.controls.map((label, index) => {
          const x = controlPositions[index];
          return (
            <g key={`control-${index}`}>
              <line
                x1={x}
                y1={62}
                x2={x}
                y2={box.y}
                stroke="#b45309"
                strokeWidth="2.2"
                markerEnd="url(#idef0-arrow-c)"
              />
              <text x={x} y={50} textAnchor="middle" className="idef0-arrow-label">
                {truncateLabel(label, 34)}
              </text>
            </g>
          );
        })}

        {/* Входы (слева направо в функциональный блок) */}
        {document.inputs.map((label, index) => {
          const y = inputPositions[index];
          return (
            <g key={`input-${index}`}>
              <line
                x1={70}
                y1={y}
                x2={box.x}
                y2={y}
                stroke="#2563eb"
                strokeWidth="2.2"
                markerEnd="url(#idef0-arrow-i)"
              />
              <text x={82} y={y - 9} textAnchor="start" className="idef0-arrow-label">
                {truncateLabel(label, 46)}
              </text>
            </g>
          );
        })}

        {/* Выходы (слева направо из функционального блока) */}
        {document.outputs.map((label, index) => {
          const y = outputPositions[index];
          return (
            <g key={`output-${index}`}>
              <line
                x1={box.x + box.width}
                y1={y}
                x2={VIEW_WIDTH - 70}
                y2={y}
                stroke="#047857"
                strokeWidth="2.2"
                markerEnd="url(#idef0-arrow-o)"
              />
              <text
                x={VIEW_WIDTH - 82}
                y={y - 9}
                textAnchor="end"
                className="idef0-arrow-label"
              >
                {truncateLabel(label, 46)}
              </text>
            </g>
          );
        })}

        {/* Механизмы (снизу вверх в функциональный блок) */}
        {document.mechanisms.map((label, index) => {
          const x = mechanismPositions[index];
          return (
            <g key={`mechanism-${index}`}>
              <line
                x1={x}
                y1={VIEW_HEIGHT - 62}
                x2={x}
                y2={box.y + box.height}
                stroke="#6d28d9"
                strokeWidth="2.2"
                markerEnd="url(#idef0-arrow-m)"
              />
              <text x={x} y={VIEW_HEIGHT - 42} textAnchor="middle" className="idef0-arrow-label">
                {truncateLabel(label, 34)}
              </text>
            </g>
          );
        })}

        {document.inputs.length === 0 && (
          <text x="82" y={box.y + box.height / 2} className="idef0-empty-hint">
            Входы не заданы
          </text>
        )}
        {document.controls.length === 0 && (
          <text
            x={box.x + box.width / 2}
            y={box.y - 36}
            textAnchor="middle"
            className="idef0-empty-hint"
          >
            Управление не задано
          </text>
        )}
        {document.outputs.length === 0 && (
          <text
            x={VIEW_WIDTH - 82}
            y={box.y + box.height / 2}
            textAnchor="end"
            className="idef0-empty-hint"
          >
            Выходы не заданы
          </text>
        )}
        {document.mechanisms.length === 0 && (
          <text
            x={box.x + box.width / 2}
            y={box.y + box.height + 36}
            textAnchor="middle"
            className="idef0-empty-hint"
          >
            Механизмы не заданы
          </text>
        )}

        {/* Функциональный блок A0 */}
        <rect
          x={box.x}
          y={box.y}
          width={box.width}
          height={box.height}
          rx="6"
          fill="#ffffff"
          stroke="#0f172a"
          strokeWidth="2.5"
        />
        <foreignObject x={box.x + 18} y={box.y + 30} width={box.width - 36} height={box.height - 78}>
          <div className="idef0-function-label" style={{ fontSize: functionFontSize }}>
            {functionName}
          </div>
        </foreignObject>
        <text
          x={box.x + box.width - 14}
          y={box.y + box.height - 12}
          textAnchor="end"
          className="idef0-node-number"
        >
          {nodeType}
        </text>
      </svg>
    </div>
  );
}

export function Idef0Legend() {
  return (
    <div className="idef0-side-card">
      <div className="panel-heading">
        <span className="panel-heading-title">
          <BoxIcon size={15} />
          IDEF0
        </span>
        <span className="panel-heading-hint">A0 · ICOM</span>
      </div>
      <div className="idef0-side-body">
        <p className="idef0-side-text">
          Контекстная диаграмма A0 показывает процесс как один функциональный блок с четырьмя
          группами стрелок ICOM.
        </p>
        <ul className="idef0-legend">
          <li>
            <span className="idef0-legend-dot is-i" />
            Входы (Inputs, I) — слева
          </li>
          <li>
            <span className="idef0-legend-dot is-c" />
            Управление (Controls, C) — сверху
          </li>
          <li>
            <span className="idef0-legend-dot is-o" />
            Выходы (Outputs, O) — справа
          </li>
          <li>
            <span className="idef0-legend-dot is-m" />
            Механизмы (Mechanisms, M) — снизу
          </li>
        </ul>
        <p className="idef0-side-text">
          Название функции и стрелки редактируются в инспекторе справа. Изменения сохраняются в
          локальной базе данных.
        </p>
      </div>
    </div>
  );
}

function toDraft(document: Idef0Document, diagramName: string) {
  return {
    name: (document.name || diagramName || '').trim(),
    inputs: document.inputs.join('\n'),
    outputs: document.outputs.join('\n'),
    controls: document.controls.join('\n'),
    mechanisms: document.mechanisms.join('\n'),
  };
}

function parseLines(value: string): string[] {
  return value
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.length > 0);
}

interface Idef0InspectorProps {
  document: Idef0Document;
  diagramId: string;
  diagramName: string;
  onSave: (next: Idef0Document) => Promise<boolean>;
}

export function Idef0Inspector({
  document,
  diagramId,
  diagramName,
  onSave,
}: Idef0InspectorProps) {
  const initial = useMemo(() => toDraft(document, diagramName), [document, diagramName]);
  const [name, setName] = useState(initial.name);
  const [inputs, setInputs] = useState(initial.inputs);
  const [outputs, setOutputs] = useState(initial.outputs);
  const [controls, setControls] = useState(initial.controls);
  const [mechanisms, setMechanisms] = useState(initial.mechanisms);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const next = toDraft(document, diagramName);
    setName(next.name);
    setInputs(next.inputs);
    setOutputs(next.outputs);
    setControls(next.controls);
    setMechanisms(next.mechanisms);
    setError(null);
  }, [diagramId, document, diagramName]);

  const dirty =
    name !== initial.name ||
    inputs !== initial.inputs ||
    outputs !== initial.outputs ||
    controls !== initial.controls ||
    mechanisms !== initial.mechanisms;

  const handleSave = async () => {
    const trimmed = name.trim();
    if (!trimmed) {
      setError('Укажите название функции');
      return;
    }
    setSaving(true);
    setError(null);
    const next: Idef0Document = {
      ...document,
      name: trimmed,
      inputs: parseLines(inputs),
      outputs: parseLines(outputs),
      controls: parseLines(controls),
      mechanisms: parseLines(mechanisms),
    };
    const ok = await onSave(next);
    setSaving(false);
    if (!ok) {
      setError('Не удалось сохранить IDEF0-диаграмму');
    }
  };

  return (
    <div className="inspector">
      <div className="panel-heading">
        <span className="panel-heading-title">Инспектор</span>
        <span className="panel-heading-hint">IDEF0 · {document.type || 'A0'}</span>
      </div>
      <div className="inspector-scroll">
        <div className="inspector-section">
          <div className="section-caption">Функциональный блок</div>
          <label className="field">
            <span className="field-label">Название функции (глагол + существительное)</span>
            <input
              className="input"
              type="text"
              value={name}
              maxLength={200}
              onChange={(event) => setName(event.target.value)}
              placeholder="Например: Обработать заявку клиента"
            />
          </label>
        </div>

        <div className="inspector-section">
          <div className="section-caption">Стрелки ICOM</div>
          <label className="field">
            <span className="field-label">Входы (Inputs, I) — слева</span>
            <textarea
              className="textarea"
              rows={3}
              value={inputs}
              onChange={(event) => setInputs(event.target.value)}
              placeholder="По одному на строку"
            />
          </label>
          <label className="field">
            <span className="field-label">Выходы (Outputs, O) — справа</span>
            <textarea
              className="textarea"
              rows={3}
              value={outputs}
              onChange={(event) => setOutputs(event.target.value)}
              placeholder="По одному на строку"
            />
          </label>
          <label className="field">
            <span className="field-label">Управление (Controls, C) — сверху</span>
            <textarea
              className="textarea"
              rows={3}
              value={controls}
              onChange={(event) => setControls(event.target.value)}
              placeholder="По одному на строку"
            />
          </label>
          <label className="field">
            <span className="field-label">Механизмы (Mechanisms, M) — снизу</span>
            <textarea
              className="textarea"
              rows={3}
              value={mechanisms}
              onChange={(event) => setMechanisms(event.target.value)}
              placeholder="По одному на строку"
            />
          </label>
          <div className="field-hint">
            Каждое значение — с новой строки. Название функции отображается в центре блока A0.
          </div>
        </div>

        {error && <div className="form-error">{error}</div>}

        <div className="inspector-section">
          <button
            type="button"
            className="btn btn-primary btn-sm"
            onClick={() => {
              void handleSave();
            }}
            disabled={saving || !dirty}
            style={{ width: '100%' }}
          >
            {saving ? 'Сохранение…' : dirty ? 'Сохранить IDEF0' : 'Изменений нет'}
          </button>
        </div>
      </div>
    </div>
  );
}
