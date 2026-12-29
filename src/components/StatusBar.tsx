import { MCP_DISPLAY_ENDPOINT } from '../mcp_client';
import { RefreshIcon } from './icons';

interface StatusBarProps {
  isConnected: boolean;
  isChecking: boolean;
  diagramName: string;
  diagramId: string | null;
  diagramType?: string;
  elementCount: number;
  flowCount: number;
  selectedLabel?: string | null;
  stale?: boolean;
  onRecheck: () => void;
}

export default function StatusBar({
  isConnected,
  isChecking,
  diagramName,
  diagramId,
  diagramType = 'bpmn',
  elementCount,
  flowCount,
  selectedLabel,
  stale = false,
  onRecheck,
}: StatusBarProps) {
  const status = isChecking ? 'checking' : isConnected ? 'online' : 'offline';
  const statusText = isChecking
    ? 'Проверка MCP-сервера…'
    : isConnected
      ? 'MCP-сервер онлайн'
      : 'MCP-сервер офлайн';

  return (
    <div className="status-bar">
      <div className={`status-item status-${status}`} title="Встроенный MCP-сервер (Streamable HTTP)">
        <span className={`status-dot ${status}`} />
        <span>{statusText}</span>
        {!isConnected && !isChecking && (
          <button type="button" className="status-retry" onClick={onRecheck}>
            <RefreshIcon size={12} />
            Проверить
          </button>
        )}
      </div>

      <span className="status-sep" />

      {diagramId ? (
        <>
          <div className="status-item status-diagram" title={`ID диаграммы: ${diagramId}`}>
            <span className="status-label">Диаграмма:</span>
            <span className="status-value">{diagramName || 'Без названия'}</span>
          </div>
          <span className="status-sep" />
          {diagramType === 'idef0' ? (
            <div className="status-item">
              Тип: <strong>IDEF0 · A0</strong>
            </div>
          ) : (
            <>
              <div className="status-item">
                Элементов: <strong>{elementCount}</strong>
              </div>
              <div className="status-item">
                Потоков: <strong>{flowCount}</strong>
              </div>
            </>
          )}
          {selectedLabel && (
            <>
              <span className="status-sep" />
              <div className="status-item status-selection" title="Выбранный элемент">
                Выбрано: <span className="status-value">{selectedLabel}</span>
              </div>
            </>
          )}
        </>
      ) : (
        <div className="status-item status-muted">Процесс не создан — начните с кнопки «Создать»</div>
      )}

      <div className="status-spacer" />

      {stale && <span className="status-badge warning">Отчёт устарел</span>}
      <div className="status-item status-local" title="Все данные хранятся локально">
        <span className="status-local-dot" />
        Локальное хранилище (SQLite)
      </div>
      <span className="status-sep status-sep-end" />
      <code className="status-endpoint" title="Адрес локального MCP-сервера (Streamable HTTP)">
        {MCP_DISPLAY_ENDPOINT}
      </code>
    </div>
  );
}
