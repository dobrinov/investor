//! The tools an AI assistant can use on a book: the same reads and writes in
//! the app's assistant panel and in the `investor-mcp` server. Reads return
//! JSON for the model; writes go through the same code as the app's screens
//! and say what they changed. Whoever calls a write is responsible for asking
//! the person first: the app shows an approval card, the MCP client asks.

use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use serde_json::{Value, json};

use std::collections::BTreeMap;

use crate::bank::{self, BalanceInput, NewAccount};
use crate::changes;
use crate::debt;
use crate::investments;
use crate::jurisdiction::JurisdictionPack;
use crate::metal::{self, Metal, MetalInput, MetalPrice};
use crate::plan::{self, Goal, Market, Plan, Profile, to_f64};
use crate::{outlook, positioning, simulate};
use crate::prices::{self, FxQuote, Quote, QuoteSource};
use crate::private::{self, Estimate, PayoutInput, PrivateInput};
use crate::reports;
use crate::trade::{self, TradeInput};
use crate::vault::Vault;
use crate::whatif::{self, Band, Month, Move, RetireInput, WhatIfInput};
use crate::{Currency, Error, Money, Result};

/// What a tool call needs from outside the book.
pub struct Env<'a> {
    pub today: NaiveDate,
    /// Unique for this call; becomes the id of anything it records, so a
    /// repeated call cannot record twice.
    pub stamp: String,
    /// The tax pack for a country and year, when there is one.
    pub pack: &'a dyn Fn(&str, i32) -> Option<JurisdictionPack>,
}

/// Guidance for the model, shared by the app and the MCP server.
pub const INSTRUCTIONS: &str = "Investor keeps a person's investments in an encrypted .invest file: a double-entry ledger, \
prices, a plan with goals, and 'what if' moves. Read tools look at it and run simulations. Write tools change it; use one \
only after the person has agreed to that exact change, then say what changed. Never invent numbers: get them from the tools. \
Amounts are in the file's base currency unless a tool says otherwise. Projections are in today's money (after inflation and \
fund costs) and come from simulated markets: give ranges, not promises. Tax figures come from draft rule packs that may be \
unverified: say so. Before suggesting a purchase or sale, run preview_trade and project to show its effects. When the preview shows a `deposit`, \
offer to record the money arriving at the broker with move_money (from one of their bank accounts, or as new money) before \
record_trade. Record every movement of money between accounts with move_money, never by changing balances, so the books \
stay reconciled. Never guess a price or a rate: take it from the person's broker, or, when you can read the web, from a page \
you have just read, recorded with update_prices and the page's address (say when a figure came only from a search summary). \
To plan an investment, preview \
its trades and save the plan with save_investment; record each trade the person places with record_trade and the plan's \
investment and step, so it is ticked off. For where the money sits against economic conditions and which way to lean, use positioning; refresh its reading with \
set_market_reading from public sources only. To explain an entry or an \
account, look it up with journal (by id, account, words or dates) and accounts; correct how an entry is filed with \
reclassify_entry once the person agrees. You are not a \
licensed adviser: explain trade-offs instead of giving orders, and answer in the person's language.";

const WRITES: [&str; 24] = [
    "set_market_reading",
    "set_holding_kind",
    "record_trade",
    "update_prices",
    "reclassify_entry",
    "save_investment",
    "remove_investment",
    "move_money",
    "add_bank_account",
    "update_bank_balance",
    "add_debt",
    "update_debt",
    "set_price",
    "set_fx_rate",
    "record_metal",
    "set_metal_price",
    "add_private_holding",
    "set_private_value",
    "record_private_payout",
    "update_profile",
    "save_goal",
    "remove_goal",
    "save_move",
    "remove_move",
];

/// Whether a tool changes the book.
pub fn is_write(name: &str) -> bool {
    WRITES.contains(&name)
}

fn schema(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required })
}

fn trade_properties() -> Value {
    json!({
        "side": { "type": "string", "enum": ["buy", "sell"] },
        "broker": { "type": "string", "description": "Account name used in the books, e.g. IBKR or Revolut (see portfolio)" },
        "symbol": { "type": "string" },
        "units": { "type": "string", "description": "Number of units" },
        "amount": { "type": "string", "description": "Instead of units: money to invest or raise, in the trade currency" },
        "whole_units": { "type": "boolean", "description": "With amount: round down to whole units. Default false (fractions)" },
        "price": { "type": "string", "description": "Per unit, in the trade currency; defaults to the latest known price" },
        "currency": { "type": "string", "description": "Defaults to the instrument's currency or the base currency" },
        "commission": { "type": "string" },
        "fx_fee": { "type": "string", "description": "Currency conversion fee" },
        "venue": { "type": "string", "description": "Exchange code, e.g. XETR; decides tax treatment in some countries" },
        "investment": { "type": "string", "description": "record_trade only: the investment plan this trade belongs to (with step), to tick it off" },
        "step": { "type": "string", "description": "record_trade only: the plan's step id" },
        "date": { "type": "string", "description": "YYYY-MM-DD; default today" },
        "fx_rate": { "type": "string", "description": "Base currency for one unit of the trade currency; default latest known" }
    })
}

