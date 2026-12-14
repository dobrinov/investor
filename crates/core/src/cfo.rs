//! The whole financial picture in one place, for a virtual CFO: what the
//! person owns and owes, cash against the emergency fund, how saving went
//! against the plan, where the money is concentrated, this year's income,
//! costs and tax, and goals. The app works out every figure; `signals` are
//! plain facts worth acting on, for a model to explain and put in order.

use std::collections::BTreeMap;

use chrono::{Datelike, Months, NaiveDate};
use rust_decimal::Decimal;
use serde::Serialize;
use serde_json::{Value, json};

use crate::jurisdiction::JurisdictionPack;
use crate::ledger;
use crate::plan::{self, GoalKind, Market, to_f64};
use crate::vault::Vault;
use crate::{debt, metal, prices, private, reports, whatif};

/// A loan dearer than this costs more than investing is likely to earn.
const HIGH_RATE: f64 = 0.06;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    High,
    Medium,
    Low,
}

/// A fact worth acting on, with the figures behind it.
#[derive(Debug, Clone, Serialize)]
pub struct Signal {
    pub kind: &'static str,
    pub severity: Severity,
    pub facts: Value,
}

/// The facts behind a risk assessment, in the base currency at the latest
/// rates: where the money is by currency, what dominates, what cannot be
/// sold quickly, and what a market or currency fall would cost. The CFO
/// rates them against the person's profile; the app only measures.
fn risk(v: &Vault, values: &[prices::Valuation], net_worth: f64, crypto: f64, metals: f64) -> Value {
    let base = &v.settings.base_currency;
    let in_base = |amount: Decimal, currency: &crate::Currency| v.prices.to_base(&crate::Money::new(amount, currency.clone()), base).map(to_f64);
    let mut by_currency: BTreeMap<String, f64> = BTreeMap::new();
    let mut assets: Vec<(String, &'static str, f64)> = Vec::new();
    let mut unpriced = Vec::new();
    for x in values {
        let value = to_f64(x.value.unwrap_or(x.cost));
        let currency = x.quote.as_ref().map_or_else(|| base.to_string(), |q| q.price.currency.to_string());
        *by_currency.entry(currency).or_default() += value;
        assets.push((x.symbol.clone(), if x.broker == metal::PHYSICAL { "metal" } else { "security" }, value));
    }
    for c in crate::reports::cash(&v.ledger) {
        match in_base(c.amount, &c.currency) {
            Some(value) => *by_currency.entry(c.currency.to_string()).or_default() += value,
            None => unpriced.push(c.currency.to_string()),
        }
    }
    let mut hard_to_sell = 0.0;
    for p in private::valuations(v).into_iter().filter(|p| p.open) {
        // Its own currency moves its value too, once there is an estimate; until then it counts at cost.
        let value = to_f64(p.value.unwrap_or(p.cost));
        *by_currency.entry(p.holding.currency.to_string()).or_default() += value;
        hard_to_sell += value;
        assets.push((p.holding.name.clone(), "private", value));
    }
    let gross: f64 = by_currency.values().sum();
    let outside: f64 = by_currency.iter().filter(|(c, _)| c.as_str() != base.as_str()).map(|(_, x)| x).sum();
    assets.sort_by(|a, b| b.2.total_cmp(&a.2));
    let shares: f64 = values.iter().filter(|x| x.broker != metal::PHYSICAL).map(|x| to_f64(x.value.unwrap_or(x.cost))).sum::<f64>() - crypto;
    json!({
        "note": "facts measured by the app at the latest prices and rates; rate each risk yourself (low, medium, high) against the person's goals, horizon and risk profile",
        "assets_before_debts": round(gross),
        "currency": {
            "by_currency": by_currency.iter().map(|(c, x)| json!({ "currency": c, "value": round(*x), "percent": share(*x, gross) })).collect::<Vec<_>>(),
            "outside_base_percent_of_net_worth": share(outside, net_worth),
            "if_10_percent_weaker": round(outside * 0.1),
            "missing_rates": unpriced,
        },
        "concentration": {
            "largest_asset": assets.first().map(|(name, kind, value)| json!({ "name": name, "kind": kind, "value": round(*value), "percent_of_net_worth": share(*value, net_worth) })),
            "top_assets": assets.iter().take(5).map(|(name, kind, value)| json!({ "name": name, "kind": kind, "value": round(*value), "percent_of_net_worth": share(*value, net_worth) })).collect::<Vec<_>>(),
        },
        "liquidity": { "hard_to_sell": round(hard_to_sell), "percent_of_net_worth": share(hard_to_sell, net_worth), "what": "private holdings that pay out only on an event" },
        "market": {
            "shares_and_funds": round(shares),
            "percent_of_net_worth": share(shares, net_worth),
            "if_markets_fall_30_percent": round(shares * 0.3),
            "crypto": round(crypto),
            "if_crypto_falls_60_percent": round(crypto * 0.6),
            "coins_and_bars": round(metals),
        },
        "profile_risk": v.plan.profile.as_ref().map(|p| p.risk),
    })
}

fn round(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

fn share(part: f64, whole: f64) -> f64 {
    if whole > 0.0 { (part / whole * 1000.0).round() / 10.0 } else { 0.0 }
}

/// The picture on `today`, with this year's tax when a pack is given.
pub fn picture(v: &Vault, today: NaiveDate, pack: Option<&JurisdictionPack>) -> Value {
    let base = &v.settings.base_currency;
    let values = prices::valuations(&v.ledger, &v.prices);
    let (cash, invested) = whatif::starting_point(&v.ledger, &v.prices);
    let metals: f64 = values.iter().filter(|x| x.broker == metal::PHYSICAL).map(|x| to_f64(x.value.unwrap_or(x.cost))).sum();
    let private_total = to_f64(private::total(v));
    let debts = debt::balances(v);
    let owed: f64 = debts.iter().filter_map(|d| d.value).map(to_f64).sum();
    let net_worth = invested + cash + private_total - owed;
    let profile = v.plan.profile.clone();
    let spending = profile.as_ref().and_then(|p| p.monthly_spending).map(to_f64);
    let planned_monthly = profile.as_ref().and_then(|p| p.monthly_investing).map(to_f64);
    let emergency_months = v.plan.goals.iter().find(|g| g.kind == GoalKind::EmergencyFund).map(|g| to_f64(g.target));
    let target = match (spending, emergency_months) {
        (Some(s), Some(m)) => Some(s * m),
        _ => None,
    };

    // Where the invested money sits.
    let mut by_holding: BTreeMap<String, (String, f64)> = BTreeMap::new();
    let mut by_currency: BTreeMap<String, f64> = BTreeMap::new();
    let mut crypto = 0.0;
    for x in &values {
        let value = to_f64(x.value.unwrap_or(x.cost));
        let name = v.ledger.instruments.get(&x.symbol).and_then(|i| i.name.clone()).unwrap_or_else(|| x.symbol.clone());
        by_holding.entry(x.symbol.clone()).or_insert((name, 0.0)).1 += value;
        let currency = x.quote.as_ref().map_or_else(|| base.to_string(), |q| q.price.currency.to_string());
        *by_currency.entry(currency).or_default() += value;
        if reports::is_crypto(&v.ledger, &x.symbol) {
            crypto += value;
        }
    }
    let mut holdings: Vec<_> = by_holding.into_iter().map(|(symbol, (name, value))| (symbol, name, value)).collect();
    holdings.sort_by(|a, b| b.2.total_cmp(&a.2));
    let largest = holdings.first().map(|h| (h.0.clone(), h.1.clone(), share(h.2, invested)));
    let foreign: f64 = by_currency.iter().filter(|(c, _)| c.as_str() != base.as_str()).map(|(_, x)| x).sum();

    // The last twelve months against the plan.
    let since = today.checked_sub_months(Months::new(12)).unwrap_or(today).format("%Y-%m").to_string();
    let flows: Vec<_> = reports::monthly_flows(&v.ledger).into_iter().filter(|m| m.month > since).collect();
    let put_in: f64 = flows.iter().map(|m| to_f64(m.deposited - m.withdrawn)).sum();
    let bought: f64 = flows.iter().map(|m| to_f64(m.bought)).sum();

    // This year's income, costs and tax.
    let year = today.year();
    let total = |prefix: &str| -> f64 {
        v.ledger.entries.iter().filter(|e| e.date.year() == year).flat_map(|e| &e.postings).filter(|p| p.account.starts_with(prefix)).map(|p| to_f64(p.base)).sum()
    };
    let dividends = -total("Income:Dividends");
    let interest = -total(ledger::INTEREST_INCOME);
    let fees = total("Expenses:Fees");
    let withheld = total(ledger::WITHHOLDING_TAX);
    let tax = pack.map(|pack| {
        let sales = reports::realized_gains_by(&v.ledger, year, pack.capital_gains.cost_basis);
        let summary = pack.summarize(&sales);
        json!({ "authority": pack.pack.authority, "realised_taxable_net": summary.taxable_gains + summary.taxable_losses, "exempt": summary.exempt, "estimated_tax": summary.tax_due, "deadlines": pack.deadlines, "verified": pack.pack.verified })
    });
    let goals = plan::evaluate_goals(&v.plan, cash, invested, year, Market::Base, 1.0);
    // Prices a week old or more, as on the Overview: the CFO can offer to update them.
    let stale: Vec<Value> = values
        .iter()
        .filter(|x| x.broker != metal::PHYSICAL)
        .filter_map(|x| match &x.quote {
            None => Some(json!({ "symbol": x.symbol, "broker": x.broker, "price": null })),
            Some(q) if (today - q.date).num_days() > 7 => Some(json!({ "symbol": x.symbol, "broker": x.broker, "price": q.price, "date": q.date, "days_old": (today - q.date).num_days() })),
            _ => None,
        })
        .collect();

    let upkeep = upkeep(v, today, &stale);
    let risk = risk(v, &values, net_worth, crypto, metals);

    let mut signals = Vec::new();
    let mut add = |kind: &'static str, severity: Severity, facts: Value| signals.push(Signal { kind, severity, facts });
    for d in debts.iter().filter(|d| d.owed > Decimal::ZERO) {
        let rate = d.debt.rate.map(to_f64).unwrap_or(0.0);
        if rate >= HIGH_RATE {
            add("high_interest_debt", Severity::High, json!({ "debt": d.debt.name, "rate_percent": round(rate * 100.0), "owed": d.value, "monthly": d.debt.monthly }));
        }
        if d.debt.monthly.is_some() && d.months_left.is_none() {
            add("debt_never_paid_off", Severity::High, json!({ "debt": d.debt.name, "rate_percent": round(rate * 100.0), "monthly": d.debt.monthly }));
        }
    }
    match (spending, target) {
        (Some(s), Some(t)) if cash < t => add("emergency_fund_short", Severity::High, json!({ "cash": round(cash), "target": round(t), "short_by": round(t - cash), "months_covered": round(cash / s) })),
        (Some(s), None) if cash < 3.0 * s => add("emergency_fund_short", Severity::High, json!({ "cash": round(cash), "months_covered": round(cash / s), "note": "no emergency fund goal; three to six months of spending is usual" })),
        (Some(s), t) => {
            let keep = t.unwrap_or(6.0 * s) + 3.0 * s;
            if cash > keep {
                add("idle_cash", Severity::Medium, json!({ "cash": round(cash), "emergency_target": t.map(round), "above_need": round(cash - keep), "note": "cash loses value to inflation" }));
            }
        }
        _ => add("profile_missing", Severity::Low, json!({ "missing": ["monthly_spending"], "why": "needed to size the emergency fund and judge idle cash" })),
    }
    if let Some((symbol, name, percent)) = &largest
        && *percent > 20.0
        && holdings.len() > 1
    {
        add("concentration", Severity::Medium, json!({ "symbol": symbol, "name": name, "share_of_invested_percent": percent }));
    }
    if share(crypto, invested) > 10.0 {
        add("crypto_share", Severity::Medium, json!({ "share_of_invested_percent": share(crypto, invested), "value": round(crypto) }));
    }
    if share(foreign, invested) > 50.0 {
        add("currency_exposure", Severity::Low, json!({ "outside_base_percent": share(foreign, invested), "base_currency": base }));
    }
    let outside = risk["currency"]["outside_base_percent_of_net_worth"].as_f64().unwrap_or(0.0);
    if outside > 30.0 {
        add("net_worth_in_other_currencies", Severity::Medium, json!({ "outside_base_percent_of_net_worth": outside, "by_currency": risk["currency"]["by_currency"], "if_10_percent_weaker": risk["currency"]["if_10_percent_weaker"] }));
    }
    let illiquid = risk["liquidity"]["percent_of_net_worth"].as_f64().unwrap_or(0.0);
    if illiquid > 30.0 {
        add("hard_to_sell", Severity::Medium, json!({ "percent_of_net_worth": illiquid, "value": risk["liquidity"]["hard_to_sell"] }));
    }
    if risk["concentration"]["largest_asset"]["percent_of_net_worth"].as_f64().is_some_and(|p| p > 25.0) {
        add("one_asset_dominates", Severity::Medium, risk["concentration"]["largest_asset"].clone());
    }
    if let Some(planned) = planned_monthly.filter(|p| *p > 0.0) {
        if put_in < 0.75 * planned * 12.0 {
            add("behind_plan", Severity::Medium, json!({ "planned_12_months": round(planned * 12.0), "put_in_12_months": round(put_in), "percent_of_plan": share(put_in, planned * 12.0) }));
        }
    } else {
        add("profile_missing", Severity::Low, json!({ "missing": ["monthly_investing"], "why": "needed to compare saving with a plan" }));
    }
    if put_in > 0.0 && bought < 0.5 * put_in && cash > target.unwrap_or(0.0) {
        add("money_not_invested", Severity::Medium, json!({ "put_in_12_months": round(put_in), "bought_12_months": round(bought) }));
    }
    for (goal, status) in v.plan.goals.iter().zip(&goals) {
        if let Some(chance) = status.chance.filter(|c| *c < 0.5) {
            add("goal_at_risk", Severity::High, json!({ "goal": goal.name, "chance_percent": round(chance * 100.0), "year": goal.year, "needed_monthly": status.needed_monthly.map(round), "planned_monthly": goal.monthly }));
        }
    }
    if let Some(tax) = &tax
        && tax["estimated_tax"].as_str().and_then(|t| t.parse::<f64>().ok()).is_some_and(|t| t > 0.0)
    {
        add("tax_to_set_aside", Severity::Low, json!({ "estimated_tax": tax["estimated_tax"], "deadlines": tax["deadlines"] }));
    }
    if bought > 0.0 && fees > 0.01 * bought {
        add("high_fees", Severity::Low, json!({ "fees_this_year": round(fees), "bought_12_months": round(bought) }));
    }
    if !stale.is_empty() {
        add(
            "stale_prices",
            Severity::Low,
            json!({ "holdings": stale, "note": "values use old prices or cost; offer to update them: look them up on public pages with update_prices if you can read the web, otherwise ask for the prices the person reads at their broker (never guess one)" }),
        );
    }
    signals.sort_by_key(|s| s.severity);

    json!({
        "as_of": today,
        "base_currency": base,
        "tax_residency": v.settings.tax_residency,
        "profile": profile,
        "balance_sheet": {
            "invested": round(invested),
            "of_which_coins_and_bars": round(metals),
            "cash": round(cash),
            "cash_currency_effect": round(cash - to_f64(prices::cash_value(&v.ledger, &v.prices).1)),
            "private_holdings": round(private_total),
            "debts": round(owed),
            "net_worth": round(net_worth),
        },
        "cash": { "total": round(cash), "accounts": crate::reports::cash(&v.ledger).iter().map(|c| {
            let bank = v.banks.iter().find(|b| b.id == c.broker);
            json!({ "account": bank.map_or(c.broker.as_str(), |b| b.name.as_str()), "kind": if bank.is_some() { "bank" } else { "broker" }, "currency": c.currency, "amount": c.amount })
        }).collect::<Vec<_>>(), "monthly_spending": spending, "months_covered": spending.filter(|s| *s > 0.0).map(|s| round(cash / s)), "emergency_fund_target": target.map(round) },
        "debts": debts.iter().map(|d| json!({ "name": d.debt.name, "kind": d.debt.kind, "rate_percent": d.debt.rate.map(|r| round(to_f64(r) * 100.0)), "monthly": d.debt.monthly, "owed": d.value, "months_left": d.months_left })).collect::<Vec<_>>(),
        "allocation": {
            "largest_holdings": holdings.iter().take(8).map(|(symbol, name, value)| json!({ "symbol": symbol, "name": name, "value": round(*value), "share_percent": share(*value, invested) })).collect::<Vec<_>>(),
            "holdings_count": holdings.len(),
            "by_currency_percent": by_currency.iter().map(|(c, x)| (c.clone(), share(*x, invested))).collect::<BTreeMap<_, _>>(),
            "crypto_percent": share(crypto, invested),
            "unrealised_gain": values.iter().filter_map(|x| x.gain).sum::<Decimal>(),
        },
        "last_12_months": { "put_in": round(put_in), "bought": round(bought), "planned": planned_monthly.map(|p| round(p * 12.0)) },
        "this_year": { "dividends": round(dividends), "interest": round(interest), "fees": round(fees), "tax_withheld_abroad": round(withheld), "tax": tax },
        "goals": v.plan.goals.iter().zip(&goals).map(|(g, s)| json!({ "name": g.name, "kind": g.kind, "target": g.target, "year": g.year, "monthly": g.monthly, "have": round(s.have), "chance_percent": s.chance.map(|c| round(c * 100.0)), "on_track": s.on_track })).collect::<Vec<_>>(),
        "signals": signals,
        "risk": risk,
        "upkeep": upkeep,
    })
}

/// What may have changed since the books last heard of it, for the CFO to ask
/// about when the file is opened: old prices, balances typed long ago, private
/// holdings valued long ago, brokers with nothing recorded lately, and
/// currencies without a rate. Each item says what to ask and which tool records the answer.
fn upkeep(v: &Vault, today: NaiveDate, stale: &[Value]) -> Vec<Value> {
    const DAYS: i64 = 30;
    let age = |d: NaiveDate| (today - d).num_days();
    let mut out = Vec::new();
    for s in stale {
        out.push(json!({ "kind": "price", "about": s, "ask": "the price now: look it up if you can read the web, or ask for the one the broker shows", "record_with": "update_prices (looked up) or set_price" }));
    }
    for b in crate::bank::balances(v) {
        if b.updated.is_none_or(|d| age(d) > DAYS) {
            out.push(json!({ "kind": "bank_balance", "account": b.account.name, "balance": b.balance, "currency": b.account.currency, "updated": b.updated, "ask": "the balance now, or money moved to or from another of their accounts", "record_with": "update_bank_balance, or move_money for a transfer between their accounts" }));
        }
    }
    for d in debt::balances(v).iter().filter(|d| d.owed > Decimal::ZERO) {
        if d.updated.is_none_or(|u| age(u) > DAYS) {
            out.push(json!({ "kind": "debt", "debt": d.debt.name, "owed": d.owed, "currency": d.debt.currency, "updated": d.updated, "ask": "what is still owed", "record_with": "update_debt" }));
        }
    }
    for p in private::valuations(v).iter().filter(|p| p.open) {
        let set = p.holding.estimate.as_ref().map(|e| e.date);
        if set.is_none_or(|d| age(d) > 180) {
            out.push(json!({ "kind": "private_value", "holding": p.holding.name, "valued": set, "ask": "what it is worth now, or whether the money came back", "record_with": "set_private_value or record_private_payout" }));
        }
    }
    // Brokers: the last day anything was recorded there.
    let banks: Vec<&str> = v.banks.iter().map(|b| b.id.as_str()).collect();
    let mut last = BTreeMap::<String, NaiveDate>::new();
    for e in &v.ledger.entries {
        for p in &e.postings {
            let broker = p
                .account
                .strip_prefix("Assets:Cash:")
                .or_else(|| p.account.strip_prefix("Assets:Securities:"))
                .and_then(|r| r.split(':').next());
            if let Some(b) = broker.filter(|b| *b != metal::PHYSICAL && !banks.contains(b)) {
                let d = last.entry(b.to_owned()).or_insert(e.date);
                *d = (*d).max(e.date);
            }
        }
    }
    for (broker, d) in last {
        if age(d) > DAYS {
            out.push(json!({ "kind": "broker_activity", "broker": broker, "last_recorded": d, "ask": "anything new there since then: trades, money in or out, dividends, fees, or a statement to import", "record_with": "record_trade, move_money, or the app's Import screen for a statement" }));
        }
    }
    let base = &v.settings.base_currency;
    let mut currencies: Vec<String> = reports::cash(&v.ledger).iter().map(|c| c.currency.to_string()).collect();
    currencies.extend(v.banks.iter().map(|b| b.currency.to_string()));
    currencies.sort();
    currencies.dedup();
    for c in currencies.iter().filter(|c| c.as_str() != base.as_str()) {
        let Ok(currency) = crate::Currency::new(c) else {
            continue;
        };
        match v.prices.latest_fx(&currency) {
            None => out.push(json!({ "kind": "fx_rate", "currency": c, "ask": "today's rate", "record_with": "update_prices (looked up) or set_fx_rate" })),
            Some(q) if age(q.date) > DAYS => out.push(json!({ "kind": "fx_rate", "currency": c, "rate": q.rate, "date": q.date, "ask": "today's rate", "record_with": "update_prices (looked up) or set_fx_rate" })),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_flags_the_car_loan_first() {
        let today = NaiveDate::from_ymd_opt(2026, 10, 26).unwrap();
        let v = crate::example::vault(today, "en").unwrap();
        let p = picture(&v, today, None);
        assert!(p["balance_sheet"]["debts"].as_f64().unwrap() > 8000.0);
        let signals = p["signals"].as_array().unwrap();
        assert_eq!(signals[0]["severity"], "high");
        assert!(signals.iter().any(|s| s["kind"] == "high_interest_debt" && s["facts"]["debt"] == "Car loan"), "{signals:?}");
        let net = p["balance_sheet"]["net_worth"].as_f64().unwrap();
        let parts = p["balance_sheet"]["invested"].as_f64().unwrap() + p["balance_sheet"]["cash"].as_f64().unwrap() + p["balance_sheet"]["private_holdings"].as_f64().unwrap() - p["balance_sheet"]["debts"].as_f64().unwrap();
        assert!((net - parts).abs() < 0.02);
        assert!(p["upkeep"].is_array());
        // Risk facts: currencies add up to everything owned, and a fall has a price.
        let risk = &p["risk"];
        let total: f64 = risk["currency"]["by_currency"].as_array().unwrap().iter().map(|c| c["percent"].as_f64().unwrap()).sum();
        assert!((total - 100.0).abs() < 0.5, "{total}");
        assert!(risk["market"]["if_markets_fall_30_percent"].as_f64().unwrap() > 0.0);
        assert!(risk["concentration"]["largest_asset"]["name"].is_string());
        assert!(risk["liquidity"]["hard_to_sell"].as_f64().unwrap() > 0.0, "the example has a startup stake");
        // A year later everything typed by hand is worth asking about again.
        let later = picture(&v, today + chrono::Days::new(365), None);
        let kinds: Vec<&str> = later["upkeep"].as_array().unwrap().iter().map(|u| u["kind"].as_str().unwrap()).collect();
        for kind in ["price", "bank_balance", "broker_activity"] {
            assert!(kinds.contains(&kind), "{kind} in {kinds:?}");
        }
    }
}
