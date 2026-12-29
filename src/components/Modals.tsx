import {
  useEffect,
  useRef,
  useState,
  type ChangeEvent,
  type FormEvent,
  type ReactNode,
} from 'react';
import type { DiagramElement } from '../stores/diagram';
import type { TemplateInfo } from '../types';
import { isGatewayType } from '../bpmn';
import {
  AlertCircleIcon,
  ConnectIcon,
  LayersIcon,
  PlusIcon,
  RefreshIcon,
  UploadIcon,
  XIcon,
} from './icons';

/* --------------------------------- Modal ---------------------------------- */

interface ModalProps {
  title: string;
  subtitle?: string;
  icon?: ReactNode;
  size?: 'md' | 'lg';
  onClose: () => void;
  children: ReactNode;
}

function Modal({ title, subtitle, icon, size = 'md', onClose, children }: ModalProps) {
  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        onClose();
      }
    };
    window.addEventListener('keydown', handler);
    return () => window.removeEventListener('keydown', handler);
  }, [onClose]);

  return (
    <div
      className="modal-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div
        className={`modal-card ${size === 'lg' ? 'modal-card-lg' : ''}`}
        role="dialog"
        aria-modal="true"
        aria-label={title}
      >
        <div className="modal-header">
          <div className="modal-title-wrap">
            {icon && <span className="modal-icon">{icon}</span>}
            <div>
              <div className="modal-title">{title}</div>
              {subtitle && <div className="modal-subtitle">{subtitle}</div>}
            </div>
          </div>
          <button type="button" className="icon-btn modal-close" onClick={onClose} title="Закрыть (Esc)">
            <XIcon size={17} />
          </button>
        </div>
        <div className="modal-body">{children}</div>
      </div>
    </div>
  );
}

/* --------------------------- Создание процесса ---------------------------- */

export type CreateProcessOptions =
  | { type: 'bpmn'; starter: 'chain' | 'empty' }
  | {
      type: 'idef0';
      inputs: string[];
      outputs: string[];
      controls: string[];
      mechanisms: string[];
    };

interface CreateProcessModalProps {
  onClose: () => void;
  onCreate: (name: string, options: CreateProcessOptions) => Promise<boolean>;
}

function parseIcomLines(value: string): string[] {
  return value
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.length > 0);
}

