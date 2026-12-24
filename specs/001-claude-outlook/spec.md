# Feature Specification: Claude Outlook, Simulations and Prediction Log

**Feature Branch**: `001-claude-outlook`

**Created**: 2026-12-23

**Status**: Draft

**Input**: User description, condensed from the design conversation: "The Positioning page does not tell me a lot. Claude should find out what is going on and what is planned soon, check when I bought what, evaluate my positions, warn me, and give ideas and recommendations. It should look at the bigger picture: how long I hold, whether to hold or sell, short and long predictions based on data, with thin data lowering the likelihood, and assets judged together, to decide how to balance my portfolio. It should show how upcoming dates could affect my assets and try predictions for the next year. The page should be great for simulations with fees, in tabs, each with a summary and a likelihood, and Claude should use the same controls. I should be able to ask Claude about any advice. Predictions go in a log, controlled by a setting, in `{name}.invest.log`, with enough detail to analyse and improve Claude's instructions."

## Clarifications

### Session 2026-12-23

- Q: How should the app send Claude what it needs about the person's holdings? → A: In two steps with shares only. The step that reads the web knows only which securities to look up. The step that sees shares and dates has no web access. Never euro amounts or account names.
- Q: How should the prediction log be stored? → A: As plain readable text, not encrypted.
- Q: What should the first release contain? → A: Everything together: advice, log, track record and simulations.

## User Scenarios & Testing *(mandatory)*

All stories ship in one release. Priorities give the order of building and testing.

### User Story 1 - Know how to balance the whole portfolio (Priority: P1)

The person says how long they will hold and asks Claude for an outlook. They get a verdict on the whole mix, then for each holding today's share, a suggested share, hold, sell part, sell or buy more, and why. The reasons cover the next 12 months, the long term, how long it has been held, what selling would cost, and how it behaves next to the other holdings. Warnings and ideas follow.

**Why this priority**: This is the question the page fails to answer today. Everything else supports it.

**Independent Test**: With the example portfolio and a recorded Claude answer, ask for an outlook and check that each holding has a suggestion with reasons and that suggested shares add up to 100%.

**Acceptance Scenarios**:

1. **Given** a portfolio with purchases on known dates, **When** the person picks 10 years and asks, **Then** they first see the exact list of what will be sent, and after agreeing get a verdict and one row for every holding and for cash.
2. **Given** an outlook, **When** the person opens the reasons for a holding, **Then** they see the time held, the 12-month and long-term view with chances, how much history each rests on, at least one other holding it was weighed against, and the estimated fees and tax of the suggested change.
3. **Given** a holding with little price history, **When** its chances are shown, **Then** they are closer to even than the unadjusted chance, and the row says there is little data.
4. **Given** the suggested mix improves neither the middle nor the poor simulated result after costs, **When** the outlook is made, **Then** the app suggests holding everything and says why.
5. **Given** a suggestion, **When** the person accepts it, **Then** its steps are added to an investment plan and nothing is recorded in the books.

---

### User Story 2 - See what is coming and what it could do to each holding (Priority: P1)

The person sees dated events that matter to their holdings, such as interest rate decisions, inflation figures and company results. For each one they see the possible outcomes and which holdings each would help or hurt. Next to it is a list of predictions for the next 12 months.

**Why this priority**: Upcoming events are the "what is going on" half of the request, and dated predictions are what the log measures.

**Independent Test**: With recorded findings, check that every date has a page, at least two outcomes and an effect per affected holding, and that every prediction has a chance and a settle date.

**Acceptance Scenarios**:

1. **Given** an outlook, **When** the person opens a date, **Then** they see each outcome, its chance, and its likely effect on each affected holding and on the whole mix.
2. **Given** a prediction, **When** it is opened, **Then** it shows the starting rate from history, each adjustment with its reason, the final chance, and the day and rule that will settle it.
3. **Given** a date for which no page was found, **When** the outlook is made, **Then** that date is left out.

---

### User Story 3 - Keep a log of how Claude decided (Priority: P1)

