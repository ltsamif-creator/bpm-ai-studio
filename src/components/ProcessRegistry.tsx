import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  apiClient,
  type ProcessEdge,
  type ProcessInfo,
  type ProcessRegistryResponse,
} from '../api';
import type { ToastMessage } from '../types';
import {
  AlertCircleIcon,
  ArrowRightIcon,
  FolderIcon,
  PlusIcon,
  RefreshIcon,
  SearchIcon,
  SitemapIcon,
  TrashIcon,
} from './icons';

interface ProcessRegistryProps {
  currentDiagramId: string | null;
  onOpenProcess: (diagramId: string) => void | Promise<void>;
  onCreateProcess: () => void;
  onChanged: () => void | Promise<void>;
  onNotify: (kind: ToastMessage['kind'], message: string, title?: string) => void;
}

interface TreeItem {
  process: ProcessInfo;
  depth: number;
  via?: ProcessEdge;
}

function formatDate(value: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value || '—';
  return date.toLocaleString('ru-RU', {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : 'Неизвестная ошибка';
}

export default function ProcessRegistry({
  currentDiagramId,
  onOpenProcess,
  onCreateProcess,
  onChanged,
  onNotify,
}: ProcessRegistryProps) {
  const [registry, setRegistry] = useState<ProcessRegistryResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState('');
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [renameValue, setRenameValue] = useState('');
  const [linkChildId, setLinkChildId] = useState('');
  const [newChildName, setNewChildName] = useState('');

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await apiClient.fetchProcesses();
      setRegistry(data);
      setSelectedId((previous) => {
        if (previous && data.processes.some((item) => item.diagramId === previous)) {
          return previous;
        }
        if (
          currentDiagramId &&
          data.processes.some((item) => item.diagramId === currentDiagramId)
        ) {
          return currentDiagramId;
        }
        return data.processes[0]?.diagramId ?? null;
      });
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, [currentDiagramId]);

  useEffect(() => {
    void load();
  }, [load]);

  const processes = registry?.processes ?? [];
  const edges = registry?.edges ?? [];

  const processById = useMemo(() => {
    const map = new Map<string, ProcessInfo>();
    for (const process of processes) map.set(process.diagramId, process);
    return map;
  }, [processes]);

  const selected = selectedId ? processById.get(selectedId) ?? null : null;

  useEffect(() => {
    setRenameValue(selected?.name ?? '');
    setLinkChildId('');
    setNewChildName('');
    setActionError(null);
  }, [selectedId, selected?.name]);

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return processes;
    return processes.filter((process) => {
      return (
        process.name.toLowerCase().includes(needle) ||
        process.diagramId.toLowerCase().includes(needle) ||
        process.type.toLowerCase().includes(needle)
      );
    });
  }, [processes, query]);

  const tree = useMemo<TreeItem[]>(() => {
    if (!registry) return [];
    const byId = new Map<string, ProcessInfo>();
    for (const process of registry.processes) byId.set(process.diagramId, process);
    const childrenByParent = new Map<string, ProcessEdge[]>();
    for (const edge of registry.edges) {
      if (!byId.has(edge.parentDiagramId) || !byId.has(edge.childDiagramId)) continue;
      const list = childrenByParent.get(edge.parentDiagramId) ?? [];
      list.push(edge);
      childrenByParent.set(edge.parentDiagramId, list);
    }
    const parentLinked = new Set(registry.edges.map((edge) => edge.childDiagramId));
    const roots = registry.processes
      .filter((process) => !parentLinked.has(process.diagramId))
      .slice()
      .sort((a, b) => a.name.localeCompare(b.name, 'ru'));

    const rendered = new Set<string>();
    const items: TreeItem[] = [];
    const walk = (diagramId: string, depth: number, via: ProcessEdge | undefined, path: Set<string>) => {
      if (path.has(diagramId) || rendered.has(diagramId)) return;
      const process = byId.get(diagramId);
      if (!process) return;
      rendered.add(diagramId);
      items.push({ process, depth, via });
      const nextPath = new Set(path);
      nextPath.add(diagramId);
      const kids = (childrenByParent.get(diagramId) ?? [])
        .slice()
        .sort((a, b) =>
          (byId.get(a.childDiagramId)?.name ?? '').localeCompare(
            byId.get(b.childDiagramId)?.name ?? '',
            'ru'
          )
        );
      for (const edge of kids) {
        walk(edge.childDiagramId, depth + 1, edge, nextPath);
      }
    };

    for (const root of roots) walk(root.diagramId, 0, undefined, new Set());
    for (const process of registry.processes) {
      if (!rendered.has(process.diagramId)) walk(process.diagramId, 0, undefined, new Set());
    }
    return items;
  }, [registry]);

  const parentLinks = useMemo(
    () => (selected ? edges.filter((edge) => edge.childDiagramId === selected.diagramId) : []),
    [edges, selected]
  );
  const childLinks = useMemo(
    () => (selected ? edges.filter((edge) => edge.parentDiagramId === selected.diagramId) : []),
    [edges, selected]
  );

  const linkCandidates = useMemo(() => {
    if (!selected) return [];
    const existing = new Set(childLinks.map((edge) => edge.childDiagramId));
    return processes.filter(
      (process) => process.diagramId !== selected.diagramId && !existing.has(process.diagramId)
    );
  }, [processes, selected, childLinks]);

  const afterMutation = useCallback(
    async (message: string, kind: ToastMessage['kind'] = 'success', title?: string) => {
      onNotify(kind, message, title);
      await load();
      await onChanged();
    },
    [load, onChanged, onNotify]
  );

  const handleRename = async () => {
    if (!selected) return;
    const name = renameValue.trim();
    if (!name) {
      setActionError('Название процесса не может быть пустым');
      return;
    }
    setBusyAction('rename');
    setActionError(null);
    try {
      const result = await apiClient.renameProcess(selected.diagramId, name);
      setSelectedId(selected.diagramId);
      await afterMutation(result.message, 'success', 'Реестр процессов');
    } catch (err) {
      const message = errorMessage(err);
      setActionError(message);
      onNotify('error', message, 'Не удалось переименовать');
    } finally {
      setBusyAction(null);
    }
  };

  const handleDelete = async () => {
    if (!selected) return;
    const confirmed = window.confirm(
      `Удалить процесс «${selected.name}»? Его элементы, потоки, отчёты анализа и параметры ФСА будут удалены, а ссылки на него в других процессах будут очищены.`
    );
    if (!confirmed) return;
    setBusyAction('delete');
    setActionError(null);
    try {
      const result = await apiClient.deleteProcess(selected.diagramId);
      setSelectedId(null);
      await afterMutation(result.message, 'info', 'Реестр процессов');
    } catch (err) {
      const message = errorMessage(err);
      setActionError(message);
      onNotify('error', message, 'Не удалось удалить');
    } finally {
      setBusyAction(null);
    }
  };

  const handleAttachExisting = async () => {
    if (!selected || !linkChildId) return;
    setBusyAction('attach');
    setActionError(null);
    try {
      const result = await apiClient.addChildProcess(selected.diagramId, {
        childDiagramId: linkChildId,
      });
      setLinkChildId('');
      await afterMutation(result.message, 'success', 'Структура процессов');
    } catch (err) {
      const message = errorMessage(err);
      setActionError(message);
      onNotify('error', message, 'Не удалось включить процесс');
    } finally {
      setBusyAction(null);
    }
  };

  const handleCreateChild = async () => {
    if (!selected) return;
    const name = newChildName.trim();
    if (!name) {
      setActionError('Укажите название нового дочернего процесса');
      return;
    }
    setBusyAction('create-child');
    setActionError(null);
    try {
      const result = await apiClient.addChildProcess(selected.diagramId, { name });
      setNewChildName('');
      await afterMutation(result.message, 'success', 'Структура процессов');
    } catch (err) {
      const message = errorMessage(err);
      setActionError(message);
      onNotify('error', message, 'Не удалось создать дочерний процесс');
    } finally {
      setBusyAction(null);
    }
  };

  const busy = busyAction !== null;

  return (
    <div className="registry-view">
      <div className="view-header">
        <div className="view-header-text">
          <div className="view-kicker">
            <SitemapIcon size={14} />
            BPMN 2.0 · процессный репозиторий
          </div>
          <h1 className="view-title">Реестр процессов</h1>
          <p className="view-subtitle">
            Находите и открывайте процессы, объединяйте их в сложную структуру через вызовы
            (Call Activity) — иерархия используется в ФСА и анализе.
          </p>
        </div>
        <div className="view-header-actions">
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={() => {
              void load();
              void onChanged();
            }}
            disabled={loading || busy}
          >
            <RefreshIcon size={15} />
            Обновить
          </button>
          <button type="button" className="btn btn-primary btn-sm" onClick={onCreateProcess}>
            <PlusIcon size={15} />
            Новый процесс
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

      <div className="registry-grid">
        <section className="registry-panel">
          <div className="registry-panel-head">
            <div className="registry-panel-title">
              <FolderIcon size={16} />
              Процессы <span className="count-badge">{processes.length}</span>
            </div>
          </div>
          <div className="registry-search">
            <SearchIcon size={15} />
            <input
              className="input registry-search-input"
              type="search"
              placeholder="Поиск по названию или ID…"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
            />
          </div>
          <div className="registry-list">
            {loading && processes.length === 0 && (
              <div className="registry-empty">Загрузка процессов…</div>
            )}
            {!loading && processes.length === 0 && (
              <div className="registry-empty">
                Процессов пока нет. Создайте первый процесс или импортируйте BPMN 2.0 XML.
              </div>
            )}
            {!loading && processes.length > 0 && filtered.length === 0 && (
              <div className="registry-empty">Ничего не найдено по запросу «{query}».</div>
            )}
            {filtered.map((process) => {
              const active = process.diagramId === selectedId;
              const isCurrent = process.diagramId === currentDiagramId;
              return (
                <button
                  key={process.diagramId}
                  type="button"
                  className={`registry-card ${active ? 'is-selected' : ''} ${
                    isCurrent ? 'is-current' : ''
                  }`}
                  onClick={() => setSelectedId(process.diagramId)}
                  onDoubleClick={() => {
                    void onOpenProcess(process.diagramId);
                  }}
                  title="Выберите процесс; двойной клик — открыть на холсте"
                >
                  <div className="registry-card-top">
                    <span className="registry-card-name">{process.name}</span>
                    {isCurrent && <span className="tag tag-indigo">открыт</span>}
                  </div>
                  <div className="registry-card-meta">
                    {process.type === 'idef0' ? (
                      <span>IDEF0 · A0 (ICOM)</span>
                    ) : (
                      <>
                        <span>задач: {process.taskCount}</span>
                        <span>элементов: {process.elementCount}</span>
                        <span>потоков: {process.flowCount}</span>
                      </>
                    )}
                    {process.childCount > 0 && <span>вызовов: {process.childCount}</span>}
                  </div>
                </button>
              );
            })}
          </div>
        </section>

        <section className="registry-panel">
          <div className="registry-panel-head">
            <div className="registry-panel-title">
              <SitemapIcon size={16} />
              Структура вызовов
            </div>
            <span className="registry-panel-hint">
              {edges.length > 0 ? `связей: ${edges.length}` : 'плоская структура'}
            </span>
          </div>
          <div className="registry-tree">
            {tree.length === 0 && !loading && (
              <div className="registry-empty">Добавьте процессы, чтобы построить структуру.</div>
            )}
            {tree.map(({ process, depth, via }) => {
              const active = process.diagramId === selectedId;
              const isCurrent = process.diagramId === currentDiagramId;
              return (
                <div
                  key={`${via?.elementId ?? 'root'}-${process.diagramId}`}
                  className="registry-tree-row"
                  style={{ paddingLeft: 10 + depth * 22 }}
                >
                  {depth > 0 && <span className="registry-tree-branch">└</span>}
                  <button
                    type="button"
                    className={`registry-tree-item ${active ? 'is-selected' : ''} ${
                      isCurrent ? 'is-current' : ''
                    }`}
                    onClick={() => setSelectedId(process.diagramId)}
                    onDoubleClick={() => {
                      void onOpenProcess(process.diagramId);
                    }}
                    title={via ? `Вызов: ${via.elementName || via.elementType}` : 'Корневой процесс'}
                  >
                    <span className="registry-tree-icon">
                      {process.childCount > 0 ? (
                        <SitemapIcon size={15} />
                      ) : (
                        <FolderIcon size={15} />
                      )}
                    </span>
                    <span className="registry-tree-text">
                      <span className="registry-tree-name">{process.name}</span>
                      {via && (
                        <span className="registry-tree-via">
                          вызов «{via.elementName || 'Вызов процесса'}»
                        </span>
                      )}
                    </span>
                    <span className="registry-tree-badges">
                      {process.type === 'idef0' ? (
                        <span className="badge-soft">IDEF0</span>
                      ) : (
                        <span className="badge-soft">{process.taskCount} задач</span>
                      )}
                      {process.childCount > 0 && (
                        <span className="badge-soft">{process.childCount} доч.</span>
                      )}
                    </span>
                  </button>
                </div>
              );
            })}
          </div>
        </section>

        <section className="registry-panel registry-detail">
          <div className="registry-panel-head">
            <div className="registry-panel-title">Карточка процесса</div>
          </div>
          {!selected ? (
            <div className="registry-empty registry-empty-large">
              Выберите процесс слева или в структуре вызовов, чтобы открыть его, переименовать,
              включить дочерние процессы или удалить.
            </div>
          ) : (
            <div className="registry-detail-scroll">
              <div className="registry-detail-head">
                <div className="registry-detail-name">{selected.name}</div>
                <div className="registry-detail-id" title={selected.diagramId}>
                  ID: {selected.diagramId}
                </div>
              </div>

              <div className="registry-detail-actions">
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={() => {
                    void onOpenProcess(selected.diagramId);
                  }}
                >
                  <ArrowRightIcon size={15} />
                  Открыть на холсте
                </button>
              </div>

              <div className="registry-stats">
                <div className="registry-stat">
                  <span className="registry-stat-value">{selected.taskCount}</span>
                  <span className="registry-stat-label">задач</span>
                </div>
                <div className="registry-stat">
                  <span className="registry-stat-value">{selected.elementCount}</span>
                  <span className="registry-stat-label">элементов</span>
                </div>
                <div className="registry-stat">
                  <span className="registry-stat-value">{selected.flowCount}</span>
                  <span className="registry-stat-label">потоков</span>
                </div>
                <div className="registry-stat">
                  <span className="registry-stat-value">{selected.childCount}</span>
                  <span className="registry-stat-label">дочерних</span>
                </div>
              </div>

              <div className="registry-detail-meta">
                <span>
                  Тип: {selected.type === 'idef0' ? 'IDEF0 · A0' : selected.type === 'bpmn' ? 'BPMN 2.0' : selected.type}
                </span>
                <span>Обновлён: {formatDate(selected.updatedAt)}</span>
              </div>

              {actionError && (
                <div className="form-error registry-action-error">{actionError}</div>
              )}

              <div className="registry-detail-section">
                <div className="section-caption">Переименовать</div>
                <div className="registry-inline-form">
                  <input
                    className="input"
                    type="text"
                    value={renameValue}
                    maxLength={200}
                    onChange={(event) => setRenameValue(event.target.value)}
                    onKeyDown={(event) => {
                      if (event.key === 'Enter') {
                        event.preventDefault();
                        void handleRename();
                      }
                    }}
                    placeholder="Название процесса"
                  />
                  <button
                    type="button"
                    className="btn btn-secondary btn-sm"
                    onClick={() => {
                      void handleRename();
                    }}
                    disabled={busy || renameValue.trim() === selected.name}
                  >
                    Сохранить
                  </button>
                </div>
              </div>

              <div className="registry-detail-section">
                <div className="section-caption">
                  Родительские процессы <span className="count-badge">{parentLinks.length}</span>
                </div>
                {parentLinks.length === 0 ? (
                  <div className="muted-note">Корневой процесс — не вызывается из других.</div>
                ) : (
                  <div className="registry-link-list">
                    {parentLinks.map((edge) => {
                      const parent = processById.get(edge.parentDiagramId);
                      return (
                        <button
                          key={edge.elementId}
                          type="button"
                          className="registry-link-item"
                          onClick={() => setSelectedId(edge.parentDiagramId)}
                        >
                          <span>{parent?.name ?? edge.parentDiagramId}</span>
                          <span className="registry-link-note">
                            «{edge.elementName || 'Вызов процесса'}»
                          </span>
                        </button>
                      );
                    })}
                  </div>
                )}
              </div>

              <div className="registry-detail-section">
                <div className="section-caption">
                  Дочерние процессы <span className="count-badge">{childLinks.length}</span>
                </div>
                {childLinks.length === 0 ? (
                  <div className="muted-note">
                    Вызовов пока нет. Включите существующий процесс или создайте новый — на
                    диаграмме появится элемент «Вызов процесса».
                  </div>
                ) : (
                  <div className="registry-link-list">
                    {childLinks.map((edge) => {
                      const child = processById.get(edge.childDiagramId);
                      return (
                        <button
                          key={edge.elementId}
                          type="button"
                          className="registry-link-item"
                          onClick={() => setSelectedId(edge.childDiagramId)}
                        >
                          <span>{child?.name ?? edge.childDiagramId}</span>
                          <span className="registry-link-note">
                            шаг «{edge.elementName || 'Вызов процесса'}»
                          </span>
                        </button>
                      );
                    })}
                  </div>
                )}

                <div className="registry-attach-block">
                  <div className="registry-attach-label">Включить существующий процесс</div>
                  <div className="registry-inline-form">
                    <select
                      className="select"
                      value={linkChildId}
                      onChange={(event) => setLinkChildId(event.target.value)}
                      disabled={linkCandidates.length === 0}
                    >
                      <option value="">
                        {linkCandidates.length === 0
                          ? 'Нет доступных процессов'
                          : 'Выберите процесс…'}
                      </option>
                      {linkCandidates.map((process) => (
                        <option key={process.diagramId} value={process.diagramId}>
                          {process.name}
                        </option>
                      ))}
                    </select>
                    <button
                      type="button"
                      className="btn btn-secondary btn-sm"
                      onClick={() => {
                        void handleAttachExisting();
                      }}
                      disabled={busy || !linkChildId}
                    >
                      Включить
                    </button>
                  </div>
                  <div className="field-hint">
                    Добавит Call Activity со ссылкой на выбранный процесс. Циклы вызовов
                    запрещены.
                  </div>
                </div>

                <div className="registry-attach-block">
                  <div className="registry-attach-label">Создать дочерний процесс</div>
                  <div className="registry-inline-form">
                    <input
                      className="input"
                      type="text"
                      value={newChildName}
                      maxLength={200}
                      onChange={(event) => setNewChildName(event.target.value)}
                      onKeyDown={(event) => {
                        if (event.key === 'Enter') {
                          event.preventDefault();
                          void handleCreateChild();
                        }
                      }}
                      placeholder="Например: Согласование бюджета"
                    />
                    <button
                      type="button"
                      className="btn btn-primary btn-sm"
                      onClick={() => {
                        void handleCreateChild();
                      }}
                      disabled={busy || !newChildName.trim()}
                    >
                      <PlusIcon size={14} />
                      Создать
                    </button>
                  </div>
                </div>
              </div>

              <div className="registry-detail-section registry-danger-zone">
                <div className="section-caption">Удаление</div>
                <button
                  type="button"
                  className="btn btn-danger-soft btn-sm"
                  onClick={() => {
                    void handleDelete();
                  }}
                  disabled={busy}
                >
                  <TrashIcon size={15} />
                  Удалить процесс
                </button>
                <div className="field-hint">
                  Процесс и его данные удаляются из локальной базы без возможности
                  восстановления.
                </div>
              </div>
            </div>
          )}
        </section>
      </div>
    </div>
  );
}
