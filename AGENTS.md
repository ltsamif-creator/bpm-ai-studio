# AGENTS.md — Технический манифест разработки BPM AI Studio

Этот файл предназначен для **ИИ-агентов-разработчиков** и людей, пишущих код продукта. Он содержит техническое задание, стек, архитектуру, контракты MCP, модели данных и правила кодирования. Любое изменение архитектуры или MCP-интерфейса должно отражаться здесь в первую очередь.

## 1. Предметная область

Разрабатывается автономное десктоп-приложение для Windows под названием **BPM AI Studio**. Оно позволяет:

- Визуально проектировать BPMN 2.0 и IDEF0 диаграммы (drag-and-drop).
- Подключать любого ИИ-агента через встроенный MCP-сервер.
- Выполнять статический и ИИ-анализ процессов по методологии BPM CBOK.
- Генерировать уточняющие вопросы к аналитику.
- Экспортировать/импортировать BPMN 2.0 XML.

## 1.2. Статус проекта по Camunda Engine (разъяснение)

**Camunda Engine НЕ является частью этого проекта и не подключён к нему.**

- В коде отсутствуют любые зависимости от Camunda (Java-движок, Camunda BPMN модель, Camunda REST API, Camunda Cockpit/Tasklist и т.п.).
- BPMN 2.0 парсинг и генерация XML реализуются собственным кодом на Rust с использованием `quick-xml` + `serde` (см. раздел 2, слой "BPMN парсер/генератор").
- Упоминание Camunda в этом документе носит чисто справочный характер: Camunda используется **только как референс нотации BPMN 2.0** (эталон того, как должны выглядеть элементы и диаграммы BPMN 2.0).
- Продукт не требует установки Camunda Engine, не запускает Camundaruntime и не зависит от него ни в runtime, ни в tiempo сборки.

Если кто-то предложит "добавить Camunda движок" — это противоречит архитектуре AGENTS.md и требует отдельного утверждения изменения архитектуры (см. раздел 12 — как поддерживать этот файл).

---


## 1.1. Методологический манифест: BPM CBOK

Книга **BPM CBOK** (Common Body of Knowledge, стандарт ABPMP; конспект: chapters 2–11, applications A–D) является главным методологическим манифестом продукта. Все инструменты, описанные в конспекте, должны поддерживаться продуктом:

- **Теоретическая поддержка:** база знаний, скилы агентов и системные промпты отражают концепции, терминологию и паттерны BPM CBOK.
- **Практическая поддержка:** MCP-инструменты и визуальный редактор позволяют моделировать все элементы, диаграммы и паттерны, описанные в конспекте.

### Обязательные разделы конспекта, которые должны быть реализованы

| Раздел конспекта | Что должен поддерживать продукт |
|------------------|--------------------------------|
| **Глава 2** — 9 областей знаний | Модель данных должна отражать все 9 областей: управление, моделирование, анализ, проектирование, измерение, ИТ, трансформация, организация, управление предприятием. |
| **Глава 3** — 5 стадий жизненного цикла BPM | Проекты в приложении проходят через стадии: согласование со стратегией → проектирование → планирование → внедрение → оценка (цикл постоянного улучшения). |
| **Глава 4** — Моделирование | Поддержка BPMN 2.0, IDEF0, EPC, Swimlanes, VSM, SIPOC, UML (схематично), уровней моделей (предприятие → бизнес-процесс → поток работ → задача → шаг задачи), процессного репозитория. |
| **Глава 5** — Анализ процессов | Инструмент `process.analyze` должен выявлять узкие места, корневые причины («5 почему», Ишикава, Парето), вариативность, передачи ответственности, метрики, бизнес-правила, риски. Отчёт анализа хранится в репозитории. |
| **Глава 6** — Проектирование | 18 принципов проектирования (взгляд снаружи, фокус на ценности, минимум передач, устранение потерь, реинжиниринг перед автоматизацией и др.) встроены в скилы агентов. Шаги проектирования: подготовка → действия → сравнение → физическое проектирование → бизнес-правила → ИТ → план внедрения → тестирование. |
| **Глава 7** — Измерение эффективности | 4 оси процесса (Время, Стоимость, Пропускная способность, Качество), матрица Раммлера, BSC (4 перспективы), 12 характеристик КПЭ, контрольные карты Шухарта, ABC-учёт. |
| **Глава 8** — ИТ в BPM | Поддержка BPMS/iBPMS концепций, BRMS/DMN, Process Mining, RPA, ИИ/ML, микросервисы, блокчейн, IoT — как области для интеграции и расширения. |
| **Глава 9** — Трансформация | Типы трансформации (операционная, операционной модели, стратегическая), управление изменениями, управление проектами, факторы успеха. |
| **Глава 10** — Организация и культура | Роли: владелец процесса, спонсор, менеджер процесса, SME, аналитик, архитектор, методолог. Центр компетенций (CoE). |
| **Глава 11** — EPM | Измерения, ориентированные на клиента, портфель процессов, план управления, репозиторий, BSC, культура сотрудничества, зрелость процесса. |
| **Приложение A** — Компетенции | Базовые блоки: моделирование/анализ/проектирование, методология, измерение, управление изменениями, ИТ, общие бизнес-компетенции. |
| **Приложение C-D** — Этика и стандарты | Продукт не должен поощрять неэтичное использование; защита конфиденциальности, ответственность за работу, соблюдение законов. |