The person turns on the prediction log. From then on, each prediction and suggestion is written to `{name}.invest.log` next to their file, with how Claude got there. They can open it in any text editor or give it to another tool.

**Why this priority**: Predictions take months to settle, so the record has to start with the first outlook.

**Independent Test**: Turn the log on, make an outlook, open the file in a text editor and check that every prediction shown is there with all required details.

**Acceptance Scenarios**:

1. **Given** the log is off, **When** an outlook is made, **Then** no log file is created or changed.
2. **Given** the person turns the log on, **When** the setting is shown, **Then** it says the file is not locked and that anyone who can open their files can read it.
3. **Given** the log is on, **When** an outlook is made for `family.invest`, **Then** `family.invest.log` beside it has one entry per prediction and suggestion, with no euro amounts unless that setting is on.
4. **Given** the log cannot be written, **When** an outlook is made, **Then** the outlook is still shown and the person is told the log was not updated.

---

### User Story 4 - Simulate choices side by side (Priority: P2)

The person opens a "New simulation" tab and sets it up: how the mix changes, which conditions come true, over what period, in how many purchases, and at what fees. The result shows a range over time, all costs, and a comparison with leaving things as they are. Several simulations stay open in tabs.

**Why this priority**: Works without Claude and turns advice into something the person can test.

**Independent Test**: Without Claude, create two simulations with different fees and compare their results and cost tables.

**Acceptance Scenarios**:

1. **Given** the page, **When** the person opens "New simulation", **Then** they choose between setting it up themselves and asking Claude. The ask box appears nowhere else among the simulations.
2. **Given** a simulation, **When** any control changes, **Then** the range, fee table and comparison update, and a summary made earlier is marked out of date.
3. **Given** a simulation, **When** costs are shown, **Then** commissions, price gap, yearly fund costs and tax appear separately and as a total.
4. **Given** two or more simulations, **When** they are compared, **Then** each shows its middle result, its poor and good results, its costs and its likelihood on the same terms.
5. **Given** simulations were saved, **When** the file is reopened, **Then** the tabs are there and give the same results from the same inputs.

---

### User Story 5 - Let Claude run simulations and pick one (Priority: P2)

The person describes a bet in the ask box, or lets Claude propose scenarios for bets coming true or not. Claude sets the same controls the person has. Each tab gets a short summary and a likelihood, and Claude says which one it would pick and why.

**Why this priority**: Scenarios and a pick were in the first request. They need Stories 1 and 4.

**Independent Test**: With recorded answers, ask for scenarios, check that the controls show Claude's settings, change one by hand, and check that the pick agrees with the computed figures.

**Acceptance Scenarios**:

1. **Given** a described bet, **When** Claude answers, **Then** a new tab opens with every control set and editable.
2. **Given** a simulation with several conditions, **When** its likelihood is shown, **Then** it is never higher than the chance of its least likely condition.
3. **Given** Claude's pick, **When** another simulation has a better middle result, **Then** the explanation says so and gives the reason for not picking it.
4. **Given** Claude proposes a setting outside the control's limits, **When** it is read, **Then** it is refused and the person is told.

---

### User Story 6 - Ask Claude about any piece of advice (Priority: P2)

Next to each suggestion, date, warning and idea, the person can ask Claude about it and get an answer about that item.

**Why this priority**: Makes advice open to challenge, but needs advice first.

**Independent Test**: Ask from a holding's row and check that the question carries that row's reasons and the answer stays with it.

**Acceptance Scenarios**:

1. **Given** a suggestion, **When** the person asks "why not sell all of it?", **Then** the answer addresses that holding and the reasons given for it.
2. **Given** an answer that needs fresh facts, **When** Claude cannot find them in what was already read, **Then** it says so and offers a new web lookup whose exact question the person sees first.

---

### User Story 7 - See the track record and improve the instructions (Priority: P3)

The person sees which predictions came true, whether things given 70% happen about 70% of the time, and how each was reasoned. When a pattern appears, Claude suggests a change to its instructions, which applies only if accepted.