export function CreateProcessModal({ onClose, onCreate }: CreateProcessModalProps) {
  const [name, setName] = useState('Новый процесс');
  const [processType, setProcessType] = useState<'bpmn' | 'idef0'>('bpmn');
  const [starter, setStarter] = useState<'chain' | 'empty'>('chain');
  const [inputs, setInputs] = useState('Исходные данные');
  const [outputs, setOutputs] = useState('Результат работы');
  const [controls, setControls] = useState('Управление процессом');
  const [mechanisms, setMechanisms] = useState('Система, обеспечивающая выполнение');
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const input = inputRef.current;
    if (!input) return;
    input.focus();
    input.select();
  }, []);

  const handleSubmit = async (event: FormEvent) => {
    event.preventDefault();
    const trimmed = name.trim();
    if (!trimmed) {
      setError('Укажите название процесса');
      inputRef.current?.focus();
      return;
    }
    setError(null);
    setSubmitting(true);
    const options: CreateProcessOptions =
      processType === 'bpmn'
        ? { type: 'bpmn', starter }
        : {
            type: 'idef0',
            inputs: parseIcomLines(inputs),
            outputs: parseIcomLines(outputs),
            controls: parseIcomLines(controls),
            mechanisms: parseIcomLines(mechanisms),
          };
    const ok = await onCreate(trimmed, options);
    setSubmitting(false);
    if (ok) onClose();
  };

  return (
    <Modal
      title="Новый процесс"
      subtitle={
        processType === 'bpmn'
          ? 'BPMN 2.0 диаграмма будет сохранена в локальной базе данных'
          : 'Контекстная диаграмма IDEF0 A0 будет сохранена в локальной базе данных'
      }
      icon={<PlusIcon size={20} />}
      onClose={onClose}
    >
      <form className="modal-form" onSubmit={handleSubmit}>
        <label className="field">
          <span className="field-label">Название процесса</span>
          <input
            ref={inputRef}
            className="input"
            type="text"
            value={name}
            placeholder="Например: Обработка заявки клиента"
            onChange={(event) => setName(event.target.value)}
            maxLength={120}
          />
        </label>

        <div className="field">
          <span className="field-label">Тип диаграммы</span>
          <div className="radio-cards">
            <label className={`radio-card ${processType === 'bpmn' ? 'is-active' : ''}`}>
              <input
                type="radio"
                name="processType"
                value="bpmn"
                checked={processType === 'bpmn'}
                onChange={() => setProcessType('bpmn')}
              />
              <span className="radio-card-body">
                <span className="radio-card-title">BPMN 2.0</span>
                <span className="radio-card-text">
                  Процессная диаграмма: события, задачи, шлюзы и потоки. Проверка и анализ CBOK.
                </span>
              </span>
            </label>
            <label className={`radio-card ${processType === 'idef0' ? 'is-active' : ''}`}>
              <input
                type="radio"
                name="processType"
                value="idef0"
                checked={processType === 'idef0'}
                onChange={() => setProcessType('idef0')}
              />
              <span className="radio-card-body">
                <span className="radio-card-title">IDEF0</span>
                <span className="radio-card-text">
                  Контекстная диаграмма A0: функциональный блок и стрелки ICOM (входы, выходы,
                  управление, механизмы).
                </span>
              </span>
            </label>
          </div>
        </div>

        {processType === 'bpmn' ? (
          <div className="field">
            <span className="field-label">Стартовое наполнение</span>
            <div className="radio-cards">
              <label className={`radio-card ${starter === 'chain' ? 'is-active' : ''}`}>
                <input
                  type="radio"
                  name="starter"
                  value="chain"
                  checked={starter === 'chain'}
                  onChange={() => setStarter('chain')}
                />
                <span className="radio-card-body">
                  <span className="radio-card-title">Базовая цепочка</span>
                  <span className="radio-card-text">
                    Начальное событие → Задача → Конечное событие, уже соединённые потоком.
                  </span>
                </span>
              </label>
              <label className={`radio-card ${starter === 'empty' ? 'is-active' : ''}`}>
                <input
                  type="radio"
                  name="starter"
                  value="empty"
                  checked={starter === 'empty'}
                  onChange={() => setStarter('empty')}
                />
                <span className="radio-card-body">
                  <span className="radio-card-title">Пустая диаграмма</span>
                  <span className="radio-card-text">
                    Чистый холст — разместите элементы самостоятельно из палитры.
                  </span>
                </span>
              </label>
            </div>
          </div>
        ) : (
          <div className="field">
            <span className="field-label">Стрелки контекстной диаграммы A0 (ICOM)</span>
            <div
              style={{
                display: 'grid',
                gridTemplateColumns: '1fr 1fr',
                gap: '12px',
              }}
            >
              <label className="field">
                <span className="field-label">Входы (Inputs, I)</span>
                <textarea
                  className="textarea"
                  rows={2}
                  value={inputs}
                  onChange={(event) => setInputs(event.target.value)}
                  placeholder="По одному на строку"
                />
              </label>
              <label className="field">
                <span className="field-label">Выходы (Outputs, O)</span>
                <textarea
                  className="textarea"
                  rows={2}
                  value={outputs}
                  onChange={(event) => setOutputs(event.target.value)}
                  placeholder="По одному на строку"
                />
              </label>
              <label className="field">
                <span className="field-label">Управление (Controls, C)</span>
                <textarea
                  className="textarea"
                  rows={2}
                  value={controls}
                  onChange={(event) => setControls(event.target.value)}
                  placeholder="По одному на строку"
                />
              </label>
              <label className="field">
                <span className="field-label">Механизмы (Mechanisms, M)</span>
                <textarea
                  className="textarea"
                  rows={2}
                  value={mechanisms}
                  onChange={(event) => setMechanisms(event.target.value)}
                  placeholder="По одному на строку"
                />
              </label>
            </div>
            <div className="field-hint">
              Каждое значение — с новой строки. Ограничений на количество стрелок нет.
            </div>
          </div>
        )}

        {error && <div className="form-error">{error}</div>}

        <div className="modal-footer">
          <button type="button" className="btn btn-secondary" onClick={onClose} disabled={submitting}>
            Отмена
          </button>
          <button type="submit" className="btn btn-primary" disabled={submitting}>
            {submitting ? 'Создание…' : 'Создать процесс'}
          </button>
        </div>
      </form>
    </Modal>
  );
}

