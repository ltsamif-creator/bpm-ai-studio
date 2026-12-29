# BPMN AI Studio

Free desktop application for Windows that enables business analysts to design, analyze, and optimize business processes together with AI agents.

## Philosophy

**Business analysis used to be painfully slow.**

Before AI, a business analyst had to:
- Conduct dozens of interviews and surveys over weeks
- Build process diagrams by hand, box after box, arrow after arrow
- Constantly verify that every diagram fits into the overall process landscape
- Ensure every "thread" (flow) stays within its boundaries or is properly denoted
- Manually transcribe information gathered from the field into BPMN notation

This was not analysis. This was transcription. This was bureaucracy.

**In the era of AI, available to absolutely everyone, doing all of this by hand is a sin (кощунство).**

AI should not replace the analyst. AI should remove the drudgery — the manual drawing, the manual validation, the manual copying — so the analyst can do what actually creates value: **improving processes, improving organizations, improving the world.**

Business analysis is not about drawing boxes. It is about understanding how work flows, where it gets stuck, where value is lost, and how to make it better. BPMN AI Studio gives you the tools to skip the mechanical part and get straight to improvement.

## What BPMN AI Studio does

- **Visual BPMN 2.0 and IDEF0 editor** — choose the process type (BPMN 2.0 or IDEF0) when creating a process; both open on the same canvas workspace. BPMN features drag-and-drop process modeling, multi-selection (Shift/Ctrl+click or marquee rectangle), group move/delete, mouse resizing for every element type including XOR/AND/OR gateways and events, and undo/redo of up to 10 actions (`Ctrl+Z` / `Ctrl+Y` plus toolbar buttons). IDEF0 renders the A0 context diagram with ICOM arrows (inputs, controls, outputs, mechanisms) and lets you edit the function name and arrow lists in the inspector; the diagram is persisted in SQLite (`idef0Json`). IDEF0 build/refine/link tools remain available via MCP (visual decomposition A1/A2 is on the roadmap)
- **Modeling convention for the project** — a single modeling contract stored in SQLite: naming rules (regex patterns for processes, tasks, events, gateways), notation rules (required start/end events, allowed gateway types XOR/AND/OR/EventBased, forbidden elements), structure (decomposition depth, `callActivity`, lanes), org structure, FSA requirements, layout, strictness level (`info` / `warning` / `error`) and “Tireless Analyst” invariants (competency logic and transferred information — always reported as errors). Four built-in presets (`quick_start`, `balanced`, `strict_bpmn`, `idef0`) can be applied from the **Соглашение о моделировании** page; violations appear in `process.validate` (`conventions` and `convention` fields) with the configured severity
- **Interview-first and FSA agent skills** — `skills/interview-first/SKILL.md` requires AI agents to interview the analyst about the process, its environment, roles, data, metrics, assumptions, FCA needs and links to other processes before creating or changing any diagram, and to check the project convention (`convention.get`, `convention.list_presets`); `skills/fsa-analyst/SKILL.md` guides functional cost analysis through the 7 FSA stages, mandatory questions, function formulation "verb + noun", significance scoring, FSA requirements from the convention and Ci/Fi/Ci−Fi interpretation
- **Built-in MCP server (33 tools)** — connect any AI agent (Claude, Cursor, OpenCode, your own) to create diagrams, ask clarifying questions, find bottlenecks, manage the organizational structure (`org.*`), run functional cost analysis (`fca.report`, `fca.set_params`), read the modeling convention (`convention.get`, `convention.list_presets`) and export BPMN 2.0 XML — all through a local JSON-RPC 2.0 interface on `127.0.0.1:3100`
- **Process registry and hierarchy** — search, open, rename and delete processes; combine them into a multi-level structure with Call Activity links and a call tree
- **Organizational structure, functional cost analysis (FCA / ABC) and FSA theory** — departments, positions and hourly rates feed a BPM CBOK Chapter 7 report: labor cost and effort per instance and per month, FTE, VA/BVA/NVA shares, breakdowns by position, department and process, and roll-up of child processes. The functional FSA layer adds `functionFormula` (verb + noun), `functionalType` (main/auxiliary/excessive/missing), `significance` (0–10), cost share `Ci`, significance share `Fi`, coefficient `Ci − Fi` (±5 p.p.), diagnoses (`overpriced`, `underfunded`, `balanced`, `excessive`, `missing`, `insufficient_data`), problem zones and recommendations. Three built-in knowledge articles cover FSA concept and terminology, the 7-step methodology with checklists, and templates/tools
- **Built-in knowledge base (13 articles)** — BPM CBOK articles, three FSA theory articles (`fsa_1_concept.md`, `fsa_2_methodology.md`, `fsa_3_tools.md`), the modeling convention article (`modeling_convention.md`) and the “Tireless Analyst” initiative, available in the UI and via `knowledge_base.search`
- **Static validation** — checks for missing start/end events, isolated elements, gateways without flows, dead-end cycles, and violations of the project modeling convention with `error` / `warning` / `info` levels (Tireless Analyst invariants are always errors)
- **Process analysis (BPM CBOK)** — identifies bottlenecks, generates clarifying questions for the analyst, and suggests improvements based on the 18 design principles from BPM CBOK Chapter 6
- **BPMN 2.0 XML export/import** — standards-compliant process files, no Camunda Engine required
- **“Tireless Analyst” initiative (roadmap)** — agents systematically enumerate and model process variants to minimize time losses while preserving competency logic and transferred information
- **Background service on Windows** — no terminal window: the server starts hidden at sign-in, survives closing the browser, logs to a file and shows a logo icon in the system tray (click to open the UI, right-click for log/stop); the Start menu shortcut simply opens the UI
- **Local-first** — your data stays on your computer. No cloud LLM required unless you explicitly choose one.