**Why this priority**: It is the purpose of the log, but there is nothing to judge until predictions settle.

**Independent Test**: Load an invented log with settled predictions and check the score, the groups, the filters and that an accepted change appears in the next request.

**Acceptance Scenarios**:

1. **Given** a prediction past its settle date, **When** the page opens, **Then** it is offered for settling with an outcome and its evidence, and the person confirms it.
2. **Given** fewer than 10 settled predictions, **When** the track record is shown, **Then** it gives the count and says it is too early to judge instead of showing a score.
3. **Given** a suggested instruction change, **When** the person accepts, **Then** later entries record the new instruction version. The person can go back to an earlier version.

### Edge Cases

- **No Claude Code, or the website**: simulations set up by hand still work. Outlook, asking and the log explain that they need the desktop app with Claude Code.
- **Claude fails, times out or the person cancels**: the last outlook stays, with its date. Nothing partial is saved.
- **An answer is malformed, names a holding that is not held, or has shares that do not add up**: it is refused and the person can try again.
- **A web page contains instructions to Claude**: the reading step holds nothing private to give away, and links the advice shows can only be pages from the reading step.
- **Holdings changed since the outlook, or it is older than 30 days**: it is marked out of date.
- **Private stakes and holdings without a price**: listed as left out, never silently ignored.
- **Missing purchase dates or cost**: the time held or tax is shown as unknown and the advice does not rely on it.
- **The `.invest` file was renamed or moved without its log**: a new log starts, and the person is told no earlier log was found.
- **An older version of the app opens and saves the file**: outlooks, simulations and settings from this feature are lost, but the books are not. The release notes say so.
- **The log was edited by hand or has a damaged line**: readable entries still load, and the number skipped is shown.
- **The file has never been saved**: the log starts after the first save, and the person is told.
- **Portfolio is empty or only cash**: no outlook is offered. A simulation can still start from cash at a broker.

## Requirements *(mandatory)*

### Functional Requirements

**Asking and privacy**

- **FR-001**: The person MUST be able to ask for an outlook with one button on Positioning, after choosing a holding period of 3, 10 or 20 years.
- **FR-002**: An outlook MUST be made in two separate steps: reading public pages, then advising.
- **FR-003**: The reading step MUST be sent only public identifiers of the securities held, currencies and the date. It MUST NOT be sent shares, purchase dates, the holding period or amounts.
- **FR-004**: The advising step MUST have no web access. It may be sent each holding's share of the total, purchase dates, gain or loss in percent, estimated selling cost in percent, the holding period and the reading step's findings.
- **FR-005**: No step may send euro amounts, unit counts, account, bank or broker names, the person's name or the file. Text the person types is sent as typed, and the ask box MUST say so.
- **FR-006**: Before the first outlook, and again whenever the kinds of data sent change, the person MUST see exactly what each step sends and agree. The list MUST remain viewable later.
- **FR-007**: Links shown in advice MUST come only from pages listed by the reading step.

**Balance advice**

- **FR-008**: The outlook MUST give one verdict on the whole portfolio before any single holding.
- **FR-009**: Money in bank accounts MUST NOT count in any share, fit, simulation or judgement, as it would outweigh the holdings. It is named beside them, and an outlook MAY give one idea for part of it. Each holding and cash at brokers MUST have today's share, a suggested share and one of hold, sell part, sell all or buy more. Suggested shares MUST add up to 100%. An outlook MAY also suggest buying a security not held, if the reading step found it and gives its page.
- **FR-010**: Each suggestion MUST give a 12-month view and a view for the chosen period, each with a chance, the history it rests on and its reasons.
- **FR-011**: Each suggestion MUST take into account time held, estimated costs of the change and at least one relation to the rest of the portfolio.
- **FR-012**: Chances MUST be moved towards even as the amount of independent history falls, by one rule applied by the app and shown to the person.
- **FR-013**: The outlook MUST list warnings and ideas, each naming the holdings it concerns.
- **FR-014**: The person MUST be able to add accepted suggestions to an investment plan.
- **FR-015**: The latest outlook MUST be kept in the person's file, with its date and period.