Правило разработки: перед реализацией любого MCP-инструмента или изменения в модели данных агенты-разработчики должны свериться с разделами конспекта и отразить соответствие в `AGENTS.md`.

---

## 2. Технологический стек (рекомендуемый)

| Слой | Решение | Обоснование |
|------|---------|-------------|
| Язык бэкенда | **Rust** | Производительность, безопасность памяти, компактный бинарник, зрелая экосистема MCP |
| Desktop фреймворк | **Tauri v2** | WebView2 под Windows, маленький размер, нативный доступ к файловой системе |
| Frontend | **TypeScript + React** (или Vanilla JS) | Внутри WebView, строгая типизация, быстрый рендер холста |
| MCP-сервер | Встроенный на Rust (`modelcontextprotocol` crate или свой HTTP) | Streamable HTTP на localhost, опционально stdio |
| BPMN парсер/генератор | Rust-библиотека для BPMN 2.0 XML (или собственная на `quick-xml` + `serde`) | Чтение/запись `.bpmn` без зависимости от Camunda runtime |
| База данных | **SQLite** (`rusqlite` или `sqlx`) | Локальное хранение проектов, версий, комментариев, конфигурации агента, репозиторий моделей |
| Установщик | **Inno Setup** / **NSIS** / **WiX** | .msi / .exe для Windows, автообновление через GitHub Releases |

Если по причинам комфорта команды выбран Go, допустима замена Rust → Go + Wails, но контракт MCP и модели данных остаются неизменными.

### 2.5. Поддержка языков (i18n/l10n)

Продукт ориентирован на бизнес-аналитиков по всему миру. Интерфейс, документация и системные промпты агентов должны поддерживать не менее 10 языков, включая русский.

**Поддерживаемые языки (10):**

| № | Язык | Код | Примечание |
|---|------|-----|------------|
| 1 | Английский | `en` | Базовый язык разработки и документации |
| 2 | Китайский (мандаринский) | `zh` | Наиболее распространённый язык по носителям |
| 3 | Хинди | `hi` | Третий по количеству носителей в мире |
| 4 | Испанский | `es` | Второй по носителям, широкое распространение в Латинской Америке и Европе |
| 5 | Французский | `fr` | Официальный язык многих международных организаций |
| 6 | Арабский | `ar` | Широкое распространение на Ближнем Востоке и в Северной Африке |
| 7 | Бенгальский | `bn` | Один из самых распространённых языков в Южной Азии |
| 8 | Португальский | `pt` | Бразилия, Португалия, Африка |
| 9 | Русский | `ru` | Основной язык целевой аудитории |
| 10 | Урду | `ur` | Широкое распространение в Пакистане и Индии |

**Требования к реализации:**

- Все строки интерфейса вынесены в ресурсы локализации (`.ftl` / `.json` по выбору команды).
- Системные промпты агентов и скилы (папка `skills/`) переводятся на все 10 языков.
- Dокументация (`README.md`, `AGENTS.md`, `PROJECT_PLAN.md`) доступна как минимум на английском и русском; остальные языки — по мере готовности.
- Переключение языка в настройках приложения без перезапуска.
- Даты, числа, валюты форматируются согласно локали пользователя.

### 2.6. Терминология и локализация (обязательно)

При переводе интерфейса, документации, системных промптов агентов и скилов запрещён любой неквалифицированный перевод ("суржик", машинный перевод без редактуры, буквальный перенос английских конструкций без адаптации под русский и другие языки).

**Требования:**

- Использовать только **общепризнанные термины** BPMN 2.0, BPM CBOK, ABPMP (start event → начало события / стартовое событие, exclusive gateway → исключающий шлюз, sequence flow → последовательный поток, process owner → владелец процесса, и т.д.).
- Для каждого языка составить и утвердить **глоссарий терминов** (BPMN-элементы, роли, стадии жизненного цикла, метрики, принципы проектирования).
- В случае отсутствия общепризнанного перевода — использовать **точную адаптацию** с сохранением английского термина в скобках при первом упоминании.
- Системные промпты агентов и скилы (папка `skills/`) переводятся с учётом терминологического глоссария, а не буквально.
- Перед релизом каждой локализации進行ть рецензию терминов специалистом по бизнес-процессам, владеющим языком.

## 3. Архитектура системы