/// Every tool with its JSON schema, as `{name, description, input_schema}`.
/// Without `writes`, only the tools that read.
pub fn tools(writes: bool) -> Value {
    let market = json!({ "type": "string", "enum": ["bear", "base", "bull"], "description": "Market assumption: bear 1%, base 3.5%, bull 6% a year above inflation. Default base." });
    let move_properties = json!({
        "kind": { "type": "string", "enum": ["lump", "spread", "monthly", "withdraw"], "description": "lump: invest at once; spread: invest in equal parts over `months` (cost averaging); monthly: invest this every month instead of the plan's amount; withdraw: take out" },
        "amount": { "type": "string", "description": "In the base currency, e.g. \"10000\"" },
        "start": { "type": "string", "description": "YYYY-MM; omit for now" },
        "months": { "type": "integer", "description": "For spread; default 12" },
        "from_cash": { "type": "boolean", "description": "For lump/spread: use cash already held instead of new money. Default false" },
        "asset": { "type": "object", "description": "For lump/spread into something other than the portfolio, in percent a year", "properties": { "real_return": { "type": "string" }, "volatility": { "type": "string" } }, "required": ["real_return", "volatility"] },
        "name": { "type": "string" }
    });
    let date = json!({ "type": "string", "description": "YYYY-MM-DD; default today" });
    let fx = json!({ "type": "string", "description": "Base currency for one unit of `currency` on that day; default latest known" });
    let mut list = vec![
        json!({ "name": "portfolio", "description": "Holdings at their latest price (or cost), coins and bars, bank accounts, private holdings, cash per broker and currency, net worth and unrealised gain. Start here.", "input_schema": schema(json!({}), &[]) }),
        json!({ "name": "plan", "description": "The person's profile (age, monthly investing, spending, risk level, retirement), goals and saved 'what if' moves.", "input_schema": schema(json!({}), &[]) }),
        json!({ "name": "goals", "description": "Progress on each goal: money assigned today, chance of reaching it, monthly saving needed.", "input_schema": schema(json!({ "market": market }), &[]) }),
        json!({
            "name": "project",
            "description": "Simulates the future from today's holdings and the plan (monthly investing, goal spending, retirement), compared with the same plan plus the given moves. Use it to test a lump sum against investing gradually, a higher monthly amount, or a withdrawal. Nothing is saved.",
            "input_schema": schema(json!({
                "years": { "type": "integer", "description": "Default 20" },
                "market": market,
                "moves": { "type": "array", "items": { "type": "object", "properties": move_properties, "required": ["kind", "amount"] }, "description": "Moves to try on top of the plan" },
                "include_saved_moves": { "type": "boolean", "description": "Also apply the moves saved in the file (switched on). Default false" },
                "spend_goals": { "type": "boolean", "description": "Take savings goals out in their year. Default true" },
                "yearly": { "type": "boolean", "description": "Every year in by_year instead of every fifth. Default false" }
            }), &[])
        }),
        json!({ "name": "preview_trade", "description": "What a purchase or sale would change, without recording it: cash at the broker, fees, FIFO gain and tax treatment for a sale, holdings before and after, and all money in 20 years with and without it. Give either units or amount.", "input_schema": schema(trade_properties(), &["side", "broker", "symbol"]) }),
        json!({ "name": "realized_gains", "description": "Sales in a year with their gain, the tax pack's treatment and summary for the person's tax residency, and employment income from payouts of private holdings.", "input_schema": schema(json!({ "year": { "type": "integer" } }), &["year"]) }),
        json!({ "name": "financial_picture", "description": "The whole financial picture in one call, as a CFO would want it: balance sheet with debts, cash against the emergency fund, the last 12 months against the plan, concentration and currency exposure, this year's income, costs and estimated tax, goals, and `signals`: facts worth acting on, most serious first. Start here for advice or a review.", "input_schema": schema(json!({}), &[]) }),
        json!({ "name": "declaration", "description": "What to type into the person's tax return for a year: each section of the forms (appendix, code, the form's own column names) filled from the books, the steps to file, and how many sales still need their venue decided. Follow it when helping someone file.", "input_schema": schema(json!({ "year": { "type": "integer" } }), &["year"]) }),
        json!({ "name": "journal", "description": "Journal entries, newest first, with their postings (amount in its own currency, `base` in the base currency; debit positive) and where each came from. Narrow it down by entry id, account, symbol, words in the description or dates. With `account` you also get the account's balance and a running balance on each entry. Use it to explain an entry or the history of an account; cite entries by id.", "input_schema": schema(json!({
                "id": { "type": "string", "description": "e.g. JE-00019" },
                "account": { "type": "string", "description": "a full account or the start of one (Assets:Cash:IBKR), or a bank or broker name (ОББ (GBP), IBKR)" },
                "symbol": { "type": "string" },
                "text": { "type": "string", "description": "words in the description or notes" },
                "from": date, "to": date,
                "limit": { "type": "integer", "description": "Default 30" }
            }), &[]) }),
        json!({ "name": "investments", "description": "The person's investment plans (the app's Plan an investment screen): each with its name, why, whether it is done, and its trades in order, each ticked off once placed (with the journal entry that records it), plus the latest known price of each symbol.", "input_schema": schema(json!({}), &[]) }),
        json!({ "name": "outlook", "description": "The latest outlook Claude made on the Positioning screen: its verdict, a suggestion with reasons and chances for each holding, dates to watch, predictions for the next 12 months, scenarios for the next 12 months and the whole period with what happens in each and how likely it is (`joint`, hundredths of a percent), warnings and ideas, and whether it is out of date. Read only; it is made in the app.", "input_schema": schema(json!({}), &[]) }),
        json!({ "name": "simulate", "description": "Works out what a different mix could do against leaving it alone, with costs and tax: poor (1 in 10), middle and good results over time in today's prices. Saves nothing. An estimate from long-run assumptions, not a forecast.", "input_schema": schema(json!({
            "shares": { "type": "object", "description": "symbol to share of the total in percent, adding up to 100; the empty symbol is cash at brokers (money in bank accounts is left out)", "additionalProperties": { "type": "number" } },
            "kinds": { "type": "object", "description": "what each symbol not held counts as (see positioning)", "additionalProperties": { "type": "string" } },
            "months": { "type": "integer", "enum": [6, 12, 36, 120, 240], "description": "Default 12" },
            "parts": { "type": "integer", "description": "monthly purchases, 1 to 24; default 1" },
            "commission": { "type": "string", "description": "per trade, in the base currency; default 2" },
            "gap": { "type": "number", "description": "lost to the price gap, percent of each trade; default 0.1" }
        }), &["shares"]) }),
        json!({ "name": "positioning", "description": "Where the person's money sits against economic conditions (the app's Positioning screen): today's reading of six forces (growth, inflation, real_rates, stress, dollar, printing; -2 to +2) with its date and whether it is out of date, each holding's kind and fit, the mix's fit in eight kinds of conditions, its weakest spot, and up to two moves (sell part of one holding, buy a kind) with the fit before and after. Money in bank accounts is left out of the mix and given as `bank`. Rules of thumb, not advice.", "input_schema": schema(json!({
                "regime": { "type": "string", "enum": ["now", "goldilocks", "boom", "stagflation", "recession", "rate_shock", "easy_money", "panic", "debt_printing"], "description": "Conditions to use instead of today's reading. Default now" },
                "share": { "type": "number", "description": "Percent of the money each move shifts. Default 5" },
                "changes": { "type": "object", "description": "Try changes to the positions without recording anything: for each symbol held, how much more (positive) or less (negative) of it in the base currency, e.g. {\"VWCE\": -2000}. The answer's `tried` has the mix after them; purchases are paid from sales, then cash at brokers, then bank accounts, then new money.", "additionalProperties": { "type": "number" } }
            }), &[]) }),
        json!({ "name": "price_changes", "description": "How much each holding's price moved over a period, from the prices kept in the file: the change in its own currency, the currency's own part, and the effect on what is held now, largest first, with the dates of the two prices compared; plus holdings it cannot say it for. Use it before explaining why something moved. The reasons are not in the file: find them in public sources, name the page, and say when none is clear; never put the person's holdings or amounts in a search.", "input_schema": schema(json!({
                "days": { "type": "integer", "description": "How far back, 1 to 3650. Default 30" }
            }), &[]) }),
        json!({ "name": "accounts", "description": "The chart of accounts with each account's balance (the trial balance): base-currency balance, amounts per currency and units, plus which bank each Assets:Cash account belongs to. Debits and credits add up to zero.", "input_schema": schema(json!({}), &[]) }),
    ];
    if writes {
        list.extend([
            json!({ "name": "record_trade", "description": "Records a purchase or sale in the books, exactly like the app's Plan an investment screen. Same fields as preview_trade; preview it first and record only what the person agreed to. For a trade from an investment plan, give its investment and step to tick it off.", "input_schema": schema(trade_properties(), &["side", "broker", "symbol"]) }),
            json!({ "name": "move_money", "description": "Moves cash between the person's accounts, or brings it in from outside the books, or takes it out. Use it to put money at a broker before a purchase (preview_trade says how much is needed as `deposit`), e.g. from one of their bank accounts. Leave `from` out for new money from outside the books; give `to` as \"outside\" for money taken out. Also records a currency exchange (`received` and `received_currency`), within one account or on the way to another; foreign cash leaves at what it was booked at, and the difference from what arrived is a realised exchange gain or loss (Income:CurrencyExchange); when the money sold is in the base currency, what it cost against the known rate is an FX cost. A broker the books do not know yet is opened by its first move: first check the names in portfolio (Interactive Brokers is usually IBKR there). Each move is one balanced journal entry, with any fee as an expense.", "input_schema": schema(json!({ "from": { "type": "string", "description": "A broker (e.g. IBKR) or bank account name; omit for new money from outside the books" }, "to": { "type": "string", "description": "A broker or bank account name, or \"outside\" to take money out" }, "amount": { "type": "string", "description": "In `currency`, positive" }, "currency": { "type": "string" }, "received": { "type": "string", "description": "For a currency exchange on the way: how much arrived" }, "received_currency": { "type": "string", "description": "The currency that arrived, e.g. EUR for GBP changed into EUR. `from` and `to` may then be the same account" }, "fee": { "type": "string", "description": "A transfer fee, if any" }, "fee_currency": { "type": "string", "description": "Default `currency`" }, "fee_from": { "type": "string", "description": "The account the fee came out of; default `from`" }, "date": date, "fx_rate": fx }), &["to", "amount", "currency"]) }),
            json!({ "name": "add_bank_account", "description": "Adds a bank account kept by hand with its balance; the money counts as cash.", "input_schema": schema(json!({ "name": { "type": "string" }, "currency": { "type": "string" }, "balance": { "type": "string" }, "date": date, "fx_rate": fx }), &["name", "currency", "balance"]) }),
            json!({ "name": "update_bank_balance", "description": "Sets a bank account's whole balance on a date; the books record the difference. Say where it came from or went: from outside the books (a contribution or withdrawal, the default), interest the bank paid, a fee it took, or a transfer from or to another of the person's accounts in the same currency (give that bank or broker as transfer_account; it moves at its booked cost).", "input_schema": schema(json!({ "account": { "type": "string", "description": "The account's name or id (see portfolio)" }, "balance": { "type": "string" }, "from": { "type": "string", "enum": ["outside", "interest", "fees", "transfer"] }, "transfer_account": { "type": "string", "description": "For a transfer: the other bank or broker" }, "date": date, "fx_rate": fx }), &["account", "balance"]) }),
            json!({ "name": "add_debt", "description": "Adds a debt kept by hand, such as a mortgage, car loan or credit card, with what is owed now. It comes off net worth.", "input_schema": schema(json!({ "name": { "type": "string" }, "kind": { "type": "string", "enum": ["mortgage", "car", "personal", "student", "credit_card", "family", "other"] }, "currency": { "type": "string" }, "owed": { "type": "string", "description": "What is still owed, positive" }, "rate": { "type": "string", "description": "Yearly interest rate as a fraction, e.g. 0.069" }, "monthly": { "type": "string", "description": "Regular monthly payment" }, "date": date, "fx_rate": fx }), &["name", "kind", "currency", "owed"]) }),
            json!({ "name": "update_debt", "description": "Sets what is still owed on a debt on a date; paying it down counts as money put in. Can also change its rate or monthly payment.", "input_schema": schema(json!({ "debt": { "type": "string", "description": "The debt's name or id (see portfolio)" }, "owed": { "type": "string" }, "rate": { "type": "string" }, "monthly": { "type": "string" }, "date": date, "fx_rate": fx }), &["debt"]) }),
            json!({ "name": "set_price", "description": "Sets the price of a holding on a date, e.g. from the person's broker.", "input_schema": schema(json!({ "symbol": { "type": "string" }, "price": { "type": "string" }, "currency": { "type": "string" }, "date": date }), &["symbol", "price", "currency"]) }),
            json!({ "name": "reclassify_entry", "description": "Corrects how an entry is filed, as an accountant would: moves one of its postings to another account (e.g. Equity:Contributions to Expenses:Fees:Other for a bank fee, or the right bank account), and may give the entry a clearer description or date. Amounts stay the same, so the entry stays balanced. Holdings (Assets:Securities, Assets:Private) cannot be moved this way. Write descriptions in English like the app's own (e.g. 'Fee 1.92 GBP', 'Deposit 1000 EUR to ОББ (EUR)'): the app translates those.", "input_schema": schema(json!({
                "id": { "type": "string" },
                "account": { "type": "string", "description": "the posting's account now" },
                "to": { "type": "string", "description": "the account it belongs in: a full account (Expenses:Fees:Other) or a bank or broker name for its cash" },
                "description": { "type": "string" },
                "date": date
            }), &["id"]) }),
            json!({ "name": "save_investment", "description": "Creates or changes an investment plan: a name, why (`note`), and its trades in the order to place them. Give `id` to change an existing plan (from investments); then leave out `steps` to keep them, or give them all (keep each step's id). Preview the trades first and save only what the person agreed to. Set `done` true when they are finished, false to reopen.", "input_schema": schema(json!({
                "id": { "type": "string" },
                "name": { "type": "string" },
                "note": { "type": "string" },
                "done": { "type": "boolean" },
                "steps": { "type": "array", "items": schema(json!({
                    "id": { "type": "string" },
                    "side": { "type": "string", "enum": ["buy", "sell"] },
                    "broker": { "type": "string" },
                    "symbol": { "type": "string" },
                    "name": { "type": "string" },
                    "isin": { "type": "string" },
                    "units": { "type": "string" },
                    "amount": { "type": "string", "description": "money to spend or raise, in `currency`" },
                    "currency": { "type": "string" },
                    "price": { "type": "string", "description": "the price expected when planning" },
                    "when": date,
                    "note": { "type": "string" },
                    "checked": { "type": "boolean" }
                }), &["side", "broker", "symbol"]) }
            }), &[]) }),
            json!({ "name": "set_market_reading", "description": "Saves today's reading of economic conditions for the Positioning screen: a level from -2 to +2 for each of the six forces (growth: slower to faster; inflation: falling to rising; real_rates: falling to rising; stress: calm to panic; dollar: weaker to stronger; printing: none to heavy money printing to fund government debt), with a note per force saying why and the page it was read on. Read the conditions from public sources only; never put the person's holdings or amounts in a search.", "input_schema": schema(json!({
                "levels": schema(json!({ "growth": { "type": "number" }, "inflation": { "type": "number" }, "real_rates": { "type": "number" }, "stress": { "type": "number" }, "dollar": { "type": "number" }, "printing": { "type": "number" } }), &["growth", "inflation", "real_rates", "stress", "dollar", "printing"]),
                "notes": { "type": "array", "items": schema(json!({ "force": { "type": "string" }, "why": { "type": "string" }, "source": { "type": "string", "description": "the page's address" } }), &["force", "why"]) },
                "by": { "type": "string", "enum": ["claude", "hand"], "description": "Default hand" },
                "date": date
            }), &["levels"]) }),
            json!({ "name": "set_holding_kind", "description": "Sets what a holding counts as on the Positioning screen (e.g. world_stocks, gov_bonds, gold), correcting the app's guess; leave kind out to go back to the guess. Kinds are listed by positioning.", "input_schema": schema(json!({ "symbol": { "type": "string" }, "kind": { "type": "string" } }), &["symbol"]) }),
            json!({ "name": "remove_investment", "description": "Deletes an investment plan. Its recorded trades stay in the books.", "input_schema": schema(json!({ "id": { "type": "string" } }), &["id"]) }),
            json!({ "name": "update_prices", "description": "Updates the prices of holdings and exchange rates in one change, each read from a public page: give the page's address as `source` and the date the figure is for (a closing price's day, not today, when the market has not closed). Use the listing in the currency the person holds it in (e.g. a fund on Xetra in EUR). For a rate give `rate` (base currency for one unit of `currency`) or `per_base` (units of `currency` for one unit of the base currency, as the ECB quotes it).", "input_schema": schema(json!({
                "prices": { "type": "array", "items": schema(json!({ "symbol": { "type": "string" }, "price": { "type": "string" }, "currency": { "type": "string" }, "date": date, "source": { "type": "string", "description": "the page's address" } }), &["symbol", "price", "currency", "date", "source"]) },
                "rates": { "type": "array", "items": schema(json!({ "currency": { "type": "string" }, "rate": { "type": "string" }, "per_base": { "type": "string" }, "date": date, "source": { "type": "string", "description": "the page's address" } }), &["currency", "date", "source"]) }
            }), &[]) }),
            json!({ "name": "set_fx_rate", "description": "Sets an exchange rate: how much of the base currency one unit of `currency` buys.", "input_schema": schema(json!({ "currency": { "type": "string" }, "rate": { "type": "string" }, "date": date }), &["currency", "rate"]) }),
            json!({ "name": "record_metal", "description": "Records buying or selling physical gold, silver, platinum or palladium (coins and bars). `amount` is everything paid or received, premium and fees included.", "input_schema": schema(json!({ "side": { "type": "string", "enum": ["buy", "sell"] }, "metal": { "type": "string", "enum": ["gold", "silver", "platinum", "palladium"] }, "weight": { "type": "string", "description": "Fine (pure) metal" }, "unit": { "type": "string", "enum": ["oz", "g"], "description": "Troy ounces or grams; default oz" }, "amount": { "type": "string" }, "currency": { "type": "string" }, "date": date, "fx_rate": fx, "description": { "type": "string", "description": "e.g. 2 x Krugerrand 1 oz" } }), &["side", "metal", "weight", "amount", "currency"]) }),
            json!({ "name": "set_metal_price", "description": "Sets the price of a metal per troy ounce or gram.", "input_schema": schema(json!({ "metal": { "type": "string", "enum": ["gold", "silver", "platinum", "palladium"] }, "price": { "type": "string" }, "unit": { "type": "string", "enum": ["oz", "g"], "description": "Default oz" }, "currency": { "type": "string" }, "date": date, "fx_rate": fx }), &["metal", "price", "currency"]) }),
            json!({ "name": "add_private_holding", "description": "Adds money put into something without a market price, e.g. an employer co-investment, paid from outside the books.", "input_schema": schema(json!({ "name": { "type": "string" }, "amount": { "type": "string", "description": "What was paid" }, "currency": { "type": "string" }, "date": date, "fx_rate": fx, "payout": { "type": "string", "enum": ["employment_income", "capital_gains", "unknown"], "description": "How the money that comes back will be taxed" }, "condition": { "type": "string" }, "paid_from": { "type": "string" } }), &["name", "amount", "currency", "payout"]) }),
            json!({ "name": "set_private_value", "description": "Sets what a private holding is worth now, in its own currency; leave amount out to go back to valuing it at cost.", "input_schema": schema(json!({ "holding": { "type": "string", "description": "Name or id (see portfolio)" }, "amount": { "type": "string" }, "date": date }), &["holding"]) }),
            json!({ "name": "record_private_payout", "description": "Records the money coming back from a private holding, all at once: the holding closes and the difference to what was paid in is booked as employment income or a capital gain.", "input_schema": schema(json!({ "holding": { "type": "string" }, "amount": { "type": "string", "description": "Before tax" }, "currency": { "type": "string" }, "date": date, "fx_rate": fx, "withheld": { "type": "string", "description": "Tax kept back through payroll, in `currency`" }, "taxed_as": { "type": "string", "enum": ["employment_income", "capital_gains"] }, "paid_into": { "type": "string" } }), &["holding", "amount", "currency", "taxed_as"]) }),
            json!({ "name": "update_profile", "description": "Changes the given fields of the person's profile; the others stay.", "input_schema": schema(json!({ "birth_year": { "type": "integer" }, "monthly_spending": { "type": "string" }, "monthly_investing": { "type": "string" }, "risk": { "type": "string", "enum": ["cautious", "balanced", "growth"] }, "retirement_age": { "type": "integer" }, "pension_age": { "type": "integer" }, "monthly_pension": { "type": "string" }, "retirement_spending": { "type": "string" } }), &[]) }),
            json!({ "name": "save_goal", "description": "Adds a goal, or changes one when `id` is given. An emergency fund's target is months of spending; a savings goal's is an amount by a year.", "input_schema": schema(json!({ "id": { "type": "string" }, "name": { "type": "string" }, "kind": { "type": "string", "enum": ["emergency_fund", "savings"] }, "target": { "type": "string" }, "year": { "type": "integer" }, "monthly": { "type": "string", "description": "Put towards it each month" } }), &["name", "kind", "target"]) }),
            json!({ "name": "remove_goal", "description": "Removes a goal by id (see plan).", "input_schema": schema(json!({ "id": { "type": "string" } }), &["id"]) }),
            json!({ "name": "save_move", "description": "Saves a 'what if' move to the plan so it shows in the app's Projections.", "input_schema": schema(move_properties, &["kind", "amount"]) }),
            json!({ "name": "remove_move", "description": "Removes a saved 'what if' move by id (see plan).", "input_schema": schema(json!({ "id": { "type": "string" } }), &["id"]) }),
        ]);
    }
    Value::Array(list)
}

