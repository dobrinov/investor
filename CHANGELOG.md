# Changelog

What changed in each release of Investor, newest first. Downloads are on
[GitHub](https://github.com/dobrinov/investor/releases).

## 0.22.0 — 2026-12-24

- Every new outlook comes with scenarios: three or four ways the next 12 months could go, and as many for your whole period. Each says what happens, how likely it is and what it does to your money, as your mix is now and as Claude suggests. The most likely comes first.
- Scenarios of one period rule each other out, so their likelihoods add up to at most 100%, and what is left is shown as something else happening. Claude estimates the likelihoods; the app refuses ones that do not fit together and works out every result.
- Each scenario is also a simulation in its own tab, to look into and change. The next outlook replaces them, except those you changed.
- For the outlook you already have, choose Build scenarios. Claude is sent nothing new for this: shares in percent and the outlook, never amounts.
- Simulations can cover 20 years.
- The details that open from a ticker no longer close by themselves when the page is still moving.

## 0.21.0 — 2026-12-23

- The outlook shows the next 12 months and your whole period each on its own, with a switch between them: Claude's view of that period, a chart of good, middle and poor results, and the points that could change it, numbered on the chart. For the next 12 months these are the coming dates; for the longer period, the things that decide it, such as rates, profits or a deep fall in shares. Each has its chances, what it could do to your money and what to do about it.
- Your next investment: enter what you add each month and see where the next amount should go, and the five after it. It goes to whatever is furthest below its suggested share, so nothing has to be sold. Claude gives each holding a share to reach now and, when you add money, one to aim for with it. It starts from the monthly investing amount in your plan. Add the next purchase to your plan in one click. The chart can count the money you add.
- The outlook says what got better or worse since the last one, and when the next check is worth doing.
- When the changes are not worth their costs, the reasons, chances and dates are still in plain view instead of behind a link.
- What's coming is no longer a tab: its dates are on the 12-month chart and its predictions on Track record.
- Claude is also sent your last outlook, to compare with, and whether you add money each month (yes or no, never the amount). As this is new on the list of what is sent, you are asked to agree once more. Ask for a new outlook to see the points for the longer period.

## 0.20.1 — 2026-12-23

- Money in bank accounts no longer counts in your mix on Positioning: not in Claude's outlook, simulations, conditions, suggested moves or Try changes. A large bank balance used to outweigh the holdings. It is named below the mix, and an outlook can add one idea for part of it. Cash waiting at a broker still counts.
- Claude is told how large that money is compared with your holdings, in whole percent, so it can make that idea. As this is new on the list of what is sent, you are asked to agree once more.
- Outlooks and simulations you already have are brought over to shares without bank money. Such an outlook shows as out of date: ask for a new one.
- Ask for a new outlook from any tab on Positioning, with the button at the top. If Claude Code is not chosen yet, the Outlook tab opens its setup.
- Try changes says what would come from your bank accounts before it asks for new money.

## 0.20.0 — 2026-12-23

- Ask Claude how to balance your portfolio, on Positioning (desktop app, with Claude Code). It judges everything you hold together, for money needed in 3, 10 or 20 years: hold, sell or buy more for each holding, with its chance over 12 months and over your period, every step that led to that chance, what it costs, warnings and ideas. When the changes are not worth their costs it says to hold everything. Add the changes to your plan in one click; nothing is ordered.
- What's coming: dates to watch with what each outcome could do to each holding, and predictions for the next 12 months. Chances with little data behind them are moved towards 50% by the app.
- Claude works in two steps. The one that reads the web is sent only tickers, names, ISINs and kinds. The one that advises has no web access and is sent shares in percent, purchase dates, gains in percent, your period and tax country. Amounts, units and the names of accounts, banks and brokers are never sent. You see the list and agree first.
- Ask about any suggestion, date, prediction, warning or idea. A web lookup is sent only after you see its text.
- Simulations side by side, each in its own tab: shares, events, period, order fees, price gap and fund costs, with the range of results, costs and tax. They work by hand everywhere, including the website; Claude can set them up with the same controls, sum them up and say which it would pick.
- Prediction log, off until you switch it on in Settings (desktop app): how each prediction was reached is written to `{name}.invest.log` beside your file. It is plain text, not encrypted. Track record shows what came true against past averages, and Claude can propose changes to its own instructions, which you accept or undo.
- What was on Positioning before is on its Conditions tab.
- An older version of the app opens a file saved by this one but drops the outlook, simulations and log settings when it saves.
- The MCP tools gain outlook and simulate.
- Positioning groups your holdings by type (stocks, bonds, real assets, other, cash) with subtotals.
- Try changes, on Positioning: raise or lower what you hold and see today against after, for each holding, each type, your fit now and in all eight kinds of conditions. It says what is paid from cash, what goes to cash and when new money is needed. Nothing is recorded.
- What moved your holdings, on Positioning: each price change over a week, a month, three months or a year, worked out from the prices kept in your file, with the currency's part shown apart. With Claude Code set up in the assistant, Explain with Claude looks up why on public pages: every reason has its page and is marked as reported or likely, and it says when there is no clear one or when public prices disagree with yours. It is sent tickers, names, ISINs and currencies with the dates and percentage of each change, never how much you hold.
- The MCP tools gain price_changes, and positioning can try changes.

## 0.19.1 — 2026-12-22

- The portfolio map leaves out cash and private stakes, whose value does not change with the markets, so the holdings that do move fill it. They are named with their amounts below the map, and shares are of what is shown.

## 0.19.0 — 2026-12-21

- Positioning replaces Your CFO. It shows where your money sits against today's economic conditions (growth, inflation, real interest rates, market stress, the US dollar and money printing for debt): your mix's fit now and in eight kinds of conditions, its weakest spot, and up to two moves (sell part of one holding, buy what fits better) with the fit before and after. Add a move to your investment plans in one click; you still place every order at your broker. Each holding's kind is guessed from its name and you can correct it. The app works out every figure.
- Update with Claude: with Claude Code set up in the assistant, Claude reads today's conditions from public pages, each level with why and its source, and you accept the reading before it is saved. It is sent none of your holdings or amounts. Without Claude Code, set the levels by hand. The reading counts as out of date after 30 days.
- Portfolio map: every holding as a tile the size of its value, grouped by kind, coloured by gain, by fit today or by kind, with a table of the same.
- Update prices with Claude, on the Overview: Claude looks up the latest prices of your holdings and exchange rates on public pages and shows each with its page; nothing changes until you accept. It is sent only tickers, ISINs and currencies.
- Your CFO, its briefing, its check-in when a file opens and the "ask your CFO" buttons are gone. The assistant (bottom right) and the connection to your own AI tool stay. The MCP tools gain positioning, set_market_reading and set_holding_kind.

## 0.18.0 — 2026-12-15

- Foreign cash you exchange or move leaves at what it was booked at. The difference from what you get is booked as a realised exchange gain or loss (Income:CurrencyExchange), so an account you empty shows nothing left over. This applies to currency exchanges your CFO records and to those in IBKR statements. The Overview's currency effect on cash includes these realised results.

## 0.17.0 — 2026-12-15

- A calmer, more consistent design on every main screen. The sidebar shows your file and whether it is saved, and counts what needs you next to Your CFO.
- Overview: net worth with "What moved it since you started" (investments, the currency effect on cash, dividends and interest, fees, tax withheld). "Your CFO noticed" gathers what needs you, rated High or Soon, including risks from your last briefing. Each price says how old it is, and "Cash and rates" shows every account in its own currency and in euros today.
- Your CFO: the conversation on the left, with the tools it read shown as small labels and the message box kept in view. The briefing, your risks and what it can do for you stay on the right.
- Plan an investment: each plan has its own card with a progress bar and how much is placed. "Record a trade" sits beside your plans and shows the total; what the trade changes follows below.
- General ledger: search, account and date filters; one row per entry with where it came from; the selected entry opens beside the list with its debits and credits.
- When you update a bank balance you say where the difference came from or went: outside Investor (money put in or taken out), interest, a bank fee, or another of your accounts in the same currency. A transfer moves at what the money was booked at, so it does not count as a currency gain or loss. Your CFO can do the same.

## 0.16.0 — 2026-12-14

- Your CFO can propose two to four investment plans side by side. Each is simulated against doing nothing with the same 1,000 market futures: a chart of what each plan adds, the expected value, the range from a bad to a good case, and what a bad first year would cost. Adjust a plan's trades (or split it into monthly parts) and the figures update; choose one and it is saved in your investment plans.
- Links in your CFO's answers are clickable and open in your browser.

## 0.15.0 — 2026-12-14

- Cash in other currencies counts at today's rate in net worth, in your CFO's figures and in the simulations. The Overview shows the currency effect on cash separately, so a currency gain is not mixed up with an investment gain. Without a rate, cash counts as booked. Private holdings still count at what you paid until you give them an estimate.

## 0.14.0 — 2026-12-14

- Your CFO assesses your risks: money by currency and what a 10% weaker currency would cost, what dominates, what you cannot sell quickly, and what a 30% market fall would cost. The briefing rates each risk low, medium or high against your goals, and "Assess my risks" asks for a full assessment.
- Before suggesting how to invest, your CFO gets to know you like a careful adviser: goal and horizon, safety net, how you would take a fall, taxes, currencies, costs and what you already hold, a few questions at a time.
- When a decision hangs on facts outside your books (tax rules, how funds compare, broker terms), your CFO offers a deeper research and comes back with sources.
- Answers you send while your CFO is still working wait in line and go out as soon as it finishes; the send buttons no longer grey out.

## 0.13.0 — 2026-12-14

- When your CFO asks you several things, each question gets its own answer box, with choices you can pick. Answer the ones you can, skip the rest, and send them together.
- Tables in your CFO's answers show as tables, not as lines of | and ---.

## 0.12.0 — 2026-12-14

- "Plan a trade" is now "Plan an investment". An investment plan is a series of trades: tick each one off as you place it, and mark the plan done when you finish. You can change anything at any time: names, the reason, trades, amounts, prices and dates.
- Record a trade straight from a plan: the form fills in from the plan, and the trade is ticked off with its journal entry once recorded.
- Your CFO plans investments with you and saves them as plans you approve. When you tell it you placed a trade, it records it and ticks it off in the plan.
- Click a symbol such as VUAA to see quick details: its name and ISIN, what you hold and its gain, its last price and where that price came from. Links open justETF or a web search, and you can ask your CFO about it.

## 0.11.0 — 2026-12-14

- Ask your CFO about your books: what an entry is, where it came from, or what went in and out of an account. Every entry and account in the general ledger has an "Ask your CFO" button.
- Your CFO can correct how an entry is filed, for example a bank fee that was booked as money taken out, or a payment booked against the wrong bank account. The amounts stay the same, and nothing changes until you approve.
- Entries you or your CFO typed in say "Entered by hand" instead of "manual, line 0".

## 0.10.0 — 2026-12-14

- With Claude Code, your CFO looks up the latest prices of your holdings and exchange rates on the web and updates them for you. Ask it to, or say yes when it offers because a price is old. Before you approve, you see each figure with its date and the site it came from, and the site's address stays with the price.
- The approval card lists several figures as readable lines, not code.
- 0.9.0 reached Windows and Linux only; this release brings it to macOS too.

## 0.9.0 — 2026-12-14

- Your CFO does the bookkeeping with you. It offers to update old prices, plan a trade, or record money you moved, and every change waits for your approval. With Claude Code it can now record changes too, not only advise.
- Money moving between your accounts is recorded properly: a transfer from a bank account to a broker, new money in or out, a currency exchange, and a transfer fee paid from any account. Each move is one balanced journal entry, so the books reconcile.
- When you open your file, your CFO checks what may be out of date (old prices, bank balances, debts, brokers with nothing recorded lately, exchange rates) and goes through it with you a question at a time.
- Your CFO now sees the balance of each account, not only the total.
- In the general ledger, click any account to see its history with a running balance; click a part of its name to see everything under it, e.g. all of IBKR's cash.

## 0.8.0 — 2026-10-27

- Your CFO draws charts: where your money is, debts against savings, the plan against what you did, or anything you ask about. Every chart can also be shown as a table.

## 0.7.2 — 2026-10-26

- On macOS, .invest files are a file type of their own, so Finder shows them as Investor files and opens them with the app.

## 0.7.1 — 2026-10-26

- Settings shows which version you have and can check for updates on demand, saying what happened if the check fails.
- An app left open also checks for a new version when you come back to it, at most once an hour.

## 0.7.0 — 2026-10-26

- Your CFO and the assistant can use Claude Code with your own sign-in: no API key, and it only reads what it is sent.
- Any password is allowed; a meter shows how strong it is, roughly how long it would take to guess, and one tip.
- Crypto has its own tab and its own slice of net worth, apart from stocks and funds.
- The website has a section on Your CFO.

## 0.6.0 — 2026-10-26

- Your CFO: a model on your computer reads your whole financial picture and gives you a short briefing — what to do first, why, and what it is worth — then answers follow-up questions.
- The picture it reads is worked out by the app: net worth with debts, cash against your emergency fund, saving against your plan, concentration, costs, tax so far and goals, plus the signals worth acting on. You can see exactly what it is sent.
- The assistant can read the same financial picture.
- Paying down a loan no longer counts as money put in for investing.

## 0.5.1 — 2026-10-26

- The example portfolio sells some Bitcoin and Ether, so the crypto part of the tax return has figures to look at.
- Coin sales are marked as crypto and are taxable wherever you sold them, on the Tax summary and in the declaration.
- The sales list shows crypto sales as Crypto.

## 0.5.0 — 2026-10-26

- Track debt: mortgages, loans and credit cards come off your net worth.
- A Debt tab on the Overview shows each debt's rate, monthly payment and when it will be paid off.
- Needs your attention flags a loan dearer than 6% and a payment that never covers the interest.
- The assistant can add and update debts, and the example has a car loan.
- Names and text you type are no longer translated by mistake.

## 0.4.1 — 2026-10-26

- Entries, import notes and the example's names show in the language you chose.
- Tax rule notes are also in each country's own language.

## 0.4.0 — 2026-10-26

- "Your declaration" on the Tax screen: the steps to file and each part of the forms, filled from your books, with amounts you can copy.
- For Bulgaria: taxable and exempt sales, crypto, dividends with the foreign tax credit, interest, shares held abroad and employment income.
- Bulgaria now taxes 90% of the net gain on a weighted average cost. A draft to check with an accountant.
- The assistant can read the declaration too.

## 0.3.1 — 2026-10-26

- Dark mode: gains are readable and the parts of net worth have distinct colors.
- Goals and Projections lead with the answers; goal actions sit behind a menu.
- Canada: the trade preview shows the average-cost gain that gets taxed.
- Examples in the app are neutral instead of Bulgarian outside Bulgarian.

## 0.3.0 — 2026-10-26

- A calmer Overview: net worth, what it is made of and what needs your attention, with holdings, banks, gold and private stakes as tabs.
- Let your own AI tool (Claude Code, Cursor, VS Code) use the open file, with every change waiting for your approval.
- The desktop app updates itself when a new version is out.
- Ten more languages, twelve in all.
- Canada: gains on average cost (adjusted cost base).

## 0.2.1 — 2026-10-26

- The macOS app is signed and notarized by Apple.

## 0.2.0 — 2026-10-26

- An AI assistant in the desktop app: a model on your computer, or Anthropic or OpenAI with your own key. Changes wait for your approval.
- Use your portfolio from any MCP-capable AI tool, with ready-made skills for check-ups, trades, taxes and retirement.
- The app warns before saving over changes made to the file elsewhere.
- The sidebar stays in the window as long pages scroll.

## 0.1.0 — 2026-10-26

- Import broker statements into double-entry books, kept in one encrypted `.invest` file. No account, no server.
- Plan a trade before you make it, and see goals, projections and retirement 20 years ahead.
- Bank accounts, physical gold and silver, and private holdings with their payouts.
- Tax help for 13 countries, an example portfolio to click around, and a guide in English and Bulgarian.
- Desktop app for Windows, macOS and Linux, or install it from the browser and use it offline.