```
┌─────────────────────────────────────────────────────────┐
│              BPM AI Studio (Tauri + Rust)               │
│                                                         │
│  ┌──────────────┐  ┌──────────────┐  ┌────────────┐   │
│  │  Frontend    │  │  IPC Bridge  │  │  Rust Core │   │
│  │ (React/TS)   │◄──┤  Tauri CMD   │──┼─► MCP Srv  │   │
│  │  WebView2    │  │  (commands)  │  │  (BpmnEng) │   │
│  └──────────────┘  └──────────────┘  └────────────┘   │
│           ▲                      ▲        ▲             │
│           │                      │        │             │
│  ┌────────┴─────────┐   ┌────────┴────────┴────────┐   │
│  │   Диаграмма      │   │  SQLite (проекты,        │   │
│  │  Canvas (BPMN)   │   │   версии, репозиторий)   │   │
│  └──────────────────┘   └──────────────────────────┘   │
│                                                         │
│  MCP HTTP Server (localhost:3100 по умолчанию)          │
│  Streamable Transport • JSON-RPC 2.0 • Без auth по умолч.│
└─────────────────────────────────────────────────────────┘
```

### Ответственность компонентов

- **Frontend (WebView2):** отрисовка холста, перетаскивание элементов, панель свойств, мастер первого запуска, чат с агентом, просмотр отчётов анализа.
- **Tauri IPC:** команды из frontend в Rust (сохранение, открытие файлов, экспорт, настройки, запуск анализа).
- **Rust Core:** бизнес-логика, модель процесса, парсер BPMN, валидатор, анализатор, MCP-сервер.
- **MCP HTTP Server:** indépendant от UI, запускается внутри приложения, доступен для любых MCP-клиентов (Claude, Cursor, OpenCode, свой агент).
- **SQLite:** локальное хранение проектов, версий диаграмм, конфигураций, кэша анализа, процессного репозитория.

## 4. MCP-интерфейс (контракт для агентов)

Транспорт: **Streamable HTTP** (`POST /mcp`), JSON-RPC 2.0. Порт по умолчанию: `3100` (настраивается). Аутентификация: опциональная (`MCP_API_KEY`), по умолчанию отключена (локальный доступ).

Каждый инструмент имеет:
- `name` — уникальное имя.
- `description` — для LLM.
- `inputSchema` — JSON Schema (Draft 07).
- `handler` — Rust-функция, возвращающая structured ответ.

### 4.1 Жизненный цикл процесса

#### `process.create`
Создаёт новый пустой BPMN-процесс.

Вход:
```json
{
  "type": "object",
  "properties": {
    "name": {"type": "string"},
    "bpmn_xml": {"type": "string", "description": "Опциональный существующий BPMN 2.0 XML для импорта"}
  },
  "required": []
}
```

Выход:
```json
{
  "type": "object",
  "properties": {
    "processId": {"type": "string"},
    "diagramId": {"type": "string"},
    "message": {"type": "string"}
  },
  "required": ["processId", "diagramId"]
}
```

#### `process.open`
Открывает существующий проект/диаграмму по пути к файлу.

Вход: `{ "filePath": "string" }`
Выход: `{ "processId": "string", "diagramId": "string", "elements": [...], "flows": [...] }`

#### `process.save`
Сохраняет диаграмму в файл.

Вход: `{ "diagramId": "string", "filePath?: "string" }`
Выход: `{ "success": true, "filePath": "string" }`

#### `process.export_xml`
Экспорт текущей диаграммы в BPMN 2.0 XML строку.

Вход: `{ "diagramId": "string" }`
Выход: `{ "xml": "string" }`

#### `process.import_xml`
Импорт BPMN 2.0 XML в новую диаграмму.

Вход: `{ "xml": "string" }`
Выход: `{ "diagramId": "string", "elementCount": number, "flowCount": number }`

### 4.2 Элементы BPMN 2.0

#### `process.add_element`
Добавляет один элемент на холст.

Вход:
```json
{
  "type": "object",
  "properties": {
    "diagramId": {"type": "string"},
    "elementType": {
      "type": "string",
      "enum": ["startEvent", "endEvent", "task", "serviceTask", "userTask", "scriptTask", "gateway", "exclusiveGateway", "parallelGateway", "inclusiveGateway", "intermediateEvent", "boundaryEvent", "subprocess", "callActivity", "pool", "lane", "annotation", "group"]
    },
    "name": {"type": "string"},
    "x": {"type": "number"},
    "y": {"type": "number"},
    "width": {"type": "number"},
    "height": {"type": "number"},
    "parentId": {"type": "string", "description": "Для вложенных элементов (subprocess, lane)"},
    "properties": {
      "type": "object",
      "description": "BPMN-специфичные атрибуты: conditionExpression, taskType, errorRef, timerValue и т.д."
    }
  },
  "required": ["diagramId", "elementType", "x", "y"]
}
```

Выход: `{ "elementId": "string" }`

#### `process.connect`
Соединяет два элемента потоком.

Вход:
```json
{
  "type": "object",
  "properties": {
    "diagramId": {"type": "string"},
    "sourceId": {"type": "string"},
    "targetId": {"type": "string"},
    "flowType": {"type": "string", "enum": ["sequenceFlow", "messageFlow"]},
    "conditionExpression": {"type": "string"},
    "waypoints": {
      "type": "array",
      "items": {"type": "object", "properties": {"x": {"type": "number"}, "y": {"type": "number"}}}
    }
  },
  "required": ["diagramId", "sourceId", "targetId"]
}
```