/// Runs a tool. Reads leave the book as it is; writes change it.
pub fn call(v: &mut Vault, name: &str, args: &Value, env: &Env) -> Result<Value> {
    match name {
        "portfolio" => Ok(portfolio(v)),
        "plan" => Ok(serde_json::to_value(&v.plan)?),
        "goals" => {
            let (cash, invested) = whatif::starting_point(&v.ledger, &v.prices);
            Ok(serde_json::to_value(plan::evaluate_goals(&v.plan, cash, invested, env.today.year(), market(args)?, 1.0))?)
        }
        "project" => project(v, args, env),
        "preview_trade" => preview_trade(v, args, env),
        "realized_gains" => realized_gains(v, args, env),
        "financial_picture" => {
            let pack = (env.pack)(&v.settings.tax_residency, env.today.year());
            Ok(crate::cfo::picture(v, env.today, pack.as_ref()))
        }
        "declaration" => {
            let year = args["year"].as_i64().ok_or_else(|| bad("year is required"))? as i32;
            let pack = (env.pack)(&v.settings.tax_residency, year).ok_or_else(|| bad(format!("no tax pack for {} {year}", v.settings.tax_residency)))?;
            Ok(serde_json::to_value(crate::declaration::declaration(&v.ledger, &pack, year, &v.settings.language))?)
        }
        "journal" => journal(v, args),
        "accounts" => Ok(accounts(v)),
        "reclassify_entry" => reclassify_entry(v, args),
        "investments" => Ok(investments(v)),
        "save_investment" => save_investment(v, args, env),
        "remove_investment" => remove_investment(v, args),
        "outlook" => {
            let state = outlook::call(v, "state", &json!({}), env)?;
            Ok(json!({ "outlook": state["outlook"], "left_out": state["left_out"] }))
        }
        "simulate" => {
            let percent = |x: &Value| x.as_f64().filter(|x| (0.0..=100.0).contains(x)).map(|x| (x * 100.0).round() as u16);
            let shares = args.get("shares").and_then(Value::as_object).ok_or_else(|| bad("give the shares"))?.iter().map(|(k, x)| Ok((k.clone(), percent(x).ok_or_else(|| bad("a share must be from 0 to 100"))?))).collect::<Result<_>>()?;
            let whole = |key: &str, or: u32| args.get(key).and_then(Value::as_u64).map_or(or, |x| x.min(1000) as u32);
            let s = simulate::Simulation {
                bank_apart: true,
                id: String::new(),
                name: "-".into(),
                shares,
                kinds: args.get("kinds").cloned().map(serde_json::from_value).transpose()?.unwrap_or_default(),
                conditions: vec![],
                months: whole("months", 12),
                parts: whole("parts", 1),
                commission: decimal(args, "commission")?.unwrap_or(simulate::COMMISSION),
                gap: args.get("gap").and_then(percent).unwrap_or(simulate::GAP),
                joint: None,
                summary: None,
                outlook: None,
                by: "claude".into(),
            };
            simulate::run(v, &s, (env.pack)(&v.settings.tax_residency, env.today.year()).as_ref(), env.today)
        }
        "positioning" => positioning::analyse(v, text(args, "regime"), None, args.get("share").and_then(Value::as_f64).filter(|x| *x > 0.0 && *x <= 50.0).unwrap_or(5.0), &tried_changes(args)?, env.today),
        "price_changes" => Ok(changes::changes(v, args.get("days").and_then(Value::as_i64).unwrap_or(30).clamp(1, 3650), env.today)),
        "set_market_reading" => set_market_reading(v, args, env),
        "set_holding_kind" => {
            let symbol = required(args, "symbol")?;
            positioning::set_kind(v, symbol, text(args, "kind"))?;
            Ok(json!({ "symbol": symbol, "kind": text(args, "kind") }))
        }
        "record_trade" => record_trade(v, args, env),
        "move_money" => move_money(v, args, env),
        "add_bank_account" => add_bank_account(v, args, env),
        "update_bank_balance" => update_bank_balance(v, args, env),
        "add_debt" => add_debt(v, args, env),
        "update_debt" => update_debt(v, args, env),
        "set_price" => set_price(v, args, env),
        "set_fx_rate" => set_fx_rate(v, args, env),
        "update_prices" => update_prices(v, args, env),
        "record_metal" => record_metal(v, args, env),
        "set_metal_price" => set_metal_price(v, args, env),
        "add_private_holding" => add_private_holding(v, args, env),
        "set_private_value" => set_private_value(v, args, env),
        "record_private_payout" => record_private_payout(v, args, env),
        "update_profile" => update_profile(v, args),
        "save_goal" => save_goal(v, args, env),
        "remove_goal" => remove_goal(v, args),
        "save_move" => save_move(v, args, env),
        "remove_move" => remove_move(v, args),
        other => Err(Error::user("assistant.unknownTool").arg("name", other)),
    }
}

fn bad(message: impl Into<String>) -> Error {
    Error::user("assistant.badArgs").arg("detail", message.into())
}

fn text<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

fn required<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    text(args, key).ok_or_else(|| bad(format!("{key} is required")))
}

fn decimal(args: &Value, key: &str) -> Result<Option<Decimal>> {
    let Some(raw) = args.get(key).and_then(|v| v.as_str().map(str::to_owned).or_else(|| v.as_f64().map(|f| f.to_string()))) else { return Ok(None) };
    let cleaned = raw.trim().replace([' ', '\u{a0}'], "").replace(',', ".");
    if cleaned.is_empty() {
        return Ok(None);
    }
    cleaned.parse::<Decimal>().map(Some).map_err(|_| bad(format!("{key} is not a number: {raw}")))
}

fn amount(args: &Value, key: &str) -> Result<Decimal> {
    decimal(args, key)?.ok_or_else(|| bad(format!("{key} is required")))
}

fn date(args: &Value, env: &Env) -> Result<NaiveDate> {
    match text(args, "date") {
        Some(d) => d.parse().map_err(|_| bad(format!("date is not YYYY-MM-DD: {d}"))),
        None => Ok(env.today),
    }
}

fn currency(args: &Value, key: &str) -> Result<Currency> {
    Currency::new(&required(args, key)?.to_uppercase())
}

fn market(args: &Value) -> Result<Market> {
    Ok(serde_json::from_value(args.get("market").cloned().filter(|m| !m.is_null()).unwrap_or(json!("base")))?)
}

fn this_month(env: &Env) -> Month {
    Month { year: env.today.year(), month: env.today.month() }
}

fn round(v: f64) -> f64 {
    // Adding zero turns -0.0 into 0.0.
    (v * 100.0).round() / 100.0 + 0.0
}

fn portfolio(v: &Vault) -> Value {
    let values = prices::valuations(&v.ledger, &v.prices);
    let (cash, invested) = whatif::starting_point(&v.ledger, &v.prices);
    let unrealised: Decimal = values.iter().filter_map(|x| x.gain).sum();
    let private_total = to_f64(private::total(v));
    let owed: f64 = debt::balances(v).iter().filter_map(|d| d.value).map(to_f64).sum();
    json!({
        "base_currency": v.settings.base_currency,
        "tax_residency": v.settings.tax_residency,
        "language": v.settings.language,
        "holdings": values.iter().filter(|x| x.broker != metal::PHYSICAL).collect::<Vec<_>>(),
        "coins_and_bars": metal::holdings(v),
        "bank_accounts": bank::balances(v),
        "debts": debt::balances(v),
        "private": private::valuations(v),
        "cash": reports::cash(&v.ledger),
        "totals": { "invested": round(invested), "cash": round(cash), "private": round(private_total), "debts": round(owed), "net_worth": round(invested + cash + private_total - owed), "unrealised_gain": unrealised },
        "note": "Coins and bars are counted in grams of fine metal and are part of `invested`. Bank accounts are part of `cash`. Holdings without a price are counted at cost. Private holdings have no market price: they count at the value set by hand, else at cost, and are left out of projections. Debts are what is still owed and come off net worth; a debt at a higher rate than investing can expect to earn is usually worth paying down first.",
    })
}

fn project(v: &Vault, args: &Value, env: &Env) -> Result<Value> {
    let (cash, invested) = whatif::starting_point(&v.ledger, &v.prices);
    let mut plan: Plan = v.plan.clone();
    if !args["include_saved_moves"].as_bool().unwrap_or(false) {
        plan.what_if.clear();
    }
    for (i, m) in args["moves"].as_array().into_iter().flatten().enumerate() {
        plan.what_if.push(read_move(m, format!("tried-{i}"))?);
    }
    let now = this_month(env);
    let retirement = plan.profile.as_ref().and_then(|p| {
        let age = (now.year - p.birth_year?).max(0) as u32;
        Some(RetireInput {
            age_now: age,
            retire_at: p.retirement_age?.max(age),
            plan_until: 95.max(age + 1),
            monthly_spending: p.retirement_spending.or(p.monthly_spending).map_or(0.0, to_f64),
            pension_from: p.pension_age.unwrap_or(65),
            monthly_pension: p.monthly_pension.map_or(0.0, to_f64),
        })
    });
    let input = WhatIfInput {
        cash,
        invested,
        today: now,
        years: args["years"].as_u64().unwrap_or(20).clamp(1, 60) as u32,
        market: market(args)?,
        spend_goals: args["spend_goals"].as_bool().unwrap_or(true),
        retirement,
        paths: 1000,
    };
    let r = whatif::what_if(&input, &plan);
    let yearly = args["yearly"].as_bool().unwrap_or(false);
    let every_five = |bands: &[Band]| -> Vec<Value> {
        let last = bands.len() - 1;
        bands
            .iter()
            .filter(|b| yearly || b.year % 5 == 0 || b.year as usize == last)
            .map(|b| json!({ "year": now.year + b.year as i32, "bad_case_p10": round(b.p10), "middle_p50": round(b.p50), "good_case_p90": round(b.p90), "new_money_put_in": round(b.put_in) }))
            .collect()
    };
    let retire = |x: &whatif::Retirement| {
        json!({ "portfolio_at_retirement": round(x.at_retirement), "money_runs_out_at_age": x.runs_out_at, "chance_money_lasts_to_95": x.chance_lasts, "safe_monthly_spending": round(x.safe_monthly_spending) })
    };
    Ok(json!({
        "assumptions": { "market": input.market, "today": { "cash": round(cash), "invested": round(invested) }, "monthly_investing": r.monthly, "goal_spending": r.spending, "cash_real_return": whatif::CASH_REAL_RETURN },
        "plan": { "by_year": every_five(&r.plan.bands), "chance_withdrawals_paid": r.plan.chance_covered },
        "with_moves": r.with_moves.as_ref().map(|w| json!({ "by_year": every_five(&w.bands), "chance_withdrawals_paid": w.chance_covered })),
        "moves_short_of_cash": r.cash_short,
        "retirement": r.retirement.as_ref().map(|x| json!({ "plan": retire(&x.plan), "with_moves": x.with_moves.as_ref().map(retire) })),
    }))
}

