# Tasks: Claude Outlook, Simulations and Prediction Log

**Input**: Design documents from `/specs/001-claude-outlook/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/

**Tests**: Included, because the constitution requires Rust tests for core behaviour and a browser test for each new flow.

**Organization**: Grouped by user story, in the order to build them. All ship in one release.

## Phase 1: Setup

- [x] T001 Add `*.invest.log` to `.gitignore`
- [x] T002 Confirm the uncommitted Positioning work (`crates/core/src/changes.rs`, `web/src/components/PriceChanges.svelte` and related edits) is committed and its tests pass, then start from it; no files of this feature change before that
- [x] T003 [P] Create `web/e2e/outlook.spec.ts` with a stand-in Claude that records each request and returns invented answers, following `claudeCode` in `web/e2e/app.spec.ts`

## Phase 2: Foundational

**Blocks all stories.**

- [x] T004 Research expected return, volatility and correlations for the 20 kinds and the scale of condition effects; write `crates/core/src/assumptions.rs` with a source and date per figure or an `estimate` mark, compare with 2008, 2020 and 2022, and record the differences in `specs/001-claude-outlook/research.md` (R5, R6)
- [x] T005 [P] Implement `settle_on` in `crates/core/src/chance.rs` with tests: steps add up exactly, 74% on 5 years for 1 year gives 70%, result "kept within 2–98%" (FR-012, FR-019)
- [x] T006 Add the new types and defaults to `crates/core/src/positioning.rs` per data-model.md, with tests that a file from 0.19.1 opens and that a new file survives sealing and opening
- [x] T007 Implement `request` in `crates/core/src/outlook.rs` for `read` and `advise`, with `web` decided by the kind alone (FR-002 to FR-005)
- [x] T008 Test in `crates/core/src/outlook.rs` that no request holds an amount, unit count, account, bank or broker name from the example portfolio, and that requests with web access hold no share or purchase date (SC-002)
- [x] T009 [P] Add the request id, 10-minute limit and `claude_code_cancel` to `desktop/src/main.rs` (research R11)
- [x] T010 Expose the functions in contracts/core-api.md through `crates/wasm/src/lib.rs` as each story adds them, and add error messages to `crates/core/src/error.rs`
- [x] T011 Implement the step runner in `web/src/lib/outlook.svelte.ts`: read, advise, one retry with the refusal reason, cancel, keep the earlier outlook on failure

**Checkpoint**: Both requests can be built, checked for privacy and run.

## Phase 3: User Story 1 - Balance the whole portfolio (P1) 🎯 MVP

**Goal**: A verdict and a reasoned suggestion for each holding.

**Independent Test**: With the example portfolio and a recorded answer, every holding has a suggestion and shares add up to 100%.

- [x] T012 [US1] Implement `receive` for `read` and `advise` in `crates/core/src/outlook.rs`: refuse "symbols neither held nor named by a finding, unknown finding ids, shares that do not add up, dates out of range and texts over 1200 characters"; work out action, time held and selling cost (FR-007 to FR-011)
- [x] T013 [US1] Test refusals, "under 50 bp is hold", a missing purchase date, a private stake and a single holding in `crates/core/src/outlook.rs`
- [x] T014 [US1] Implement the path simulation and costs in `crates/core/src/simulate.rs` for a mix against the unchanged one, with a fixed seed and tests that repeated runs match (FR-022 to FR-024)
- [x] T015 [US1] Use it in `crates/core/src/outlook.rs` to suggest holding everything when neither the middle nor the poor result improves after costs, with a test (FR-045)
- [x] T016 [US1] Implement `keep` and marking out of date after 30 days or changed holdings in `crates/core/src/outlook.rs` (FR-015)
- [x] T017 [P] [US1] Build `web/src/components/outlook/Consent.svelte` from the rows of contracts/claude-requests.md, viewable again later (FR-006)
- [x] T018 [P] [US1] Build `web/src/components/outlook/Balance.svelte`: verdict, table, reasons, warnings and ideas, with amounts added by the app (FR-008 to FR-011, FR-013, FR-046)
- [x] T019 [US1] Put the button, the 3, 10 or 20 year choice and the outlook first in `web/src/screens/Positioning.svelte`, move the existing parts to a Conditions tab, and explain the desktop app and Claude Code where missing (FR-001, FR-043, FR-044)
- [x] T020 [US1] Add accepted suggestions as investment plan steps through `web/src/lib/investments.ts` (FR-014)
- [x] T021 [US1] Browser test in `web/e2e/outlook.spec.ts`: consent, outlook, reasons, add to plan, cancel, refused answer

## Phase 4: User Story 2 - Dates and next-year predictions (P1)

**Goal**: What is coming, what each outcome does to each holding, and dated predictions.

**Independent Test**: Every date has a page and at least two outcomes, every prediction a chance and a settle date.

- [x] T022 [US2] Extend `receive` in `crates/core/src/outlook.rs` with dates ("2 to 4" outcomes, "chances add up to 10000", effect on the mix worked out) and predictions ("5 to 10", "settles within 12 months", rule required, "neither question nor rule may mention a share of the portfolio"), with tests (FR-016 to FR-019)
- [x] T023 [P] [US2] Build `web/src/components/outlook/Dates.svelte` with the effect on each holding and the mix
- [x] T024 [P] [US2] Build `web/src/components/outlook/Predictions.svelte` with the start, each adjustment and the settling rule
- [x] T025 [US2] Browser test in `web/e2e/outlook.spec.ts`: open a date and a prediction, and a date without a page is left out

## Phase 5: User Story 3 - Prediction log (P1)

**Goal**: A readable record from the first outlook.

**Independent Test**: With the log on, every prediction shown is in the file with its details.

- [x] T026 [US3] Implement `lines` and `read` in `crates/core/src/log.rs` per contracts/log-format.md, with tests: nothing when off, no amounts unless on, unknown kinds kept, damaged lines counted (FR-032, FR-034, FR-036)
- [x] T027 [P] [US3] Add `append_log`, `read_log` and `delete_log` to `desktop/src/main.rs`, accepting only `.invest` paths, with tests on a temporary folder (FR-033, FR-035)
- [x] T028 [US3] Write entries after each outlook in `web/src/lib/log.ts`: a failed write never hides the outlook, an unsaved file waits for its first save, a missing earlier log is reported
- [x] T029 [P] [US3] Build `web/src/components/outlook/LogSettings.svelte`: four switches, "not locked" warning, separate delete that asks first
- [x] T030 [US3] Browser test in `web/e2e/outlook.spec.ts`: off by default, on, amounts, failed write, delete

## Phase 6: User Story 4 - Simulate side by side (P2)

**Goal**: Tabs with controls, ranges, costs and comparison, without Claude.

**Independent Test**: On the website, two simulations with different fees can be compared.

- [x] T031 [US4] Extend `crates/core/src/simulate.rs` with conditions, parts, all periods and the product likelihood, with tests that costs add up to the cent and limits in data-model.md are enforced (FR-021 to FR-025)
- [x] T032 [US4] Implement `save` and `remove` in `crates/core/src/simulate.rs`: up to 20 simulations, name "1 to 60 characters" (FR-020)
- [x] T033 [US4] Measure 15 holdings over 10 years in the browser against SC-005 and reduce paths while dragging if needed, in `web/src/lib/simulate.ts`
- [x] T034 [US4] Build `web/src/components/outlook/Simulations.svelte`: tabs, controls, range chart, cost table with "not known", comparison, and "New simulation" with both choices (FR-020 to FR-026)
- [x] T035 [US4] Add typing in a yearly fund cost, and "Open as simulation" from Try changes, in `web/src/screens/Positioning.svelte`
- [x] T036 [US4] Browser test in `web/e2e/outlook.spec.ts`: create two by hand on the website, compare, save and reopen

## Phase 7: User Story 5 - Claude runs simulations and picks (P2)

**Goal**: Claude sets the same controls, summarises each tab and picks one.

**Independent Test**: The controls show Claude's settings, and the pick agrees with the figures.

- [x] T037 [US5] Add `simulate` and `summarise` requests and answers to `crates/core/src/outlook.rs`: the person's limits apply, the joint chance is kept between `max(0, sum − (n − 1))` and the smallest single chance, with tests (FR-025, FR-027)
- [x] T038 [US5] Add asking, summaries, out-of-date marks and the pick to `web/src/components/outlook/Simulations.svelte`, stating when another has a better middle result (FR-026 to FR-029)
- [x] T039 [US5] Log simulations through `web/src/lib/log.ts` when switched on
- [x] T040 [US5] Browser test in `web/e2e/outlook.spec.ts`: ask, edit a control Claude set, summary goes out of date, setting out of limits refused

## Phase 8: User Story 6 - Ask about any advice (P2)

**Goal**: A question on each item, answered about that item.

**Independent Test**: The request carries the row's reasons, and the answer stays with it.

- [x] T041 [US6] Add `ask` and `look_up` to `crates/core/src/outlook.rs`, with a test that `look_up` holds only the approved question (FR-030, FR-031)
- [x] T042 [US6] Build `web/src/components/outlook/Ask.svelte`, saying that typed text is sent as typed, and add it to each suggestion, date, prediction, warning and idea (FR-005, FR-030)
- [x] T043 [US6] Browser test in `web/e2e/outlook.spec.ts`: ask from a row, approve and refuse a lookup, log only when switched on

## Phase 9: User Story 7 - Track record and instructions (P3)

**Goal**: See what came true and improve how Claude predicts.

**Independent Test**: An invented log gives the expected score, groups and filters.

- [x] T044 [US7] Implement `track_record` in `crates/core/src/log.rs`: due predictions, five groups, squared error for Claude and for the historical rate, "no score under 10 settled", with tests (FR-038)
- [x] T045 [US7] Add `settle` and `improve` to `crates/core/src/outlook.rs`, and settling from kept prices; the exact text of a web lookup is approved first, with a test that it holds nothing else (FR-031, FR-037, FR-040)
- [x] T046 [US7] Implement instruction versions in `crates/core/src/outlook.rs`: "up to 2000 characters for all additions", going back, with a test that additions change neither the web switch nor the data sent (FR-040, FR-041)
- [x] T047 [US7] Build `web/src/components/outlook/TrackRecord.svelte`: due, score, groups, filters, full reasoning, suggested changes (FR-037 to FR-040)
- [x] T048 [US7] Browser test in `web/e2e/outlook.spec.ts`: settle one, too few to judge, accept and undo an instruction change

## Phase 10: Polish

- [x] T049 [P] Add the `outlook` and `simulate` read tools to `crates/core/src/assistant.rs` and update its tool count test
- [x] T050 Write all texts in the 12 files in `web/src/lib/locales/`, and check that every key exists in each (FR-042)
- [x] T051 [P] Update `README.md` and `CHANGELOG.md` with what is sent in each step, the plain log and what an older app drops
- [x] T052 [P] Check keyboard use, phone width and dark mode of the new parts in `web/src/components/outlook/`
- [x] T053 Run `specs/001-claude-outlook/quickstart.md` in full, including the privacy check with the built desktop app and one real Claude answer on the example portfolio (Done except clicking through the packaged app: the real answer was taken through the website build with the same Claude command line.)

## Dependencies

- Setup → Foundational → stories.
- US1 blocks US2, US5, US6. US3 needs US1 and is complete once US2 supplies predictions.
- US4 needs T014 from US1. The rest of US4 does not need Claude and can be built beside US2 and US3.
- US5 needs US4. US7 needs US3.
- Texts are written in English as each story is built. T050 completes the other languages.

## Parallel Opportunities

- Phase 2: T005 and T009 beside T004.
- US1: T017 and T018 once T012 fixes the shape. US2: T023 and T024. US3: T027 and T029.
- After US1: US4 beside US2 and US3, as they share only `web/src/screens/Positioning.svelte`.
- Phase 10: T049, T051 and T052.

## Implementation Strategy

1. Setup and Foundational, starting with T004: weak assumptions would make everything after them weak.
2. US1, then stop and look at one real outlook on the example portfolio before going on. This is the first point where the quality of the advice can be judged.
3. US2 and US3, so predictions can be recorded.
4. US4, US5, US6, US7, then Polish and one release.