Выход: `{ "flowId": "string" }`

#### `process.update_element`
Частичное обновление свойств элемента.

Вход:
```json
{
  "type": "object",
  "properties": {
    "diagramId": {"type": "string"},
    "elementId": {"type": "string"},
    "patch": {"type": "object"}
  },
  "required": ["diagramId", "elementId", "patch"]
}
```

Выход: `{ "success": true }`

#### `process.delete_element`
Удаляет элемент и все связанные с ним потоки.

Вход: `{ "diagramId": "string", "elementId": "string" }`
Выход: `{ "success": true }`

#### `process.clone_element`
Клонирует элемент.

Вход:
```json
{
  "type": "object",
  "properties": {
    "diagramId": {"type": "string"},
    "sourceId": {"type": "string"},
    "name?": {"type": "string"},
    "x?": {"type": "number"},
    "y?": {"type": "number"},
    "deep?": {"type": "boolean"}
  },
  "required": ["diagramId", "sourceId"]
}
```

### 4.3 Запрос состояния диаграммы

#### `process.get_diagram`
Возвращает полную модель диаграммы.

Вход: `{ "diagramId": "string" }`
Выход:
```json
{
  "type": "object",
  "properties": {
    "elements": {"type": "array"},
    "flows": {"type": "array"},
    "pools": {"type": "array"},
    "lanes": {"type": "array"}
  },
  "required": ["elements", "flows"]
}
```

### 4.4 Валидация

#### `process.validate`
Статическая проверка корректности BPMN-диаграммы.

Вход:
```json
{
  "type": "object",
  "properties": {
    "diagramId": {"type": "string"},
    "severity": {"type": "string", "enum": ["error", "warning", "all"], "default": "all"}
  },
  "required": ["diagramId"]
}
```

Выход:
```json
{
  "type": "object",
  "properties": {
    "valid": {"type": "boolean"},
    "errors": {
      "type": "array",
      "items": {
        "type": "object",
        "properties": {
          "elementId": {"type": "string"},
          "elementType": {"type": "string"},
          "message": {"type": "string"},
          "severity": {"type": "string"}
        }
      }
    },
    "warnings": {"type": "array"}
  },
  "required": ["valid", "errors"]
}
```

Правила валидации (минимум для MVP):
- Есть хотя бы один `startEvent`.
- Есть хотя бы один `endEvent`.
- Каждый `gateway` имеет хотя бы один входящий и один исходящий поток (кроме событийных шлюзов).
- Нет неConnected элементов (изолированных узлов).
- Нет циклов без выхода (для предупреждения).
- У задачи, за которой следует шлюз, определена логика ветвления.

### 4.5 Анализ процессов (по методологии BPM CBOK, глава 5)

#### `process.analyze`
ИИ-анализ диаграммы: узкие места, пропущенные переменные, уточняющие вопросы.

Вход:
```json
{
  "type": "object",
  "properties": {
    "diagramId": {"type": "string"},
    "depth": {"type": "string", "enum": ["basic", "full"], "default": "basic"}
  },
  "required": ["diagramId"]
}
```

Выход:
```json
{
  "type": "object",
  "properties": {
    "bottlenecks": {
      "type": "array",
      "items": {
        "type": "object",
        "properties": {
          "location": {"type": "string"},
          "elementId": {"type": "string"},
          "description": {"type": "string"},
          "severity": {"type": "string", "enum": ["low", "medium", "high"]},
          "rootCause?": {"type": "string", "description": "Корневая причина (5 почему, Ишикава, Парето)"}
        }
      }
    },
    "questions": {
      "type": "array",
      "items": {
        "type": "object",
        "properties": {
          "id": {"type": "string"},
          "question": {"type": "string"},
          "context": {"type": "string"},
          "elementId?": {"type": "string"},
          "suggestedAnswer?": {"type": "string"}
        }
      }
    },
    "suggestions": {
      "type": "array",
      "items": {
        "type": "object",
        "properties": {
          "type": {"type": "string", "enum": ["addRole", "addVariable", "simplifyGateway", "addBoundaryEvent", "documentTask", "eliminateWaste", "reduceBatches", "singlePointOfContact"]},
          "description": {"type": "string"},
          "principle?": {"type": "string", "description": "Ссылка на один из 18 принципов проектирования CBOK"}
        }
      }
    },
    "metrics": {
      "type": "object",
      "properties": {
        "timeAxis?": {"type": "number"},
        "costAxis?": {"type": "number"},
        "throughputAxis?": {"type": "number"},
        "qualityAxis?": {"type": "number"}
      }
    }
  },
  "required": ["bottlenecks", "questions", "suggestions"]
}
```