/* ---------------------------- Импорт BPMN XML ----------------------------- */

interface ImportProcessModalProps {
  onClose: () => void;
  onImport: (xml: string) => Promise<boolean>;
}

export function ImportProcessModal({ onClose, onImport }: ImportProcessModalProps) {
  const [xml, setXml] = useState('');
  const [fileName, setFileName] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const handleFile = async (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    if (!file) return;
    try {
      const text = await file.text();
      setXml(text);
      setFileName(file.name);
      setError(null);
    } catch {
      setError('Не удалось прочитать файл');
    }
    event.target.value = '';
  };

  const handleSubmit = async (event: FormEvent) => {
    event.preventDefault();
    const content = xml.trim();
    if (!content) {
      setError('Вставьте BPMN 2.0 XML или выберите файл .bpmn');
      return;
    }
    if (!content.includes('<') || !content.includes('definitions')) {
      setError('Текст не похож на BPMN 2.0 XML: ожидается корневой элемент <definitions>');
      return;
    }
    setError(null);
    setSubmitting(true);
    const ok = await onImport(content);
    setSubmitting(false);
    if (ok) onClose();
  };

  return (
    <Modal
      title="Импорт BPMN 2.0 XML"
      subtitle="Элементы и потоки из файла будут разобраны и открыты на холсте"
      icon={<UploadIcon size={20} />}
      size="lg"
      onClose={onClose}
    >
      <form className="modal-form" onSubmit={handleSubmit}>
        <div className="file-drop">
          <label className="btn btn-secondary btn-sm file-pick">
            <UploadIcon size={15} />
            Выбрать файл .bpmn
            <input type="file" accept=".bpmn,.xml,text/xml,application/xml" onChange={handleFile} />
          </label>
          <span className="file-drop-text">
            {fileName ? `Загружен файл: ${fileName}` : 'или вставьте XML в поле ниже'}
          </span>
        </div>

        <label className="field">
          <span className="field-label">BPMN 2.0 XML</span>
          <textarea
            className="textarea xml-textarea"
            rows={10}
            value={xml}
            placeholder={'<?xml version="1.0" encoding="UTF-8"?>\n<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" ...>'}
            onChange={(event) => setXml(event.target.value)}
            spellCheck={false}
          />
        </label>

        {error && <div className="form-error">{error}</div>}

        <div className="modal-footer">
          <button type="button" className="btn btn-secondary" onClick={onClose} disabled={submitting}>
            Отмена
          </button>
          <button type="submit" className="btn btn-primary" disabled={submitting}>
            {submitting ? 'Импорт…' : 'Импортировать и открыть'}
          </button>
        </div>
      </form>
    </Modal>
  );
}

/* -------------------------------- Шаблоны --------------------------------- */

interface TemplatesModalProps {
  templates: TemplateInfo[];
  loading: boolean;
  error: string | null;
  hasProcess: boolean;
  busy: boolean;
  onRefresh: () => void;
  onApply: (templateId: string) => Promise<boolean>;
  onClose: () => void;
}