fn read_move(m: &Value, id: String) -> Result<Move> {
    let mut m = m.clone();
    if let Some(o) = m.as_object_mut() {
        o.retain(|_, v| !v.is_null());
        o.insert("id".into(), json!(id));
        o.insert("enabled".into(), json!(true));
    }
    serde_json::from_value(m).map_err(|e| bad(format!("reading a move: {e}")))
}

/// The trade the arguments describe, with the price and units filled in.
fn trade_input(v: &Vault, args: &Value, env: &Env, id: String) -> Result<TradeInput> {
    let symbol = required(args, "symbol")?.to_uppercase();
    let quote = v.prices.latest(&symbol);
    let instrument = v.ledger.instruments.get(&symbol);
    let currency = match text(args, "currency") {
        Some(c) => Currency::new(&c.to_uppercase())?,
        None => quote.map(|q| q.price.currency.clone()).or_else(|| instrument.and_then(|i| i.currency.clone())).unwrap_or_else(|| v.settings.base_currency.clone()),
    };
    let price = match decimal(args, "price")? {
        Some(p) => p,
        None => quote.filter(|q| q.price.currency == currency).map(|q| q.price.amount).ok_or_else(|| bad("no known price: give price"))?,
    };
    let units = match (decimal(args, "units")?, decimal(args, "amount")?) {
        (Some(u), _) => u,
        (None, Some(amount)) if !price.is_zero() => trade::units_for(amount, price, args["whole_units"].as_bool().unwrap_or(false)),
        _ => return Err(bad("give units, or an amount and a price")),
    };
    let mut fees = Vec::new();
    for (key, kind) in [("commission", "commission"), ("fx_fee", "fx_conversion")] {
        if let Some(amount) = decimal(args, key)? {
            fees.push(json!({ "kind": kind, "amount": amount }));
        }
    }
    let venue = text(args, "venue").map(str::to_owned).or_else(|| {
        // The exchange used before for this symbol, so tax treatment carries over.
        v.ledger.entries.iter().rev().find(|e| e.postings.iter().any(|p| p.account.ends_with(&format!(":{symbol}")))).and_then(|e| e.venue.as_ref()).map(|v| v.code.clone())
    });
    serde_json::from_value(json!({
        "id": id,
        "date": date(args, env)?,
        "broker": required(args, "broker")?,
        "side": required(args, "side")?,
        "symbol": symbol,
        "name": instrument.and_then(|i| i.name.clone()),
        "units": units,
        "price": price,
        "currency": currency,
        "fees": fees,
        "venue": venue,
        "fx_rate": decimal(args, "fx_rate")?,
    }))
    .map_err(|e| bad(e.to_string()))
}

fn preview_trade(v: &Vault, args: &Value, env: &Env) -> Result<Value> {
    let input = trade_input(v, args, env, "preview".into())?;
    let pack = (env.pack)(&v.settings.tax_residency, input.date.year());
    let settings = WhatIfInput { cash: 0.0, invested: 0.0, today: this_month(env), years: 20, market: Market::Base, spend_goals: true, retirement: None, paths: 1000 };
    let outlook = trade::outlook(&v.ledger, &v.prices, &v.plan, &input, pack.as_ref(), &settings)?;
    let mut value = serde_json::to_value(&outlook)?;
    value["units"] = json!(input.units);
    value["price"] = json!(input.price);
    value["venue"] = json!(input.venue);
    value["note"] = json!("Nothing was recorded. record_trade with the same fields records it.");
    Ok(value)
}

fn record_trade(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    let input = trade_input(v, args, env, format!("assistant-{}", env.stamp))?;
    // Check the plan's step before recording, so a wrong id records nothing.
    let step = match (text(args, "investment"), text(args, "step")) {
        (Some(p), Some(s)) => {
            let mut probe = v.plan.investments.clone();
            investments::check(&mut probe, p, s, None)?;
            Some((p.to_owned(), s.to_owned()))
        }
        (None, None) => None,
        _ => return Err(bad("give both investment and step, or neither")),
    };
    let entry = trade::record(&mut v.ledger, &mut v.prices, &input)?;
    if let Some((p, s)) = &step {
        investments::check(&mut v.plan.investments, p, s, Some(&entry.id))?;
    }
    Ok(json!({ "recorded": entry.description, "entry": entry, "checked": step.map(|(_, s)| s) }))
}

fn investments(v: &Vault) -> Value {
    let plans: Vec<Value> = v
        .plan
        .investments
        .iter()
        .map(|p| {
            let mut out = json!(p);
            let steps: Vec<Value> = p
                .steps
                .iter()
                .map(|s| {
                    let mut step = json!(s);
                    step["latest_price"] = json!(v.prices.latest(&s.symbol));
                    step
                })
                .collect();
            out["steps"] = json!(steps);
            out
        })
        .collect();
    json!({ "investments": plans })
}

fn read_step(item: &Value) -> Result<investments::Step> {
    let side = match required(item, "side")?.to_lowercase().as_str() {
        "buy" => trade::Side::Buy,
        "sell" => trade::Side::Sell,
        other => return Err(bad(format!("side must be buy or sell, not {other}"))),
    };
    Ok(investments::Step {
        id: text(item, "id").unwrap_or_default().to_owned(),
        side,
        broker: required(item, "broker")?.to_owned(),
        symbol: required(item, "symbol")?.to_owned(),
        name: text(item, "name").map(str::to_owned),
        isin: text(item, "isin").map(str::to_owned),
        units: decimal(item, "units")?,
        amount: decimal(item, "amount")?,
        currency: text(item, "currency").map(|c| Currency::new(&c.to_uppercase())).transpose()?,
        price: decimal(item, "price")?,
        when: text(item, "when").map(|d| d.parse().map_err(|_| bad(format!("when is not YYYY-MM-DD: {d}")))).transpose()?,
        note: text(item, "note").unwrap_or_default().to_owned(),
        checked: item["checked"].as_bool().unwrap_or(false),
        entry: text(item, "entry").map(str::to_owned),
    })
}

fn save_investment(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    let old = text(args, "id")
        .map(|id| v.plan.investments.iter().find(|p| p.id == id).cloned().ok_or_else(|| bad(format!("no investment plan {id}"))))
        .transpose()?;
    let given = match args.get("steps").and_then(Value::as_array) {
        Some(items) => items.iter().map(read_step).collect::<Result<Vec<_>>>()?,
        None => old.as_ref().map(|p| p.steps.clone()).unwrap_or_default(),
    };
    // A step given back with its id keeps the journal entry that records it.
    let steps = given
        .into_iter()
        .map(|mut s| {
            if s.entry.is_none()
                && let Some(prev) = old.as_ref().and_then(|p| p.steps.iter().find(|x| x.id == s.id))
                && prev.entry.is_some()
            {
                s.entry = prev.entry.clone();
            }
            s
        })
        .collect();
    let done = match args.get("done").and_then(Value::as_bool) {
        Some(true) => old.as_ref().and_then(|p| p.done).or(Some(env.today)),
        Some(false) => None,
        None => old.as_ref().and_then(|p| p.done),
    };
    // Given (even empty) replaces; left out keeps.
    let keep = |key: &str, was: Option<&String>| args.get(key).and_then(Value::as_str).map(|t| t.trim().to_owned()).or_else(|| was.cloned()).unwrap_or_default();
    let plan = investments::Investment {
        id: old.as_ref().map(|p| p.id.clone()).unwrap_or_else(|| format!("inv-{}", env.stamp)),
        name: keep("name", old.as_ref().map(|p| &p.name)),
        note: keep("note", old.as_ref().map(|p| &p.note)),
        created: old.as_ref().map(|p| p.created).unwrap_or(env.today),
        done,
        steps,
    };
    let entries: Vec<&str> = v.ledger.entries.iter().map(|e| e.id.as_str()).collect();
    let plan = investments::tidy(plan, &entries)?;
    investments::save(&mut v.plan.investments, plan.clone());
    Ok(json!({ "saved": plan }))
}

/// The amounts to try more or less of, by symbol.
fn tried_changes(args: &Value) -> Result<BTreeMap<String, f64>> {
    let Some(given) = args.get("changes").filter(|c| !c.is_null()) else { return Ok(BTreeMap::new()) };
    let given = given.as_object().ok_or_else(|| bad("changes must be an object of amounts by symbol"))?;
    given
        .iter()
        .map(|(symbol, amount)| match amount.as_f64() {
            Some(a) if a.is_finite() => Ok((symbol.clone(), a)),
            _ => Err(bad(format!("the change to {symbol} must be a number"))),
        })
        .collect()
}

fn set_market_reading(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    let given = args.get("levels").ok_or_else(|| bad("levels is required"))?;
    let mut levels = std::collections::BTreeMap::new();
    for f in positioning::FORCES {
        let level = decimal(given, f)?.ok_or_else(|| bad(format!("levels.{f} is required")))?;
        levels.insert(f.to_owned(), level.round_dp(1));
    }
    let notes = args
        .get("notes")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|n| Some(positioning::Note { force: text(n, "force")?.to_owned(), why: text(n, "why")?.to_owned(), source: text(n, "source").unwrap_or_default().to_owned() }))
                .filter(|n| positioning::FORCES.contains(&n.force.as_str()))
                .collect()
        })
        .unwrap_or_default();
    let by = if text(args, "by") == Some("claude") { "claude" } else { "hand" };
    let reading = positioning::Reading { date: date(args, env)?, levels, notes, by: by.into() };
    positioning::set_reading(v, reading.clone())?;
    Ok(json!({ "saved": reading }))
}

fn remove_investment(v: &mut Vault, args: &Value) -> Result<Value> {
    let id = required(args, "id")?;
    let before = v.plan.investments.len();
    v.plan.investments.retain(|p| p.id != id);
    if v.plan.investments.len() == before {
        return Err(bad(format!("no investment plan {id}")));
    }
    Ok(json!({ "removed": id }))
}

const TRANSFER_FEES: &str = "Expenses:Fees:Transfer";
const FX_COSTS: &str = "Expenses:Fees:FX";

/// The account segment for a broker or bank account the person named.
fn cash_owner(v: &Vault, name: &str) -> Result<String> {
    if let Ok(id) = bank_id(v, name) {
        return Ok(id);
    }
    let segment = |account: &str| {
        account
            .strip_prefix("Assets:Cash:")
            .or_else(|| account.strip_prefix("Assets:Securities:"))
            .and_then(|rest| rest.split(':').next())
            .map(str::to_owned)
    };
    v.ledger
        .entries
        .iter()
        .flat_map(|e| &e.postings)
        .filter_map(|p| segment(&p.account))
        .find(|b| b.eq_ignore_ascii_case(name) && b != metal::PHYSICAL)
        .ok_or_else(|| bad(format!("no broker or bank account called {name} (see portfolio)")))
}

/// Like `cash_owner`, but a name the books do not know yet becomes a new broker account.
fn cash_owner_or_new(v: &Vault, name: &str) -> Result<String> {
    cash_owner(v, name).or_else(|_| {
        let id = crate::ledger::slug(name);
        if id.is_empty() || id == metal::PHYSICAL { Err(bad(format!("{name} cannot be an account name"))) } else { Ok(id) }
    })
}

/// Base currency for one unit of `currency`: the given rate, else the latest known.
fn rate_for(v: &Vault, currency: &Currency, given: Option<Decimal>) -> Result<Decimal> {
    let base = &v.ledger.base_currency;
    if currency == base {
        return Ok(Decimal::ONE);
    }
    let rate = given
        .or_else(|| v.prices.latest_fx(currency).map(|q| q.rate))
        .ok_or_else(|| Error::user("fx.missing").arg("base", base).arg("currency", currency))?;
    if rate <= Decimal::ZERO {
        return Err(Error::user("fx.notPositive"));
    }
    Ok(rate)
}