Логика анализа (статическая, без симуляции в MVP):
- **Узкое место:** элемент с высокой степенью связности (多 incoming flows) или задача без assigned role.
- **Пропущенная переменная:** шлюз с `conditionExpression`, но переменная в условии не объявлена в модели.
- **Пропущенный вход/выход:** процесс без start/end, задача без входного или выходного потока.
- **Вопросы к аналитику:** «Кто отвечает за эту задачу?», «Какое значение переменной определяет ветку «Да»?», «Что происходит при ошибке в этой задаче?», «Где точки передачи ответственности между отделами?», «Какие метрики эффективности привязаны к этому процессу?»

### 4.6 IDEF0

#### `idef0.build_a0`
Создаёт контекстную диаграмму A0 (входы, выходы, управление, механизмы).

Вход:
```json
{
  "type": "object",
  "properties": {
    "projectId": {"type": "string"},
    "name": {"type": "string"},
    "inputs": {"type": "array", "items": {"type": "string"}},
    "outputs": {"type": "array", "items": {"type": "string"}},
    "controls": {"type": "array", "items": {"type": "string"}},
    "mechanisms": {"type": "array", "items": {"type": "string"}}
  },
  "required": ["projectId", "name"]
}
```

Выход: `{ "diagramId": "string", "functionId": "string" }`

#### `idef0.refine`
Декомпозирует функцию на дочернюю диаграмму (A0 → A1 → A2).

Вход: `{ "parentDiagramId": "string", "functionId": "string" }`
Выход: `{ "childDiagramId": "string" }`

#### `idef0.link_to_bpmn`
Связывает функцию IDEF0 с BPMN-процессом.

Вход: `{ "functionId": "string", "processId": "string" }`
Выход: `{ "success": true }`

### 4.7 База знаний и шаблоны (по скилам CBOK)

#### `knowledge_base.search`
Поиск по методологии иベスト-практикам BPM CBOK.

Вход: `{ "query": "string", "limit?": number }`
Выход: `{ "results": [{ "file": "string", "excerpt": "string", "score": number }] }`

#### `templates.list`
Список доступных шаблонов процессов (референсные модели: SCOR, APQC PCF, цепочка создания ценности Портера).

Вход: `{}`
Выход: `{ "templates": [{ "id": "string", "name": "string", "description": "string" }] }`

#### `templates.apply`
Применяет шаблон (только по запросу пользователя).

Вход: `{ "templateId": "string", "projectId": "string" }`
Выход: `{ "diagramId": "string" }`

### 4.8 Системные инструменты

#### `system.status`
Версия приложения, статус MCP-сервера, список открытых диаграмм.

#### `system.settings.get` / `system.settings.set`
Чтение/запись конфигурации (путь к скилам, директория методологии, предпочитаемая LLM, порт MCP).

## 5. Модели данных (SQLite)

### Таблица `projects`
```sql
CREATE TABLE projects (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  path TEXT NOT NULL,
  skills_dir TEXT,
  methodology_file TEXT,
  lifecycle_stage TEXT DEFAULT 'strategy_alignment', -- стратегия, проектирование, планирование, внедрение, оценка
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
```

### Таблица `diagrams`
```sql
CREATE TABLE diagrams (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL,
  name TEXT NOT NULL,
  type TEXT NOT NULL, -- 'bpmn' | 'idef0' | 'epc' | 'vsm' | 'si poc'
  bpmn_xml TEXT,
  idef0_json TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  FOREIGN KEY (project_id) REFERENCES projects(id)
);
```

### Таблица `elements`
```sql
CREATE TABLE elements (
  id TEXT PRIMARY KEY,
  diagram_id TEXT NOT NULL,
  element_type TEXT NOT NULL,
  name TEXT,
  x REAL NOT NULL,
  y REAL NOT NULL,
  width REAL DEFAULT 100,
  height REAL DEFAULT 60,
  parent_id TEXT,
  properties TEXT, -- JSON
  FOREIGN KEY (diagram_id) REFERENCES diagrams(id)
);
```

### Таблица `flows`
```sql
CREATE TABLE flows (
  id TEXT PRIMARY KEY,
  diagram_id TEXT NOT NULL,
  source_id TEXT NOT NULL,
  target_id TEXT NOT NULL,
  flow_type TEXT NOT NULL, -- 'sequenceFlow' | 'messageFlow'
  condition_expression TEXT,
  waypoints TEXT, -- JSON array of {x,y}
  FOREIGN KEY (diagram_id) REFERENCES diagrams(id)
);
```

### Таблица `analysis_reports`
```sql
CREATE TABLE analysis_reports (
  id TEXT PRIMARY KEY,
  diagram_id TEXT NOT NULL,
  created_at TEXT NOT NULL,
  bottlenecks TEXT, -- JSON
  questions TEXT, -- JSON
  suggestions TEXT, -- JSON
  metrics TEXT, -- JSON
  FOREIGN KEY (diagram_id) REFERENCES diagrams(id)
);
```

### Таблица `process_metrics` (измерение эффективности, глава 7)
```sql
CREATE TABLE process_metrics (
  id TEXT PRIMARY KEY,
  process_id TEXT NOT NULL,
  axis TEXT NOT NULL, -- 'time' | 'cost' | 'throughput' | 'quality'
  value REAL NOT NULL,
  measured_at TEXT NOT NULL,
  FOREIGN KEY (process_id) REFERENCES projects(id)
);
```

