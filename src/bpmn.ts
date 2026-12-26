/**
 * Справочник элементов BPMN 2.0 и вспомогательные функции редактора.
 * Не зависит от React — используется Canvas, палитрой и инспектором.
 */

export const ELEMENT_DND_MIME = 'application/x-bpm-element';

export type ElementCategory = 'events' | 'tasks' | 'gateways' | 'containers' | 'artifacts';

export interface ElementMeta {
  type: string;
  label: string;
  tileLabel: string;
  category: ElementCategory;
  defaultName: string;
  width: number;
  height: number;
  description: string;
}

export const ELEMENT_TYPES: ElementMeta[] = [
  {
    type: 'startEvent',
    label: 'Начальное событие',
    tileLabel: 'Начало',
    category: 'events',
    defaultName: 'Начало',
    width: 44,
    height: 44,
    description: 'Start Event — точка запуска процесса',
  },
  {
    type: 'endEvent',
    label: 'Конечное событие',
    tileLabel: 'Конец',
    category: 'events',
    defaultName: 'Конец',
    width: 44,
    height: 44,
    description: 'End Event — завершение процесса',
  },
  {
    type: 'intermediateEvent',
    label: 'Промежуточное событие',
    tileLabel: 'Событие',
    category: 'events',
    defaultName: 'Событие',
    width: 44,
    height: 44,
    description: 'Intermediate Event — событие внутри процесса',
  },
  {
    type: 'boundaryEvent',
    label: 'Граничное событие',
    tileLabel: 'Граница',
    category: 'events',
    defaultName: 'Ошибка',
    width: 44,
    height: 44,
    description: 'Boundary Event — обработка исключений на задаче',
  },
  {
    type: 'task',
    label: 'Задача',
    tileLabel: 'Задача',
    category: 'tasks',
    defaultName: 'Задача',
    width: 164,
    height: 76,
    description: 'Task — действие в процессе',
  },
  {
    type: 'userTask',
    label: 'Пользовательская задача',
    tileLabel: 'Польз. задача',
    category: 'tasks',
    defaultName: 'Действие пользователя',
    width: 164,
    height: 76,
    description: 'User Task — задача, выполняемая человеком',
  },
  {
    type: 'serviceTask',
    label: 'Сервисная задача',
    tileLabel: 'Сервис',
    category: 'tasks',
    defaultName: 'Автоматическое действие',
    width: 164,
    height: 76,
    description: 'Service Task — автоматизированное действие',
  },
  {
    type: 'scriptTask',
    label: 'Скрипт-задача',
    tileLabel: 'Скрипт',
    category: 'tasks',
    defaultName: 'Скрипт',
    width: 164,
    height: 76,
    description: 'Script Task — действие, выполняемое скриптом',
  },
  {
    type: 'subprocess',
    label: 'Подпроцесс',
    tileLabel: 'Подпроцесс',
    category: 'tasks',
    defaultName: 'Подпроцесс',
    width: 164,
    height: 88,
    description: 'SubProcess — вложенный процесс',
  },
  {
    type: 'callActivity',
    label: 'Вызов процесса',
    tileLabel: 'Вызов',
    category: 'tasks',
    defaultName: 'Вызов процесса',
    width: 164,
    height: 76,
    description: 'Call Activity — вызов другого процесса',
  },
  {
    type: 'exclusiveGateway',
    label: 'Исключающий шлюз (XOR)',
    tileLabel: 'XOR',
    category: 'gateways',
    defaultName: '',
    width: 56,
    height: 56,
    description: 'Exclusive Gateway — ветвление «или»',
  },
  {
    type: 'parallelGateway',
    label: 'Параллельный шлюз (AND)',
    tileLabel: 'AND',
    category: 'gateways',
    defaultName: '',
    width: 56,
    height: 56,
    description: 'Parallel Gateway — параллельное ветвление',
  },
  {
    type: 'inclusiveGateway',
    label: 'Включающий шлюз (OR)',
    tileLabel: 'OR',
    category: 'gateways',
    defaultName: '',
    width: 56,
    height: 56,
    description: 'Inclusive Gateway — ветвление «и/или»',
  },
  {
    type: 'pool',
    label: 'Пул',
    tileLabel: 'Пул',
    category: 'containers',
    defaultName: 'Пул',
    width: 920,
    height: 260,
    description: 'Pool — участник процесса целиком',
  },
  {
    type: 'lane',
    label: 'Дорожка',
    tileLabel: 'Дорожка',
    category: 'containers',
    defaultName: 'Дорожка',
    width: 920,
    height: 164,
    description: 'Lane — дорожка внутри пула',
  },
  {
    type: 'annotation',
    label: 'Аннотация',
    tileLabel: 'Аннотация',
    category: 'artifacts',
    defaultName: 'Комментарий',
    width: 184,
    height: 72,
    description: 'Text Annotation — комментарий или пояснение к процессу',
  },
  {
    type: 'group',
    label: 'Группа',
    tileLabel: 'Группа',
    category: 'artifacts',
    defaultName: 'Группа',
    width: 280,
    height: 190,
    description: 'Group — визуальная группировка элементов',
  },
];