fn move_money(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    use crate::ledger::{JournalEntry, Posting, Source, cash_account};
    let outside = |s: Option<&str>| s.is_none_or(|s| s.eq_ignore_ascii_case("outside"));
    let (from, to) = (text(args, "from"), text(args, "to"));
    if outside(from) && outside(to) {
        return Err(bad("give `from` or `to`: a broker or bank account"));
    }
    let sent = Money::new(amount(args, "amount")?, currency(args, "currency")?);
    if sent.amount <= Decimal::ZERO {
        return Err(bad("amount must be positive"));
    }
    // A currency exchange on the way: what arrived, in its own currency.
    let received = match (decimal(args, "received")?, text(args, "received_currency")) {
        (Some(amount), Some(_)) => Money::new(amount, currency(args, "received_currency")?),
        (Some(amount), None) => Money::new(amount, sent.currency.clone()),
        (None, Some(_)) => {
            return Err(bad("with received_currency, give `received`: how much arrived"));
        }
        (None, None) => sent.clone(),
    };
    if received.amount <= Decimal::ZERO {
        return Err(bad("received must be positive"));
    }
    let fingerprint = format!("{}:move:{}", trade::MANUAL, env.stamp);
    if v.ledger.contains_fingerprint(&fingerprint) {
        return Err(bad("this move is already recorded"));
    }
    let base = v.ledger.base_currency.clone();
    let from = if outside(from) { None } else { Some(cash_owner(v, from.unwrap())?) };
    let to = if outside(to) { None } else { Some(cash_owner_or_new(v, to.unwrap())?) };
    if from.is_some() && from == to && sent.currency == received.currency {
        return Err(bad("`from` and `to` are the same account"));
    }
    // A bank account holds one currency, and a move must not take it below zero.
    for (owner, money) in [(&from, &sent), (&to, &received)] {
        if let Some(bank) = owner.as_ref().and_then(|id| v.banks.iter().find(|b| &b.id == id))
            && bank.currency != money.currency
        {
            return Err(bad(format!("{} holds {}, not {}", bank.name, bank.currency, money.currency)));
        }
    }
    let held = |v: &Vault, id: &str, c: &Currency| {
        v.ledger.balances().get(&cash_account(id, c)).and_then(|b| b.amounts.get(c).copied()).unwrap_or_default()
    };
    if let Some(id) = from.as_ref().filter(|id| v.banks.iter().any(|b| &b.id == *id)) {
        let has = held(v, id, &sent.currency);
        if has < sent.amount {
            return Err(bad(format!("{id} holds only {has} {}", sent.currency)));
        }
    }
    let fx = decimal(args, "fx_rate")?;
    // Foreign cash leaves at what it was booked at, so moving or exchanging it
    // leaves nothing behind and the exchange shows what it gained or lost.
    let at_cost = from
        .as_ref()
        .filter(|_| sent.currency != base)
        .and_then(|id| v.ledger.cost_of(&cash_account(id, &sent.currency), sent.amount));
    let value_out = match at_cost {
        Some(cost) => cost,
        None => (sent.amount * rate_for(v, &sent.currency, fx.filter(|_| sent.currency != base))?).round_dp(2),
    };
    let value_in = if received.currency == sent.currency && at_cost.is_some() && to.is_some() {
        // The same money in another account keeps its cost.
        (value_out * received.amount / sent.amount).round_dp(2)
    } else if received.currency == sent.currency {
        (received.amount * rate_for(v, &received.currency, fx.filter(|_| received.currency != base))?).round_dp(2)
    } else if received.currency == base {
        received.amount
    } else if sent.currency == base {
        // The exchange itself sets the rate.
        value_out
    } else {
        (received.amount * rate_for(v, &received.currency, None)?).round_dp(2)
    };
    let mut postings = Vec::new();
    match &to {
        Some(id) => postings.push(Posting::new(cash_account(id, &received.currency), received.clone(), value_in)),
        None => postings.push(Posting::new(crate::ledger::CONTRIBUTIONS, Money::new(value_out, base.clone()), value_out)),
    }
    match &from {
        Some(id) => {
            postings.push(Posting::new(cash_account(id, &sent.currency), Money::new(-sent.amount, sent.currency.clone()), -value_out))
        }
        None => postings.push(Posting::new(crate::ledger::CONTRIBUTIONS, Money::new(-value_in, base.clone()), -value_in)),
    }
    // What the exchange cost (or, when negative, earned) in the base currency.
    let cost = if from.is_some() && to.is_some() { value_out - value_in } else { Decimal::ZERO };
    if !cost.is_zero() {
        // Against the cost of foreign cash it is a realised exchange gain or loss;
        // against today's rate it is what the exchange cost.
        let account = if at_cost.is_some() && received.currency != sent.currency { crate::ledger::FX_RESULT } else { FX_COSTS };
        postings.push(Posting::new(account, Money::new(cost, base.clone()), cost));
    }
    // Descriptions in the app's own patterns, so they show in the chosen language.
    let name = |id: &String| v.banks.iter().find(|b| &b.id == id).map_or_else(|| id.clone(), |b| b.name.clone());
    let description = match (&from, &to) {
        (None, Some(t)) => format!("Deposit {received} to {}", name(t)),
        (Some(f), None) => format!("Withdrawal {sent} from {}", name(f)),
        (Some(f), Some(t)) if f == t => format!("Convert {sent} to {received}"),
        (Some(f), Some(t)) if received == sent => {
            format!("Transfer {sent} from {} to {}", name(f), name(t))
        }
        (Some(f), Some(t)) => format!("Transfer {sent} from {} to {} as {received}", name(f), name(t)),
        (None, None) => unreachable!("checked above"),
    };
    let mut notes = Vec::new();
    if let Some(fee) = decimal(args, "fee")?.filter(|f| !f.is_zero()) {
        if fee < Decimal::ZERO {
            return Err(bad("fee must be positive"));
        }
        let fee =
            Money::new(fee, if text(args, "fee_currency").is_some() { currency(args, "fee_currency")? } else { sent.currency.clone() });
        let payer = match text(args, "fee_from") {
            Some(name) => cash_owner(v, name)?,
            None => from.clone().ok_or_else(|| bad("say which account paid the fee in `fee_from`"))?,
        };
        let value = (fee.amount * if fee.currency == sent.currency { value_out / sent.amount } else { rate_for(v, &fee.currency, None)? })
            .round_dp(2);
        postings.push(Posting::new(TRANSFER_FEES, fee.clone(), value));
        postings.push(Posting::new(cash_account(&payer, &fee.currency), Money::new(-fee.amount, fee.currency.clone()), -value));
        notes.push(format!("Transfer fee {fee} from {}", name(&payer)));
    }
    let entry = JournalEntry {
        id: String::new(),
        date: date(args, env)?,
        description,
        postings,
        venue: None,
        source: Some(Source { broker: trade::MANUAL.into(), file: trade::MANUAL.into(), line: 0, fingerprint }),
        notes,
        provisional: None,
    };
    let entry = v.ledger.post(entry)?.clone();
    Ok(json!({ "recorded": entry.description, "entry": entry, "cash": reports::cash(&v.ledger), "bank_accounts": bank::balances(v) }))
}

fn realized_gains(v: &Vault, args: &Value, env: &Env) -> Result<Value> {
    let year = args["year"].as_i64().ok_or_else(|| bad("year is required"))? as i32;
    let employment = reports::employment_income(&v.ledger, year);
    let Some(pack) = (env.pack)(&v.settings.tax_residency, year) else {
        let gains = reports::realized_gains(&v.ledger, year);
        return Ok(json!({ "sales": gains, "employment_income": employment, "tax": format!("no tax pack for {} {year}", v.settings.tax_residency) }));
    };
    let gains = reports::realized_gains_by(&v.ledger, year, pack.capital_gains.cost_basis);
    let sales: Vec<Value> = gains.iter().map(|g| json!({ "sale": g, "treatment": pack.classify(g) })).collect();
    Ok(json!({
        "sales": sales,
        "summary": pack.summarize(&gains),
        "employment_income": employment,
        "employment_rule": pack.employment_income,
        "pack": { "authority": pack.pack.authority, "verified": pack.pack.verified, "rate": pack.capital_gains.rate, "inclusion_rate": pack.capital_gains.inclusion_rate, "form": pack.capital_gains.form, "notes": pack.pack.notes.as_ref().map(|n| n.get(&v.settings.language)), "deadlines": pack.deadlines, "currency": pack.pack.currency },
    }))
}

const TOP: [&str; 5] = ["Assets", "Liabilities", "Equity", "Income", "Expenses"];

/// Which accounts a name means: a full account or the start of one, a bank
/// (its cash), or a broker or other part of an account's name.
type AccountFilter = Box<dyn Fn(&str) -> bool>;

fn account_filter(v: &Vault, name: &str) -> Result<AccountFilter> {
    let lower = name.trim().trim_end_matches(':').to_lowercase();
    if TOP.iter().any(|t| lower.split(':').next() == Some(t.to_lowercase().as_str())) {
        return Ok(Box::new(move |a: &str| {
            let a = a.to_lowercase();
            a == lower || a.starts_with(&format!("{lower}:"))
        }));
    }
    if let Ok(id) = bank_id(v, name) {
        let prefix = format!("Assets:Cash:{id}:");
        return Ok(Box::new(move |a: &str| a.starts_with(&prefix)));
    }
    let slug = crate::ledger::slug(name).to_lowercase();
    let part = move |a: &str| a.split(':').any(|s| s.to_lowercase() == lower || s.to_lowercase() == slug);
    if !v.ledger.entries.iter().flat_map(|e| &e.postings).any(|p| part(&p.account)) {
        return Err(bad(format!("no account matches {name}")));
    }
    Ok(Box::new(part))
}

fn journal(v: &Vault, args: &Value) -> Result<Value> {
    let limit = args["limit"].as_u64().unwrap_or(30) as usize;
    let number = |id: &str| id.to_uppercase().trim_start_matches("JE-").trim_start_matches('0').to_owned();
    let id = text(args, "id").map(number);
    let symbol = text(args, "symbol").map(str::to_uppercase);
    let words = text(args, "text").map(str::to_lowercase);
    let day = |key: &str| text(args, key).map(|d| d.parse::<NaiveDate>().map_err(|_| bad(format!("{key} is not YYYY-MM-DD: {d}")))).transpose();
    let (from, to) = (day("from")?, day("to")?);
    let account = text(args, "account").map(|a| account_filter(v, a)).transpose()?;
    let mut entries = v.ledger.entries_by_date();
    entries.sort_by(|a, b| a.date.cmp(&b.date).then(a.id.cmp(&b.id)));
    // The account's running balance goes through every entry, oldest first.
    let mut running = Decimal::ZERO;
    let mut picked = Vec::new();
    for e in entries {
        let touches = account.as_ref().is_none_or(|f| e.postings.iter().any(|p| f(&p.account)));
        let change: Decimal = account.as_ref().map(|f| e.postings.iter().filter(|p| f(&p.account)).map(|p| p.base).sum()).unwrap_or_default();
        running += change;
        let keep = touches
            && id.as_ref().is_none_or(|i| &number(&e.id) == i)
            && symbol.as_ref().is_none_or(|s| e.postings.iter().any(|p| p.account.ends_with(&format!(":{s}"))))
            && words.as_ref().is_none_or(|w| e.description.to_lowercase().contains(w) || e.notes.iter().any(|n| n.to_lowercase().contains(w)))
            && from.is_none_or(|d| e.date >= d)
            && to.is_none_or(|d| e.date <= d);
        if keep {
            let mut item = json!(e);
            if account.is_some() {
                item["account_change"] = json!(change);
                item["running_balance"] = json!(running);
            }
            picked.push(item);
        }
    }
    let matching = picked.len();
    picked.reverse();
    picked.truncate(limit);
    let mut out = json!({ "entries": picked, "matching": matching, "shown": matching.min(limit), "base_currency": v.ledger.base_currency });
    if let Some(f) = &account {
        let mine: Vec<(String, crate::ledger::Balance)> = v.ledger.balances().into_iter().filter(|(a, _)| f(a)).collect();
        let total: Decimal = mine.iter().map(|(_, b)| b.base).sum();
        let list: Vec<Value> = mine.iter().map(|(a, b)| json!({ "account": a, "base": b.base, "amounts": b.amounts, "units": b.units })).collect();
        out["balance"] = json!({ "base": total, "accounts": list });
    }
    Ok(out)
}