## 6. Структура репозитория

```
BPM AI Studio/
├── src-tauri/              # Rust бэкенд (Tauri)
│   ├── main.rs             # Точка входа, запуск MCP-сервера
│   ├── commands.rs         # Tauri команды (IPC с frontend)
│   ├── mcp_server.rs       # MCP HTTP сервер, регистрация инструментов
│   ├── handlers/           # Обработчики MCP-инструментов
│   │   ├── process.rs      # create, add_element, connect, validate, analyze, export, import
│   │   ├── idef0.rs        # build_a0, refine, link_to_bpmn
│   │   ├── kb.rs           # поиск по базе знаний CBOK
│   │   └── templates.rs    # шаблоны (референсные модели)
│   ├── bpmn_engine/        # Парсер/генератор BPMN 2.0 XML, модель данных, валидатор
│   ├── analyzer/           # Статический анализатор процессов (глава 5 CBOK)
│   ├── metrics/            # Измерение эффективности (глава 7 CBOK: 4 оси, KPI, BSC)
│   ├── db/                 # SQLite схема, миграции, запросы (процессный репозиторий)
│   └── config/             # Настройки приложения, директории скилов
├── src/                    # Frontend (TypeScript + React)
│   ├── components/         # Canvas, узлы, соединения, панель свойств
│   ├── stores/             # Состояние приложения (Zustand/Redux)
│   ├── mcp_client/         # Клиент для подключения к локальному MCP-серверу
│   └── pages/              # Главная, настройки, мастер первого запуска, отчёты анализа
├── skills/                 # Шаблон скилов и методологии (копируется в проект пользователя)
│   ├── methodology.md      # Обязательный файл методологии (на основе CBOK)
│   ├── cbok_principles.md  # 18 принципов проектирования (глава 6)
│   ├── cbok_analysis.md    # Методика анализа процессов (глава 5)
│   ├── cbok_metrics.md     # Измерение эффективности (глава 7)
│   └── bpmn_best_practices.md
├── examples/               # Примеры BPMN-процессов и IDEF0
├── tests/                  # Интеграционные и unit-тесты
├── installer/              # Inno Setup / NSIS скрипты
├── Cargo.toml
├── package.json
├── tauri.conf.json
└── AGENTS.md
```

## 7. Жёсткие требования к проверке выполнения спринта (чек-лист приёмки)

Каждый спринт считается выполненным только после прохождения **всех** пунктов ниже. Проверка проводится разработчиком, который не участвовал в реализации спринта (крочеки), и фиксируется в коммите приёмки.

### 7.1. Общие требования (обязательны для любого спринта)

- [ ] Код собирается без ошибок: `cargo build --release` проходит чисто.
- [ ] `cargo clippy` — ноль предупреждений уровня `warning` и выше.
- [ ] `cargo fmt` применён ко всем изменённым `.rs` файлам.
- [ ] AGENTS.md обновлён **до** начала написания кода (раздел 4 — контракты MCP, раздел 5 — модели данных, раздел 3 — архитектура при изменениях).
- [ ] PROJECT_PLAN.md обновлён (этапы, критерии готовности, риски) если спринт меняет дорожную карту.
- [ ] Все существующие тесты проходят: `cargo test` (если тесты есть).
- [ ] JSON-RPC 2.0 обработка ошибок: каждый инструмент возвращает `{jsonrpc:"2.0", id, error}` при некорректных входных данных.
- [ ] inputSchema валидирует входные параметры (отсутствие обязательного поля → ошибка, неверный тип → ошибка).

### 7.2. Требования к MCP-инструментам (если спринт реализует инструмент)

- [ ] Инструмент зарегистрирован в `mcp_tools()` с `name`, `description`, `input_schema`.
- [ ] Handler возвращает структурированный `Result<Value, Value>`, не вызывает `panic!`/`unwrap()`.
- [ ] Инструмент вызывается через HTTP `POST /mcp` и возвращает корректный JSON-RPC ответ.
- [ ] inputSchema соответствует разделу 4 AGENTS.md (поля, типы, required, enum).
- [ ] Выходной документ соответствует схеме из раздела 4 AGENTS.md.

### 7.3. Требования к базе данных (если спринт меняет модели)

- [ ] Миграция добавлена в `db::run_migrations` с `CREATE TABLE IF NOT EXISTS`.
- [ ] Старая схема не ломается (обратная совместимость).
- [ ] Новые таблицы/колонки отражены в разделе 5 AGENTS.md.

### 7.4. Требования к валидации и анализу (спринты M4+)

- [ ] `process.validate` корректно обнаруживает: отсутствие start/end, изолированные элементы, шлюзы без входящего/исходящего потока, циклы без выхода.
- [ ] `process.analyze` возвращает массивы `bottlenecks`, `questions`, `suggestions` (не null, не отсутствующие).
- [ ] Отчёт анализа сохраняется в таблицу `analysis_reports`.

