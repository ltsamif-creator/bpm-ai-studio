import type { DragEvent as ReactDragEvent } from 'react';
import {
  CATEGORY_LABELS,
  CATEGORY_ORDER,
  ELEMENT_DND_MIME,
  ELEMENT_TYPES,
  type ElementCategory,
  type ElementMeta,
} from '../bpmn';
import { PaletteIcon } from './icons';

interface ToolbarProps {
  disabled?: boolean;
  onAddElement: (type: string) => void;
}

export default function Toolbar({ disabled = false, onAddElement }: ToolbarProps) {
  const groups = CATEGORY_ORDER.map((category) => ({
    category,
    items: ELEMENT_TYPES.filter((meta) => meta.category === category),
  })).filter((group) => group.items.length > 0);

  return (
    <div className="palette">
      <div className="panel-heading">
        <span className="panel-heading-title">Палитра</span>
        <span className="panel-heading-hint">BPMN 2.0</span>
      </div>

      <div className="palette-scroll">
        {groups.map((group) => (
          <PaletteGroup
            key={group.category}
            category={group.category}
            items={group.items}
            disabled={disabled}
            onAddElement={onAddElement}
          />
        ))}
      </div>

      <div className="palette-footer">
        {disabled
          ? 'Создайте или импортируйте процесс, чтобы добавлять элементы'
          : 'Нажмите на элемент или перетащите его на холст'}
      </div>
    </div>
  );
}

interface PaletteGroupProps {
  category: ElementCategory;
  items: ElementMeta[];
  disabled: boolean;
  onAddElement: (type: string) => void;
}

function PaletteGroup({ category, items, disabled, onAddElement }: PaletteGroupProps) {
  const handleDragStart = (event: ReactDragEvent<HTMLButtonElement>, type: string) => {
    if (disabled) {
      event.preventDefault();
      return;
    }
    event.dataTransfer.setData(ELEMENT_DND_MIME, type);
    event.dataTransfer.setData('text/plain', type);
    event.dataTransfer.effectAllowed = 'copyMove';
  };

  return (
    <section className="palette-group" aria-label={CATEGORY_LABELS[category]}>
      <h3 className="palette-group-title">{CATEGORY_LABELS[category]}</h3>
      <div className={`palette-grid ${category === 'containers' ? 'palette-grid-wide' : ''}`}>
        {items.map((meta) => (
          <button
            key={meta.type}
            type="button"
            className="palette-item"
            disabled={disabled}
            draggable={!disabled}
            onDragStart={(event) => handleDragStart(event, meta.type)}
            onClick={() => onAddElement(meta.type)}
            title={`${meta.label} — ${meta.description}`}
          >
            <span className="palette-item-icon">
              <PaletteIcon type={meta.type} size={30} />
            </span>
            <span className="palette-item-label">{meta.tileLabel}</span>
          </button>
        ))}
      </div>
    </section>
  );
}
