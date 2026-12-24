# Data Model: Claude Outlook, Simulations and Prediction Log

`bp` is hundredths of a percent as a whole number: 10000 is 100%. All new fields in the file have defaults, so older files open.

## In the encrypted `.invest` file

`Vault.positioning` gains `outlook`, `simulations`, `instructions`, `log` and `consent`. `Vault.positioning.monthly` is what the person adds each month; the plan's monthly investing amount is used until it is set. `Vault.positioning.costs` maps a symbol to its yearly cost in bp, with an optional page and date.

### Outlook

| Field | Type | Rules |
|---|---|---|
| `id`, `made` | text, date | |
| `horizon_years` | number | 3, 10 or 20 |
| `verdict` | text | not empty |
| `findings` | list of Finding | |
| `suggestions` | list of Suggestion | one per counted holding and one for cash at brokers, if any |
| `dates` | list of WatchDate | within 12 months of `made` |
| `predictions` | list of Prediction | 5 to 10 |
| `notes` | list of `{id, kind: warning or idea, text, symbols, findings}` | |
| `bank_idea` | `{symbol, name, part, why}` | at most one, for part of the money in bank accounts |
| `bank_apart` | yes or no | missing in files from 0.20.0, whose shares are converted when opened |
| `ahead_short`, `ahead_long` | `{title, text}` | since 0.21.0 |
| `drivers` | list of `{id, title, why, act, from_year, to_year, findings, outcomes}` | 2 to 6, within the period; outcomes as for a date, with effects over the whole period |
| `suggestions[].aim` | bp, may be missing | where money added each month should bring the share, without sales; aims add up to 10000 |
| `scenarios` | list of Simulation | since 0.22.0; those of one period share their conditions and rule each other out; `joint` is the likelihood |
| `changes`, `since` | list of `{direction, text}`, date | what differs from the outlook of that date |
| `talks` | list of `{about, question, answer, made}` | newest 50 kept |
| `basis` | text | fingerprint of holdings and shares, used to mark it out of date |
| `model`, `instructions` | text | |

### Finding

`id`, `text`, `url` (http or https only), `read_on`, `symbols`. Only the reading step creates these.

### Suggestion

| Field | Type | Rules |
|---|---|---|
| `symbol` | text | held today, or a new one named by a finding; empty for cash |
| `share_now`, `share_suggested` | bp | each column adds up to 10000 |
| `action` | hold, sell_part, sell_all, buy_more | worked out by the core from the two shares; under 50 bp is hold |
| `short`, `long` | View | |
| `held_since` | date, optional | first open purchase; absent if unknown |
| `cost` | bp, optional | estimated fees and tax of the change; absent if unknown |
| `with_others` | list of `{symbol, why}` | at least one unless it is the only holding |
| `why` | text | |

**View**: `question`, `start` (bp, optional), `adjustments` (list of `{why, points, findings}`), `years_of_record`, `chance` (bp). `start` plus all adjustments, including "little data", equals `chance`.

### WatchDate

`id`, `date`, `what`, `finding`, `act` (what to do about it), `outcomes` (2 to 4 of `{text, chance, effects, on_mix}`). Chances add up to 10000. `effects` is a list of `{symbol, direction: helps or hurts, size: small, medium or large}`. `on_mix` is worked out by the core.

### Prediction

A View plus `id`, `settles` (within 12 months), `rule`, `symbols`, `against` (options decided against), `change_mind`. The rule must name a figure, its source and a threshold. Neither question nor rule may mention a share of the portfolio.

State: `open` → `due` (settle date passed) → `settled` with yes, no or void. State comes from the log and is not stored in the file.

### Simulation

| Field | Type | Rules |
|---|---|---|
| `id`, `name` | text | name 1 to 60 characters |
| `shares` | symbol to bp | adds up to 10000; may include a kind not held |
| `conditions` | list | up to 6 |
| `months` | number | 6, 12, 36 or 120 |
| `parts` | number | 1 to 24 monthly purchases |
| `commission` | amount per trade | 0 to 1000 |
| `gap` | bp | 0 to 500 |
| `joint` | bp, optional | Claude's chance that all fixed conditions happen |
| `summary` | `{text, basis, made}`, optional | out of date when `basis` differs from the inputs |

**Condition**: `id`, `text`, `date`, `chance` (bp), `shift_yes` and `shift_no` (six numbers, −200 to 200, hundredths of a level), `set` (yes, no or either).

Up to 20 simulations. `pick` is `{simulation, why, basis}`. Results are never stored: the same inputs give the same results.

### InstructionVersion

`number`, `text` (up to 2000 characters for all additions), `why`, `entries` (log ids behind it), `accepted`, `active`. Going back makes an earlier version active and deletes nothing.

### LogSettings

`on` (default false), `simulations` (default true), `talks` (default false), `amounts` (default false).

### Consent

`list_version`, `agreed`. Asked again when the app's list version is higher.

## Beside the file

`{name}.invest.log`: see [contracts/log-format.md](contracts/log-format.md).

## Worked out, never stored

- **SimulationResult**: yearly bands `{p10, p50, p90}` for the simulation and the unchanged mix, costs `{commission, gap, fund, tax, total, unknown}`, `likelihood`, `beats_unchanged`.
- **TrackRecord**: settled count, five confidence groups with how often they came true, the average squared error for Claude and for the historical rate alone. No score under 10 settled.

## Added while building

- **Outlook** also has `parts`: the months to spread purchases over.
- **Findings** also has `candidates`: up to 3 securities not held, each with its kind and page. Only these may be suggested as new.
- **Simulation** also has `kinds`: what each security not held counts as.
- **Prediction** may have `price_test` (`symbol`, optional `versus`): settled from the prices kept in the file, then confirmed by the person.
- Adding a condition or changing its chance or setting by hand drops Claude's joint chance, as it was given for other conditions.