### 7.5. Повторная проверка (перепроверка результатов)

После исправления всех замечаний из первичной проверки:
- [ ] Повторно запускается полный набор проверок 7.1–7.4.
- [ ] Каждый MCP-инструмент, затронутый спринтом, вызывается минимум 3 раза подряд с валидными и невалидными аргументами — результат стабилен.
- [ ] Составляется акт приёмки спринта (текстовый файл в `tests/acceptance/sprint_N.md`) со списком пройденных и не пройденных пунктов.
- [ ] Акт приёмки прикрепляется к коммиту завершения спринта.

---

### 7.6. Запреты (автоматически проваливают спринт)

- Любой `panic!`, `unwrap()`, `expect()` в коде обработки MCP-запросов (кроме инициализации при старте).
- Жёстко заданные пути к файлам внутри кода (только через конфигурацию/аргументы).
- Отправка данных пользователя в сеть без явного предупреждения (локальность по умолчанию).
- Отсутствие обновления AGENTS.md при изменении MCP-контракта или модели данных.

---

## 8. Текущий статус проекта (честный доклад)

### Стадия: M1 — Ядро и MCP-сервер (завершён) + M2 — Фронтенд (в процессе)

Пройдено:
- `README.md` — описание проекта для пользователей (есть).
- `AGENTS.md` — технический манифест для разработчиков (есть, обновлён).
- `PROJECT_PLAN.md` — дорожная карта и этапы разработки (есть).
- Определение требований (завершено conceptually).
- Утверждение стека технологий: Rust + Tauri v2 + SQLite + quick-xml (утверждено в документации).
- `cargo check` — код компилируется без ошибок типов/синтаксиса.
- SQLite схема и миграции (6 таблиц: projects, diagrams, elements, flows, analysis_reports, process_metrics).
- MCP-сервер на axum, Streamable HTTP, порт 3100, JSON-RPC 2.0.
- Релизная сборка проходит (`cargo build --release`, bpm-ai-studio.exe 10.5 МБ).
- Все 9 интеграционных тестов проходят (`cargo test --test mcp_tests`).

MCP-инструменты, реализованные в коде (14 из ~20 запланированных):
- ✅ `process.create` — создание процесса + сохранение проекта и диаграммы в SQLite
- ✅ `process.open` — открытие диаграммы по diagramId или filePath
- ✅ `process.save` — сохранение пути к файлу в проекте
- ✅ `process.export_xml` — экспорт BPMN 2.0 XML (из БД или генерация)
- ✅ `process.import_xml` — импорт BPMN 2.0 XML с валидацией
- ✅ `process.add_element` — добавление элемента в БД
- ✅ `process.connect` — создание sequenceFlow между элементами
- ✅ `process.update_element` — частичное обновление свойств элемента
- ✅ `process.delete_element` — удаление элемента и связанных потоков
- ✅ `process.clone_element` — клонирование элемента
- ✅ `process.get_diagram` — получение полной модели диаграммы (элементы, потоки, пулы, дорожки)
- ✅ `process.validate` — статическая валидация (start/end, шлюзы, изолированные элементы, циклы без выхода)
- ✅ `process.analyze` — статический анализ по CBOK (узкие места, вопросы, предложения, отчёт в БД)
- ✅ `knowledge_base.search` — поиск по статьям базы знаний BPM CBOK из папки `knowledge/` (релевантность, отрывки, теги)
- ✅ `system.status` — статус сервера

База знаний (папка `knowledge/`):
- 8 статей по BPM CBOK с YAML frontmatter (id, title, tags, audience, related, updated)
- Статьи доступны через `knowledge_base.search` для агентов и через панель "База знаний" в.frontend для человека

Фронтенд (React + TypeScript + Vite + Tauri):
- ✅ `src/App.tsx` — главная панель: создание процесса, валидация, анализ CBOK, экспорт XML, переключатель вида Canvas / База знаний
- ✅ `src/components/Canvas.tsx` — SVG-холст с рендером элементов, клик, drag-and-drop
- ✅ `src/components/Toolbar.tsx` — панель элементов (события, задачи, шлюзы, контейнеры)
- ✅ `src/components/PropertiesPanel.tsx` — свойства элемента, удаление
- ✅ `src/components/KnowledgePanel.tsx` — панель знаний: поиск по статьям CBOK, просмотр отрывков, детальный просмотр статьи
- ✅ `src/components/StatusBar.tsx` — статус MCP-сервера, счётчики
- ✅ `src/mcp_client/index.ts` — клиент для JSON-RPC 2.0 вызовов к localhost:3100/mcp
- ✅ `src/stores/diagram.ts` — Zustand-хранилище диаграммы
- ✅ `src/vite-env.d.ts` — типы ImportMetaEnv
- ✅ `npm run build` — сборка проходит (170 KB бандл)
- ✅ `npx tsc --noEmit` — TypeScript строгий режим без ошибок