fn accounts(v: &Vault) -> Value {
    let list: Vec<Value> = v
        .ledger
        .balances()
        .into_iter()
        .map(|(account, b)| {
            let bank = account.strip_prefix("Assets:Cash:").and_then(|r| r.split(':').next()).and_then(|id| v.banks.iter().find(|x| x.id == id)).map(|x| x.name.clone());
            json!({ "account": account, "base": b.base, "amounts": b.amounts, "units": b.units, "bank": bank })
        })
        .collect();
    json!({ "accounts": list, "base_currency": v.ledger.base_currency })
}

fn reclassify_entry(v: &mut Vault, args: &Value) -> Result<Value> {
    let id = required(args, "id")?.to_uppercase();
    let to = text(args, "to");
    let description = text(args, "description");
    let day = text(args, "date").map(|d| d.parse::<NaiveDate>().map_err(|_| bad(format!("date is not YYYY-MM-DD: {d}")))).transpose()?;
    if to.is_none() && description.is_none() && day.is_none() {
        return Err(bad("give to, description or date"));
    }
    let index = v.ledger.entries.iter().position(|e| e.id == id).ok_or_else(|| bad(format!("no entry {id}")))?;
    let held = |a: &str| a.starts_with("Assets:Securities:") || a.starts_with("Assets:Private:");
    let mut entry = v.ledger.entries[index].clone();
    let before = entry.clone();
    if let Some(to) = to {
        let from = required(args, "account")?;
        let posting = entry.postings.iter().position(|p| p.account.eq_ignore_ascii_case(from)).ok_or_else(|| bad(format!("{id} has no posting to {from}")))?;
        let currency = entry.postings[posting].amount.currency.clone();
        let target = if to.contains(':') {
            if !TOP.contains(&to.split(':').next().unwrap_or_default()) || to.split(':').any(str::is_empty) {
                return Err(bad(format!("{to} is not an account name")));
            }
            to.to_owned()
        } else {
            crate::ledger::cash_account(&cash_owner(v, to)?, &currency)
        };
        if held(&entry.postings[posting].account) || held(&target) {
            return Err(bad("holdings cannot be moved this way: record or correct the trade instead"));
        }
        if let Some(rest) = target.strip_prefix("Assets:Cash:") {
            let mut parts = rest.split(':');
            let (owner, cur) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
            if cur != currency.as_str() {
                return Err(bad(format!("{target} holds {cur}, but the posting is in {currency}")));
            }
            if let Some(bank) = v.banks.iter().find(|b| b.id == owner)
                && bank.currency != currency
            {
                return Err(bad(format!("{} is a {} account", bank.name, bank.currency)));
            }
        }
        entry.postings[posting].account = target;
    }
    if let Some(d) = description {
        entry.description = d.to_owned();
    }
    if let Some(d) = day {
        entry.date = d;
    }
    crate::ledger::Ledger::validate(&entry)?;
    v.ledger.entries[index] = entry.clone();
    Ok(json!({ "before": before, "after": entry }))
}

fn bank_id(v: &Vault, name: &str) -> Result<String> {
    let slug = crate::ledger::slug(name);
    v.banks
        .iter()
        .find(|a| a.id == name || a.name.eq_ignore_ascii_case(name) || a.id == slug)
        .map(|a| a.id.clone())
        .ok_or_else(|| Error::user("bank.unknown").arg("id", name))
}

fn add_bank_account(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    let input = NewAccount {
        name: required(args, "name")?.to_owned(),
        currency: currency(args, "currency")?,
        balance: BalanceInput { entry_id: format!("assistant-{}", env.stamp), date: date(args, env)?, balance: amount(args, "balance")?, fx_rate: decimal(args, "fx_rate")? },
    };
    bank::add(v, &input)?;
    Ok(json!({ "added": input.name, "accounts": bank::balances(v) }))
}

fn update_bank_balance(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    let id = bank_id(v, required(args, "account")?)?;
    let input = BalanceInput { entry_id: format!("assistant-{}", env.stamp), date: date(args, env)?, balance: amount(args, "balance")?, fx_rate: decimal(args, "fx_rate")? };
    let funding = match args["from"].as_str().unwrap_or("outside") {
        "outside" => bank::Funding::Outside,
        "interest" => bank::Funding::Interest,
        "fees" => bank::Funding::Fees,
        "transfer" => {
            let other = required(args, "transfer_account")?;
            let currency = v.banks.iter().find(|a| a.id == id).map(|a| a.currency.clone()).ok_or_else(|| Error::user("bank.unknown").arg("id", &id))?;
            let broker = bank_id(v, other).unwrap_or_else(|_| other.to_owned());
            bank::Funding::Transfer { account: crate::ledger::cash_account(&broker, &currency) }
        }
        _ => return Err(bad("from must be one of outside, interest, fees, transfer")),
    };
    let entry = bank::set_balance_from(v, &id, &input, &funding)?;
    Ok(json!({ "booked": entry.map(|e| e.description), "account": bank::balances(v).into_iter().find(|b| b.account.id == id) }))
}

fn debt_kind(args: &Value) -> Result<debt::DebtKind> {
    serde_json::from_value(args["kind"].clone()).map_err(|_| bad("kind must be one of mortgage, car, personal, student, credit_card, family, other"))
}

fn add_debt(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    let input = debt::NewDebt {
        terms: debt::Terms { name: required(args, "name")?.to_owned(), kind: debt_kind(args)?, rate: decimal(args, "rate")?, monthly: decimal(args, "monthly")? },
        currency: currency(args, "currency")?,
        owed: BalanceInput { entry_id: format!("assistant-{}", env.stamp), date: date(args, env)?, balance: amount(args, "owed")?, fx_rate: decimal(args, "fx_rate")? },
    };
    debt::add(v, &input)?;
    Ok(json!({ "added": input.terms.name, "debts": debt::balances(v) }))
}

fn update_debt(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    let name = required(args, "debt")?;
    let slug = crate::ledger::slug(name);
    let current = v.debts.iter().find(|d| d.id == name || d.name.eq_ignore_ascii_case(name) || d.id == slug).cloned().ok_or_else(|| Error::user("debt.unknown").arg("id", name))?;
    let (rate, monthly) = (decimal(args, "rate")?, decimal(args, "monthly")?);
    if rate.is_some() || monthly.is_some() {
        let terms = debt::Terms { name: current.name.clone(), kind: current.kind, rate: rate.or(current.rate), monthly: monthly.or(current.monthly) };
        debt::edit(v, &current.id, &terms)?;
    }
    let booked = match args.get("owed").filter(|o| !o.is_null()) {
        Some(_) => {
            let input = BalanceInput { entry_id: format!("assistant-{}", env.stamp), date: date(args, env)?, balance: amount(args, "owed")?, fx_rate: decimal(args, "fx_rate")? };
            debt::set_owed(v, &current.id, &input)?.map(|e| e.description)
        }
        None => None,
    };
    Ok(json!({ "booked": booked, "debt": debt::balances(v).into_iter().find(|d| d.debt.id == current.id) }))
}

fn set_price(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    let symbol = required(args, "symbol")?.to_uppercase();
    let price = Money::new(amount(args, "price")?, currency(args, "currency")?);
    if price.amount <= Decimal::ZERO {
        return Err(Error::user("metal.priceNotPositive"));
    }
    v.prices.add_quote(&symbol, Quote { date: date(args, env)?, price: price.clone(), source: QuoteSource::Manual, url: None });
    Ok(json!({ "symbol": symbol, "price": price }))
}

fn set_fx_rate(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    let currency = currency(args, "currency")?;
    let rate = amount(args, "rate")?;
    if rate <= Decimal::ZERO {
        return Err(Error::user("fx.notPositive"));
    }
    v.prices.add_fx(currency.clone(), FxQuote { date: date(args, env)?, rate, source: QuoteSource::Manual, url: None });
    Ok(json!({ "currency": currency, "rate": rate, "base": v.settings.base_currency }))
}

/// Prices and rates looked up on the web, all checked before any is kept.
fn update_prices(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    let list = |key: &str| args.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
    let (prices, rates) = (list("prices"), list("rates"));
    if prices.is_empty() && rates.is_empty() {
        return Err(bad("give prices or rates"));
    }
    let source = |item: &Value| -> Result<String> {
        let url = required(item, "source")?;
        if url.starts_with("https://") || url.starts_with("http://") { Ok(url.to_owned()) } else { Err(bad(format!("source is not a web address: {url}"))) }
    };
    let day = |item: &Value| -> Result<NaiveDate> {
        let day = date(item, env)?;
        if day > env.today { Err(bad(format!("{day} is in the future"))) } else { Ok(day) }
    };
    let held: Vec<String> = crate::prices::valuations(&v.ledger, &v.prices).into_iter().map(|h| h.symbol).collect();
    let mut quotes = Vec::new();
    for item in &prices {
        let symbol = required(item, "symbol")?.to_uppercase();
        if !held.contains(&symbol) {
            return Err(bad(format!("{symbol} is not among the holdings")));
        }
        let price = Money::new(amount(item, "price")?, currency(item, "currency")?);
        if price.amount <= Decimal::ZERO {
            return Err(Error::user("metal.priceNotPositive"));
        }
        quotes.push((symbol, Quote { date: day(item)?, price, source: QuoteSource::Manual, url: Some(source(item)?) }));
    }
    let base = v.settings.base_currency.clone();
    let mut fx = Vec::new();
    for item in &rates {
        let cur = currency(item, "currency")?;
        if cur == base {
            return Err(bad(format!("{cur} is the base currency")));
        }
        let rate = match (decimal(item, "rate")?, decimal(item, "per_base")?) {
            (Some(rate), _) => rate,
            (None, Some(per)) if per > Decimal::ZERO => (Decimal::ONE / per).round_dp(8),
            (None, Some(_)) => return Err(Error::user("fx.notPositive")),
            (None, None) => return Err(bad("rate or per_base is required")),
        };
        if rate <= Decimal::ZERO {
            return Err(Error::user("fx.notPositive"));
        }
        fx.push((cur, FxQuote { date: day(item)?, rate, source: QuoteSource::Manual, url: Some(source(item)?) }));
    }
    // How much each figure moved, so a wrong listing or currency stands out.
    let change = |was: Option<Decimal>, now: Decimal| was.filter(|w| !w.is_zero()).map(|w| ((now - w) / w * Decimal::ONE_HUNDRED).round_dp(1));
    let mut out_prices = Vec::new();
    for (symbol, q) in quotes {
        let was = v.prices.latest(&symbol).map(|w| w.price.clone());
        let moved = change(was.as_ref().filter(|w| w.currency == q.price.currency).map(|w| w.amount), q.price.amount);
        out_prices.push(json!({ "symbol": symbol, "price": q.price, "date": q.date, "was": was, "change_percent": moved, "source": q.url }));
        v.prices.add_quote(&symbol, q);
    }
    let mut out_rates = Vec::new();
    for (cur, q) in fx {
        let was = v.prices.latest_fx(&cur).map(|w| w.rate);
        out_rates.push(json!({ "currency": cur, "rate": q.rate, "base": base, "date": q.date, "was": was, "change_percent": change(was, q.rate), "source": q.url }));
        v.prices.add_fx(cur, q);
    }
    Ok(json!({ "prices": out_prices, "rates": out_rates, "note": "a change of more than 20% usually means another listing or currency: check it with the person" }))
}

fn metal_of(args: &Value) -> Result<Metal> {
    serde_json::from_value(json!(required(args, "metal")?.to_lowercase())).map_err(|_| bad("metal is gold, silver, platinum or palladium"))
}

/// Grams in one of the given unit (troy ounces unless `g`).
fn grams_in(args: &Value) -> Decimal {
    if text(args, "unit").is_some_and(|u| u.eq_ignore_ascii_case("g")) { Decimal::ONE } else { metal::grams_per_ounce() }
}

