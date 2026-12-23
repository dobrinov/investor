# Investor Constitution

## Core Principles

### I. The Person's Money Stays on Their Computer

- Financial data MUST live in files the person owns: the encrypted `.invest` file, and files they
  switch on themselves. The project MUST NOT run a server that receives any of it.
- Anything sent to a model provider MUST be listed on screen before the first send, in plain words.
- One request MUST NOT both carry the person's holdings and be able to reach the web.
- Euro amounts, account and bank names and the person's name MUST NOT be sent by a feature unless
  the person chose that for that feature. The general assistant and the MCP server, which the person
  connects to a provider themselves, follow their own stated rules.
- Real holdings, amounts and passwords MUST NOT appear in the repository, tests, specs or designs.

Rationale: the repository is public and the data is as private as data gets.

### II. The Core Does the Arithmetic

- Every amount, share, fee, tax estimate and simulated path MUST be computed in `crates/core`.
- A model may supply judgement (a chance, a reason, a choice between options). It MUST NOT supply an
  amount the core can work out, and its input MUST be checked by the core before use.
- Books MUST use decimal arithmetic. Floating point is allowed only for estimates and simulations.

Rationale: a wrong sum in confident prose is worse than no sum.

### III. Say What Is Known, Estimated and Unknown

- A claim from the web MUST carry the page it was read on and the date it was read.
- An estimate MUST be marked as one and show what it rests on. Little data MUST lower the stated
  confidence, never be hidden.
- "No clear answer" MUST be a possible result wherever a model is asked a question.

### IV. The Person Decides

- Nothing a model proposes MUST change the books, a plan or its own instructions until the person
  accepts it. The app MUST NOT place trades.
- Every feature using a model MUST have a way to do the same job by hand, or say plainly that it
  needs a model.

### V. One Feature, Every Surface

- Logic lives in `crates/core`, which MUST keep compiling to `wasm32-unknown-unknown`. The web app,
  desktop app, command line and MCP server MUST NOT redefine it.
- Where a platform cannot do something, the app MUST say so instead of failing.
- Every text the app shows MUST exist in all supported languages.

### VI. Old Files Always Open

- A new release MUST open every `.invest` file written by an earlier one, and new fields MUST have
  defaults.
- Work MUST NOT be lost when a write is interrupted.

## Technical Constraints

- Rust core compiled to WebAssembly, Svelte and TypeScript interface, Tauri desktop app.
- The website runs without a backend. Features needing Claude Code are desktop only.
- Tax rules live in jurisdiction packs, and unverified assumptions MUST be shown as such.
- New dependencies MUST be justified in the plan.

## Development Workflow

- Core behaviour MUST have Rust tests. Each new user flow MUST have a browser test.
- `cargo test`, `cargo clippy --all-targets`, `pnpm check` and `pnpm e2e` MUST pass before release.
- Never run `cargo fmt` on the workspace: the code is not formatted with rustfmt.
- `CHANGELOG.md` and `README.md` MUST describe a user-visible change in the commit that makes it,
  including what is sent to a model.

## Governance

This constitution takes precedence over other practices in the repository. Every plan checks itself
against it, and a departure needs a written reason in the plan's Complexity Tracking table.
Amendments are commits that change this file and its version: MAJOR for removing or redefining a
principle, MINOR for adding one, PATCH for wording. Compliance is reviewed when a plan is written and
again before release.

**Version**: 1.0.0 | **Ratified**: 2026-12-23 | **Last Amended**: 2026-12-23
