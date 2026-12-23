import { useState, useEffect } from 'react';
import { useDiagramStore } from './stores/diagram';
import { mcpClient } from './mcp_client';
import Canvas from './components/Canvas';
import Toolbar from './components/Toolbar';
import PropertiesPanel from './components/PropertiesPanel';
import StatusBar from './components/StatusBar';

export default function App() {
  const [isConnected, setIsConnected] = useState(false);
  const [isChecking, setIsChecking] = useState(true);
  const {
    diagramId,
    processId,
    name,
    elements,
    flows,
    isLoading,
    error,
    setDiagram,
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

  const handleCreateProcess = async () => {
    const procName = window.processName || 'Новый процесс';
    setLoading(true);
    setError(null);
    try {
      const result: any = await mcpClient.callTool('process.create', {
        name: procName,
      });
      if (result.success) {
        const { diagramId: did, processId: pid, xml } = result.data || {};
        setDiagram(did, pid, procName, [], []);
        // Импортируем XML если есть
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
  };

  const handleValidate = async () => {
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
  };

  const handleAnalyze = async () => {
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
  };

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
        </div>
      </header>

      <div className="app-body">
        <aside className="sidebar">
          <h2>Элементы</h2>
          <Toolbar onAddElement={(type, name, x, y) => {
            if (!diagramId) return;
            mcpClient.callTool('process.add_element', {
              diagramId,
              elementType: type,
              name,
              x,
              y,
            });
          }} />
        </aside>

        <main className="canvas-area">
          <Canvas
            elements={elements}
            flows={flows}
            diagramId={diagramId || ''}
          />
        </main>

        <aside className="properties">
          <PropertiesPanel
            elements={elements}
            flows={flows}
            selectedElementId={null}
          />
        </aside>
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
