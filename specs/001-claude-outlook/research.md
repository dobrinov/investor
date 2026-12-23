# Research: Claude Outlook, Simulations and Prediction Log

Decisions come from reading the code on 2026-12-23. Items marked **To verify** are not yet known.

## R1. Two separate Claude requests

- **Decision**: Request 1 (reading) runs with web tools and is built from symbols, names, ISINs and currencies. Request 2 (advising) runs with no tools and is built from shares, dates and the findings. Both use the existing `claude_code_ask`, whose `web` argument already switches the tools between `WebSearch,WebFetch` and none.
- **Rationale**: The separation is enforced by code, not by asking Claude to behave. A hostile page can distort a finding, but the request that reads it has nothing private to send.
- **Remaining leak**: Request 2 could write private data into a link the person then opens. So it returns finding ids, never addresses, and the app shows only addresses from request 1.
- **Second leak**: Predictions are written by request 2 and later looked up on the web to settle them, so their wording could carry private data. The person sees and approves the exact text before any such lookup, and the core refuses predictions whose text mentions a share of the portfolio.
- **Alternatives considered**: One request with both (rejected by the person). A tool-using loop through the MCP bridge (mixes holdings and web access).

## R2. Core builds requests and checks answers

- **Decision**: New Rust functions build the data for each request and check each answer. TypeScript only passes text to Claude Code and back.
- **Rationale**: Constitution II. One Rust test can prove that no amount is in a request. Today's `claude.ts` checks answers in TypeScript, which is fine for its small answers and stays as it is.

## R3. Numbers in the encrypted file

- **Decision**: Store chances and shares as whole numbers in hundredths of a percent (`u16`, 0–10000), signed changes as `i16`, and settings such as commission as `Decimal`.
- **Rationale**: `Vault` derives `Eq`, so `f64` fields do not compile. Whole numbers also make "adds up to 100%" and "steps add up to the chance" exact.

## R4. Little data lowers confidence

- **Decision**: `n = max(years of record / years ahead, 1)`, `trust = n / (n + 1)`, `final = 50% + (chance − 50%) × trust`. The difference is shown as the last adjustment, "little data", so the shown steps add up. The final chance is kept within 2–98%. A view with no record starts at 50% and counts as one period, never none, so Claude's reasons still move it.
- **Examples**: 5 years of record for a 1-year question: trust 0.83, so 74% becomes 70%. 54 years for a 10-year question: trust 0.84.
- **Rationale**: One rule that can be explained, applied by the app rather than by Claude.
- **Limit**: It is a judgement, not a fitted model. The track record will show whether it is too strong or too weak.
- **Alternatives considered**: Letting Claude lower its own confidence (not repeatable). A full Bayesian model (needs data the app does not have).

## R5. Simulation model

- **Decision**: New `simulate.rs`, monthly steps, 2,000 paths, a fixed seed. Each holding follows its kind's expected return, volatility and correlation with the other kinds. Every simulation and the unchanged portfolio use the same random draws, so differences come from the choices.
- **Money**: Simulated in future euros so tax and commissions are right, shown in today's money at 2% inflation, matching `CASH_REAL_RETURN` in `whatif.rs`.
- **Rationale**: `whatif.rs` treats the invested part as one pool with one return, so it cannot compare mixes. Its band format (p10, p50, p90) is reused.
- **Cost**: 2,000 × 120 months × 15 holdings is 3.6 million steps, which should fit SC-005. Measured in T033, with fewer paths while dragging as the fallback.
- **Sources** (read 23 December 2026): returns from [Robeco's 5-year expected returns 2027–2031](https://www.robeco.com/files/docm/docu-summary-expected-returns-2027-2031-en.pdf), swings from the index pages on [curvo.eu](https://curvo.eu).
- **Our own estimates, marked on screen**: gold, crypto, long bonds, inflation-linked bonds, trend-following, the swing of emerging market bonds, all correlations and the extra swing of a single company.
- **Cash** is assumed to earn nothing, as elsewhere in the app.
- **Measured** (T033): 10 years of 15 holdings took about 0.12 seconds in Chrome, so no paths are dropped while dragging.

## R6. Conditions

- **Decision**: A condition is a named event with a date, a chance and a shift on the existing six forces (−2 to +2). The existing sensitivities turn the shift into a one-time effect on each kind, scaled by its volatility. "Yes" applies the shift, "no" applies the smaller opposite shift given with it, "either" draws yes or no in each path by its chance.
- **Rationale**: Reuses the 20 × 6 table and gives Claude a small, checkable vocabulary.
- **Checked against real years**: with a scale of 0.4, a panic year gives world shares −34% (2008: −39%), US −35% (−34%), Europe −44% (−43%), commodities −37% (−32%). A rate shock gives world shares −23% (2022: −13%), property −24% (−20%), high yield −11% (−9%).
- **Further off**: government bonds −3% against −18.5% in 2022, corporate bonds −5% against −14%, commodities +6% against +23%; in 2008 property −28% against −46%, high yield −16% against −32%, emerging markets −68% against −51%. A shock like 2022 would hurt bonds far more than the app shows. The test in `assumptions.rs` prints these.

## R7. Likelihood of a simulation

- **Decision**: For conditions set to yes or no, Claude gives the chance that they all happen together. The core keeps it between `max(0, sum − (n − 1))` and the smallest single chance. Without Claude it is the product, labelled as assuming the conditions are unrelated. With no fixed condition no likelihood is shown.

## R8. Costs

- **Decision**: Commission as in `TradeFee`, price gap as a percentage of each trade (half the spread), yearly fund cost from a new optional value per holding, tax from `JurisdictionPack` as in `trade::outlook`.
- **Finding**: Yearly fund costs are not stored today. The reading step looks them up with a page, or the person types them. If unknown, the cost table says "not known", not zero.

## R9. The log

- **Decision**: JSON Lines in UTF-8, one entry per line, only ever added to. An outcome is a new line pointing at the prediction. The core turns entries into lines and back. Three new desktop commands add, read and delete, and accept only paths ending in `.invest.log`.
- **Rationale**: Readable in a text editor, easy for scripts, and a damaged line costs one entry.
- **Alternatives considered**: One JSON document (every write rewrites everything). Markdown (hard to read back). Encrypted with the file's password (rejected by the person).
- **Finding**: `.gitignore` covers `*.invest` but not `*.invest.log`. Fixed in T001.

## R10. Instructions that can improve

- **Decision**: The app's own instructions are part of each release. Accepted additions are stored in the file as numbered versions and sent as a separate section of request 2 only. Each log entry records both, for example `0.20.0+3`.
- **Rationale**: Additions cannot switch on web access or add data, because code decides both (R1, R2).

## R11. Waiting and cancelling

- **Finding**: `claude_code_ask` waits for the program without a time limit, and nothing can stop it.
- **Decision**: Add a request id, a 10-minute limit and a cancel command that ends the process. The app shows which step is running.

## R12. Work in progress

- **Finding**: Uncommitted work adds "Try changes", price change explanations and `changes.rs`, and edits `positioning.rs`, `claude.ts`, `Positioning.svelte` and all 12 languages. This feature edits the same files.
- **Decision**: That work lands first. New code goes into new files where possible. "Try changes" stays as the quick look, with a button to open its changes as a simulation.
