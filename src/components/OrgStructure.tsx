import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  apiClient,
  type OrgPosition,
  type OrgResponse,
  type OrgUnit,
} from '../api';
import type { ToastMessage } from '../types';
import {
  AlertCircleIcon,
  BuildingIcon,
  CheckIcon,
  PlusIcon,
  RefreshIcon,
  TrashIcon,
  XIcon,
} from './icons';

interface OrgStructureProps {
  onChanged: () => void | Promise<void>;
  onNotify: (kind: ToastMessage['kind'], message: string, title?: string) => void;
}

interface UnitTreeItem {
  unit: OrgUnit;
  depth: number;
}

interface PositionDraft {
  unitId: string;
  name: string;
  roleCode: string;
  ratePerHour: string;
  monthlyHours: string;
  headcount: string;
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : 'Неизвестная ошибка';
}

function formatMoney(value: number): string {
  return new Intl.NumberFormat('ru-RU', {
    style: 'currency',
    currency: 'RUB',
    maximumFractionDigits: 2,
  }).format(Number.isFinite(value) ? value : 0);
}

function formatNumber(value: number, digits = 0): string {
  return new Intl.NumberFormat('ru-RU', {
    maximumFractionDigits: digits,
  }).format(Number.isFinite(value) ? value : 0);
}

function buildUnitTree(units: OrgUnit[]): UnitTreeItem[] {
  const ids = new Set(units.map((unit) => unit.id));
  const children = new Map<string | null, OrgUnit[]>();
  for (const unit of units) {
    const key = unit.parentId && ids.has(unit.parentId) ? unit.parentId : null;
    const list = children.get(key) ?? [];
    list.push(unit);
    children.set(key, list);
  }
  for (const list of children.values()) {
    list.sort(
      (a, b) => a.sortOrder - b.sortOrder || a.name.localeCompare(b.name, 'ru')
    );
  }
  const rendered = new Set<string>();
  const items: UnitTreeItem[] = [];
  const walk = (unit: OrgUnit, depth: number) => {
    if (rendered.has(unit.id)) return;
    rendered.add(unit.id);
    items.push({ unit, depth });
    for (const child of children.get(unit.id) ?? []) walk(child, depth + 1);
  };
  for (const root of children.get(null) ?? []) walk(root, 0);
  // Подстраховка от циклов/осиротевших узлов.
  for (const unit of units) {
    if (!rendered.has(unit.id)) walk(unit, 0);
  }
  return items;
}

function collectDescendants(units: OrgUnit[], rootId: string): Set<string> {
  const result = new Set<string>();
  let changed = true;
  while (changed) {
    changed = false;
    for (const unit of units) {
      if (unit.parentId && (unit.parentId === rootId || result.has(unit.parentId))) {
        if (!result.has(unit.id)) {
          result.add(unit.id);
          changed = true;
        }
      }
    }
  }
  return result;
}