## New initiative — “Tireless Analyst”: autonomous process enumeration

AI agents and models can work long and tirelessly. BPM AI Studio proposes to put that endurance to work not for a single clever suggestion, but for **systematic enumeration and modeling of process variants** in search of an ideal process with minimal time losses (waiting, unnecessary handoffs, approvals, rework, idle time).

A business analyst defines the AS-IS process and its constraints; agents then generate many candidate redesigns, validate them and compare them. Two invariants are non-negotiable in every variant:

- **Competency logic** — every step is still performed by a role that is qualified and authorized for it; decisions and accountability are never handed to an unqualified role.
- **Transferred information** — every step still receives all required inputs and passes on its outputs; documents, data, variables, notifications and control points stay intact.

Variants that cut time only by breaking a competency or an information flow are rejected or explicitly flagged as requiring an organizational decision. Valid candidates are evaluated on cycle time (processing + waiting), handoffs, WIP and throughput (Little's law), resource load, cost, quality and implementation risk — and returned as a Pareto set of TO-BE proposals rather than a single answer. The human analyst and process owner make the final call.

The initiative's protocol is described in the built-in knowledge base (article “Tireless Analyst”, available to humans and to agents through `knowledge_base.search`), in `AGENTS.md` §1.3, and in the roadmap `PROJECT_PLAN.md` (milestone M8). Dedicated MCP tools for variant enumeration are not implemented yet: the contract will be agreed and documented before any tool is added.

## Supported notations

- **BPMN 2.0** — process maps, tasks, events, gateways, flows, roles, variables
- **IDEF0** (modern) — functional decomposition A0, A1, A2 … with inputs, outputs, mechanisms, and controls (ICOM)

## Target audience

Business analysts working with AI technologies. The application is free, open source, and available worldwide.

## Core principles

- **Local-first:** data is stored on the user's computer; network access only by choice (cloud LLM)
- **LLM-agnostic:** the user connects their own local or cloud model
- **Abstraction for everyone:** the diagram is understandable not only to the analyst, but also to the customer
- **The agent asks, not guesses:** the AI forms clarifying questions about missing variables, roles, and bottlenecks

## Quick start

1. Download the installer (`BPM_AI_Studio_Setup_0.1.0.exe`) and install it on Windows.
2. Launch **BPM AI Studio** from the Start menu — the local server is already running as a hidden background service (no terminal window) and the editor opens in your default browser at `http://127.0.0.1:3100/`.
3. Create a process, draw a diagram or apply a template, choose the project modeling convention in **Соглашение о моделировании** (or apply a preset), run validation and CBOK analysis, combine processes in the **Реестр процессов** view, fill in **Оргструктура**, and review costs and value shares in **ФСА**. Export BPMN 2.0 XML when ready.
4. Connect any MCP agent (Claude, Cursor, OpenCode, your own) to the built-in Streamable HTTP endpoint `http://127.0.0.1:3100/mcp` (change the port with the `BPM_PORT` environment variable).
5. Browse the built-in knowledge base from the **База знаний** panel (13 articles, including the modeling convention and the “Tireless Analyst” initiative) or through the `knowledge_base.search` MCP tool.

All project data is stored locally in `%LOCALAPPDATA%\BPM AI Studio\bpm_ai_studio.db`. No cloud services are required.

### Background service (Windows)

The release executable is built as a GUI-subsystem application, so no console window appears. The installer registers auto-start at user sign-in (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, value `BPM AI Studio`, command `"…\bpm-ai-studio.exe" --background`). Closing the browser does not stop the server; launching the shortcut again simply reopens the UI.

While the server is running, its logo icon is shown in the Windows system tray (Windows 11 may place new icons in the hidden icons overflow `^` — drag it onto the taskbar to keep it always visible). Left-click opens the UI; right-click opens a menu with **Открыть BPM AI Studio**, **Открыть журнал сервера**, and **Остановить сервер и выйти**. The icon is restored automatically if Explorer restarts.

```powershell
bpm-ai-studio.exe --background           # start hidden, do not open the browser
bpm-ai-studio.exe --install-autostart    # enable auto-start for the current user (no admin required)
bpm-ai-studio.exe --uninstall-autostart  # disable auto-start
bpm-ai-studio.exe --shutdown             # gracefully stop the running server
bpm-ai-studio.exe --no-tray              # run without the tray icon (tests/CI; or BPM_NO_TRAY=1)
```

Server logs are written to `%LOCALAPPDATA%\BPM AI Studio\logs\server.log` (rotated to `server.old.log` above 5 MB). The Windows service implementation is a per-user background process rather than an SCM service, so it works with the user's own database and needs no account password. For normal use just leave it running; the UI lives at `http://127.0.0.1:3100/`.

The application logo (`assets/bpm-ai-studio-logo.svg` / `.png`, multi-size `assets/bpm-ai-studio.ico`) is embedded into `bpm-ai-studio.exe`, used by the installer (`SetupIconFile`), shortcuts and the tray icon.

## Building from source

```powershell
npm install
npm run build
cargo build --release
ISCC.exe installer\bpm_ai_studio.iss   # Inno Setup 7 → installer\output\BPM_AI_Studio_Setup_0.1.0.exe
```

For `cargo` builds on Windows you need MinGW-w64 (e.g. `BrechtSanders.WinLibs.POSIX.UCRT`) on `PATH` (including `windres`, which embeds the application icon into the executable) or Visual Studio Build Tools. To regenerate the icon from `assets/bpm-ai-studio-logo.svg`, render it to PNG at several sizes and pack the PNG entries into `assets/bpm-ai-studio.ico` (16, 24, 32, 48, 64, 128, 256).

## License

MIT / Apache 2.0 (planned).

## Documentation

- `AGENTS.md` — technical manifesto for developers and AI agents writing code for the product.
- `PROJECT_PLAN.md` — development roadmap and milestones.