**Не начато:**
- Репозиторий на GitHub — создан (`https://github.com/ltsamif-creator/bpm-ai-studio`), ветка `main` синхронизирована.
- Инструменты: `idef0.*`, `templates.list`, `templates.apply`, `system.settings.get/set`.
- Установщик скрипт создан (`installer/bpm_ai_studio.iss`), не собран (требует Inno Setup).
- Тесты: 9 интеграционных тестов проходят; unit-тесты нужны.
- Шаблон акта приёмки спринта создан (`tests/acceptance/SPRINT_TEMPLATE.md`).
- Папки `skills/`, `examples/` созданы, но пусты.
- База данных `bpm_ai_studio.db` создана миграциями, таблицы пусты (0 строк).

### Оценка готовности к MVP

| Критерий MVP | Статус |
|--------------|--------|
| Установка через .msi/.exe | ⚠️ Скрипт Inno Setup готов, не собран |
| Создать BPMN-процесс через агента | ⚠️ Через MCP `process.create` + UI фронтенда |
| Статическая валидация + уточняющие вопросы | ✅ `process.validate` и `process.analyze` реализованы |
| Экспорт в BPMN 2.0 XML | ✅ `process.export_xml` реализован (из БД + UI кнопка) |
| Подключение любого MCP-агента | ✅ 15 инструментов на 127.0.0.1:3100 |

### Требования к окружению для сборки

Для сборки под Windows требуется MinGW-w64 (установлен через winget: `BrechtSanders.WinLibs.POSIX.UCRT`). PATH нужно обновить после установки. Альтернатива: Visual Studio Build Tools с Windows SDK.

### Вывод

Проект находится на **стадии M1 (завершён) + M2 (фронтенд в процессе)**. Бэкенд функционален на уровне 15 MCP-инструментов (включая `knowledge_base.search`). Фронтенд создан с панелью знаний BPM CBOK и подключён к MCP-серверу. Осталось: инструменты idef0/шаблоны/настройки, установщик, unit-тесты. Ожидаемая продолжительность до MVP: 約 8–12 недель.

---

## 9. Правила разработки

1. **Контракт 우선:** перед реализацией нового MCP-инструмента обновить `AGENTS.md` (раздел 4), затем написать handler, затем frontend.
2. **JSON Schema:** каждый MCP-инструмент должен иметь строгую `inputSchema`. Валидация входных данных обязательна.
3. **Обработка ошибок:** все MCP-вызовы возвращают JSON-RPC 2.0 с полем `error` при неудаче. Не паниковать в Rust; использовать `Result` и корректные сообщения.
4. **Локальность:** данные по умолчанию не покидают компьютер. Если используется облачная LLM — показывать предупреждение пользователю.
5. **Тестирование:** unit-тесты на парсер BPMN, валидатор и анализатор. Интеграционные тесты на MCP-сервер (запуск локального сервера, вызов инструментов через HTTP).
6. **Стиль кода:** `cargo clippy`, `cargo fmt`, `rustfmt`. Frontend: TypeScript `strict: true`, ESLint.
7. **Сборка:** `cargo build --release` для бэкенда; `tauri build` для инсталятора.
8. **Версионирование:** семантическое версионирование (SemVer) для приложения и MCP-контракта.
9. **Сверка с CBOK:** любое изменение в инструментах или моделях должно соответствовать разделам конспекта BPM CBOK (главы 2–11, приложения A–D).
10. **Терминология:** любой перевод интерфейса, документации, промптов или скилов должен использовать общепризнанные термины BPMN 2.0 / BPM CBOK / ABPMP. Запрещён неквалифицированный перевод ("суржик", машинный перевод без редактуры). Для каждого языка ведётся глоссарий терминов.

## 10. Сборка и запуск (для разработчика)

```bash
# Клонирование репозитория
git clone <repo>
cd "BPM AI Studio"

# Установка зависимостей Rust
cargo build

# Установка зависимостей frontend
npm install

# Режим разработки (Tauri dev)
cargo tauri dev

# Сборка релиза (инсталятор Windows)
cargo tauri build
```

## 11. Критерии готовности MVP

Пользователь (бизнес-аналитик) может:
1. Установить приложение через .msi/.exe.
2. Создать проект и нарисовать BPMN-диаграмму мышкой.
3. Подключить любого MCP-агента к локальному серверу.
4. Попросить агента добавить элементы, соединить их, экспортировать BPMN 2.0 XML.
5. Запустить `process.validate` и получить список ошибок/предупреждений.
6. Запустить `process.analyze` и получить узкие места + уточняющие вопросы (по методологии CBOK).
7. Сохранить проект локально и открыть его повторно.
8. Сохранить отчёт анализа в процессном репозитории.

## 12. Как поддерживать этот файл

AGENTS.md — живой документ. При любом изменении:
- MCP-инструментов (добавление, удаление, изменение схемы),
- Моделей данных,
- Архитектуры компонентов,
- Технологического стека,
- Соответствия разделам конспекта BPM CBOK,

обновить этот файл перед началом написания кода. Это техническое задание для всех агентов-разработчиков в проекте.