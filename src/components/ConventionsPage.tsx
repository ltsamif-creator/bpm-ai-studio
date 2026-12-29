import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  apiClient,
  type ConventionParams,
  type ConventionPreset,
  type ConventionSeverity,
  type ModelingConvention,
} from '../api';
import type { ToastMessage } from '../types';
import {
  AlertCircleIcon,
  BookIcon,
  CheckIcon,
  FileTextIcon,
  InfoIcon,
  RefreshIcon,
  SparklesIcon,
} from './icons';

interface ConventionsPageProps {
  onChanged: () => void | Promise<void>;
  onNotify: (kind: ToastMessage['kind'], message: string, title?: string) => void;
}

const GATEWAY_OPTIONS: Array<{ value: string; label: string }> = [
  { value: 'XOR', label: 'XOR — исключающий' },
  { value: 'AND', label: 'AND — параллельный' },
  { value: 'OR', label: 'OR — включающий' },
  { value: 'EventBased', label: 'EventBased — событийный' },
];

const SEVERITY_OPTIONS: Array<{ value: ConventionSeverity; label: string; hint: string }> = [
  { value: 'info', label: 'Информация', hint: 'Замечания носят рекомендательный характер' },
  { value: 'warning', label: 'Предупреждение', hint: 'Нарушения соглашения — предупреждения' },
  { value: 'error', label: 'Ошибка', hint: 'Нарушения соглашения блокируют валидность' },
];

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : 'Неизвестная ошибка';
}

function splitList(text: string): string[] {
  return text
    .split(',')
    .map((item) => item.trim())
    .filter(Boolean);
}

function cloneParams(params: ConventionParams): ConventionParams {
  return JSON.parse(JSON.stringify(params)) as ConventionParams;
}