fn record_metal(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    let input = MetalInput {
        entry_id: format!("assistant-{}", env.stamp),
        date: date(args, env)?,
        metal: metal_of(args)?,
        grams: (amount(args, "weight")? * grams_in(args)).round_dp(4),
        amount: amount(args, "amount")?,
        currency: currency(args, "currency")?,
        fx_rate: decimal(args, "fx_rate")?,
        description: text(args, "description").unwrap_or_default().to_owned(),
    };
    let entry = match required(args, "side")? {
        "buy" => metal::buy(v, &input)?,
        "sell" => metal::sell(v, &input)?,
        _ => return Err(bad("side is buy or sell")),
    };
    Ok(json!({ "recorded": entry.description, "holdings": metal::holdings(v) }))
}

fn set_metal_price(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    let input = MetalPrice {
        date: date(args, env)?,
        metal: metal_of(args)?,
        per_gram: (amount(args, "price")? / grams_in(args)).round_dp(4),
        currency: currency(args, "currency")?,
        fx_rate: decimal(args, "fx_rate")?,
    };
    metal::set_price(v, &input)?;
    Ok(json!({ "holdings": metal::holdings(v) }))
}

fn private_id(v: &Vault, name: &str) -> Result<String> {
    let slug = crate::ledger::slug(name);
    v.private
        .iter()
        .find(|h| h.id == name || h.name.eq_ignore_ascii_case(name) || h.id == slug)
        .map(|h| h.id.clone())
        .ok_or_else(|| Error::user("private.unknown").arg("id", name))
}

fn add_private_holding(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    let input = PrivateInput {
        entry_id: format!("assistant-{}", env.stamp),
        name: required(args, "name")?.to_owned(),
        date: date(args, env)?,
        amount: amount(args, "amount")?,
        currency: currency(args, "currency")?,
        fx_rate: decimal(args, "fx_rate")?,
        paid_from: text(args, "paid_from").unwrap_or_default().to_owned(),
        payout: serde_json::from_value(json!(required(args, "payout")?)).map_err(|_| bad("payout is employment_income, capital_gains or unknown"))?,
        condition: text(args, "condition").unwrap_or_default().to_owned(),
    };
    private::add(v, &input)?;
    Ok(json!({ "added": input.name, "private": private::valuations(v) }))
}

fn set_private_value(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    let id = private_id(v, required(args, "holding")?)?;
    let estimate = decimal(args, "amount")?.map(|amount| Ok::<_, Error>(Estimate { date: date(args, env)?, amount })).transpose()?;
    private::set_estimate(v, &id, estimate)?;
    Ok(json!({ "private": private::valuations(v).into_iter().find(|h| h.holding.id == id) }))
}

fn record_private_payout(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    let id = private_id(v, required(args, "holding")?)?;
    let input = PayoutInput {
        entry_id: format!("assistant-{}", env.stamp),
        date: date(args, env)?,
        amount: amount(args, "amount")?,
        currency: currency(args, "currency")?,
        fx_rate: decimal(args, "fx_rate")?,
        withheld: decimal(args, "withheld")?.unwrap_or_default(),
        taxed_as: serde_json::from_value(json!(required(args, "taxed_as")?)).map_err(|_| bad("taxed_as is employment_income or capital_gains"))?,
        paid_into: text(args, "paid_into").unwrap_or_default().to_owned(),
    };
    let entry = private::pay_out(v, &id, &input)?;
    Ok(json!({ "recorded": entry.description, "private": private::valuations(v).into_iter().find(|h| h.holding.id == id) }))
}

fn update_profile(v: &mut Vault, args: &Value) -> Result<Value> {
    let mut profile = serde_json::to_value(&v.plan.profile)?;
    if !profile.is_object() {
        profile = json!({});
    }
    for key in ["birth_year", "monthly_spending", "monthly_investing", "risk", "retirement_age", "pension_age", "monthly_pension", "retirement_spending"] {
        if let Some(value) = args.get(key).filter(|v| !v.is_null()) {
            profile[key] = match value {
                Value::Number(n) if !matches!(key, "birth_year" | "retirement_age" | "pension_age") => json!(n.to_string()),
                other => other.clone(),
            };
        }
    }
    let profile: Profile = serde_json::from_value(profile).map_err(|e| bad(format!("profile: {e}")))?;
    v.plan.profile = Some(profile);
    Ok(json!({ "profile": v.plan.profile }))
}

fn save_goal(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    let id = text(args, "id").map_or_else(|| format!("goal-{}", env.stamp), str::to_owned);
    let goal: Goal = serde_json::from_value(json!({
        "id": id,
        "name": required(args, "name")?,
        "kind": required(args, "kind")?,
        "target": amount(args, "target")?,
        "year": args.get("year").filter(|y| !y.is_null()),
        "monthly": decimal(args, "monthly")?.unwrap_or_default(),
    }))
    .map_err(|e| bad(format!("goal: {e}")))?;
    match v.plan.goals.iter_mut().find(|g| g.id == goal.id) {
        Some(existing) => *existing = goal,
        None => v.plan.goals.push(goal),
    }
    Ok(json!({ "goals": v.plan.goals }))
}

fn remove_goal(v: &mut Vault, args: &Value) -> Result<Value> {
    let id = required(args, "id")?;
    let before = v.plan.goals.len();
    v.plan.goals.retain(|g| g.id != id);
    if v.plan.goals.len() == before {
        return Err(bad(format!("no goal {id}")));
    }
    Ok(json!({ "goals": v.plan.goals }))
}

fn save_move(v: &mut Vault, args: &Value, env: &Env) -> Result<Value> {
    let m = read_move(args, format!("move-{}", env.stamp))?;
    v.plan.what_if.push(m);
    Ok(json!({ "what_if": v.plan.what_if }))
}

