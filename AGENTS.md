# AGENTS.md

Read `docs/agent-quickstart.md` first — the minimal, high-signal guide for agents working in this repo: core entry points, common task recipes, build shortcuts, and **live UI testing over WebView2 remote debugging** (see `tools/agent-ui-debug/README.md` for the full workflow and script).

See `.github/copilot-instructions.md` for the fuller playbook: coding conventions, C++ and Rust formatting (`node tools/format-cpp.mjs --changed`, `node tools/format-rust.mjs --changed`), DSP/messaging essentials, and the change checklist.

## Core Project Rules

- **Never auto-commit.** Always wait for explicit user approval before committing.
- **UI parity (WebView + Nano Q):** Any UI feature or change must be implemented in **both** the WebView UI (`core/ui/`) and the native Nano Q UI (`nanoq/` + `core/src/uiclient/`) unless the user explicitly scopes the task to one UI only.
- **The backend owns persistent state; a UI is a view of it.** Every UI uses the same settings, messages and value formats: app settings (`core/ui/data/app-settings.json`), `uiSettings` and `uiViewState` (patches only). No key, file, cache format or fallback reader of one UI's own.
- **No third-party plugin benchmarks or references in the repo.** Do not name competing third-party audio plugins in committed code, comments, docs, tests, or commit messages. Compare against our own engines and cite public, generic prior art where credit is needed. (User-facing product integrations such as the Tone3000 model library import are unaffected.)
- **Original content only.** Write UI hints, docs, and curated data (such as Scale Guide descriptions and non-standard progressions) from scratch or standard music-theory references.
- **Real-time & profile safety:**
  - Keep audio-thread paths allocation- and lock-free; parameters needing a rebuild must use `DeferredRebuild`.
  - Engine tests constructing `PluginController` or touching the resource library must call `test::SetSettingsEnvRoot(<unique temp dir>)` first so they never write to the user's real profile.
- **Topic rules:** Focused engineering gotchas live under `.agents/rules/` and load on demand by topic.