export const CATEGORY_LABELS: Record<ElementCategory, string> = {
  events: 'События',
  tasks: 'Задачи',
  gateways: 'Шлюзы',
  containers: 'Контейнеры',
  artifacts: 'Артефакты',
};

export const CATEGORY_ORDER: ElementCategory[] = [
  'events',
  'tasks',
  'gateways',
  'containers',
  'artifacts',
];

const META_BY_TYPE: Record<string, ElementMeta> = Object.fromEntries(
  ELEMENT_TYPES.map((meta) => [meta.type, meta])
);

export function isKnownElementType(type: string): boolean {
  return Object.prototype.hasOwnProperty.call(META_BY_TYPE, type);
}

/**
 * Разбирает данные перетаскивания из палитры. Поддерживает как кастомный MIME,
 * так и резервный text/plain (некоторые браузеры/WebView очищают кастомные типы).
 */
export function parseElementDragPayload(payload: string): string | null {
  const text = payload.trim();
  if (!text) return null;
  const candidate = text.startsWith('bpm-element:') ? text.slice('bpm-element:'.length) : text;
  return isKnownElementType(candidate) ? candidate : null;
}

export function getElementMeta(type: string): ElementMeta {
  return (
    META_BY_TYPE[type] || {
      type,
      label: type || 'Элемент',
      tileLabel: type || 'Элемент',
      category: 'tasks',
      defaultName: '',
      width: 164,
      height: 76,
      description: '',
    }
  );
}

export function isEventType(type: string): boolean {
  return type === 'startEvent' || type === 'endEvent' || type === 'intermediateEvent' || type === 'boundaryEvent';
}

export function isGatewayType(type: string): boolean {
  return (
    type === 'gateway' ||
    type === 'exclusiveGateway' ||
    type === 'parallelGateway' ||
    type === 'inclusiveGateway'
  );
}

export function isTaskType(type: string): boolean {
  return (
    type === 'task' ||
    type === 'userTask' ||
    type === 'serviceTask' ||
    type === 'scriptTask' ||
    type === 'subprocess' ||
    type === 'callActivity'
  );
}

export function isContainerType(type: string): boolean {
  return type === 'pool' || type === 'lane';
}

export function isArtifactType(type: string): boolean {
  return type === 'annotation' || type === 'group' || type === 'textAnnotation';
}

/** Тип элемента в человекочитаемом виде */
export function elementTypeLabel(type: string): string {
  if (type === 'gateway') return 'Шлюз';
  if (type === 'textAnnotation') return 'Комментарий';
  return getElementMeta(type).label;
}

/** Слой отрисовки: контейнеры под узлами, артефакты поверх */
export function elementLayer(type: string): number {
  if (type === 'pool') return 0;
  if (type === 'lane') return 1;
  if (type === 'group') return 2;
  if (type === 'annotation' || type === 'textAnnotation') return 5;
  return 3;
}

/** Разбивает строку на строки по ширине (в символах) */
export function wrapText(text: string, maxChars: number, maxLines = 3): string[] {
  const clean = (text || '').trim();
  if (!clean) return [];
  const limit = Math.max(6, maxChars);
  const words = clean.split(/\s+/);
  const lines: string[] = [];
  let current = '';

  const pushBrokenWord = (word: string) => {
    let rest = word;
    while (rest.length > limit) {
      if (current) {
        lines.push(current);
        current = '';
      }
      lines.push(rest.slice(0, limit - 1) + '…');
      rest = rest.slice(limit - 1);
    }
    current = rest;
  };

  for (const word of words) {
    if (word.length > limit) {
      if (current) {
        lines.push(current);
        current = '';
      }
      pushBrokenWord(word);
      continue;
    }
    const candidate = current ? `${current} ${word}` : word;
    if (candidate.length <= limit) {
      current = candidate;
    } else {
      if (current) lines.push(current);
      current = word;
    }
  }
  if (current) lines.push(current);

  if (lines.length > maxLines) {
    const trimmed = lines.slice(0, maxLines);
    const last = trimmed[maxLines - 1];
    trimmed[maxLines - 1] = last.length > limit ? last.slice(0, limit - 1) + '…' : last + '…';
    return trimmed;
  }
  return lines;
}

/** Обрезает длинную строку для подписи */
export function truncate(text: string, maxLength: number): string {
  if (text.length <= maxLength) return text;
  return text.slice(0, Math.max(0, maxLength - 1)) + '…';
}