fn remove_move(v: &mut Vault, args: &Value) -> Result<Value> {
    let id = required(args, "id")?;
    let before = v.plan.what_if.len();
    v.plan.what_if.retain(|m| m.id != id);
    if v.plan.what_if.len() == before {
        return Err(bad(format!("no move {id}")));
    }
    Ok(json!({ "what_if": v.plan.what_if }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(stamp: &str) -> Env<'static> {
        Env { today: NaiveDate::from_ymd_opt(2026, 10, 25).unwrap(), stamp: stamp.into(), pack: &|_, _| None }
    }

    fn example() -> Vault {
        crate::example::vault(NaiveDate::from_ymd_opt(2026, 10, 25).unwrap(), "en").unwrap()
    }

    #[test]
    fn every_tool_is_listed_and_reads_are_separate() {
        let all = tools(true);
        let names: Vec<&str> = all.as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names.len(), 39);
        assert!(WRITES.iter().all(|w| names.contains(w)));
        assert_eq!(tools(false).as_array().unwrap().len(), 15);
    }

    #[test]
    fn positioning_reads_conditions_and_suggests_moves() {
        let mut v = example();
        let out = call(&mut v, "positioning", &json!({}), &env("p")).unwrap();
        assert!(out["reading"].is_null());
        assert!(out["total"].as_f64().unwrap() > 0.0);
        assert!(out["holdings"].as_array().unwrap().iter().any(|h| h["symbol"] == "VWCE" && h["kind"] == "world_stocks"));
        let levels = json!({ "growth": 0.2, "inflation": 0.6, "real_rates": 0.3, "stress": 0.2, "dollar": -0.5, "printing": 0.8 });
        call(&mut v, "set_market_reading", &json!({ "levels": levels, "by": "claude", "date": "2026-09-01", "notes": [{ "force": "growth", "why": "PMIs near 50", "source": "https://example.org" }, { "force": "nonsense", "why": "x" }] }), &env("w")).unwrap();
        let reading = v.positioning.reading.clone().unwrap();
        assert_eq!(reading.by, "claude");
        assert_eq!(reading.notes.len(), 1);
        let out = call(&mut v, "positioning", &json!({}), &env("p")).unwrap();
        assert_eq!(out["reading"]["age_days"], 54);
        assert_eq!(out["reading"]["stale"], true);
        assert_eq!(out["levels"][1], 0.6);
        // In a stagflation the mix of stocks leans towards something that fits it better.
        let out = call(&mut v, "positioning", &json!({ "regime": "stagflation" }), &env("p")).unwrap();
        let moves = out["moves"].as_array().unwrap();
        assert!(!moves.is_empty());
        for m in moves {
            assert!(m["fit_now"]["after"].as_f64() > m["fit_now"]["before"].as_f64() || m["fit_weakest"]["after"].as_f64() > m["fit_weakest"]["before"].as_f64());
            assert!(m["amount"].as_f64().unwrap() > 0.0);
        }
        assert!(call(&mut v, "set_market_reading", &json!({ "levels": { "growth": 3, "inflation": 0, "real_rates": 0, "stress": 0, "dollar": 0, "printing": 0 } }), &env("w")).is_err());
        assert!(call(&mut v, "set_holding_kind", &json!({ "symbol": "VWCE", "kind": "rocket" }), &env("w")).is_err());
        call(&mut v, "set_holding_kind", &json!({ "symbol": "VWCE", "kind": "us_stocks" }), &env("w")).unwrap();
        let out = call(&mut v, "positioning", &json!({}), &env("p")).unwrap();
        assert!(out["holdings"].as_array().unwrap().iter().any(|h| h["symbol"] == "VWCE" && h["kind"] == "us_stocks" && h["guessed"] == false));
        call(&mut v, "set_holding_kind", &json!({ "symbol": "VWCE" }), &env("w")).unwrap();
        assert!(v.positioning.kinds.is_empty());
    }

    #[test]
    fn reads_leave_the_book_alone() {
        let mut v = example();
        let before = v.clone();
        for name in ["portfolio", "plan", "goals", "journal", "outlook", "positioning", "price_changes"] {
            call(&mut v, name, &json!({}), &env("r")).unwrap();
        }
        call(&mut v, "preview_trade", &json!({ "side": "buy", "broker": "IBKR", "symbol": "VWCE", "units": "2" }), &env("r")).unwrap();
        assert_eq!(v, before);
    }

    #[test]
    fn the_journal_answers_questions_about_entries_and_accounts() {
        let mut v = example();
        let bank = v.banks[0].clone();
        let all = call(&mut v, "journal", &json!({ "limit": 1000 }), &env("j")).unwrap();
        assert_eq!(all["matching"].as_u64().unwrap() as usize, v.ledger.entries.len());

        let first = &v.ledger.entries[0];
        let one = call(&mut v.clone(), "journal", &json!({ "id": first.id.trim_start_matches("JE-").trim_start_matches('0') }), &env("j")).unwrap();
        assert_eq!(one["entries"][0]["id"], json!(first.id), "an id finds its entry, with or without JE- and zeros");

        // By bank name: only its cash, with the balance the app shows and a running balance.
        let by_bank = call(&mut v, "journal", &json!({ "account": bank.name, "limit": 1000 }), &env("j")).unwrap();
        let prefix = format!("Assets:Cash:{}:", bank.id);
        for e in by_bank["entries"].as_array().unwrap() {
            assert!(e["postings"].as_array().unwrap().iter().any(|p| p["account"].as_str().unwrap().starts_with(&prefix)));
        }
        let balance = &by_bank["balance"]["base"];
        assert_eq!(&by_bank["entries"][0]["running_balance"], balance, "the newest running balance is the balance");
        assert!(call(&mut v, "journal", &json!({ "account": "Nowhere Bank" }), &env("j")).is_err());

        let chart = call(&mut v, "accounts", &json!({}), &env("j")).unwrap();
        let sum: Decimal = chart["accounts"].as_array().unwrap().iter().map(|a| a["base"].as_str().unwrap().parse::<Decimal>().unwrap()).sum();
        assert_eq!(sum, Decimal::ZERO, "the trial balance adds up");
        assert!(chart["accounts"].as_array().unwrap().iter().any(|a| a["bank"] == json!(bank.name)));
    }

    #[test]
    fn an_entry_can_be_filed_again_without_changing_its_amounts() {
        let mut v = example();
        call(&mut v, "move_money", &json!({ "to": "IBKR", "amount": "2", "currency": "EUR" }), &env("in")).unwrap();
        let id = v.ledger.entries.last().unwrap().id.clone();
        let out = call(
            &mut v,
            "reclassify_entry",
            &json!({ "id": id, "account": "Equity:Contributions", "to": "Expenses:Fees:Other", "description": "Fee 2 EUR" }),
            &env("rc"),
        )
        .unwrap();
        let entry = v.ledger.entries.iter().find(|e| e.id == id).unwrap();
        assert!(entry.postings.iter().any(|p| p.account == "Expenses:Fees:Other"));
        assert_eq!(entry.description, "Fee 2 EUR");
        assert_eq!(out["before"]["description"], json!("Deposit 2 EUR to IBKR"));

        // To a bank by its name: its cash in the posting's currency.
        let bank = v.banks[0].clone();
        call(&mut v, "reclassify_entry", &json!({ "id": id, "account": "Expenses:Fees:Other", "to": bank.name }), &env("rc2")).unwrap();
        assert!(v.ledger.entries.iter().find(|e| e.id == id).unwrap().postings.iter().any(|p| p.account == format!("Assets:Cash:{}:EUR", bank.id)));

        let before = v.clone();
        let trade = v.ledger.entries.iter().find(|e| e.postings.iter().any(|p| p.account.starts_with("Assets:Securities:"))).unwrap();
        let held = trade.postings.iter().find(|p| p.account.starts_with("Assets:Securities:")).unwrap().account.clone();
        for args in [
            json!({ "id": id }),
            json!({ "id": "JE-99999", "description": "x" }),
            json!({ "id": id, "account": "Expenses:Nope", "to": "Expenses:Fees:Other" }),
            json!({ "id": id, "account": "Assets:Cash:IBKR:EUR", "to": "Assets:Cash:IBKR:USD" }),
            json!({ "id": id, "account": "Assets:Cash:IBKR:EUR", "to": "Nonsense:Account" }),
            json!({ "id": id, "account": "Assets:Cash:IBKR:EUR", "to": "Assets:Securities:IBKR:VWCE" }),
            json!({ "id": trade.id, "account": held, "to": "Expenses:Fees:Other" }),
        ] {
            assert!(call(&mut v, "reclassify_entry", &args, &env("bad")).is_err(), "{args}");
        }
        assert_eq!(v, before);
    }

    #[test]
    fn an_investment_is_planned_placed_step_by_step_and_finished() {
        let mut v = example();
        assert!(!v.plan.investments.is_empty(), "the example has a plan");
        v.plan.investments.clear();
        let out = call(
            &mut v,
            "save_investment",
            &json!({ "name": "Invest the GBP", "note": "Two funds", "steps": [
                { "side": "buy", "broker": "IBKR", "symbol": "vwce", "amount": "500", "currency": "EUR" },
                { "side": "buy", "broker": "IBKR", "symbol": "VWCE", "units": "2", "when": "2026-11-01" }
            ] }),
            &env("p1"),
        )
        .unwrap();
        let id = out["saved"]["id"].as_str().unwrap().to_owned();
        assert_eq!(id, "inv-p1");
        let step = out["saved"]["steps"][0]["id"].as_str().unwrap().to_owned();

        // Recording the trade ticks off its step with the entry.
        let rec = call(&mut v, "record_trade", &json!({ "side": "buy", "broker": "IBKR", "symbol": "VWCE", "units": "3", "investment": id, "step": step }), &env("t")).unwrap();
        let entry = rec["entry"]["id"].as_str().unwrap().to_owned();
        let plan = &v.plan.investments[0];
        assert!(plan.steps[0].checked && plan.steps[0].entry.as_deref() == Some(entry.as_str()));
        assert!(!plan.steps[1].checked);
        let before = v.ledger.entries.len();
        assert!(call(&mut v, "record_trade", &json!({ "side": "buy", "broker": "IBKR", "symbol": "VWCE", "units": "1", "investment": id, "step": "nope" }), &env("t2")).is_err());
        assert_eq!(v.ledger.entries.len(), before, "a wrong step records nothing");

        // Edited freely: the steps given back keep their entry; done and reopened.
        let mut steps = json!(v.plan.investments[0].steps);
        steps[1]["units"] = json!("4");
        for s in steps.as_array_mut().unwrap() {
            s.as_object_mut().unwrap().remove("entry");
        }
        call(&mut v, "save_investment", &json!({ "id": id, "steps": steps, "done": true }), &env("p2")).unwrap();
        let plan = &v.plan.investments[0];
        assert_eq!(plan.name, "Invest the GBP", "what is left out stays");
        assert_eq!(plan.steps[0].entry.as_deref(), Some(entry.as_str()));
        assert_eq!(plan.steps[1].units, Some(Decimal::from(4)));
        assert_eq!(plan.done, Some(env("x").today));
        call(&mut v, "save_investment", &json!({ "id": id, "done": false }), &env("p3")).unwrap();
        assert_eq!(v.plan.investments[0].done, None);

        let listed = call(&mut v, "investments", &json!({}), &env("r")).unwrap();
        assert!(!listed["investments"][0]["steps"][0]["latest_price"].is_null());
        call(&mut v, "remove_investment", &json!({ "id": id }), &env("rm")).unwrap();
        assert!(v.plan.investments.is_empty());
        assert!(v.ledger.entries.iter().any(|e| e.id == entry), "its trades stay in the books");
    }

    #[test]
    fn looked_up_prices_and_rates_keep_their_page() {
        let mut v = example();
        let page = "https://example.com/vwce";
        let out = call(
            &mut v,
            "update_prices",
            &json!({
                "prices": [{ "symbol": "vwce", "price": "131.5", "currency": "EUR", "date": "2026-10-24", "source": page }],
                "rates": [{ "currency": "USD", "per_base": "1.25", "date": "2026-10-24", "source": "https://www.ecb.europa.eu/" }]
            }),
            &env("u1"),
        )
        .unwrap();
        let quote = v.prices.latest("VWCE").unwrap();
        assert_eq!((quote.price.amount, quote.url.as_deref()), (Decimal::new(1315, 1), Some(page)));
        assert_eq!(v.prices.latest_fx(&Currency::new("USD").unwrap()).unwrap().rate, Decimal::new(8, 1), "1.25 USD per EUR is 0.8 EUR per USD");
        assert!(!out["prices"][0]["change_percent"].is_null());

        let before = v.clone();
        let refused = [
            json!({}),
            json!({ "prices": [{ "symbol": "VWCE", "price": "1", "currency": "EUR", "date": "2026-10-24" }] }),
            json!({ "prices": [{ "symbol": "VWCE", "price": "1", "currency": "EUR", "date": "2026-10-24", "source": "my broker" }] }),
            json!({ "prices": [{ "symbol": "NOPE", "price": "1", "currency": "EUR", "date": "2026-10-24", "source": page }] }),
            json!({ "prices": [{ "symbol": "VWCE", "price": "1", "currency": "EUR", "date": "2026-11-24", "source": page }] }),
            // One bad figure keeps the good one out too.
            json!({ "prices": [{ "symbol": "VWCE", "price": "140", "currency": "EUR", "date": "2026-10-24", "source": page }], "rates": [{ "currency": "EUR", "rate": "1", "date": "2026-10-24", "source": page }] }),
        ];
        for args in refused {
            assert!(call(&mut v, "update_prices", &args, &env("u2")).is_err(), "{args}");
        }
        assert_eq!(v, before);
    }

    #[test]
    fn writes_record_through_the_same_code_as_the_app() {
        let mut v = example();
        let args = json!({ "side": "buy", "broker": "IBKR", "symbol": "VWCE", "units": "2", "commission": "1.25" });
        let out = call(&mut v, "record_trade", &args, &env("t1")).unwrap();
        assert!(out["recorded"].as_str().unwrap().contains("VWCE"));
        assert!(call(&mut v, "record_trade", &args, &env("t1")).is_err(), "the same call records once");

        let cash = |v: &Vault, account: &str| {
            v.ledger.balances().get(account).map(|b| b.amounts.values().copied().sum::<Decimal>()).unwrap_or_default()
        };
        let ibkr = cash(&v, "Assets:Cash:IBKR:EUR");
        call(&mut v, "move_money", &json!({ "to": "ibkr", "amount": "500", "currency": "EUR" }), &env("mv1")).unwrap();
        assert_eq!(cash(&v, "Assets:Cash:IBKR:EUR"), ibkr + Decimal::from(500), "new money arrives at the broker");
        assert!(
            call(&mut v, "move_money", &json!({ "to": "IBKR", "amount": "500", "currency": "EUR" }), &env("mv1")).is_err(),
            "the same call moves once"
        );
        let bank = format!("Assets:Cash:{}:EUR", v.banks[0].id);
        let saved = cash(&v, &bank);
        call(&mut v, "move_money", &json!({ "from": "savings account", "to": "IBKR", "amount": "200", "currency": "EUR" }), &env("mv2"))
            .unwrap();
        assert_eq!(cash(&v, &bank), saved - Decimal::from(200), "the bank account pays for it");
        assert!(
            call(
                &mut v,
                "move_money",
                &json!({ "from": "savings account", "to": "IBKR", "amount": "99999999", "currency": "EUR" }),
                &env("mv3")
            )
            .is_err(),
            "not more than it holds"
        );
        assert!(
            call(&mut v, "move_money", &json!({ "from": "Nowhere", "to": "IBKR", "amount": "1", "currency": "EUR" }), &env("mv4")).is_err()
        );
        let out = call(
            &mut v,
            "move_money",
            &json!({ "from": "savings account", "to": "Trading 212", "amount": "100", "currency": "EUR", "fee": "2" }),
            &env("mv5"),
        )
        .unwrap();
        assert_eq!(cash(&v, "Assets:Cash:TRADING-212:EUR"), Decimal::from(100), "a new broker opens with its first move");
        assert_eq!(cash(&v, &bank), saved - Decimal::from(302), "the fee comes out of the same account");
        assert_eq!(out["entry"]["postings"].as_array().unwrap().len(), 4);

        // Changing money at a broker: what arrived goes in, the cost against the known rate is booked.
        let usd = cash(&v, "Assets:Cash:IBKR:USD");
        let eur = cash(&v, "Assets:Cash:IBKR:EUR");
        let out = call(
            &mut v,
            "move_money",
            &json!({ "from": "IBKR", "to": "IBKR", "amount": "100", "currency": "USD", "received": "88", "received_currency": "EUR" }),
            &env("mv7"),
        )
        .unwrap();
        assert_eq!(cash(&v, "Assets:Cash:IBKR:USD"), usd - Decimal::from(100));
        assert_eq!(cash(&v, "Assets:Cash:IBKR:EUR"), eur + Decimal::from(88));
        assert_eq!(out["entry"]["postings"].as_array().unwrap().len(), 3, "in, out and the cost");
        let result = |v: &Vault| v.ledger.balances().get(crate::ledger::FX_RESULT).map(|b| b.base).unwrap_or_default();
        assert!(!result(&v).is_zero(), "foreign cash leaves at its cost: the difference is a realised exchange result");

        // Exchanging all of it leaves nothing booked on the empty account.
        let left = cash(&v, "Assets:Cash:IBKR:USD");
        let booked = v.ledger.balances()["Assets:Cash:IBKR:USD"].base;
        let before = result(&v);
        call(
            &mut v,
            "move_money",
            &json!({ "from": "IBKR", "to": "IBKR", "amount": left.to_string(), "currency": "USD", "received": "1", "received_currency": "EUR" }),
            &env("mv8"),
        )
        .unwrap();
        assert_eq!(v.ledger.balances()["Assets:Cash:IBKR:USD"].base, Decimal::ZERO);
        assert_eq!(result(&v) - before, booked - Decimal::ONE, "what it was booked at, less what it brought");

        call(&mut v, "update_bank_balance", &json!({ "account": "savings account", "balance": "15000" }), &env("b1")).unwrap();
        assert_eq!(bank::balances(&v)[0].balance, Decimal::from(15000));

        call(&mut v, "record_metal", &json!({ "side": "buy", "metal": "silver", "weight": "10", "amount": "350", "currency": "EUR" }), &env("m1")).unwrap();
        assert!(metal::holdings(&v).iter().any(|h| h.metal == Metal::Silver));

        call(&mut v, "update_profile", &json!({ "monthly_investing": 1000 }), &env("p")).unwrap();
        assert_eq!(v.plan.profile.as_ref().unwrap().monthly_investing, Some(Decimal::from(1000)));
        assert_eq!(v.plan.profile.as_ref().unwrap().retirement_age, Some(60), "other fields stay");

        call(&mut v, "save_goal", &json!({ "name": "Car", "kind": "savings", "target": "20000", "year": 2029 }), &env("g1")).unwrap();
        assert!(v.plan.goals.iter().any(|g| g.id == "goal-g1"));
        call(&mut v, "remove_goal", &json!({ "id": "goal-g1" }), &env("g2")).unwrap();
        assert!(call(&mut v, "remove_goal", &json!({ "id": "goal-g1" }), &env("g3")).is_err());
    }
}