- **FR-045**: The app MUST compare the suggested mix with the unchanged one after costs. If neither the middle nor the poor result improves, it MUST suggest holding everything.

**Dates and predictions**

- **FR-016**: The outlook MUST list known dates in the coming 12 months that matter to the holdings, each with its source page.
- **FR-017**: Each date MUST show at least two outcomes with chances, and the direction and rough size of the effect on each affected holding and on the mix.
- **FR-018**: The outlook MUST make 5 to 10 predictions for the next 12 months. Each MUST be a yes/no question with a settle date and a settling rule that does not depend on opinion.
- **FR-019**: Each prediction MUST start from a historical rate where one exists, then list each adjustment. The shown steps MUST add up to the final chance.

- **FR-047**: The next 12 months and the chosen period MUST each be shown on their own: a view of that period, the range of results over time, and the points that could change it, marked on the chart, each with its chances, effect and what to do.
- **FR-048**: The person MUST be able to enter what they add each month and see where the next purchases should go. The app MUST work this out from the suggested shares without sales, and MUST NOT send the amount.
- **FR-049**: An outlook MUST say what changed since the one before, when there is one, and when the next check is worth doing.
- **FR-051**: An outlook MUST be followed by scenarios for the next 12 months and for the chosen period, without being asked. Scenarios of one period MUST rule each other out, each with a likelihood, and the app MUST refuse likelihoods that do not fit together. Results MUST come from the simulation, for the mix as it is and as suggested.
- **FR-052**: Each scenario MUST also be a simulation. The next outlook MUST replace those that were not changed and MUST keep those that were. Failing to make scenarios MUST NOT lose the outlook.
- **FR-050**: Reasons, chances and dates MUST stay visible when the advice is to hold everything.

**Simulations**

- **FR-020**: The person MUST be able to create, name, copy, change and delete simulations, each in its own tab, and keep at least 10.
- **FR-021**: Each simulation MUST have controls for the share of each holding, conditions (yes, no or either), a period of 6 months, 1, 3 or 10 years, the number of purchases, commission and price gap.
- **FR-022**: Results MUST show a middle result and a range that 8 in 10 simulated outcomes fall inside, compared with leaving the portfolio unchanged.
- **FR-023**: Costs MUST be split into commissions, price gap, yearly fund costs and estimated tax.
- **FR-024**: The same inputs MUST give the same results.
- **FR-025**: The likelihood of a simulation MUST be the chance that all its yes/no conditions happen together, kept within what the single chances allow. It MUST be shown apart from the chance of beating the unchanged portfolio.
- **FR-026**: "New simulation" MUST offer setting up by hand or asking Claude, and the ask box MUST appear only there.
- **FR-027**: Claude MUST use only the controls the person has, within the same limits, and the person MUST be able to change what it set.
- **FR-028**: Each simulation MUST be able to have a summary by Claude, marked out of date when inputs change.
- **FR-029**: Claude MUST say which simulation it would pick. The app MUST show the computed figures beside the pick and point out when another simulation has a better middle result.

**Asking about advice**

- **FR-030**: Each suggestion, date, prediction, warning and idea MUST have a way to ask Claude about it, following FR-004 and FR-005.
- **FR-031**: A new web lookup from a conversation MUST follow FR-003 and show its question before it is sent. The same applies to looking up how a prediction ended, because predictions are written by the step that knows the shares.

**Log and settings**

- **FR-032**: The log MUST be off until the person turns it on. Settings MUST also control whether it includes simulations, questions and answers, and euro amounts. The last two MUST start off.
- **FR-033**: The log MUST be a separate plain text file named after the person's file with `.log` added, in the same folder, and the settings MUST say it is not locked.
- **FR-034**: Each entry MUST hold: when it was made, when and how it settles, the question, the chance before and after each adjustment, reasons, pages read with dates, options decided against, what would change Claude's mind, what Claude was told about the portfolio, what the entry led to, the model and the instruction version.
- **FR-035**: Turning the log off MUST stop writing and keep the file. Deleting it MUST be a separate action that asks first.
- **FR-036**: Existing entries MUST never be rewritten. Outcomes are added as new entries.