export default function ConventionsPage({ onChanged, onNotify }: ConventionsPageProps) {
  const [convention, setConvention] = useState<ModelingConvention | null>(null);
  const [presets, setPresets] = useState<ConventionPreset[]>([]);
  const [nameDraft, setNameDraft] = useState('');
  const [descriptionDraft, setDescriptionDraft] = useState('');
  const [params, setParams] = useState<ConventionParams | null>(null);
  const [forbiddenText, setForbiddenText] = useState('');
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  const applyLoaded = useCallback((data: ModelingConvention) => {
    setConvention(data);
    setNameDraft(data.name);
    setDescriptionDraft(data.description ?? '');
    setParams(cloneParams(data.params));
    setForbiddenText(data.params.notation.forbiddenElements.join(', '));
  }, []);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [data, presetData] = await Promise.all([
        apiClient.fetchConvention(),
        apiClient.fetchConventionPresets(),
      ]);
      applyLoaded(data);
      setPresets(presetData.presets ?? []);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, [applyLoaded]);

  useEffect(() => {
    void load();
  }, [load]);

  const dirty = useMemo(() => {
    if (!convention || !params) return false;
    return (
      nameDraft !== convention.name ||
      descriptionDraft !== (convention.description ?? '') ||
      JSON.stringify({ ...params, notation: { ...params.notation, forbiddenElements: splitList(forbiddenText) } }) !==
        JSON.stringify(convention.params)
    );
  }, [convention, params, nameDraft, descriptionDraft, forbiddenText]);

  const updateParams = useCallback((updater: (current: ConventionParams) => ConventionParams) => {
    setParams((current) => (current ? updater(cloneParams(current)) : current));
  }, []);

  const runAction = async (key: string, action: () => Promise<void>) => {
    setBusy(key);
    try {
      await action();
    } catch (err) {
      onNotify('error', errorMessage(err), 'Соглашение о моделировании');
    } finally {
      setBusy(null);
    }
  };

  const handleSave = () => {
    if (!params) return;
    void runAction('save', async () => {
      const payload: ConventionParams = {
        ...params,
        notation: { ...params.notation, forbiddenElements: splitList(forbiddenText) },
      };
      const updated = await apiClient.updateConvention({
        name: nameDraft,
        description: descriptionDraft,
        isActive: true,
        params: payload,
      });
      applyLoaded(updated);
      onNotify('success', 'Соглашение о моделировании сохранено', 'Настройки проекта');
      await onChanged();
    });
  };

  const handleApplyPreset = (preset: ConventionPreset) => {
    void runAction(`preset:${preset.code}`, async () => {
      const updated = await apiClient.applyConventionPreset(preset.code);
      applyLoaded(updated);
      onNotify('success', `Применён пресет «${preset.name}»`, 'Соглашение о моделировании');
      await onChanged();
    });
  };

  const currentBusy = busy !== null;

  return (
    <div className="convention-view org-view">
      <div className="view-header">
        <div className="view-header-text">
          <div className="view-kicker">
            <FileTextIcon size={14} />
            Настройки проекта
          </div>
          <h1 className="view-title">Соглашение о моделировании</h1>
          <p className="view-subtitle">
            Единый контракт проекта: правила именования, нотации, структуры, оргструктуры, ФСА и
            инварианты «Неутомимого аналитика». Нарушения отображаются в результатах проверки
            диаграммы с уровнем строгости. Инварианты «Неутомимого аналитика» всегда имеют уровень
            «ошибка».
          </p>
        </div>
        <div className="view-header-actions">
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={() => {
              void load();
            }}
            disabled={loading || currentBusy}
          >
            <RefreshIcon size={15} />
            Обновить
          </button>
          <button
            type="button"
            className="btn btn-primary btn-sm"
            onClick={handleSave}
            disabled={loading || currentBusy || !params || !nameDraft.trim() || !dirty}
          >
            <CheckIcon size={14} />
            Сохранить соглашение
          </button>
        </div>
      </div>

      {error && (
        <div className="view-banner is-error">
          <AlertCircleIcon size={16} />
          <span>{error}</span>
          <button
            type="button"
            className="link-btn"
            onClick={() => {
              void load();
            }}
          >
            Повторить
          </button>
        </div>
      )}

      {loading && !params ? (
        <div className="registry-empty">Загрузка соглашения о моделировании…</div>
      ) : !params ? (
        <div className="registry-empty">Не удалось загрузить соглашение о моделировании.</div>
      ) : (
        <div className="convention-grid">
          <div className="convention-main">
            <section className="org-panel">
              <div className="org-panel-head">
                <div className="org-panel-title">
                  <BookIcon size={16} />
                  Общие сведения
                </div>
                {dirty && <span className="badge-soft">Есть несохранённые изменения</span>}
              </div>
              <div className="org-form-grid">
                <label className="field">
                  <span className="field-label">Название соглашения</span>
                  <input
                    className="input"
                    type="text"
                    value={nameDraft}
                    maxLength={200}
                    onChange={(event) => setNameDraft(event.target.value)}
                  />
                </label>
                <label className="field">
                  <span className="field-label">Уровень строгости нарушений соглашения</span>
                  <select
                    className="select"
                    value={params.strictness}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        strictness: event.target.value as ConventionSeverity,
                      }))
                    }
                  >
                    {SEVERITY_OPTIONS.map((option) => (
                      <option key={option.value} value={option.value}>
                        {option.label}
                      </option>
                    ))}
                  </select>
                  <span className="field-hint">
                    {SEVERITY_OPTIONS.find((option) => option.value === params.strictness)?.hint}
                  </span>
                </label>
              </div>
              <label className="field">
                <span className="field-label">Описание</span>
                <input
                  className="input"
                  type="text"
                  value={descriptionDraft}
                  maxLength={400}
                  placeholder="Например, стандарт моделирования отдела продаж"
                  onChange={(event) => setDescriptionDraft(event.target.value)}
                />
              </label>
            </section>

            <section className="org-panel">
              <div className="org-panel-head">
                <div className="org-panel-title">Именование</div>
              </div>
              <div className="org-form-grid">
                <label className="field">
                  <span className="field-label">Язык именования</span>
                  <select
                    className="select"
                    value={params.naming.language}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        naming: { ...current.naming, language: event.target.value },
                      }))
                    }
                  >
                    <option value="ru">Русский (ru)</option>
                    <option value="en">English (en)</option>
                  </select>
                </label>
                <label className="field">
                  <span className="field-label">Шаблон имени процесса (regex)</span>
                  <input
                    className="input"
                    type="text"
                    value={params.naming.processPattern}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        naming: { ...current.naming, processPattern: event.target.value },
                      }))
                    }
                  />
                </label>
                <label className="field">
                  <span className="field-label">Шаблон имени задачи (regex)</span>
                  <input
                    className="input"
                    type="text"
                    value={params.naming.taskPattern}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        naming: { ...current.naming, taskPattern: event.target.value },
                      }))
                    }
                  />
                </label>
                <label className="field">
                  <span className="field-label">Шаблон имени события (regex)</span>
                  <input
                    className="input"
                    type="text"
                    value={params.naming.eventPattern}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        naming: { ...current.naming, eventPattern: event.target.value },
                      }))
                    }
                  />
                </label>
                <label className="field">
                  <span className="field-label">Шаблон имени шлюза (regex)</span>
                  <input
                    className="input"
                    type="text"
                    value={params.naming.gatewayPattern}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        naming: { ...current.naming, gatewayPattern: event.target.value },
                      }))
                    }
                  />
                  <span className="field-hint">
                    Шаблон в стиле JavaScript/PCRE, например ^[А-ЯA-Z].*$. Значение ^.*$ отключает
                    проверку.
                  </span>
                </label>
              </div>
            </section>

            <section className="org-panel">
              <div className="org-panel-head">
                <div className="org-panel-title">Нотация</div>
              </div>
              <div className="convention-checks">
                <label className="fca-checkbox-field">
                  <input
                    type="checkbox"
                    checked={params.notation.requireStartEvent}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        notation: { ...current.notation, requireStartEvent: event.target.checked },
                      }))
                    }
                  />
                  <span>Требовать начальное событие (startEvent)</span>
                </label>
                <label className="fca-checkbox-field">
                  <input
                    type="checkbox"
                    checked={params.notation.requireEndEvent}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        notation: { ...current.notation, requireEndEvent: event.target.checked },
                      }))
                    }
                  />
                  <span>Требовать конечное событие (endEvent)</span>
                </label>
              </div>
              <div className="field">
                <span className="field-label">Допустимые типы шлюзов</span>
                <div className="convention-checks">
                  {GATEWAY_OPTIONS.map((option) => {
                    const checked = params.notation.allowedGatewayTypes.includes(option.value);
                    return (
                      <label key={option.value} className="fca-checkbox-field">
                        <input
                          type="checkbox"
                          checked={checked}
                          onChange={(event) =>
                            updateParams((current) => {
                              const list = new Set(current.notation.allowedGatewayTypes);
                              if (event.target.checked) list.add(option.value);
                              else list.delete(option.value);
                              return {
                                ...current,
                                notation: {
                                  ...current.notation,
                                  allowedGatewayTypes: Array.from(list),
                                },
                              };
                            })
                          }
                        />
                        <span>{option.label}</span>
                      </label>
                    );
                  })}
                </div>
              </div>
              <label className="field">
                <span className="field-label">Запрещённые типы элементов</span>
                <input
                  className="input"
                  type="text"
                  value={forbiddenText}
                  placeholder="Например: boundaryEvent, annotation"
                  onChange={(event) => setForbiddenText(event.target.value)}
                />
                <span className="field-hint">
                  Технические типы элементов BPMN через запятую (task, userTask, boundaryEvent,
                  annotation и т.д.).
                </span>
              </label>
            </section>

            <section className="org-panel">
              <div className="org-panel-head">
                <div className="org-panel-title">Структура и оргструктура</div>
              </div>
              <div className="org-form-grid">
                <label className="field">
                  <span className="field-label">Максимальная глубина декомпозиции</span>
                  <input
                    className="input"
                    type="number"
                    min={1}
                    max={50}
                    value={params.structure.maxDecompositionDepth}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        structure: {
                          ...current.structure,
                          maxDecompositionDepth: Number(event.target.value) || 1,
                        },
                      }))
                    }
                  />
                </label>
              </div>
              <div className="convention-checks">
                <label className="fca-checkbox-field">
                  <input
                    type="checkbox"
                    checked={params.structure.requireCallActivity}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        structure: {
                          ...current.structure,
                          requireCallActivity: event.target.checked,
                        },
                      }))
                    }
                  />
                  <span>Требовать декомпозицию крупных процессов через callActivity</span>
                </label>
                <label className="fca-checkbox-field">
                  <input
                    type="checkbox"
                    checked={params.structure.laneRequired}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        structure: { ...current.structure, laneRequired: event.target.checked },
                      }))
                    }
                  />
                  <span>Требовать размещение процесса в дорожках/пулах</span>
                </label>
                <label className="fca-checkbox-field">
                  <input
                    type="checkbox"
                    checked={params.org.laneMustReferencePosition}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        org: { ...current.org, laneMustReferencePosition: event.target.checked },
                      }))
                    }
                  />
                  <span>Каждая дорожка должна ссылаться на должность или роль</span>
                </label>
                <label className="fca-checkbox-field">
                  <input
                    type="checkbox"
                    checked={params.org.forbidUnnamedRoles}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        org: { ...current.org, forbidUnnamedRoles: event.target.checked },
                      }))
                    }
                  />
                  <span>Запрещать задачи без назначенной роли или должности</span>
                </label>
              </div>
            </section>

            <section className="org-panel">
              <div className="org-panel-head">
                <div className="org-panel-title">ФСА, компоновка и инварианты</div>
              </div>
              <div className="convention-checks">
                <label className="fca-checkbox-field">
                  <input
                    type="checkbox"
                    checked={params.fsa.requireFunctionFormula}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        fsa: { ...current.fsa, requireFunctionFormula: event.target.checked },
                      }))
                    }
                  />
                  <span>ФСА: требовать формулу функции (глагол + существительное)</span>
                </label>
                <label className="fca-checkbox-field">
                  <input
                    type="checkbox"
                    checked={params.fsa.requireFunctionalType}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        fsa: { ...current.fsa, requireFunctionalType: event.target.checked },
                      }))
                    }
                  />
                  <span>ФСА: требовать тип функции (main/auxiliary/excessive/missing)</span>
                </label>
                <label className="fca-checkbox-field">
                  <input
                    type="checkbox"
                    checked={params.fsa.requireSignificance}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        fsa: { ...current.fsa, requireSignificance: event.target.checked },
                      }))
                    }
                  />
                  <span>ФСА: требовать значимость функции (0–10)</span>
                </label>
                <label className="fca-checkbox-field">
                  <input
                    type="checkbox"
                    checked={params.layout.snapToGrid}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        layout: { ...current.layout, snapToGrid: event.target.checked },
                      }))
                    }
                  />
                  <span>Компоновка: элементы выровнены по сетке 10 px (информационно)</span>
                </label>
              </div>
              <div className="org-form-grid">
                <label className="field">
                  <span className="field-label">Направление потока</span>
                  <select
                    className="select"
                    value={params.layout.flowDirection}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        layout: { ...current.layout, flowDirection: event.target.value },
                      }))
                    }
                  >
                    <option value="left-to-right">Слева направо (BPMN)</option>
                    <option value="top-to-bottom">Сверху вниз</option>
                    <option value="vertical">Вертикально (IDEF0)</option>
                  </select>
                </label>
              </div>
              <div className="convention-invariants-note">
                <InfoIcon size={15} />
                <span>
                  Инварианты «Неутомимого аналитика»: логика компетенций и передаваемая информация.
                  При включении нарушения этих инвариантов всегда считаются ошибками и не зависят
                  от уровня строгости соглашения.
                </span>
              </div>
              <div className="convention-checks">
                <label className="fca-checkbox-field">
                  <input
                    type="checkbox"
                    checked={params.invariants.enforceCompetencyLogic}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        invariants: {
                          ...current.invariants,
                          enforceCompetencyLogic: event.target.checked,
                        },
                      }))
                    }
                  />
                  <span>Инвариант компетенций: задача назначена роли/должности (всегда ошибка)</span>
                </label>
                <label className="fca-checkbox-field">
                  <input
                    type="checkbox"
                    checked={params.invariants.enforceTransferredInformation}
                    onChange={(event) =>
                      updateParams((current) => ({
                        ...current,
                        invariants: {
                          ...current.invariants,
                          enforceTransferredInformation: event.target.checked,
                        },
                      }))
                    }
                  />
                  <span>
                    Инвариант передаваемой информации: цепочки входов/выходов не разорваны (всегда
                    ошибка)
                  </span>
                </label>
              </div>
            </section>
          </div>

          <aside className="convention-presets">
            <section className="org-panel">
              <div className="org-panel-head">
                <div className="org-panel-title">
                  <SparklesIcon size={16} />
                  Пресеты
                  <span className="count-badge">{presets.length}</span>
                </div>
              </div>
              <div className="convention-preset-list">
                {presets.map((preset) => (
                  <div key={preset.code} className="convention-preset-card">
                    <div className="convention-preset-head">
                      <div className="convention-preset-name">{preset.name}</div>
                      <span className={`convention-severity-chip is-${preset.params.strictness}`}>
                        {preset.params.strictness === 'error'
                          ? 'ошибка'
                          : preset.params.strictness === 'info'
                            ? 'инфо'
                            : 'предупреждение'}
                      </span>
                    </div>
                    {preset.description && (
                      <div className="convention-preset-desc">{preset.description}</div>
                    )}
                    <div className="convention-preset-meta">
                      <span>Шлюзы: {preset.params.notation.allowedGatewayTypes.join(', ') || '—'}</span>
                      <span>
                        Дорожки: {preset.params.structure.laneRequired ? 'да' : 'нет'} · ФСА:{' '}
                        {preset.params.fsa.requireFunctionFormula ? 'да' : 'нет'}
                      </span>
                    </div>
                    <button
                      type="button"
                      className="btn btn-secondary btn-sm"
                      disabled={currentBusy}
                      onClick={() => handleApplyPreset(preset)}
                    >
                      Применить пресет
                    </button>
                  </div>
                ))}
              </div>
            </section>
            <section className="org-panel convention-active-panel">
              <div className="org-panel-head">
                <div className="org-panel-title">Активное соглашение</div>
              </div>
              <div className="convention-active-row">
                <span>Название</span>
                <strong>{convention?.name ?? '—'}</strong>
              </div>
              <div className="convention-active-row">
                <span>Уровень строгости</span>
                <strong>{convention?.params.strictness ?? '—'}</strong>
              </div>
              <div className="convention-active-row">
                <span>Обновлено</span>
                <strong>{convention?.updatedAt ?? '—'}</strong>
              </div>
            </section>
          </aside>
        </div>
      )}
    </div>
  );
}
