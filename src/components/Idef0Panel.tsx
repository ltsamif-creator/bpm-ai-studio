import { useState, useEffect } from 'react';
import { BoxIcon } from './icons';

interface Idef0PanelProps {
  currentDiagramId: string | null;
  refreshKey: number;
  onOpenProcess: (diagramId: string) => void;
  onOpenBpmn: () => void;
  onNotify: (kind: 'success' | 'error' | 'info' | 'warning', message: string, title?: string) => void;
}

export default function Idef0Panel({
  currentDiagramId,
  refreshKey,
  onOpenProcess,
  onOpenBpmn,
  onNotify,
}: Idef0PanelProps) {
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const refresh = async () => {
      setLoading(true);
      setError(null);
      try {
        await fetch('http://127.0.0.1:3100/api/idef0/refresh', { method: 'POST' });
        onNotify('info', 'IDEF0 обновлена');
      } catch (err) {
        setError(err instanceof Error ? err.message : 'Ошибка обновления IDEF0');
        onNotify('error', 'Ошибка при обновлении IDEF0');
      } finally {
        setLoading(false);
      }
    };

    if (refreshKey !== refreshKey + 1) return;
    refresh();
  }, [refreshKey, onNotify]);

  const handleCreateA0 = async () => {
    try {
      const res = await fetch('http://127.0.0.1:3100/mcp', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          jsonrpc: '2.0',
          id: 1,
          method: 'idef0.build_a0',
          params: {
            projectId: currentDiagramId || 'default',
            name: 'Контекстная диаграмма A0',
            inputs: ['Исходные данные'],
            outputs: ['Результат работы'],
            controls: ['Управление процессом'],
            mechanisms: ['Система, обеспечивающая выполнение'],
          },
        }),
      });

      const data = await res.json();
      if (data.error) {
        setError(data.error.message || 'Ошибка создания IDEF0');
        onNotify('error', 'Ошибка создания IDEF0');
        return;
      }
      onNotify('success', `IDEF0 A0 создана: ${data.result?.functionId}`);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Ошибка');
      onNotify('error', 'Ошибка при создании IDEF0');
    }
  };

  return (
    <div className="app-body view-body" style={{ maxWidth: '1200px', margin: '0 auto' }}>
      <header className="page-header">
        <h1>IDEF0 - Контекстные диаграммы и декомпозиция</h1>
        <p className="page-subtitle">
          Инструменты для создания контекстных диаграмм A0 и их декомпозиции (BPM CBOK глава 4)
        </p>
      </header>

      <div className="idef0-main-content">
        <section className="idef0-section">
          <h2>Создание контекстной диаграммы A0</h2>
          <p>
            Контекстная диаграмма A0 показывает процесс как черную коробку с четырьмя элементами:
          </p>
          <ul>
            <li><strong>Inputs (I)</strong> — входы, необходимые для выполнения процесса</li>
            <li><strong>Outputs (O)</strong> — результаты работы процесса</li>
            <li><strong>Controls (C)</strong> — управление процессом</li>
            <li><strong>Mechanisms (M)</strong> — механизмы, обеспечивающие выполнение процесса</li>
          </ul>
          <button className="btn btn-primary" onClick={handleCreateA0} disabled={loading}>
            <BoxIcon size={18} />
            Создать контекстную диаграмму A0
          </button>
        </section>

        <section className="idef0-section">
          <h2>Декомпозиция функции</h2>
          <p>
            После создания A0 диаграммы можно декомпозировать каждую функцию на дочерние диаграммы
            (A1, A2 уровни), показывая внутреннюю структуру процесса.
          </p>
          <div className="idef0-actions">
            <button className="btn btn-secondary" onClick={onOpenBpmn}>
              Вернуться к BPMN редактору
            </button>
            {currentDiagramId && (
              <button className="btn btn-info" onClick={() => onNotify('info', 'Реализация декомпозиции в разработке')}>
                Декомпозиция функции
              </button>
            )}
          </div>
        </section>

        <section className="idef0-section">
          <h2>Связь с BPMN</h2>
          <p>
            Каждая функция IDEF0 может быть связана с соответствующим BPMN-процессом для полной
            моделирования бизнес-процесса.
          </p>
          <button className="btn btn-info" onClick={() => onNotify('info', 'Реализация связи IDEF0-BPMN в разработке')}>
            Связать функцию с BPMN процессом
          </button>
        </section>

        {error && (
          <div className="alert alert-error">
            <strong>Ошибка:</strong> {error}
          </div>
        )}

        <div className="idef0-info-box">
          <h3>Информация</h3>
          <p>
            IDEF0 — стандартная нотация для описания бизнес-процессов и систем. В BPM AI Studio
            мы используем IDEF0 как дополнение к BPMN 2.0 для более высокого уровня абстракции.
          </p>
        </div>
      </div>
    </div>
  );
}