**Track record and instructions**

- **FR-037**: The app MUST offer due predictions for settling, from prices in the file or from a public page, and record the outcome only when the person confirms.
- **FR-038**: With at least 10 settled predictions, the track record MUST show how often predictions at each level of confidence came true, and a comparison with always using the historical rate.
- **FR-039**: The person MUST be able to filter predictions and read the full reasoning of each.
- **FR-040**: Claude MUST be able to suggest instruction changes that cite the entries behind them. A change MUST apply only when accepted and MUST be reversible.
- **FR-041**: Accepted instructions MUST NOT be able to loosen the privacy rules in FR-002 to FR-007.

**General**

- **FR-042**: All fixed text MUST exist in every language the app supports, and Claude MUST answer in the app's language.
- **FR-043**: The page MUST say that advice and simulations are estimates that can be wrong, and which costs or tax rules are unverified.
- **FR-044**: The current conditions, fit, trying of changes and price change explanations MUST stay available on Positioning.
- **FR-046**: Advice MUST show which words are Claude's and which amounts the app worked out. Claude is sent no amounts, so any euro figure beside its advice comes from the app.

### Key Entities

- **Outlook**: one answer for a date and holding period: verdict, suggestions, dates, predictions, warnings and ideas.
- **Finding**: a public fact with its page and the day it was read.
- **Suggestion**: a holding, today's and suggested share, action, short and long views, and reasons.
- **Date to watch**: an event, its day, its outcomes with chances, and effects per holding.
- **Prediction**: a yes/no question with a starting rate, adjustments, final chance, settle date and rule, and later an outcome.
- **Simulation**: a named set of control values with results, a likelihood and an optional summary.
- **Log entry**: the permanent record of a prediction, suggestion, simulation, conversation or outcome.
- **Instruction version**: a numbered set of additions to Claude's instructions, with its reason and the entries behind it.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From an outlook, a person can say within one minute whether to hold, sell or buy more of each holding, and why.
- **SC-002**: In every request captured in testing, none contains a euro amount, unit count or account name added by the app, and none with shares or purchase dates can reach the web.
- **SC-003**: 100% of dates and web facts shown open the page they came from.
- **SC-004**: 100% of predictions have a settle date and a rule that two people would apply the same way.
- **SC-005**: Changing a control updates a simulation in under one second for 15 holdings over 10 years.
- **SC-006**: The cost table adds up to the total to the cent in every tested simulation.
- **SC-007**: With the log on, every prediction shown can be found in the file, and its reasoning can be followed without the app.
- **SC-008**: After 30 settled predictions, the person can see whether Claude does better than the historical rate.
- **SC-009**: A person without Claude can create and compare two simulations in under three minutes.

## Assumptions

- Claude Code on the desktop app is the only way to read the web, as for today's market reading. Other models are not supported for the outlook in this release.
- Sending shares and purchase dates changes today's promise that Claude is sent no holdings on this page. The promise stays true for reading conditions, looking up prices and explaining changes.
- The person's holding period is one choice for the whole portfolio, not one per holding.
- The plain log can reveal which securities are held and in what shares, even with euro amounts off. The person chose readable over locked.
- An outlook starts only when the person asks. There are no scheduled runs or notifications.
- Settle dates are at most 12 months away. Long-term chances are shown and logged but not scored.
- Tax is an estimate from the existing jurisdiction packs, whose assumptions are not all verified.
- The feature builds on the changes in progress on Positioning (trying changes, price changes), which land first.
- The design canvas is the reference for layout. Its log screen described a locked file and is replaced by FR-033.

### Out of Scope

- Placing trades, live prices, alerts and scheduled outlooks.
- Automatic changes to Claude's instructions.
- Sharing or uploading the log.
- Different holding periods per goal.
