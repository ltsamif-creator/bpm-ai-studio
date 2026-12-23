import { useState } from 'react';

const ELEMENT_TYPES = [
  { type: 'startEvent', label: 'Событие начала', color: '#22c55e' },
  { type: 'endEvent', label: 'Событие конца', color: '#ef4444' },
  { type: 'task', label: 'Задача', color: '#2563eb' },
  { type: 'serviceTask', label: 'Сервисная задача', color: '#4f46e5' },
  { type: 'userTask', label: 'Пользовательская задача', color: '#db2777' },
  { type: 'exclusiveGateway', label: 'Исключающий шлюз', color: '#d97706' },
  { type: 'parallelGateway', label: 'Параллельный шлюз', color: '#d97706' },
  { type: 'intermediateEvent', label: 'Промежуточное событие', color: '#d97706' },
  { type: 'subprocess', label: 'Подпроцесс', color: '#6b7280' },
  { type: 'annotation', label: 'Аннотация', color: '#ca8a04' },
  { type: 'pool', label: 'Бассейн (Pool)', color: '#94a3b8' },
  { type: 'lane', label: 'Дорожка (Lane)', color: '#94a3b8' },
];

interface ToolbarProps {
  onAddElement: (type: string, name: string, x: number, y: number) => void;
}

export default function Toolbar({ onAddElement }: ToolbarProps) {
  const [position, setPosition] = useState({ x: 100, y: 100 });

  const handleAdd = (type: string, label: string) => {
    onAddElement(type, label, position.x, position.y);
    setPosition((prev) => ({ x: prev.x + 120, y: prev.y }));
  };

  return (
    <div className="toolbar">
      <div className="toolbar-group">
        <h3>События</h3>
        <button
          className="toolbar-btn"
          onClick={() => handleAdd('startEvent', 'Начало')}
          title="Событие начала (Start Event)"
        >
          ⭮
        </button>
        <button
          className="toolbar-btn"
          onClick={() => handleAdd('endEvent', 'Конец')}
          title="Событие конца (End Event)"
        >
          ⭯
        </button>
      </div>

      <div className="toolbar-group">
        <h3>Задачи</h3>
        <button
          className="toolbar-btn"
          onClick={() => handleAdd('task', 'Задача')}
          title="Задача (Task)"
        >
          Задача
        </button>
        <button
          className="toolbar-btn"
          onClick={() => handleAdd('serviceTask', 'Сервисная')}
          title="Сервисная задача (Service Task)"
        >
          Сервис
        </button>
        <button
          className="toolbar-btn"
          onClick={() => handleAdd('userTask', 'Пользовательская')}
          title="Пользовательская задача (User Task)"
        >
          Пользователь
        </button>
      </div>

      <div className="toolbar-group">
        <h3>Шлюзы</h3>
        <button
          className="toolbar-btn"
          onClick={() => handleAdd('exclusiveGateway', 'XOR')}
          title="Исключающий шлюз (Exclusive Gateway)"
        >
          ◇
        </button>
        <button
          className="toolbar-btn"
          onClick={() => handleAdd('parallelGateway', 'PARALLEL')}
          title="Параллельный шлюз (Parallel Gateway)"
        >
          ✚
        </button>
      </div>

      <div className="toolbar-group">
        <h3>Контейнеры</h3>
        <button
          className="toolbar-btn"
          onClick={() => handleAdd('subprocess', 'Подпроцесс')}
          title="Подпроцесс (SubProcess)"
        >
          ⊞
        </button>
        <button
          className="toolbar-btn"
          onClick={() => handleAdd('pool', 'Бассейн')}
          title="Бассейн (Pool)"
        >
          Pool
        </button>
        <button
          className="toolbar-btn"
          onClick={() => handleAdd('lane', 'Дорожка')}
          title="Дорожка (Lane)"
        >
          Lane
        </button>
      </div>

      <div className="toolbar-hint">
        Позиция: X {position.x}, Y {position.y}
      </div>
    </div>
  );
}
