interface StatusBarProps {
  isConnected: boolean;
  isChecking: boolean;
  diagramId: string | null;
  processId: string | null;
  elementCount: number;
  flowCount: number;
  error: string | null;
}

export default function StatusBar({
  isConnected,
  isChecking,
  diagramId,
  processId,
  elementCount,
  flowCount,
  error,
}: StatusBarProps) {
  return (
    <div className="status-bar">
      <div className="status-item">
        <span className={`indicator ${isConnected ? 'online' : 'offline'}`}></span>
        {isChecking ? 'Проверка соединения...' : isConnected ? 'MCP-сервер: онлайн' : 'MCP-сервер: офлайн'}
      </div>
      <div className="status-item">
        Диаграмма: {diagramId || '—'}
      </div>
      <div className="status-item">
        Процесс: {processId || '—'}
      </div>
      <div className="status-item">
        Элементы: {elementCount} | Потоки: {flowCount}
      </div>
      {error && (
        <div className="status-error">{error}</div>
      )}
    </div>
  );
}
