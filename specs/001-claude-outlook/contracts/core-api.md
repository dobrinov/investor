# Contract: Core, WebAssembly and Desktop

## Core (`crates/core`)

| Function | Purpose |
|---|---|
| `outlook::request(v, kind, args, today) -> Request { web, system, prompt }` | builds every request in [claude-requests.md](claude-requests.md) |
| `outlook::receive(v, kind, args, answer, today) -> Result<Value>` | checks an answer and works out the rest; changes nothing |
| `outlook::keep(v, outlook)` | stores an outlook that `receive` returned |
| `chance::settle_on(start, adjustments, years, ahead) -> (adjustments, chance)` | the little-data rule |
| `simulate::run(v, simulation, pack, today) -> SimulationResult` | |
| `simulate::save / remove(v, …)` | checks limits, then stores |
| `log::lines(settings, event) -> Vec<String>` | empty when switched off |
| `log::read(text) -> (Vec<Entry>, skipped)` | |
| `log::track_record(entries, today) -> TrackRecord` | |

`Request.web` comes from the kind alone. No argument can change it.

## WebAssembly (`crates/wasm`)

One function, `outlookCall(name, args, stamp, today)`, JSON in and out, over `outlook::call`. Names: `state`, `agree`, `request`, `receive`, `keep`, `forget`, `talk`, `simulate`, `save_simulation`, `remove_simulation`, `summaries`, `set_cost`, `log_settings`, `log_settings_now`, `log_lines`, `log_read`, `accept_instruction`, `use_instructions`. `outlook::WRITES` lists the ones that change the file; they run on a copy, so a failed one changes nothing.

## Assistant and MCP tools

Two reads are added: `outlook` (the latest one) and `simulate` (inputs as in the data model, saves nothing).

## Desktop commands (`desktop/src/main.rs`)

| Command | Rule |
|---|---|
| `claude_code_ask(id, system, prompt, web)` | adds `id` and a 10-minute limit |
| `claude_code_cancel(id)` | ends that process |
| `claude_code_model()` | the model behind the last answer, for the log |
| `append_log(invest, lines)` | writes to `{invest}.log`; creates it readable by the user only where the system allows |
| `read_log(invest)` | nothing when there is none |
| `delete_log(invest)` | only after the app has asked |

Each log command takes the `.invest` path, checks it ends in `.invest` and adds `.log` itself.
