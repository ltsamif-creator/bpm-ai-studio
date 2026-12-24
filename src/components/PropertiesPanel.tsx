interface PropertiesPanelProps {
  elements: Array<{ id: string; name: string; elementType: string; properties?: Record<string, unknown> }>;
  flows: Array<{ id: string; sourceId: string; targetId: string }>;
  selectedElementId: string | null;
  onDelete: () => void;
}

export default function PropertiesPanel({
  elements,
  flows,
  selectedElementId,
  onDelete,
}: PropertiesPanelProps) {
  const element = selectedElementId ? elements.find((e) => e.id === selectedElementId) : null;
  const connectedFlows = selectedElementId
    ? flows.filter((f) => f.sourceId === selectedElementId || f.targetId === selectedElementId)
    : [];

  return (
    <div className="properties-panel">
      <h2>Свойства</h2>
      {!element ? (
        <div className="empty-state">
          Выберите элемент на холсте, чтобы просмотреть его свойства.
        </div>
      ) : (
        <>
          <div className="property-group">
            <h3>{element.name}</h3>
            <div className="property-row">
              <label>Тип:</label>
              <span className="property-value">{element.elementType}</span>
            </div>
            <div className="property-row">
              <label>ID:</label>
              <span className="property-value">{element.id}</span>
            </div>
            <div className="property-row">
              <label>Связанных потоков:</label>
              <span className="property-value">{connectedFlows.length}</span>
            </div>
            {element.properties && Object.keys(element.properties).length > 0 && (
              <div className="property-group">
                <h4>Дополнительные свойства</h4>
                {Object.entries(element.properties).map(([key, value]) => (
                  <div key={key} className="property-row">
                    <label>{key}:</label>
                    <span className="property-value">{String(value)}</span>
                  </div>
                ))}
              </div>
            )}
          </div>
          <div className="property-group">
            <h3>Потоки элемента</h3>
            {connectedFlows.length === 0 ? (
              <span className="empty-state">Нет подключённых потоков</span>
            ) : (
              <ul>
                {connectedFlows.map((f) => (
                  <li key={f.id}>
                    {f.sourceId === selectedElementId ? '→ ' : '← '} {f.targetId}
                  </li>
                ))}
              </ul>
            )}
          </div>
          <button
            className="btn btn-secondary"
            onClick={onDelete}
            style={{ width: '100%', marginTop: '1rem' }}
          >
            Удалить элемент
          </button>
        </>
      )}
    </div>
  );
}