export function TemplatesModal({
  templates,
  loading,
  error,
  hasProcess,
  busy,
  onRefresh,
  onApply,
  onClose,
}: TemplatesModalProps) {
  const [applyingId, setApplyingId] = useState<string | null>(null);

  const handleApply = async (templateId: string) => {
    setApplyingId(templateId);
    await onApply(templateId);
    setApplyingId(null);
  };

  return (
    <Modal
      title="Шаблоны процессов"
      subtitle="Референсные модели и типовые цепочки — создают новую диаграмму в текущем проекте"
      icon={<LayersIcon size={20} />}
      size="lg"
      onClose={onClose}
    >
      {!hasProcess && (
        <div className="modal-inline-note">
          <AlertCircleIcon size={16} />
          Сначала создайте процесс — шаблон будет применён к его проекту.
        </div>
      )}

      <div className="template-list">
        {loading && (
          <div className="template-state">
            <RefreshIcon size={16} className="spin" />
            Загрузка шаблонов…
          </div>
        )}
        {error && !loading && (
          <div className="template-state is-error">
            <AlertCircleIcon size={16} />
            {error}
            <button type="button" className="btn btn-secondary btn-xs" onClick={onRefresh}>
              Повторить
            </button>
          </div>
        )}
        {!loading &&
          !error &&
          templates.map((template) => (
            <div key={template.id} className="template-card">
              <div className="template-card-body">
                <div className="template-card-title">{template.name}</div>
                <div className="template-card-desc">{template.description}</div>
                <code className="template-card-id">{template.id}</code>
              </div>
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                disabled={!hasProcess || busy || applyingId !== null}
                onClick={() => handleApply(template.id)}
              >
                {applyingId === template.id ? 'Применение…' : 'Применить'}
              </button>
            </div>
          ))}
      </div>

      <div className="modal-footer">
        <button type="button" className="btn btn-secondary" onClick={onClose}>
          Закрыть
        </button>
      </div>
    </Modal>
  );
}

/* ------------------------- Создание потока (connect) ---------------------- */

interface ConnectModalProps {
  source: DiagramElement;
  target: DiagramElement;
  onClose: () => void;
  onSubmit: (flowType: 'sequenceFlow' | 'messageFlow', condition: string) => Promise<boolean>;
}

export function ConnectModal({ source, target, onClose, onSubmit }: ConnectModalProps) {
  const [flowType, setFlowType] = useState<'sequenceFlow' | 'messageFlow'>('sequenceFlow');
  const [condition, setCondition] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const gatewaySource = isGatewayType(source.elementType);
  const label = (element: DiagramElement) => element.name?.trim() || element.elementType;

  const handleSubmit = async (event: FormEvent) => {
    event.preventDefault();
    setSubmitting(true);
    const ok = await onSubmit(flowType, condition.trim());
    setSubmitting(false);
    if (ok) onClose();
  };

  return (
    <Modal
      title="Новый поток"
      subtitle="Соедините элементы последовательным или сообщением-потоком"
      icon={<ConnectIcon size={20} />}
      onClose={onClose}
    >
      <form className="modal-form" onSubmit={handleSubmit}>
        <div className="endpoint-card">
          <div className="endpoint-link static">
            <span className="endpoint-caption">Источник</span>
            <span className="endpoint-name">{label(source)}</span>
          </div>
          <span className="endpoint-arrow">→</span>
          <div className="endpoint-link static">
            <span className="endpoint-caption">Цель</span>
            <span className="endpoint-name">{label(target)}</span>
          </div>
        </div>

        <label className="field">
          <span className="field-label">Тип потока</span>
          <select
            className="select"
            value={flowType}
            onChange={(event) => setFlowType(event.target.value as 'sequenceFlow' | 'messageFlow')}
          >
            <option value="sequenceFlow">Sequence Flow — последовательный поток управления</option>
            <option value="messageFlow">Message Flow — обмен сообщениями между участниками</option>
          </select>
        </label>

        <label className="field">
          <span className="field-label">Условие перехода (необязательно)</span>
          <input
            className="input"
            type="text"
            value={condition}
            placeholder={
              gatewaySource
                ? 'Например: сумма заказа > 100 000'
                : 'Например: заявка одобрена'
            }
            onChange={(event) => setCondition(event.target.value)}
          />
          <span className="field-hint">
            {gatewaySource
              ? 'Исходящая ветка шлюза: условие помогает ИИ-агенту понять логику ветвления и найти пробелы в правилах.'
              : 'Условие отображается на линии потока и сохраняется в BPMN XML.'}
          </span>
        </label>

        <div className="modal-footer">
          <button type="button" className="btn btn-secondary" onClick={onClose} disabled={submitting}>
            Отмена
          </button>
          <button type="submit" className="btn btn-primary" disabled={submitting}>
            {submitting ? 'Создание…' : 'Создать поток'}
          </button>
        </div>
      </form>
    </Modal>
  );
}
