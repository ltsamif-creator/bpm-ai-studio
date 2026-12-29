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

## 1.3. Инициатива «Неутомимый аналитик»: автономный перебор вариантов процесса

**Суть.** ИИ-агенты и модели способны работать долго и неустанно. Им можно поручить моделирование методов перебора вариантов организации процесса, чтобы искать «идеальный» процесс с минимальными потерями времени (ожидание, лишние передачи, согласования, возвраты на доработку, простои). Агент перебирает десятки допустимых конфигураций там, где человек успевает рассмотреть одну-две.

**Неприкосновенные инварианты (проверяются для каждого варианта):**
- **Логика компетенций:** каждая задача выполняется ролью, обладающей нужной компетенцией и полномочиями; ответственность за решения сохраняется и не передаётся роли без квалификации.
- **Передаваемая информация:** каждый шаг получает необходимые входы и передаёт выходы; цепочки документов, данных, переменных, уведомлений и контрольных точек не разрываются.
- **Логика процесса:** условия ветвления, бизнес-правила, события начала/завершения и результат для клиента сохраняются.
- Вариант, нарушающий любой инвариант, отклоняется либо явно помечается как требующий отдельного организационного решения (изменение компетенций, полномочий или информационных потоков).

**Оценка вариантов:** время цикла (обработка + ожидание), доля ожидания и передач, VA-share, число передач между ролями, WIP и пропускная способность (закон Литтла), загрузка ресурсов (60–80 %), стоимость, качество и риски, сложность внедрения. Результат — Парето-множество TO-BE-предложений с отчётом-обоснованием, допущениями и списком затронутых компетенций и информации, а не один «окончательный» ответ.

**Границы и этика:** агент готовит черновики-предложения для аналитика и владельца процесса и не заменяет AS-IS автоматически; при отсутствии метрик AS-IS оценки даются только как диапазоны с допущениями; данные остаются локальными; изменения бизнес-правил и контрольных точек требуют подтверждения человека.

**Соответствие BPM CBOK:** глава 5 (анализ процессов и потери), глава 6 (18 принципов проектирования: устранение потерь, минимум передач, фокус на ценности, реинжиниринг перед автоматизацией), глава 7 (4 оси эффективности и метрики).

**Статус в v0.1.0:** инициатива зафиксирована в `README.md`, `PROJECT_PLAN.md` (этап M8) и базе знаний — статья `knowledge/09-tireless-analyst.md` (доступна в UI и через `knowledge_base.search`; содержит протокол перебора и правила для ИИ-агента). Отдельных MCP-инструментов перебора пока нет; их добавление требует согласования контракта (раздел 4) и обновления этого файла.

---

## 2. Технологический стек (рекомендуемый)

| Слой | Решение | Обоснование |
|------|---------|-------------|
| Язык бэкенда | **Rust** | Производительность, безопасность памяти, компактный бинарник, зрелая экосистема MCP |
| Desktop фреймворк | **Tauri v2** (на перспективу; в v0.1.0 UI открывается в браузере) | WebView2 под Windows, маленький размер, нативный доступ к файловой системе |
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

Фактическая реализация v0.1.0 — автономный локальный сервер на Rust/axum, который отдаёт собранный React-интерфейс и MCP-сервер по одному HTTP-порту `127.0.0.1:3100`. Tauri в текущей сборке не подключён (ни как runtime, ни как зависимость в `Cargo.toml`); desktop-поставка — установщик Inno Setup, запускающий `bpm-ai-studio.exe` и открывающий UI в системном браузере.

```
┌──────────────────────────────────────────────────────────────┐
│ BPM AI Studio (Rust + axum, bpm-ai-studio.exe)               │
│                                                              │
│  Frontend (React/TS → src-tauri/gen/dist → {app}\www)        │
│     │  HTTP GET /            │ POST /mcp (JSON-RPC 2.0)      │
│     ▼                        ▼                               │
│  axum static server     MCP Streamable HTTP (127.0.0.1:3100) │
│     │                        │                               │
│     └──────────┬─────────────┘                               │
│                ▼                                             │
│  Rust Core: bpmn_engine/parser, handlers/*, db (SQLite)      │
│  SQLite: %LOCALAPPDATA%\BPM AI Studio\bpm_ai_studio.db       │
│  Knowledge: {app}\knowledge\*.md (13 статей: CBOK, ФСА, соглашение, инициатива) │
└──────────────────────────────────────────────────────────────┘
```

### Ответственность компонентов

- **Frontend (React/TS, `src/`):** визуальный редактор BPMN 2.0 (SVG-холст, панорамирование/масштаб, drag-and-drop, изменение размера, соединение потоков, инспектор свойств), панель базы знаний BPM CBOK, выезжающая панель результатов проверки/анализа, модальные окна создания/импорта/шаблонов.
- **Статический сервер (axum):** отдаёт `index.html`, `/assets/*` и SPA-fallback; защищает от path traversal, кэширует ассеты, ограничивает размер тела запроса; `/health` возвращает версию и статус.
- **MCP HTTP Server:** тот же axum-сервер, `POST /mcp`, JSON-RPC 2.0, Streamable HTTP; 33 инструмента (см. раздел 4), доступен любым MCP-клиентам (Claude, Cursor, OpenCode, свой агент), включая `org.*` (7) и `fca.*` (2) для ФСА, а также `convention.*` (2) для соглашения о моделировании.
- **Внутренний UI API (`/api/*`):** REST-эндпоинты того же axum-сервера, обслуживающие интерфейс приложения (реестр и иерархия процессов, оргструктура, ФСА, восстановление снимка для Undo/Redo). MCP-инструменты оргструктуры и ФСА (`org.*`, `fca.*`) зарегистрированы отдельно; детали — в разделах 4.9, 4.10 и 5.
- **Rust Core:** бизнес-логика, модель процесса, собственный парсер/генератор BPMN 2.0 XML (`quick-xml`), валидатор, статический анализатор CBOK, шаблоны процессов, IDEF0, оргструктура и функционально-стоимостной анализ (ФСА).
- **SQLite (`rusqlite`, bundled):** локальное хранение проектов, диаграмм, элементов, потоков, отчётов анализа, метрик.
- **База знаний (`knowledge/*.md`):** 13 статей с YAML frontmatter (8 статей BPM CBOK + 3 статьи по ФСА: `fsa_1_concept.md`, `fsa_2_methodology.md`, `fsa_3_tools.md` + статья об инициативе «Неутомимый аналитик» + статья о соглашении о моделировании `modeling_convention.md`); встроены в бандл фронтенда для панели «База знаний» и доступны агентам через `knowledge_base.search`.
- **Скилы агентов (`skills/`):** `interview-first/SKILL.md` (сначала интервью и допущения — потом модель; проверка соглашения через `convention.get`/`convention.list_presets`), `fsa-analyst/SKILL.md` (ФСА по 7 этапам, вопросы, формула «глагол + существительное», Ci/Fi/Ci−Fi, инструменты `org.*`/`fca.*`, требования ФСА из соглашения), `tireless-analyst/SKILL.md` (перебор вариантов).
- **Соглашение о моделировании (конвенция проекта):** таблицы `modeling_convention` и `convention_presets` в SQLite; 4 встроенных пресета (`quick_start`, `balanced`, `strict_bpmn`, `idef0`); страница UI «Соглашение о моделировании»; проверка диаграмм по соглашению в `process.validate` (поля `conventions` и `convention`); MCP `convention.get` и `convention.list_presets`; инварианты «Неутомимого аналитика» всегда уровня `error`.
- **IDEF0 поддержка:** IDEF0 — такой же процесс на холсте, как BPMN 2.0 (отдельной вкладки навигации нет). Тип диаграммы (`BPMN 2.0` или `IDEF0`) выбирается в модальном окне создания процесса; `process.create` с `type = "idef0"` создаёт проект и контекстную диаграмму A0 с ICOM. Холст `Idef0Canvas.tsx` рисует функциональный блок A0 со стрелками ICOM, инспектор `Idef0Inspector` редактирует название функции и списки стрелок с сохранением через `PUT /api/processes/:id/idef0`. Для IDEF0 недоступны BPMN-специфичные действия (проверка/анализ BPMN, экспорт XML, шаблоны, Undo/Redo, палитра BPMN). MCP `idef0.build_a0`, `idef0.refine`, `idef0.link_to_bpmn` сохранены.