export default function OrgStructure({ onChanged, onNotify }: OrgStructureProps) {
  const [org, setOrg] = useState<OrgResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  const [selectedUnitId, setSelectedUnitId] = useState<string | null>(null);
  const [newUnitName, setNewUnitName] = useState('');
  const [newUnitParentId, setNewUnitParentId] = useState('');
  const [unitNameDraft, setUnitNameDraft] = useState('');
  const [unitParentDraft, setUnitParentDraft] = useState('');
  const [unitDescDraft, setUnitDescDraft] = useState('');

  const [posDraft, setPosDraft] = useState<PositionDraft>({
    unitId: '',
    name: '',
    roleCode: '',
    ratePerHour: '',
    monthlyHours: '160',
    headcount: '1',
  });
  const [editingPositionId, setEditingPositionId] = useState<string | null>(null);
  const [editDraft, setEditDraft] = useState<PositionDraft | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await apiClient.fetchOrg();
      setOrg(data);
      setSelectedUnitId((previous) => {
        if (previous && data.units.some((unit) => unit.id === previous)) return previous;
        return data.units[0]?.id ?? null;
      });
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const units = org?.units ?? [];
  const positions = org?.positions ?? [];

  const unitTree = useMemo(() => buildUnitTree(units), [units]);
  const selectedUnit = useMemo(
    () => units.find((unit) => unit.id === selectedUnitId) ?? null,
    [units, selectedUnitId]
  );

  const unitById = useMemo(() => {
    const map = new Map<string, OrgUnit>();
    for (const unit of units) map.set(unit.id, unit);
    return map;
  }, [units]);

  const positionsPerUnit = useMemo(() => {
    const counts = new Map<string, number>();
    for (const position of positions) {
      counts.set(position.unitId, (counts.get(position.unitId) ?? 0) + 1);
    }
    return counts;
  }, [positions]);

  const unitPositions = useMemo(
    () => positions.filter((position) => position.unitId === selectedUnitId),
    [positions, selectedUnitId]
  );

  const unitParentOptions = useMemo(() => {
    if (!selectedUnit) return units;
    const blocked = collectDescendants(units, selectedUnit.id);
    blocked.add(selectedUnit.id);
    return units.filter((unit) => !blocked.has(unit.id));
  }, [units, selectedUnit]);

  useEffect(() => {
    if (!selectedUnit) {
      setUnitNameDraft('');
      setUnitParentDraft('');
      setUnitDescDraft('');
      return;
    }
    setUnitNameDraft(selectedUnit.name);
    setUnitParentDraft(selectedUnit.parentId ?? '');
    setUnitDescDraft(selectedUnit.description ?? '');
  }, [selectedUnit]);

  useEffect(() => {
    setPosDraft((previous) => {
      const nextUnitId =
        selectedUnitId && units.some((unit) => unit.id === selectedUnitId)
          ? selectedUnitId
          : units[0]?.id ?? '';
      return previous.unitId === nextUnitId ? previous : { ...previous, unitId: nextUnitId };
    });
    setEditingPositionId(null);
    setEditDraft(null);
  }, [selectedUnitId, units]);

  const afterMutation = useCallback(
    async (message: string, title: string, kind: ToastMessage['kind'] = 'success') => {
      onNotify(kind, message, title);
      await load();
      await onChanged();
    },
    [load, onChanged, onNotify]
  );

  const runAction = async (key: string, action: () => Promise<void>) => {
    setBusy(key);
    try {
      await action();
    } catch (err) {
      onNotify('error', errorMessage(err), 'Оргструктура');
    } finally {
      setBusy(null);
    }
  };

  const handleCreateUnit = () => {
    const name = newUnitName.trim();
    if (!name) {
      onNotify('warning', 'Укажите название подразделения', 'Оргструктура');
      return;
    }
    void runAction('create-unit', async () => {
      const result = await apiClient.createUnit({
        name,
        parentId: newUnitParentId || null,
      });
      setNewUnitName('');
      setSelectedUnitId(result.unit.id);
      await afterMutation(result.message, 'Подразделение создано');
    });
  };

  const handleUpdateUnit = () => {
    if (!selectedUnit) return;
    const name = unitNameDraft.trim();
    if (!name) {
      onNotify('warning', 'Название подразделения не может быть пустым', 'Оргструктура');
      return;
    }
    void runAction('update-unit', async () => {
      const result = await apiClient.updateUnit(selectedUnit.id, {
        name,
        parentId: unitParentDraft || null,
        description: unitDescDraft.trim() || null,
      });
      await afterMutation(result.message, 'Подразделение сохранено');
    });
  };

  const handleDeleteUnit = () => {
    if (!selectedUnit) return;
    const confirmed = window.confirm(
      `Удалить подразделение «${selectedUnit.name}»? Удаление возможно только без дочерних подразделений и должностей.`
    );
    if (!confirmed) return;
    void runAction('delete-unit', async () => {
      const result = await apiClient.deleteUnit(selectedUnit.id);
      setSelectedUnitId(null);
      await afterMutation(result.message, 'Подразделение удалено', 'info');
    });
  };

  const parsePositionDraft = (draft: PositionDraft) => {
    const name = draft.name.trim();
    if (!name) throw new Error('Укажите название должности');
    if (!draft.unitId) throw new Error('Выберите подразделение');
    const ratePerHour = Number(draft.ratePerHour.replace(',', '.'));
    if (!Number.isFinite(ratePerHour) || ratePerHour < 0) {
      throw new Error('Ставка должна быть неотрицательным числом');
    }
    const monthlyHours = Number(draft.monthlyHours.replace(',', '.'));
    if (!Number.isFinite(monthlyHours) || monthlyHours <= 0) {
      throw new Error('Норма часов в месяц должна быть больше нуля');
    }
    const headcount = Number(draft.headcount.replace(',', '.'));
    if (!Number.isFinite(headcount) || headcount < 1) {
      throw new Error('Количество штатных единиц должно быть не меньше 1');
    }
    return {
      unitId: draft.unitId,
      name,
      roleCode: draft.roleCode.trim(),
      ratePerHour,
      monthlyHours,
      headcount: Math.round(headcount),
    };
  };

  const handleCreatePosition = () => {
    void runAction('create-position', async () => {
      const payload = parsePositionDraft(posDraft);
      const result = await apiClient.createPosition({
        ...payload,
        roleCode: payload.roleCode || undefined,
      });
      setPosDraft((previous) => ({
        unitId: previous.unitId,
        name: '',
        roleCode: '',
        ratePerHour: '',
        monthlyHours: previous.monthlyHours || '160',
        headcount: previous.headcount || '1',
      }));
      await afterMutation(result.message, 'Должность создана');
    });
  };

  const beginEditPosition = (position: OrgPosition) => {
    setEditingPositionId(position.id);
    setEditDraft({
      unitId: position.unitId,
      name: position.name,
      roleCode: position.roleCode ?? '',
      ratePerHour: String(position.ratePerHour),
      monthlyHours: String(position.monthlyHours),
      headcount: String(position.headcount),
    });
  };

  const handleUpdatePosition = () => {
    if (!editingPositionId || !editDraft) return;
    void runAction('update-position', async () => {
      const payload = parsePositionDraft(editDraft);
      const result = await apiClient.updatePosition(editingPositionId, {
        ...payload,
        roleCode: payload.roleCode || null,
      });
      setEditingPositionId(null);
      setEditDraft(null);
      await afterMutation(result.message, 'Должность сохранена');
    });
  };

  const handleDeletePosition = (position: OrgPosition) => {
    const confirmed = window.confirm(
      `Удалить должность «${position.name}»? Назначения на эту должность в задачах процессов будут очищены.`
    );
    if (!confirmed) return;
    void runAction('delete-position', async () => {
      const result = await apiClient.deletePosition(position.id);
      const suffix =
        result.clearedAssignments > 0
          ? ` (очищено назначений в задачах: ${result.clearedAssignments})`
          : '';
      await afterMutation(`${result.message}${suffix}`, 'Должность удалена', 'info');
    });
  };

  const currentBusy = busy !== null;

  return (
    <div className="org-view">
      <div className="view-header">
        <div className="view-header-text">
          <div className="view-kicker">
            <BuildingIcon size={14} />
            BPM CBOK · главы 7 и 10
          </div>
          <h1 className="view-title">Оргструктура</h1>
          <p className="view-subtitle">
            Подразделения, должности, роли и ставки затрат. На должности ссылаются задачи
            процессов — на этих данных строится функционально-стоимостной анализ (ФСА).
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

      <div className="org-grid">
        <section className="org-panel">
          <div className="org-panel-head">
            <div className="org-panel-title">
              Подразделения <span className="count-badge">{units.length}</span>
            </div>
          </div>

          <div className="org-create-card">
            <div className="section-caption">Новое подразделение</div>
            <input
              className="input"
              type="text"
              value={newUnitName}
              maxLength={200}
              placeholder="Название, например «Отдел закупок»"
              onChange={(event) => setNewUnitName(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === 'Enter') {
                  event.preventDefault();
                  handleCreateUnit();
                }
              }}
            />
            <select
              className="select"
              value={newUnitParentId}
              onChange={(event) => setNewUnitParentId(event.target.value)}
              aria-label="Родительское подразделение"
            >
              <option value="">Корневое подразделение</option>
              {units.map((unit) => (
                <option key={unit.id} value={unit.id}>
                  {unitDepthLabel(unit, unitById)}
                </option>
              ))}
            </select>
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={handleCreateUnit}
              disabled={currentBusy || !newUnitName.trim()}
            >
              <PlusIcon size={14} />
              Добавить подразделение
            </button>
          </div>

          <div className="org-tree">
            {loading && units.length === 0 && (
              <div className="registry-empty">Загрузка оргструктуры…</div>
            )}
            {!loading && units.length === 0 && (
              <div className="registry-empty">
                Подразделений пока нет. Создайте первое подразделение, чтобы добавить должности
                и ставки.
              </div>
            )}
            {unitTree.map(({ unit, depth }) => {
              const active = unit.id === selectedUnitId;
              const count = positionsPerUnit.get(unit.id) ?? 0;
              return (
                <button
                  key={unit.id}
                  type="button"
                  className={`org-tree-item ${active ? 'is-selected' : ''}`}
                  style={{ paddingLeft: 12 + depth * 20 }}
                  onClick={() => setSelectedUnitId(unit.id)}
                  title={unit.description || unit.name}
                >
                  <span className="org-tree-branch">{depth > 0 ? '└' : '•'}</span>
                  <span className="org-tree-name">{unit.name}</span>
                  {count > 0 && <span className="badge-soft">{count} должн.</span>}
                </button>
              );
            })}
          </div>

          {selectedUnit && (
            <div className="org-unit-editor">
              <div className="section-caption">Выбранное подразделение</div>
              <label className="field">
                <span className="field-label">Название</span>
                <input
                  className="input"
                  type="text"
                  value={unitNameDraft}
                  maxLength={200}
                  onChange={(event) => setUnitNameDraft(event.target.value)}
                />
              </label>
              <label className="field">
                <span className="field-label">Родительское подразделение</span>
                <select
                  className="select"
                  value={unitParentDraft}
                  onChange={(event) => setUnitParentDraft(event.target.value)}
                >
                  <option value="">Корневое подразделение</option>
                  {unitParentOptions.map((unit) => (
                    <option key={unit.id} value={unit.id}>
                      {unitDepthLabel(unit, unitById)}
                    </option>
                  ))}
                </select>
              </label>
              <label className="field">
                <span className="field-label">Описание</span>
                <input
                  className="input"
                  type="text"
                  value={unitDescDraft}
                  maxLength={400}
                  placeholder="Зона ответственности подразделения"
                  onChange={(event) => setUnitDescDraft(event.target.value)}
                />
              </label>
              <div className="org-unit-actions">
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={handleUpdateUnit}
                  disabled={currentBusy}
                >
                  <CheckIcon size={14} />
                  Сохранить
                </button>
                <button
                  type="button"
                  className="btn btn-danger-soft btn-sm"
                  onClick={handleDeleteUnit}
                  disabled={currentBusy}
                >
                  <TrashIcon size={14} />
                  Удалить
                </button>
              </div>
            </div>
          )}
        </section>

        <section className="org-panel org-panel-positions">
          <div className="org-panel-head">
            <div className="org-panel-title">
              Должности и ставки{' '}
              <span className="count-badge">{selectedUnit ? unitPositions.length : positions.length}</span>
            </div>
            <span className="org-panel-hint">
              {selectedUnit ? `Подразделение: ${selectedUnit.name}` : 'Все должности'}
            </span>
          </div>

          {units.length === 0 ? (
            <div className="registry-empty registry-empty-large">
              Сначала создайте подразделение слева — должности и ставки привязываются к
              подразделениям.
            </div>
          ) : (
            <div className="org-positions-scroll">
              <div className="org-position-form">
                <div className="section-caption">Новая должность</div>
                <div className="org-form-grid">
                  <label className="field">
                    <span className="field-label">Подразделение</span>
                    <select
                      className="select"
                      value={posDraft.unitId}
                      onChange={(event) =>
                        setPosDraft((previous) => ({ ...previous, unitId: event.target.value }))
                      }
                    >
                      {units.map((unit) => (
                        <option key={unit.id} value={unit.id}>
                          {unitDepthLabel(unit, unitById)}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label className="field">
                    <span className="field-label">Название должности</span>
                    <input
                      className="input"
                      type="text"
                      value={posDraft.name}
                      maxLength={200}
                      placeholder="Например: Менеджер по закупкам"
                      onChange={(event) =>
                        setPosDraft((previous) => ({ ...previous, name: event.target.value }))
                      }
                    />
                  </label>
                  <label className="field">
                    <span className="field-label">Код роли</span>
                    <input
                      className="input"
                      type="text"
                      value={posDraft.roleCode}
                      maxLength={80}
                      placeholder="Совпадает с role в задаче"
                      onChange={(event) =>
                        setPosDraft((previous) => ({ ...previous, roleCode: event.target.value }))
                      }
                    />
                  </label>
                  <label className="field">
                    <span className="field-label">Ставка, ₽/час</span>
                    <input
                      className="input"
                      type="number"
                      min={0}
                      step="0.01"
                      value={posDraft.ratePerHour}
                      placeholder="800"
                      onChange={(event) =>
                        setPosDraft((previous) => ({
                          ...previous,
                          ratePerHour: event.target.value,
                        }))
                      }
                    />
                  </label>
                  <label className="field">
                    <span className="field-label">Норма, ч/мес</span>
                    <input
                      className="input"
                      type="number"
                      min={1}
                      step="0.5"
                      value={posDraft.monthlyHours}
                      onChange={(event) =>
                        setPosDraft((previous) => ({
                          ...previous,
                          monthlyHours: event.target.value,
                        }))
                      }
                    />
                  </label>
                  <label className="field">
                    <span className="field-label">Штат, чел.</span>
                    <input
                      className="input"
                      type="number"
                      min={1}
                      step={1}
                      value={posDraft.headcount}
                      onChange={(event) =>
                        setPosDraft((previous) => ({
                          ...previous,
                          headcount: event.target.value,
                        }))
                      }
                    />
                  </label>
                </div>
                <div className="org-form-actions">
                  <button
                    type="button"
                    className="btn btn-primary btn-sm"
                    onClick={handleCreatePosition}
                    disabled={currentBusy || !posDraft.name.trim() || !posDraft.unitId}
                  >
                    <PlusIcon size={14} />
                    Добавить должность
                  </button>
                  <span className="field-hint">
                    Код роли позволяет автоматически сопоставлять задачу с должностью по полю
                    «Роль» в инспекторе.
                  </span>
                </div>
              </div>

              <div className="org-position-list">
                {unitPositions.length === 0 && (
                  <div className="registry-empty">
                    В этом подразделении пока нет должностей. Добавьте первую — например, с
                    кодом роли, совпадающим с ролью задачи.
                  </div>
                )}
                {unitPositions.map((position) => {
                  const editing = editingPositionId === position.id && editDraft !== null;
                  if (editing && editDraft) {
                    return (
                      <div key={position.id} className="org-position-card is-editing">
                        <div className="org-form-grid">
                          <label className="field">
                            <span className="field-label">Название</span>
                            <input
                              className="input"
                              type="text"
                              value={editDraft.name}
                              maxLength={200}
                              onChange={(event) =>
                                setEditDraft({ ...editDraft, name: event.target.value })
                              }
                            />
                          </label>
                          <label className="field">
                            <span className="field-label">Код роли</span>
                            <input
                              className="input"
                              type="text"
                              value={editDraft.roleCode}
                              maxLength={80}
                              onChange={(event) =>
                                setEditDraft({ ...editDraft, roleCode: event.target.value })
                              }
                            />
                          </label>
                          <label className="field">
                            <span className="field-label">Ставка, ₽/час</span>
                            <input
                              className="input"
                              type="number"
                              min={0}
                              step="0.01"
                              value={editDraft.ratePerHour}
                              onChange={(event) =>
                                setEditDraft({ ...editDraft, ratePerHour: event.target.value })
                              }
                            />
                          </label>
                          <label className="field">
                            <span className="field-label">Норма, ч/мес</span>
                            <input
                              className="input"
                              type="number"
                              min={1}
                              step="0.5"
                              value={editDraft.monthlyHours}
                              onChange={(event) =>
                                setEditDraft({ ...editDraft, monthlyHours: event.target.value })
                              }
                            />
                          </label>
                          <label className="field">
                            <span className="field-label">Штат, чел.</span>
                            <input
                              className="input"
                              type="number"
                              min={1}
                              step={1}
                              value={editDraft.headcount}
                              onChange={(event) =>
                                setEditDraft({ ...editDraft, headcount: event.target.value })
                              }
                            />
                          </label>
                          <label className="field">
                            <span className="field-label">Подразделение</span>
                            <select
                              className="select"
                              value={editDraft.unitId}
                              onChange={(event) =>
                                setEditDraft({ ...editDraft, unitId: event.target.value })
                              }
                            >
                              {units.map((unit) => (
                                <option key={unit.id} value={unit.id}>
                                  {unitDepthLabel(unit, unitById)}
                                </option>
                              ))}
                            </select>
                          </label>
                        </div>
                        <div className="org-position-actions">
                          <button
                            type="button"
                            className="btn btn-primary btn-sm"
                            onClick={handleUpdatePosition}
                            disabled={currentBusy}
                          >
                            <CheckIcon size={14} />
                            Сохранить
                          </button>
                          <button
                            type="button"
                            className="btn btn-secondary btn-sm"
                            onClick={() => {
                              setEditingPositionId(null);
                              setEditDraft(null);
                            }}
                            disabled={currentBusy}
                          >
                            <XIcon size={14} />
                            Отмена
                          </button>
                        </div>
                      </div>
                    );
                  }
                  return (
                    <div key={position.id} className="org-position-card">
                      <div className="org-position-main">
                        <div className="org-position-name">{position.name}</div>
                        <div className="org-position-meta">
                          {position.roleCode && (
                            <span className="tag tag-indigo">роль: {position.roleCode}</span>
                          )}
                          <span className="tag tag-neutral">
                            {formatMoney(position.ratePerHour)}/час
                          </span>
                          <span className="tag tag-neutral">
                            {formatNumber(position.monthlyHours, 1)} ч/мес
                          </span>
                          <span className="tag tag-neutral">
                            штат: {position.headcount}
                          </span>
                        </div>
                        {position.description && (
                          <div className="org-position-desc">{position.description}</div>
                        )}
                      </div>
                      <div className="org-position-actions">
                        <button
                          type="button"
                          className="btn btn-secondary btn-sm"
                          onClick={() => beginEditPosition(position)}
                          disabled={currentBusy}
                        >
                          Изменить
                        </button>
                        <button
                          type="button"
                          className="btn btn-danger-soft btn-sm"
                          onClick={() => handleDeletePosition(position)}
                          disabled={currentBusy}
                        >
                          <TrashIcon size={14} />
                          Удалить
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </section>
      </div>
    </div>
  );
}

function unitDepthLabel(unit: OrgUnit, unitById: Map<string, OrgUnit>): string {
  const names: string[] = [unit.name];
  const seen = new Set<string>([unit.id]);
  let current = unit;
  while (current.parentId && unitById.has(current.parentId) && !seen.has(current.parentId)) {
    const parent = unitById.get(current.parentId);
    if (!parent) break;
    seen.add(parent.id);
    names.unshift(parent.name);
    current = parent;
  }
  return names.join(' / ');
}
