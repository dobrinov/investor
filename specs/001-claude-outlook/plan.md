# Implementation Plan: Claude Outlook, Simulations and Prediction Log

**Branch**: `001-claude-outlook` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/001-claude-outlook/spec.md`

## Summary

Positioning becomes the place to decide how to balance the portfolio. Claude first reads public pages knowing only which securities to look up, then advises on shares and dates with no web access. The core builds both requests, checks the answers and does all arithmetic. A new simulator compares mixes with fees, tax and conditions, by hand or set up by Claude. A plain text log beside the file records how each prediction was made, and a track record judges them. Everything ships in one release, built in the order of the user stories.

## Technical Context

**Language/Version**: Rust 2024 edition, TypeScript 6, Svelte 5

**Primary Dependencies**: Those already in use: serde, rust_decimal, chrono, Tauri. No new ones.

**Storage**: The encrypted `.invest` file, and `{name}.invest.log` as plain JSON Lines

**Testing**: `cargo test`, `cargo clippy`, `svelte-check`, Playwright with a stand-in Claude

**Target Platform**: Website (WebAssembly) and desktop app. Claude and the log are desktop only.

**Project Type**: Shared core with web, desktop, command line and MCP front ends

**Performance Goals**: A simulation of 15 holdings over 10 years redraws in under one second

**Constraints**: No server. No euro amounts to Claude. No request with both holdings and web access. Older files open.

**Scale/Scope**: One person, up to about 50 holdings, 20 simulations and some thousands of log lines. One screen reworked, about six new components, 12 languages.

## Constitution Check

| Principle | Before research | After design |
|---|---|---|
| I. Money stays local | Pass: consent list, two steps | Pass: the web switch comes from the request kind in the core, and links come only from findings |
| II. Core does the arithmetic | Pass | Pass: Claude does not send final chances, actions, costs or effects on the mix |
| III. Known, estimated, unknown | At risk: return and correlation figures have no sources yet | Pass if T004 is done: each figure has a source or is marked as an estimate on screen |
| IV. The person decides | Pass | Pass: suggestions go to a plan only when accepted, as do outcomes and instructions |
| V. Every surface | Pass | Pass: logic is in the core, simulations by hand work on the website |
| VI. Old files open | Pass | Pass: new fields have defaults. An older app drops them when saving, as the spec states |

The log is a plain file that shows shares. Principle I allows files the person switches on. It is off by default and the setting says so.

## Project Structure

### Documentation (this feature)

```text
specs/001-claude-outlook/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── claude-requests.md
│   ├── core-api.md
│   └── log-format.md
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
crates/core/src/
├── outlook.rs        # new: requests, answers, stored outlook
├── chance.rs         # new: adjustments and the little-data rule
├── assumptions.rs    # new: returns, volatility, correlations, with sources
├── simulate.rs       # new: paths, costs, likelihood
├── log.rs            # new: entries, reading, track record
├── positioning.rs    # new fields only
├── assistant.rs      # two read tools
└── error.rs          # messages
crates/wasm/src/lib.rs
desktop/src/main.rs   # log commands, time limit, cancel
web/src/lib/
├── outlook.svelte.ts # new: runs the steps and holds their state
├── simulate.ts       # new
├── log.ts            # new
└── locales/*.ts      # 12 languages
web/src/components/outlook/
├── Consent.svelte  Balance.svelte  Dates.svelte  Predictions.svelte
├── Ask.svelte      Simulations.svelte  TrackRecord.svelte  LogSettings.svelte
web/src/screens/Positioning.svelte   # tabs: Outlook, What's coming, Simulations, Track record, Conditions (the existing parts)
web/e2e/outlook.spec.ts              # new
```

**Structure Decision**: Keep the current layout. New behaviour goes in new files so it overlaps little with the uncommitted work on Positioning. The existing conditions, fit, "Try changes" and price change parts stay on the page in a tab of their own, Conditions.

## Risks

| Risk | Answer |
|---|---|
| Expected returns decide the advice, and have no sources yet | T004 comes before any simulation work |
| Claude sounds more certain than it is | The app lowers chances for little data and shows the historical rate beside each |
| A hostile page distorts findings | It cannot reach holdings. Each finding shows its page. The person decides |
| One large release waits on its slowest part | Each story is finished and tested on its own. Release can be cut after any of them if the person changes their mind |
| Few predictions settle at first | No score under 10. Some predictions settle within weeks |

## Complexity Tracking

No departures from the constitution.