### 3.1. Расположение файлов и переменные окружения

- **База данных:** по умолчанию `%LOCALAPPDATA%\BPM AI Studio\bpm_ai_studio.db` (вне каталога установки, чтобы обновления не затирали данные). При первом запуске, если рядом с exe есть старая `bpm_ai_studio.db`, она копируется в каталог данных. Переопределение — `BPM_STUDIO_DB_PATH`.
- **Статика:** `{app}\www` рядом с exe (в репозитории — `src-tauri/gen/dist`), переопределение — `BPM_STATIC_DIR`. Если `index.html` не найден, сервер сообщает об ошибке.
- **База знаний:** `{app}\knowledge` рядом с exe (fallback: `knowledge` относительно cwd / родительского каталога), переопределение — `BPM_KNOWLEDGE_DIR`.
- **Порт:** `BPM_PORT` (1–65535), по умолчанию `3100`. Если порт уже занят работающим экземпляром, второй процесс не падает, а открывает существующий URL (в интерактивном режиме) и завершается.
- **Браузер:** при успешном интерактивном старте автоматически открывается `http://127.0.0.1:<port>/` (под Windows — через `ShellExecuteW`, без консольного окна); отключение — `BPM_NO_BROWSER=1` (используется в тестах/CI) или флаг `--background`.
- **Фоновая служба (Windows):** release-бинарник собирается как GUI-приложение (`#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]`) — консольное окно не появляется и его нельзя случайно закрыть. Установщик прописывает автозапуск при входе пользователя в `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (`"...\bpm-ai-studio.exe" --background`); сборка из `%LOCALAPPDATA%` может включить его командой `bpm-ai-studio.exe --install-autostart`, выключить — `--uninstall-autostart`.
- **CLI-флаги:** `--background` (запуск без браузера и без окна), `--open` (принудительно открыть браузер), `--install-autostart` / `--uninstall-autostart` (управление автозапуском HKCU Run), `--shutdown` (остановить запущенный экземпляр через локальный `POST /api/shutdown`; используется деинсталлятором и обновлением), `--no-tray` (не показывать значок в трее; также переменная `BPM_NO_TRAY=1` для тестов/CI). Повторный запуск exe ярлыком при работающем сервере просто открывает браузер и завершается.
- **Значок в системном трее (Windows):** сервер создаёт скрытое окно класса `BpmAiStudioTrayWindow` и добавляет значок `Shell_NotifyIconW` (иконка из ресурса exe, ID 1; при перезапуске проводника восстанавливается по сообщению `TaskbarCreated`). Клик по значку открывает UI; контекстное меню: «Открыть BPM AI Studio», «Открыть журнал сервера», «Остановить сервер и выйти» (`watch`-канал завершения). Значок удаляется при остановке сервера. Сборка иконки: `assets/bpm-ai-studio-logo.svg` → PNG/ICO (`assets/bpm-ai-studio.ico`, 7 размеров 16–256), `src-tauri/build.rs` встраивает ресурс через `windres` (`1 ICON`), установщик использует `SetupIconFile`.
- **Логи:** в фоновом режиме и в release-сборке под Windows — файл `%LOCALAPPDATA%\BPM AI Studio\logs\server.log` (ротация в `server.old.log` при размере > 5 МБ); в debug-сборке — консоль. `RUST_LOG` управляет уровнем логирования.

## 4. MCP-интерфейс (контракт для агентов)

Транспорт: **Streamable HTTP** (`POST /mcp`), JSON-RPC 2.0. Порт по умолчанию: `3100` (настраивается). Аутентификация: опциональная (`MCP_API_KEY`), по умолчанию отключена (локальный доступ).

Каждый инструмент имеет:
- `name` — уникальное имя.
- `description` — для LLM.
- `inputSchema` — JSON Schema (Draft 07).
- `handler` — Rust-функция, возвращающая structured ответ.

### 4.1 Жизненный цикл процесса

#### `process.create`
Создаёт новый процесс: пустой BPMN 2.0 (по умолчанию) или контекстную диаграмму IDEF0 A0 (с реальным проектом в `projects`).

Вход:
```json
{
  "type": "object",
  "properties": {
    "name": {"type": "string"},
    "type": {
      "type": "string",
      "enum": ["bpmn", "idef0"],
      "default": "bpmn",
      "description": "Тип диаграммы: BPMN 2.0 или IDEF0"
    },
    "bpmn_xml": {"type": "string", "description": "Опциональный существующий BPMN 2.0 XML для импорта (только для type = bpmn)"},
    "inputs": {"type": "array", "items": {"type": "string"}, "description": "IDEF0 (A0): входы (I)"},
    "outputs": {"type": "array", "items": {"type": "string"}, "description": "IDEF0 (A0): выходы (O)"},
    "controls": {"type": "array", "items": {"type": "string"}, "description": "IDEF0 (A0): управление (C)"},
    "mechanisms": {"type": "array", "items": {"type": "string"}, "description": "IDEF0 (A0): механизмы (M)"}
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
    "name": {"type": "string"},
    "type": {"type": "string", "enum": ["bpmn", "idef0"]},
    "idef0Json": {
      "type": "object",
      "description": "Только для type = idef0: { functionId, name, type: 'A0', inputs, outputs, controls, mechanisms }"
    },
    "elementCount": {"type": "number"},
    "flowCount": {"type": "number"},
    "message": {"type": "string"}
  },
  "required": ["processId", "diagramId"]
}
```

Ошибки входных данных (неизвестный `type`, `bpmn_xml` вместе с `type = "idef0"`, нестроковые элементы ICOM-массивов) возвращаются как JSON-RPC `error` с кодом `-32602`.

#### `process.open`
Открывает существующий проект/диаграмму по `diagramId` (или по пути к файлу `filePath`).

Вход: `{ "diagramId": "string" }` (либо `{ "filePath": "string" }`)
Выход: `{ "processId": "string", "diagramId": "string", "name": "string", "type": "bpmn" | "idef0", "idef0Json": object | null, "elements": [...], "flows": [...] }`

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
- **Узкое место:** элемент с высокой степенью связности (много входящих потоков) или задача без assigned role.
- **Пропущенная переменная:** шлюз с `conditionExpression`, но переменная в условии не объявлена в модели.
- **Пропущенный вход/выход:** процесс без start/end, задача без входного или выходного потока.
- **Потери времени (инициатива «Неутомимый аналитик»):** петли доработки (обратные рёбра графа потоков, rework loops) и передачи работы между ролями (поток между задачами с разными `properties.role`, handoffs) добавляются в `bottlenecks` с `rootCause`; при их наличии добавляется предложение `eliminateWaste`.
- **Вопросы к аналитику:** «Кто отвечает за эту задачу?», «Какое значение переменной определяет ветку «Да»?», «Что происходит при ошибке в этой задаче?», «Где точки передачи ответственности между отделами?», «Какие метрики эффективности привязаны к этому процессу?»

### 4.6 IDEF0

Для создания и редактирования IDEF0 из интерфейса используется `process.create` с `type = "idef0"` и UI API `PUT /api/processes/:id/idef0`; инструменты `idef0.*` ниже остаются доступными агентам через MCP (декомпозиция и связь с BPMN).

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
Поиск по методологии и лучшим практикам BPM CBOK.

Вход: `{ "query": "string", "limit?": number }`
Выход: `{ "results": [{ "id": "string", "title": "string", "tags": ["string"], "audience": ["string"], "excerpt": "string", "score": number, "file": "string", "file_path": "string" }], "query": "string", "count": number }`

Поле `file` — каноническое (путь к `.md`-статье), `file_path` дублирует его для обратной совместимости. Выдержка (`excerpt`) строится по символам UTF-8, а не по байтам, поэтому кириллица и другие многобайтовые алфавиты не приводят к панике.

#### `templates.list`
Список доступных шаблонов процессов (референсные модели: SCOR, APQC PCF, цепочка создания ценности Портера, SIPOC, Order-to-Cash, Procure-to-Pay).

Вход: `{}`
Выход: `{ "templates": [{ "id": "string", "name": "string", "description": "string" }], "count": number }`

#### `templates.apply`
Применяет шаблон (только по запросу пользователя): создаёт новую диаграмму в проекте, парсит BPMN XML шаблона и наполняет таблицы `elements`/`flows`.

Вход: `{ "templateId": "string", "projectId": "string" }`
Выход: `{ "diagramId": "string", "templateId": "string", "name": "string", "description": "string", "elementCount": number, "flowCount": number, "message": "string" }`

### 4.8 Системные инструменты

#### `system.status`
Версия приложения, статус MCP-сервера, фактический порт (из `BPM_PORT`, по умолчанию 3100).

#### `system.settings.get` / `system.settings.set`
Чтение/запись конфигурации (путь к скилам, директория методологии, предпочитаемая LLM, порт MCP).

#### Уточнения по BPMN XML
- `process.create` с `bpmn_xml` парсит XML и наполняет `elements`/`flows` (ID переназначаются на UUID).
- `process.import_xml` парсит BPMN 2.0 XML (включая namespace-префиксы и BPMN DI), переназначает ID и сохраняет геометрию; при ошибке парсинга возвращает JSON-RPC `error` без паники.
- `process.export_xml` при наличии элементов в БД генерирует BPMN 2.0 XML (`definitions`, `process`, `sequenceFlow`, `bpmndi:BPMNDiagram`/`BPMNShape`/`BPMNEdge`/`dc:Bounds`) и синхронизирует `diagrams.bpmn_xml`.

### 4.9 Внутренний UI API (`/api/*`, не MCP)

Эти эндпоинты предназначены для интерфейса приложения: реестр процессов, иерархия вызовов, оргструктура, ФСА и соглашение о моделировании; MCP-контракт (33 инструмента, включая `org.*`, `fca.*` и `convention.*`, см. 4.10–4.11) они не заменяют. Все ответы — JSON, ошибки — HTTP 4xx/5xx с телом `{ "error": "текст" }`.

**Реестр и структура процессов (BPMN):**
- `GET /api/processes` → `{ "processes": [{ "diagramId", "processId", "name", "type", "elementCount", "flowCount", "taskCount", "callActivityCount", "parentIds", "childCount", "createdAt", "updatedAt" }], "edges": [{ "parentDiagramId", "childDiagramId", "elementId", "elementName", "elementType" }], "count": number }`. Рёбра строятся по элементам `callActivity`/`subprocess` со свойством `properties.calledDiagramId`.
- `PATCH /api/processes/:id` `{ "name": "string" }` — переименовать процесс.
- `DELETE /api/processes/:id` — удалить диаграмму, её элементы, потоки, отчёты и параметры ФСА; ссылки `calledDiagramId` на неё в других диаграммах очищаются; осиротевший проект удаляется.
- `POST /api/processes/:id/children` `{ "childDiagramId": "string" }` — включить существующий процесс в структуру: создаёт на диаграмме родителя элемент `callActivity` со свойством `calledDiagramId` (проверяются дубликат и цикл). Либо `{ "name": "string" }` — создать новый дочерний процесс и сразу включить его. Ответ: `{ "success", "parentDiagramId", "childDiagramId", "elementId", "childName", "created", "parentName", "message" }`.
- `PUT /api/processes/:id/content` `{ "elements": [...], "flows": [...] }` — атомарно заменяет состав диаграммы снимком состояния (используется механизмом отмены/повтора действий Ctrl+Z / Ctrl+Y в интерфейсе). Сохраняет исходные `id` элементов и потоков, свойства, геометрию, `conditionExpression` и `waypoints`. Валидирует уникальность `id`, наличие обязательных полей, положительные ширину/высоту, ссылки потоков на существующие элементы; ошибки 400/404 не изменяют диаграмму. Ответ: `{ "success", "diagramId", "elementCount", "flowCount", "message" }`.
- `PUT /api/processes/:id/idef0` `{ "name"?: "string", "inputs"?: ["string"], "outputs"?: ["string"], "controls"?: ["string"], "mechanisms"?: ["string"] }` — обновляет контекстную диаграмму IDEF0 (название функции и ICOM-списки) в `diagrams.idef0_json` и синхронизирует `diagrams.name`. Поля необязательны (частичное обновление); пустое название, нестроковые элементы массивов и не-IDEF0 диаграмма → `400 Bad Request`; отсутствующая диаграмма → `404 Not Found`. Ответ: `{ "success": true, "diagramId", "name", "idef0Json", "message" }`.

**Оргструктура (BPM CBOK, главы 7 и 10):**
- `GET /api/org` → `{ "units": [{ "id", "name", "parentId", "description", "sortOrder", "createdAt", "updatedAt" }], "positions": [{ "id", "unitId", "name", "roleCode", "ratePerHour", "monthlyHours", "headcount", "description", "createdAt", "updatedAt" }], "unitCount": number, "positionCount": number }`.
- `POST /api/org/units` `{ "name", "parentId?", "description?" }`; `PATCH /api/org/units/:id` — изменить название/родителя/описание (циклы запрещены); `DELETE /api/org/units/:id` — только если нет дочерних подразделений и должностей.
- `POST /api/org/positions` `{ "unitId", "name", "roleCode?", "ratePerHour", "monthlyHours", "headcount", "description?" }`; `PATCH /api/org/positions/:id` — изменить поля; `DELETE /api/org/positions/:id` — удалить должность и очистить `properties.assigneePositionId` у задач.

**ФСА (функционально-стоимостной анализ, BPM CBOK глава 7):**
- `PUT /api/fca/params/:diagramId` `{ "frequencyMonth": number, "includeChildren": boolean }` — сохранить частоту запусков процесса в месяц и признак свёртки дочерних процессов.
- `GET /api/fca/report?diagramId=...` → отчёт: `summary` (трудоёмкость, стоимость на экземпляр и в месяц, FTE, доли VA/BVA/NVA, число неназначенных задач), `tasks`, `byPosition`, `byUnit`, `byValue`, `byProcess` (разрез по иерархии процессов), `warnings`, `params`.
- Расчёт использует свойства элементов: `durationMin` (длительность на экземпляр, мин), `valueType` (`VA` | `BVA` | `NVA`), `assigneePositionId` (должность из оргструктуры; при отсутствии — сопоставление `role` с названием/кодом должности), `calledDiagramId` (для `callActivity`/`subprocess` — рекурсивная свёртка затрат дочернего процесса при `includeChildren=true`). Ставка = `ratePerHour` должности; стоимость задачи = `durationMin / 60 * ratePerHour`. Задачи `serviceTask`/`scriptTask` без должности считаются автоматизированными (ставка 0). При отсутствии длительности, должности или ставки формируются предупреждения. **Важно:** если у `callActivity`/`subprocess` задана собственная `durationMin`, она учитывается как отдельная задача-вызов (сверх затрат дочернего процесса); для чистой свёртки без двойного счёта у элемента-вызова должны быть только `calledDiagramId` (и при необходимости `documentation`), без `durationMin`/должности. Без `includeChildren` такой вызов учитывается как задача с предупреждениями `missing_duration` / `missing_assignee`.
- `POST /api/shutdown` — локальная команда корректной остановки сервера (используется CLI `--shutdown` и деинсталлятором); ответ `{ "success": true, "message": "…" }`.

**Соглашение о моделировании (настройки проекта):**
- `GET /api/convention/get` → активное соглашение: `{ "id", "projectId", "name", "description", "isActive", "params": { "naming", "notation", "structure", "org", "fsa", "layout", "invariants", "strictness" }, "updatedAt" }`. Если соглашения ещё нет, создаётся значение по умолчанию (пресет `balanced`, `strictness = "warning"`).
- `GET /api/convention/list_presets` → `{ "presets": [{ "id", "code", "name", "description", "params" }], "count": 4 }`.
- `POST /api/convention/update` `{ "name"?, "description"?, "isActive"?, "params": {...} }` — валидирует регулярные выражения именования, диапазон `maxDecompositionDepth` (1–50), допустимые типы шлюзов; некорректные данные → `400 Bad Request`. Сохраняет соглашение и возвращает его.
- `POST /api/convention/apply_preset` `{ "code": "quick_start" | "balanced" | "strict_bpmn" | "idef0" }` (либо `{ "presetId": number }`) — заменяет `params` активного соглашения параметрами пресета, сохраняя название и описание; ответ — обновлённое соглашение с полем `presetCode`.

### 4.10 MCP-инструменты оргструктуры и ФСА (добавлены в v0.1.0+, всего 33 инструмента)

Оргструктура (BPM CBOK гл. 7, 10) и функционально-стоимостной анализ доступны агентам напрямую через MCP (те же операции, что в UI API; ошибки возвращаются как JSON-RPC `error` с кодом `-32602` для ошибок входных данных и `-32603` для внутренних):

- `org.get_structure` `{}` → `{ units, positions, unitCount, positionCount }` (аналогично `GET /api/org`).
- `org.create_unit` `{ name, parentId?, description? }` → `{ success, unit, message }`.
- `org.update_unit` `{ id, name?, parentId?, description? }` → `{ success, unit, message }` (циклы запрещены).
- `org.delete_unit` `{ id }` → `{ success, message }` (только пустое подразделение).
- `org.create_position` `{ unitId, name, roleCode?, ratePerHour?, monthlyHours?, headcount?, description? }` → `{ success, position, message }`.
- `org.update_position` `{ id, unitId?, name?, roleCode?, ratePerHour?, monthlyHours?, headcount?, description? }` → `{ success, position, message }`.
- `org.delete_position` `{ id }` → `{ success, clearedAssignments, message }` (очищает `properties.assigneePositionId` у задач).
- `fca.set_params` `{ diagramId, frequencyMonth?, includeChildren? }` → `{ success, params: { diagramId, frequencyMonth, includeChildren }, message }`.
- `fca.report` `{ diagramId }` → полный отчёт ФСА: `diagramId`, `processName`, `params`, `summary`, `functional`, `tasks`, `byPosition`, `byUnit`, `byValue`, `byProcess`, `warnings`.

**Функциональная часть ФСА (`functional` и поля задач):** для каждой задачи-носителя функции поддерживаются свойства элементов:
- `properties.functionFormula` — формулировка функции по правилу «глагол + существительное» (если не задана, используется название шага; `functionFormulaProvided=false` и задача попадает в `functional.missingFormulaTasks`);
- `properties.functionalType` — `main` | `auxiliary` | `excessive` | `missing`; если не задана, выводится эвристика из `valueType` (VA→main, BVA→auxiliary, NVA→excessive) с `functionalTypeSource="derived_from_value_type"`;
- `properties.significance` — значимость функции 0–10 (если не задана, диагноз `insufficient_data` и задача не участвует в расчёте `Fi`).

Отчёт `fca.report` для каждой задачи возвращает `functionFormula`, `functionalType`, `functionalTypeSource`, `significance`, `costShare` (Ci), `significanceShare` (Fi), `coefficient` (Ci − Fi в долях), `coefficientPercent` (п.п.), `diagnosis` (`overpriced` при Ci − Fi > +5 п.п., `underfunded` при < −5 п.п., `balanced`, `excessive`, `missing`, `insufficient_data`) и `functionalRecommendation`. Блок `functional` содержит: `theory`, `functionCount`, `explicitFormulaCount`, `missingFormulaCount`, `missingFormulaTasks`, `significanceAssessedCount`, `totalSignificance`, `byType`, `overpricedCount`, `underfundedCount`, `balancedCount`, `insufficientDataCount`, `excessiveCount`, `missingFunctionCount`, `excessiveCostPerInstance`, `excessiveCostMonth`, `problemZoneCount`, `problemZones`, `recommendations`.

**Скилы и знания по ФСА:** `skills/fsa-analyst/SKILL.md` (7 этапов, обязательные вопросы, протокол работы с `org.*`/`fca.*`, правила Ci−Fi, шаблоны отчёта); `skills/interview-first/SKILL.md` (вопросы об объекте, цели, форме ФСА, функциях, значимости, ставках, допущениях до моделирования); статьи `knowledge/fsa_1_concept.md` (`kb-diagrams-10`), `knowledge/fsa_2_methodology.md` (`kb-diagrams-11`), `knowledge/fsa_3_tools.md` (`kb-diagrams-12`).

### 4.11 MCP-инструменты соглашения о моделировании (добавлены в v0.1.0+, всего 33 инструмента)

- `convention.get` `{}` → активное соглашение о моделировании (то же, что `GET /api/convention/get`).
- `convention.list_presets` `{}` → `{ "presets": [...], "count": 4 }` (`quick_start`, `balanced`, `strict_bpmn`, `idef0`).

**Интеграция с валидацией (`process.validate`):** в ответ добавлены поля `conventions` (все нарушения соглашения: `{ "source": "convention", "rule", "elementId", "elementType", "message", "severity" }`) и `convention` (`{ "name", "strictness" }`). Нарушения с уровнем `strictness = "error"` добавляются в `errors` и делают `valid = false`; `warning` — в `warnings` (при `severity` фильтре `warning`/`all`); `info` — только в `conventions`. Исключения: нарушения инвариантов «Неутомимого аналитика» (`invariants.competencyLogic`, `invariants.transferredInformation`) **всегда** имеют `severity = "error"` независимо от `strictness`; нарушения компоновки (`layout.snapToGrid`) всегда `info`. Правила: `naming.task/event/gateway`, `notation.forbiddenElements/allowedGatewayTypes/requireStartEvent/requireEndEvent`, `structure.laneRequired/requireCallActivity`, `org.forbidUnnamedRoles/laneMustReferencePosition`, `fsa.requireFunctionFormula/requireFunctionalType/requireSignificance`, `layout.snapToGrid`, `invariants.competencyLogic/transferredInformation`.

**Знание и скилы по соглашению:** статья `knowledge/modeling_convention.md` (`kb-diagrams-13`); `skills/interview-first/SKILL.md` (протокол `convention.get`/`convention.list_presets` до моделирования и `process.validate` после); `skills/fsa-analyst/SKILL.md` (требования ФСА из соглашения и инварианты).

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
  updated_at TEXT, -- добавляется миграцией ensure_column для старых БД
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

### Таблица `org_units` (организационная структура, глава 10)
```sql
CREATE TABLE org_units (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  parent_id TEXT,              -- иерархия подразделений; NULL — корневое
  description TEXT,
  sort_order INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
```

### Таблица `org_positions` (должности и ставки для ФСА, главы 7 и 10)
```sql
CREATE TABLE org_positions (
  id TEXT PRIMARY KEY,
  unit_id TEXT NOT NULL,
  name TEXT NOT NULL,
  role_code TEXT,              -- альтернативный код для сопоставления с properties.role
  rate_per_hour REAL NOT NULL DEFAULT 0,   -- ставка затрат, ₽/час
  monthly_hours REAL NOT NULL DEFAULT 160, -- норма часов в месяц
  headcount INTEGER NOT NULL DEFAULT 1,    -- штатных единиц
  description TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  FOREIGN KEY (unit_id) REFERENCES org_units(id)
);
```

### Таблица `fca_params` (параметры ФСА процесса)
```sql
CREATE TABLE fca_params (
  diagram_id TEXT PRIMARY KEY,
  frequency_month REAL NOT NULL DEFAULT 1, -- частота запусков в месяц
  include_children INTEGER NOT NULL DEFAULT 1, -- свёртка дочерних процессов
  updated_at TEXT NOT NULL,
  FOREIGN KEY (diagram_id) REFERENCES diagrams(id)
);
```

### Таблица `modeling_convention` (активное соглашение о моделировании проекта)
```sql
CREATE TABLE modeling_convention (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  project_id INTEGER NOT NULL DEFAULT 1, -- задел на мультипроектность
  name TEXT NOT NULL DEFAULT 'Соглашение о моделировании',
  description TEXT,
  is_active INTEGER NOT NULL DEFAULT 1,
  params TEXT NOT NULL DEFAULT '{}', -- JSON: naming, notation, structure, org, fsa, layout, invariants, strictness
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
```

### Таблица `convention_presets` (справочник пресетов соглашения)
```sql
CREATE TABLE convention_presets (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  code TEXT NOT NULL UNIQUE, -- 'quick_start' | 'balanced' | 'strict_bpmn' | 'idef0'
  name TEXT NOT NULL,
  description TEXT,
  params TEXT NOT NULL DEFAULT '{}' -- JSON-шаблон параметров
);
```

**Иерархия процессов** отдельной таблицы не требует: связи «родитель → дочерний процесс» хранятся в элементах `callActivity`/`subprocess` через `properties.calledDiagramId` (JSON), что позволяет задавать их и через MCP (`process.add_element`/`process.update_element`), и через UI API. **Свойства элементов для ФСА и структуры:** `properties.assigneePositionId`, `properties.durationMin`, `properties.valueType`, `properties.role`, `properties.calledDiagramId`, а также функциональной модели ФСА: `properties.functionFormula`, `properties.functionalType` (`main` | `auxiliary` | `excessive` | `missing`), `properties.significance` (0–10). Новые поля хранятся в JSON `properties` и не требуют изменения схемы БД.

## 6. Структура репозитория

Фактическая структура на v0.1.0 (плановые каталоги `analyzer/`, `metrics/`, `config/`, `commands.rs`, `src/pages` пока не выделены — их логика находится в `handlers/` и `src/components/`):

```
BPM AI Studio/
├── src-tauri/                    # Rust бэкенд
│   ├── Cargo.toml
│   ├── build.rs                  # Встраивание иконки exe в ресурсы (windres)
│   ├── src/
│   │   ├── main.rs               # Точка входа: axum, статика, порт, БД, браузер, /api/*, CLI фоновой службы, логирование, трей
│   │   ├── lib.rs                # Экспорт модулей для тестов
│   │   ├── mcp_server.rs         # MCP: tools/list, tools/call, JSON-RPC 2.0
│   │   ├── db/mod.rs             # SQLite схема, миграции (11 таблиц)
│   │   ├── bpmn_engine/
│   │   │   ├── mod.rs            # Валидатор, анализ, модель
│   │   │   ├── model.rs          # Модель BPMN-элементов/потоков
│   │   │   └── parser.rs         # Парсер и генератор BPMN 2.0 XML (quick-xml)
│   │   └── handlers/
│   │       ├── mod.rs            # AppState, ApiError, ProcessHandlers::dispatch
│   │       ├── process.rs        # create, open, save, экспорт/импорт XML, элементы, validate, analyze
│   │       ├── registry.rs       # Реестр процессов, иерархия callActivity, привязка дочерних процессов
│   │       ├── org.rs            # Оргструктура: подразделения, должности, ставки
│   │       ├── fca.rs            # Функционально-стоимостной анализ (ФСА)
│   │       ├── convention.rs     # Соглашение о моделировании: параметры, пресеты, проверка диаграмм
│   │       ├── idef0.rs          # build_a0, refine, link_to_bpmn, update_diagram (UI API)
│   │       ├── kb.rs             # загрузка knowledge/*.md, скоринг, безопасные выдержки
│   │       ├── templates.rs      # 6 шаблонов процессов, парсинг и наполнение диаграммы
│   │       └── settings.rs       # system.settings.get/set
│   ├── tests/mcp_tests.rs        # 2 интеграционных теста MCP
│   ├── tests/api_tests.rs        # 8 интеграционных тестов UI API/MCP (реестр, оргструктура, ФСА, соглашение о моделировании, IDEF0 A0, миграция старой БД, восстановление снимка)
│   ├── gen/dist/                 # Сборка фронтенда (Vite outDir)
│   └── tauri.conf.json           # Конфигурация Tauri (на перспективу)
├── src/                          # Frontend (React + TypeScript + Vite)
│   ├── main.tsx, App.tsx         # Точка входа и композиция приложения
│   ├── index.css                 # Дизайн-система (светлая тема, системные шрифты)
│   ├── bpmn.ts, types.ts         # Справочник элементов BPMN, типы
│   ├── api.ts                    # Клиент внутреннего UI API /api/*
│   ├── components/
│   │   ├── Canvas.tsx            # SVG-холст: pan/zoom, drag, resize, connect, фигуры
│   │   ├── Toolbar.tsx           # Палитра элементов (pointer drag-and-drop и клик)
│   │   ├── PropertiesPanel.tsx   # Инспектор элемента (роль, должность, длительность, ценность, вызов процесса)
│   │   ├── ProcessRegistry.tsx   # Реестр процессов, поиск, иерархия вызовов
│   │   ├── OrgStructure.tsx      # Оргструктура: подразделения, должности, ставки
│   │   ├── FcaPanel.tsx          # ФСА: отчёт по стоимости, трудоёмкости, ценности
│   │   ├── ConventionsPage.tsx   # Соглашение о моделировании: параметры, пресеты, сохранение
│   │   ├── Idef0Canvas.tsx       # IDEF0 на холсте: функциональный блок A0, ICOM-стрелки, инспектор, легенда
│   │   ├── ResultsDrawer.tsx     # Вкладки «Проверка» и «Анализ CBOK» (включая info-замечания соглашения)
│   │   ├── KnowledgePanel.tsx    # База знаний BPM CBOK (Markdown-статьи)
│   │   ├── Modals.tsx            # Создание, импорт, шаблоны, соединение
│   │   ├── Markdown.tsx          # Локальный рендер Markdown статей
│   │   ├── StatusBar.tsx         # Статус сервера, счётчики, endpoint
│   │   └── icons.tsx             # SVG-иконки
│   ├── stores/diagram.ts         # Zustand-хранилище диаграммы
│   └── mcp_client/index.ts       # JSON-RPC клиент к /mcp, MCP_DISPLAY_ENDPOINT
├── assets/                       # Логотип и иконка приложения: bpm-ai-studio-logo.svg/.png, bpm-ai-studio.ico
├── knowledge/                    # 13 статей (*.md с YAML frontmatter: 8 BPM CBOK + 3 статьи по ФСА + соглашение о моделировании + инициатива)
├── skills/                       # Скилы агентов: interview-first/SKILL.md (интервью до моделирования), fsa-analyst/SKILL.md (ФСА), tireless-analyst/SKILL.md (перебор вариантов)
├── examples/                     # Заготовка для примеров (пока .gitkeep)
├── installer/
│   ├── bpm_ai_studio.iss         # Inno Setup 7 (PrivilegesRequired=admin)
│   └── output/BPM_AI_Studio_Setup_0.1.0.exe
├── bpm_ai_studio.db              # Dev-БД (в git не хранится; установщик её не копирует)
├── AGENTS.md, PROJECT_PLAN.md, README.md
├── package.json, vite.config.ts, tsconfig.json
└── Cargo.toml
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
- [ ] UI компоненты синхронизированы с бэкендом (IDEF0 выбирается при создании процесса и редактируется на холсте через `process.create` и `PUT /api/processes/:id/idef0`).

### 7.2. Требования к MCP-инструментам (если спринт реализует инструмент)

- [ ] Инструмент зарегистрирован в `mcp_tools()` с `name`, `description`, `input_schema`.
- [ ] Handler возвращает структурированный `Result<Value, Value>`, не вызывает `panic!`/`unwrap()`.
- [ ] Инструмент вызывается через HTTP `POST /mcp` и возвращает корректный JSON-RPC ответ.
- [ ] inputSchema соответствует разделу 4 AGENTS.md (поля, типы, required, enum).
- [ ] Выходной документ соответствует схеме из раздела 4 AGENTS.md.
- [ ] Для новых инструментов добавлены интеграционные тесты в `src-tauri/tests/mcp_tests.rs`.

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

### Стадия: M1 (ядро и MCP) — завершён; M2 (визуальный редактор BPMN) — рабочий MVP; M3–M6 — частично

Что реально проверено и работает (v0.1.0, декабрь 2026):

- **Бэкенд:** `cargo build --release` проходит; бинарник `bpm-ai-studio.exe` (~9,2 МБ) объединяет axum-сервер статики и MCP Streamable HTTP на `127.0.0.1:3100` (порт через `BPM_PORT`). Неиспользуемые зависимости `tauri`, `tower-http`, `thiserror` удалены из `src-tauri/Cargo.toml`; Tauri-оболочка остаётся на перспективу.
- **MCP-инструменты:** все 33 зарегистрированы в `mcp_server.rs` и проверены через HTTP `POST /mcp` и интеграционные тесты: `process.*` (13), `idef0.*` (3), `knowledge_base.search`, `templates.*` (2), `org.*` (7: `get_structure`, `create_unit`, `update_unit`, `delete_unit`, `create_position`, `update_position`, `delete_position`), `fca.*` (2: `set_params`, `report`), `convention.*` (2: `get`, `list_presets`), `system.settings.get/set`, `system.status`. `system.status` возвращает фактический порт из `BPM_PORT`. Некорректные аргументы и неизвестные инструменты/методы возвращают JSON-RPC `error`.
- **BPMN 2.0 XML:** собственный парсер/генератор на `quick-xml` (`bpmn_engine/parser.rs`): namespace-префиксы и default namespace, BPMN DI (координаты/размеры), условия потоков, дорожки. DTD/DOCTYPE отклоняются (защита от XXE и entity expansion). `process.create` с `bpmn_xml`, `process.import_xml` и `templates.apply` наполняют `elements`/`flows`; `process.export_xml` генерирует валидный XML с DI. Некорректный XML возвращает JSON-RPC `error` без паники.
- **Шаблоны процессов:** `templates.apply` создаёт диаграмму в проекте, парсит XML шаблона и заполняет элементы/потоки (проверено: Order-to-Cash — 6 элементов, 5 потоков; round-trip export → import → validate → analyze).
- **База знаний:** 13 статей `knowledge/*.md` с YAML frontmatter (8 статей BPM CBOK + 3 статьи по ФСА `fsa_1_concept.md`, `fsa_2_methodology.md`, `fsa_3_tools.md` + статья о соглашении о моделировании `modeling_convention.md` + статья об инициативе «Неутомимый аналитик»); `knowledge_base.search` ищет по ним, возвращает `file` (и дублирующее `file_path`). `extract_frontmatter` поддерживает LF/CRLF, BOM, пустой frontmatter и обрезанные файлы; `excerpt` строится по символам UTF-8 (исправлена паника на кириллице, покрыта unit- и интеграционным тестами).
- **Инициатива «Неутомимый аналитик»:** концепция автономного перебора вариантов процесса с сохранением компетенций и передаваемой информации зафиксирована в `README.md`, `AGENTS.md` §1.3, `PROJECT_PLAN.md` (M8), статье `knowledge/09-tireless-analyst.md` и скиле `skills/tireless-analyst/SKILL.md` (протокол перебора, инварианты, правила для ИИ-агента). `process.analyze` статически выявляет петли доработки (rework loops) и передачи работы между ролями (handoffs) как источники потерь времени. Отдельных MCP-инструментов перебора пока нет — контракт требует согласования.
- **Фронтенд (React + TypeScript + Vite, `src/`):** светлая дизайн-система без внешних шрифтов/CDN; SVG-холст с панорамированием (инструмент «Рука» / средняя кнопка мыши), зумом, fit-to-content, перетаскиванием, изменением размера за 8 ручек **всех** элементов (задачи, контейнеры, артефакты свободно; события и шлюзы, включая XOR/AND/OR, — с сохранением квадратных пропорций, минимум 32 px), drag-and-drop из палитры (исправлено: `effectAllowed='copyMove'`, приём `application/x-bpm-element`/`text/plain`/`text`, dragenter/dragleave со счётчиком), добавлением по клику в свободное место, соединением потоков с условием; **множественное выделение**: Shift/Ctrl/Cmd+клик добавляет/исключает элемент, рамка (marquee) на пустом месте холста выделяет пересекающиеся элементы (с Shift — добавляет к текущему выделению), групповое перемещение перетаскиванием любого выделенного элемента (batch-сохранение через `process.update_element` с откатом при ошибке), групповое удаление клавишей Delete и из инспектора; **история действий (Undo/Redo)**: Ctrl+Z / Ctrl+Y (и Ctrl+Shift+Z), кнопки отмены/повтора в шапке, до 10 действий в стеке, снимки `elements + flows` до/после действия, восстановление через `PUT /api/processes/:id/content` (охватывает добавление, изменение свойств/имени, перемещение и групповое перемещение, ресайз, удаление, дублирование, создание потока, базовую цепочку; история сбрасывается при смене/создании/импорте процесса); инспектор элемента/потока/обзора/группы (состав выделения, удаление выбранных) с полями ФСА (длительность, тип ценности VA/BVA/NVA, должность) и вызовом процесса (`calledDiagramId`); выезжающая панель «Проверка»/«Анализ CBOK»; верхняя навигация «Холст / Реестр процессов / Оргструктура / ФСА / Соглашение о моделировании / База знаний» и быстрый переключатель процесса; страница «Соглашение о моделировании» (редактирование названия, описания, строгости и параметров всех групп, допустимые типы шлюзов, запрещённые элементы, инварианты, применение 4 пресетов, сохранение); реестр процессов с поиском, деревом иерархии вызовов, переименованием, удалением, привязкой существующего/созданием нового дочернего процесса; оргструктура (подразделения, должности, ставки, штат); панель ФСА (KPI, доли VA/BVA/NVA, предупреждения, таблицы по должностям, подразделениям, процессам и задачам); панель «База знаний» с Markdown; модальные окна создания/импорта/шаблонов; тосты; горячие клавиши; автосохранение в SQLite; восстановление последней диаграммы; стартовая цепочка «Начало → Задача → Конец»; на приветственном экране — карточка инициативы «Неутомимый аналитик».
- **Внутренний UI API:** `src-tauri/src/main.rs` (маршруты `/api/*`, `POST /api/shutdown`) + `handlers/registry.rs`, `handlers/org.rs`, `handlers/fca.rs`, `handlers/convention.rs`; клиент — `src/api.ts`. MCP-контракт расширен до 33 инструментов (`org.*` — 7, `fca.*` — 2, `convention.*` — 2) и синхронизирован с теми же обработчиками.
- **Статика и запуск:** сервер отдаёт `www` (Vite `outDir = src-tauri/gen/dist`), `/favicon.ico` → 204, защита от path traversal (400), `Cache-Control` для ассетов, лимит тела 16 МБ, `/health`. Второй экземпляр на занятом порту открывает уже работающий сервер (в интерактивном режиме) и выходит. Release-бинарник под Windows — GUI-subsystem без консольного окна; фоновая служба с автозапуском HKCU Run (`--background`), логи в `%LOCALAPPDATA%\BPM AI Studio\logs\server.log`, остановка `--shutdown`. БД по умолчанию — `%LOCALAPPDATA%\BPM AI Studio\bpm_ai_studio.db`; при первом запуске автоматически создаётся и мигрируется (старая БД рядом с exe переносится). Переменные окружения: `BPM_PORT`, `BPM_STUDIO_DB_PATH`, `BPM_KNOWLEDGE_DIR`, `BPM_STATIC_DIR`, `BPM_NO_BROWSER`.
- **Качество кода:** `cargo fmt` применён; `cargo clippy --all-targets -- -D warnings` — 0 предупреждений; `cargo test` — 20 тестов (10 unit в библиотеке: парсер BPMN, база знаний, соглашение о моделировании; 8 интеграционных UI API/MCP в `src-tauri/tests/api_tests.rs`, включая миграцию старой таблицы `elements` без `updated_at`, восстановление снимка диаграммы, org/fca MCP-инструменты, соглашение о моделировании и создание/обновление IDEF0 A0; 2 в `src-tauri/tests/mcp_tests.rs`) проходят; `npx tsc --noEmit`, `npm run build` и `cargo build --release` проходят без ошибок.
- **Проверка UI:** портативная раскладка (exe + www + knowledge + data) на порту 3210 проверена headless Edge через CDP: приветствие, создание процесса, добавление элементов, drag, resize, соединение с условием, валидация, анализ, база знаний, шаблоны, перезагрузка с восстановлением, drag-and-drop из палитры, навигация по разделам, реестр процессов с иерархией, оргструктура, ФСА с расчётом и редактирование длительности в инспекторе — без ошибок консоли. Перемещение элемента реальными событиями мыши (pointerdown → pointermove → pointerup) проверено: координаты сохраняются в БД, ошибок сохраняется 0. Также проверены CLI: `--shutdown`, `--install-autostart`, `--uninstall-autostart`, запись логов в файл.
- **Исправление ошибки перетаскивания:** в старых БД отсутствовала колонка `elements.updated_at`, из-за чего `process.update_element` (и очистка ссылок при удалении) падали с `no such column: updated_at`, а фронтенд откатывал позицию. Миграция `ensure_column` добавляет колонку идемпотентно; покрыто тестом `legacy_elements_table_is_migrated_and_updates_work`.
- **Множественное выделение и ресайз (проверено CDP реальными событиями мыши):** Shift+клик выбирает 2 элемента, групповое перетаскивание сдвигает оба в БД на одинаковую дельту, клик по пустому месту сбрасывает выделение, рамка выделяет только пересекающиеся элементы, у XOR-шлюза и startEvent отображаются 8 ручек, ресайз сохраняет квадрат (56×56 → 135×135; 44×44 → 83×83), Delete удаляет группу вместе со связанными потоками.
- **Отмена/повтор действий (проверено CDP):** Ctrl+Z отменяет перемещение (координаты в БД возвращаются), изменение размера, добавление элемента с палитры и удаление элемента вместе с потоками (восстанавливаются те же `id` и `conditionExpression`); Ctrl+Y повторяет действие; после 12 действий в стеке остаётся 10, 11-й Ctrl+Z ничего не меняет и показывает «Отменять нечего»; кнопки в шапке отражают доступность и подпись действия; ошибок консоли нет.
- **ФСА по теории (концепция, 7 этапов, инструменты):** в базу знаний добавлены 3 статьи (`fsa_1_concept.md`, `fsa_2_methodology.md`, `fsa_3_tools.md`) с id `kb-diagrams-10/11/12`; всего 13 статей. Добавлен скил `fsa-analyst/SKILL.md`, расширен `interview-first` вопросами ФСА. MCP: 9 новых инструментов (`org.*`, `fca.*`), в отчёт `fca.report` добавлен блок `functional` (формула функции, тип функции, значимость, Ci/Fi/Ci−Fi, диагнозы overpriced/underfunded/balanced/excessive/missing/insufficient_data, проблемные зоны и рекомендации) и поля задач; UI инспектора — поля `functionFormula`, `functionalType`, `significance`; панель «ФСА» показывает функциональный анализ. Проверено интеграционным тестом `mcp_exposes_org_and_fca_tools_with_functional_analysis` (33 MCP-инструмента, расчёт 900 ₽/экз., VA 600 ₽ — underfunded −8,33 п.п., NVA 300 ₽ — overpriced +8,33 п.п., отсутствие significance → insufficient_data).
- **Соглашение о моделировании:** добавлены таблицы `modeling_convention` и `convention_presets` (4 встроенных пресета: `quick_start`, `balanced`, `strict_bpmn`, `idef0`), модуль `handlers/convention.rs` (параметры именования/нотации/структуры/оргструктуры/ФСА/компоновки/инвариантов, валидация regex, проверка диаграмм `check_diagram`), UI-страница «Соглашение о моделировании» (`ConventionsPage.tsx`), MCP-инструменты `convention.get` и `convention.list_presets`, API `/api/convention/*`, интеграция с `process.validate` (поля `conventions` и `convention`, уровни `error`/`warning`/`info`; инварианты «Неутомимого аналитика» всегда `error`), статья `knowledge/modeling_convention.md` (`kb-diagrams-13`), обновлены скилы `interview-first` и `fsa-analyst`. Проверено интеграционным тестом `modeling_convention_get_presets_update_and_validation`: пресет `strict_bpmn` → нарушение `invariants.competencyLogic` уровня `error`; переключение на `info` → нарушение `naming.task` уровня `info`; некорректный regex → `400 Bad Request`.
- **Иконка и трей:** сгенерирован фирменный логотип `assets/bpm-ai-studio-logo.svg/.png` (индиго-градиент, стартовое событие, задача, шлюз-ромб с mint-акцентом, две ветки к конечным событиям) и мультиразмерный `assets/bpm-ai-studio.ico` (16, 24, 32, 48, 64, 128, 256). Иконка встроена в exe (`build.rs` → `windres`), используется установщиком (`SetupIconFile`), ярлыками и значком в системном трее. Проверено: скрытое окно `BpmAiStudioTrayWindow` создаётся, `Shell_NotifyIconW(NIM_ADD)` успешен, команда меню «Остановить сервер и выйти» корректно завершает процесс.
- **Установщик:** `installer/bpm_ai_studio.iss` (Inno Setup 7, `PrivilegesRequired=admin`, `CloseApplications=force`, `SetupIconFile=..\assets\bpm-ai-studio.ico`, `UninstallDisplayIcon`), результат — `installer/output/BPM_AI_Studio_Setup_0.1.0.exe`.
- **Документация:** `README.md` (английский), `AGENTS.md` (этот файл), `PROJECT_PLAN.md` (русский).

**Известные ограничения (честно):**
- Tauri runtime не подключён: UI открывается в системном браузере по локальному адресу; `src-tauri/tauri.conf.json` оставлен на перспективу.
- Редактирование и удаление уже созданных потоков в UI не реализовано: в MCP-контракте нет `process.update_flow`/`process.delete_flow` (добавление таких инструментов требует согласования с заказчиком). Поток можно создать с условием и просмотреть в инспекторе.
- IDEF0 во фронтенде поддерживает выбор типа при создании процесса, контекстную диаграмму A0 на холсте и редактирование названия функции и ICOM-стрелок; декомпозиция A1/A2 доступна только через MCP (`idef0.refine`), визуального редактора дочерних IDEF0-диаграмм пока нет.
- Панель «База знаний» использует статьи, встроенные в бандл при сборке Vite; бэкенд читает `knowledge/*.md` из каталога установки для `knowledge_base.search`.
- `skills/` содержит три скила: `interview-first/SKILL.md` — обязательный протокол «сначала интервью — потом модель» (агент не создаёт и не меняет диаграмму, пока не собрана полная информация о процессе и окружении; спрашивает про границы, роли, данные, бизнес-правила, метрики, допущения, необходимость ФСА/должностей/ставок, функции и значимость, связи с другими процессами; черновик — только по явному запросу с пометкой и списком допущений), `fsa-analyst/SKILL.md` — проведение ФСА по 7 этапам теории (обязательные вопросы этапов 1–3, формулировка функций «глагол + существительное», классификация, значимость 0–10, протокол работы с `org.*`/`fca.*`, интерпретация Ci/Fi/Ci−Fi и рекомендации) и `tireless-analyst/SKILL.md` (протокол «Неутомимого аналитика», ссылается на `interview-first` и `fsa-analyst`); `examples/` пока содержит только `.gitkeep`.
- Полноценная установка поверх `C:\Program Files (x86)\BPM AI Studio` требует прав администратора (UAC); автоматическая проверка выполнена на портативной копии релизной сборки. В рабочей среде без прав администратора новая версия развёрнута в `%LOCALAPPDATA%\BPM AI Studio\app` с автозапуском HKCU Run; для обновления Program Files нужно запустить новый установщик и подтвердить UAC.
- «Фоновая служба» — это не SCM-служба Windows (services.msc), а фоновый процесс текущего пользователя без консольного окна с автозапуском при входе (HKCU Run): так он работает с пользовательской БД в `%LOCALAPPDATA%` и не требует пароля учётной записи. Остановка — `bpm-ai-studio.exe --shutdown` или завершение процесса в Диспетчере задач.

### Оценка готовности к MVP

| Критерий MVP | Статус |
|--------------|--------|
| Установка через .exe | ✅ `installer/output/BPM_AI_Studio_Setup_0.1.0.exe` собран (Inno Setup); ⚠️ установка на чистую машину требует UAC |
| Создать BPMN-процесс через агента | ✅ 33 MCP-инструмента (включая `org.*`, `fca.*` и `convention.*`), проверено по HTTP и интеграционными тестами |
| Визуальный редактор BPMN | ✅ Холст, палитра, drag/resize, потоки, инспектор, автосохранение |
| Статическая валидация + уточняющие вопросы | ✅ `process.validate` и `process.analyze`, отчёт в `analysis_reports` |
| Экспорт/импорт BPMN 2.0 XML | ✅ С DI, кириллицей, conditionExpression, round-trip |
| Подключение любого MCP-агента | ✅ `http://127.0.0.1:3100/mcp` (порт настраивается через `BPM_PORT`) |
| База знаний BPM CBOK и ФСА | ✅ 13 статей: 8 CBOK + 3 статьи по ФСА + соглашение о моделировании + инициатива «Неутомимый аналитик»; панель в UI + `knowledge_base.search` |
| Соглашение о моделировании проекта | ✅ Пресеты (`quick_start`, `balanced`, `strict_bpmn`, `idef0`), страница настроек в UI, проверка диаграмм в `process.validate` с уровнями `error`/`warning`/`info`, инварианты «Неутомимого аналитика» всегда `error`, MCP `convention.get`/`convention.list_presets` |
| Шаблоны процессов | ✅ 6 шаблонов, `templates.apply` создаёт готовую диаграмму |
| Навигация по процессам и сложная структура | ✅ Реестр процессов, поиск, переименование, удаление, дерево иерархии вызовов (`calledDiagramId`), привязка/создание дочерних процессов |
| Оргструктура и ФСА (BPM CBOK гл. 7, 10) | ✅ Подразделения, должности, ставки; ABC-отчёт по должностям/подразделениям/процессам/типам ценности, свёртка дочерних процессов |
| Фоновая служба без окна терминала | ✅ GUI-subsystem exe, автозапуск HKCU Run, логи в файл, `--shutdown` |

### Требования к окружению для сборки

Для сборки под Windows требуется MinGW-w64 (установлен через winget: `BrechtSanders.WinLibs.POSIX.UCRT`). Добавьте `...\WinLibs\...\mingw64\bin` в `PATH` перед `cargo build`/`cargo test`. Inno Setup 7 — `ISCC.exe` (установлен в `%LOCALAPPDATA%\Programs\Inno Setup 7`). Для фронтенда — Node.js и `npm install`.

### Вывод

Проект находится на **стадии рабочего MVP**: ядро, MCP-сервер (33 инструмента, включая оргструктуру, ФСА и соглашение о моделировании), визуальный редактор BPMN 2.0, проверка/анализ CBOK, соглашение о моделировании с пресетами и проверкой диаграмм, ФСА по теории (функциональная модель, Ci/Fi/Ci−Fi), база знаний (13 статей, включая 3 статьи по ФСА, соглашение о моделировании и инициативу «Неутомимый аналитик»), скилы `interview-first` / `fsa-analyst` / `tireless-analyst`, шаблоны и BPMN 2.0 XML round-trip работают и покрыты тестами. До полноценного продукта осталось: согласовать и добавить инструменты редактирования потоков (при необходимости), визуальный редактор декомпозиции IDEF0 (A1/A2), расширение тестов UI/установки и решение по Tauri-оболочке, а также развитие инициативы «Неутомимый аналитик» по этапу M8 `PROJECT_PLAN.md`.

---

## 9. Правила разработки

1. **Контракт 우선:** перед реализацией нового MCP-инструмента обновить `AGENTS.md` (раздел 4), затем написать handler, затем frontend.
2. **JSON Schema:** каждый MCP-инструмент должен иметь строгую `inputSchema`. Валидация входных данных обязательна.
3. **Обработка ошибок:** все MCP-вызовы возвращают JSON-RPC 2.0 с полем `error` при неудаче. Не паниковать в Rust; использовать `Result` и корректные сообщения.
4. **Локальность:** данные по умолчанию не покидают компьютер. Если используется облачная LLM — показывать предупреждение пользователю.
5. **Тестирование:** unit-тесты на парсер BPMN, валидатор и анализатор. Интеграционные тесты на MCP-сервер (запуск локального сервера, вызов инструментов через HTTP).
6. **Стиль кода:** `cargo clippy`, `cargo fmt`, `rustfmt`. Frontend: TypeScript `strict: true`, ESLint.
7. **Сборка:** `cargo build --release` для бэкенда; `npm run build` для фронтенда; `ISCC.exe installer\bpm_ai_studio.iss` для инсталлятора Windows.
8. **Версионирование:** семантическое версионирование (SemVer) для приложения и MCP-контракта.
9. **Сверка с CBOK:** любое изменение в инструментах или моделях должно соответствовать разделам конспекта BPM CBOK (главы 2–11, приложения A–D).
10. **Терминология:** любой перевод интерфейса, документации, промптов или скилов должен использовать общепризнанные термины BPMN 2.0 / BPM CBOK / ABPMP. Запрещён неквалифицированный перевод ("суржик", машинный перевод без редактуры). Для каждого языка ведётся глоссарий терминов.

## 10. Сборка и запуск (для разработчика)

```bash
# Клонирование репозитория
git clone <repo>
cd bpm_ai_studio

# Установка зависимостей frontend
npm install

# Сборка фронтенда (outDir: src-tauri/gen/dist)
npm run build

# Сборка и тесты бэкенда (PATH должен содержать mingw64\bin)
cargo build --release
cargo test

# Сборка установщика Windows (Inno Setup 7)
"C:\Users\<user>\AppData\Local\Programs\Inno Setup 7\ISCC.exe" installer\bpm_ai_studio.iss
# → installer\output\BPM_AI_Studio_Setup_0.1.0.exe

# Локальный запуск без установки (debug-сборка пишет логи в консоль)
$env:BPM_NO_BROWSER = "1"; $env:BPM_PORT = "3100"
.\target\release\bpm-ai-studio.exe --background

# Фоновая служба Windows: автозапуск при входе пользователя (HKCU Run) и управление
.\target\release\bpm-ai-studio.exe --install-autostart
.\target\release\bpm-ai-studio.exe --uninstall-autostart
.\target\release\bpm-ai-studio.exe --shutdown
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