import { useState, useEffect, useCallback } from 'react';
import { useDiagramStore } from './stores/diagram';
import { mcpClient } from './mcp_client';
import Canvas from './components/Canvas';
import Toolbar from './components/Toolbar';
import PropertiesPanel from './components/PropertiesPanel';
import StatusBar from './components/StatusBar';
import KnowledgePanel from './components/KnowledgePanel';

type ViewMode = 'canvas' | 'knowledge';

export default function App() {
  const [isConnected, setIsConnected] = useState(false);
  const [isChecking, setIsChecking] = useState(true);
  const [viewMode, setViewMode] = useState<ViewMode>('canvas');
  const [selectedElementId, setSelectedElementId] = useState<string | null>(null);
  const {
    diagramId,
    processId,
    name,
    elements,
    flows,
    isLoading,
    error,
    setDiagram,
    addElement,
    updateElement,
    deleteElement,
    removeFlowsForElement,
    setLoading,
    setError,
  } = useDiagramStore();

  useEffect(() => {
    const checkConnection = async () => {
      setIsChecking(true);
      try {
        const ok = await mcpClient.healthCheck();
        setIsConnected(ok);
      } catch {
        setIsConnected(false);
      } finally {
        setIsChecking(false);
      }
    };
    checkConnection();
  }, []);

  const handleCreateProcess = useCallback(async () => {
    const procName = window.prompt ? window.prompt('Название процесса:', 'Новый процесс') : 'Новый процесс';
    if (!procName) return;
    setLoading(true);
    setError(null);
    try {
      const result: any = await mcpClient.callTool('process.create', {
        name: procName,
      });
      if (result.success) {
        const { diagramId: did, processId: pid, xml } = result.data || {};
        setDiagram(did, pid, procName, [], []);
        if (xml) {
          await mcpClient.callTool('process.import_xml', { xml });
        }
      } else {
        setError(result.error?.message || 'Не удалось создать процесс');
      }
    } catch (err: any) {
      setError(err.message);
    } finally {
      setLoading(false);
    }
  }, [setDiagram, setLoading, setError]);

  const handleValidate = useCallback(async () => {
    if (!diagramId) return;
    setLoading(true);
    setError(null);
    try {
      const result: any = await mcpClient.callTool('process.validate', {
        diagramId,
        severity: 'all',
      });
      if (result.success) {
        const { valid, errors, warnings } = result.data || {};
        if (!valid) {
          setError(
            `Валидация не пройдена: ${errors.length} ошибок, ${warnings.length} предупреждений`
          );
        } else {
          setError('Валидация пройдена успешно');
        }
      } else {
        setError(result.error?.message || 'Ошибка валидации');
      }
    } catch (err: any) {
      setError(err.message);
    } finally {
      setLoading(false);
    }
  }, [diagramId, setLoading, setError]);

  const handleAnalyze = useCallback(async () => {
    if (!diagramId) return;
    setLoading(true);
    setError(null);
    try {
      const result: any = await mcpClient.callTool('process.analyze', {
        diagramId,
        depth: 'basic',
      });
      if (result.success) {
        const { bottlenecks, questions, suggestions } = result.data || {};
        setError(
          `Анализ завершён: ${bottlenecks?.length || 0} узких мест, ${questions?.length || 0} вопросов, ${suggestions?.length || 0} предложений`
        );
      } else {
        setError(result.error?.message || 'Ошибка анализа');
      }
    } catch (err: any) {
      setError(err.message);
    } finally {
      setLoading(false);
    }
  }, [diagramId, setLoading, setError]);

  const handleAddElement = useCallback(async (type: string, label: string, x: number, y: number) => {
    if (!diagramId) return;
    setLoading(true);
    setError(null);
    try {
      const result: any = await mcpClient.callTool('process.add_element', {
        diagramId,
        elementType: type,
        name: label,
        x,
        y,
      });
      if (result.success) {
        const elementId = result.data?.elementId;
        addElement({
          id: elementId,
          elementType: type,
          name: label,
          x,
          y,
          width: 100,
          height: 60,
          properties: {},
        });
        setSelectedElementId(elementId);
      } else {
        setError(result.error?.message || 'Не удалось добавить элемент');
      }
    } catch (err: any) {
      setError(err.message);
    } finally {
      setLoading(false);
    }
  }, [diagramId, addElement, setLoading, setError]);

  const handleElementDrag = useCallback(async (id: string, x: number, y: number) => {
    if (!diagramId) return;
    try {
      await mcpClient.callTool('process.update_element', {
        diagramId,
        elementId: id,
        patch: { x, y },
      });
      updateElement(id, { x, y });
    } catch (err: any) {
      setError(err.message);
    }
  }, [diagramId, updateElement, setError]);

  const handleElementClick = useCallback((id: string) => {
    setSelectedElementId(id);
  }, []);

  const handleDeleteElement = useCallback(async () => {
    if (!selectedElementId || !diagramId) return;
    if (!window.confirm('Удалить элемент и все связанные потоки?')) return;
    setLoading(true);
    setError(null);
    try {
      const result: any = await mcpClient.callTool('process.delete_element', {
        diagramId,
        elementId: selectedElementId,
      });
      if (result.success) {
        deleteElement(selectedElementId);
        removeFlowsForElement(selectedElementId);
        setSelectedElementId(null);
      } else {
        setError(result.error?.message || 'Не удалось удалить элемент');
      }
    } catch (err: any) {
      setError(err.message);
    } finally {
      setLoading(false);
    }
  }, [selectedElementId, diagramId, deleteElement, removeFlowsForElement, setLoading, setError]);

  const handleExportXml = useCallback(async () => {
    if (!diagramId) return;
    setLoading(true);
    setError(null);
    try {
      const result: any = await mcpClient.callTool('process.export_xml', {
        diagramId,
      });
      if (result.success) {
        const xml = result.data?.xml || '';
        const blob = new Blob([xml], { type: 'application/xml' });
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = `${name || 'process'}.bpmn`;
        document.body.appendChild(a);
        a.click();
        document.body.removeChild(a);
        URL.revokeObjectURL(url);
        setError('BPMN 2.0 XML экспортирован');
      } else {
        setError(result.error?.message || 'Ошибка экспорта');
      }
    } catch (err: any) {
      setError(err.message);
    } finally {
      setLoading(false);
    }
  }, [diagramId, name, setLoading, setError]);

  return (
    <div className="app">
      <header className="app-header">
        <h1>BPM AI Studio</h1>
        <div className="header-actions">
          <button
            disabled={!isConnected || isLoading}
            onClick={handleCreateProcess}
            className="btn btn-primary"
          >
            {isLoading ? 'Создание...' : 'Создать процесс'}
          </button>
          <button
            disabled={!diagramId || isLoading}
            onClick={handleValidate}
            className="btn btn-secondary"
          >
            Валидация
          </button>
          <button
            disabled={!diagramId || isLoading}
            onClick={handleAnalyze}
            className="btn btn-secondary"
          >
            Анализ (CBOK)
          </button>
          <button
            disabled={!diagramId || isLoading}
            onClick={handleExportXml}
            className="btn btn-secondary"
          >
            Экспорт XML
          </button>
          <button
            onClick={() => setViewMode('knowledge')}
            className={`btn btn-secondary ${viewMode === 'knowledge' ? 'btn-active' : ''}`}
          >
            База знаний
          </button>
        </div>
      </header>

      <div className="app-body">
        {viewMode === 'canvas' ? (
          <>
            <aside className="sidebar">
              <h2>Элементы</h2>
              <Toolbar onAddElement={handleAddElement} />
              {diagramId && (
                <div className="toolbar-hint">
                  Диаграмма: {diagramId.substring(0, 8)}...
                </div>
              )}
            </aside>

            <main className="canvas-area">
              <Canvas
                elements={elements}
                flows={flows}
                diagramId={diagramId || ''}
                onElementClick={handleElementClick}
                onElementDrag={handleElementDrag}
              />
            </main>

            <aside className="properties">
              <PropertiesPanel
                elements={elements}
                flows={flows}
                selectedElementId={selectedElementId}
                onDelete={handleDeleteElement}
              />
            </aside>
          </>
        ) : (
          <KnowledgePanel />
        )}
      </div>

      <footer className="app-footer">
        <StatusBar
          isConnected={isConnected}
          isChecking={isChecking}
          diagramId={diagramId}
          processId={processId}
          elementCount={elements.length}
          flowCount={flows.length}
          error={error}
        />
      </footer>
    </div>
  );
}
