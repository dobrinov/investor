//! What a change to the mix could do: many possible futures for the changed
//! and the unchanged mix with the same luck in both, so a difference comes
//! from the choices alone. The same inputs give the same results.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use rust_decimal::prelude::{FromPrimitive, ToPrimitive};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::assumptions::{self, COMPANY_SWING};
use crate::jurisdiction::{JurisdictionPack, Treatment};
use crate::plan::{Rng, to_f64};
use crate::positioning::{self, Holding};
use crate::trade::{self, Side, TradeInput};
use crate::vault::Vault;
use crate::{Error, Result, chance, metal, prices, reports};

pub const MOST: usize = 20;
pub const MONTHS: [u32; 5] = [6, 12, 36, 120, 240];
const PATHS: usize = 2000;
const SEED: u64 = 0x1A7E_57ED;
/// Prices in general rise about this much a year, as in Projections.
const INFLATION: f64 = 0.02;
/// Used where nothing else is known; both can be changed in a simulation.
pub const COMMISSION: Decimal = Decimal::TWO;
pub const GAP: u16 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Set {
    Yes,
    No,
    #[default]
    Either,
}

/// Something that may happen on a day, and how it would move the forces, in
/// hundredths of a level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Condition {
    pub text: String,
    pub date: NaiveDate,
    pub chance: u16,
    pub shift_yes: [i16; 6],
    pub shift_no: [i16; 6],
    #[serde(default)]
    pub set: Set,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    pub text: String,
    /// The inputs it was written for; others make it out of date.
    pub basis: String,
    pub made: NaiveDate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Simulation {
    #[serde(default)]
    pub id: String,
    pub name: String,
    /// Symbol to share in hundredths of a percent; cash is the empty symbol.
    pub shares: BTreeMap<String, u16>,
    /// What each security not held counts as.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub kinds: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<Condition>,
    pub months: u32,
    pub parts: u32,
    pub commission: Decimal,
    /// Lost to the gap between buying and selling prices, hundredths of a percent.
    pub gap: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joint: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<Summary>,
    /// `claude` or `hand`.
    #[serde(default)]
    pub by: String,
    /// The outlook this is an unchanged scenario of; the next one replaces it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outlook: Option<String>,
    /// The shares leave out money in bank accounts, as all do since 0.20.1.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bank_apart: bool,
}

impl Simulation {
    pub fn check(&self) -> Result<()> {
        let bad = |why: &str| Err(Error::user("simulate.invalid").arg("detail", why));
        if !(1..=60).contains(&self.name.trim().chars().count()) {
            return bad("the name needs 1 to 60 characters");
        }
        if self.shares.values().map(|s| u32::from(*s)).sum::<u32>() != 10_000 {
            return bad("the shares must add up to 100%");
        }
        if let Some(k) = self.kinds.values().find(|k| !positioning::is_kind(k)) {
            return Err(Error::user("positioning.unknownKind").arg("kind", k));
        }
        if !MONTHS.contains(&self.months) {
            return bad("the period must be 6 months, 1, 3, 10 or 20 years");
        }
        if !(1..=24).contains(&self.parts) || self.parts > self.months {
            return bad("choose 1 to 24 monthly purchases within the period");
        }
        if self.commission < Decimal::ZERO || self.commission > Decimal::from(1000) {
            return bad("the commission must be between 0 and 1000");
        }
        if self.gap > 500 {
            return bad("the price gap must be between 0% and 5%");
        }
        if self.conditions.len() > 6 {
            return bad("no more than 6 conditions");
        }
        for c in &self.conditions {
            if c.text.trim().is_empty() || c.text.chars().count() > 300 || c.chance > 10_000 || c.shift_yes.iter().chain(&c.shift_no).any(|s| s.abs() > 200) {
                return bad("a condition needs a text, a chance up to 100% and changes from -2 to +2");
            }
        }
        if self.joint.is_some_and(|j| j > 10_000) {
            return bad("a chance cannot be more than 100%");
        }
        Ok(())
    }

    /// What the results depend on, as text to compare.
    pub fn basis(&self, v: &Vault) -> String {
        let own = Simulation { id: String::new(), name: "-".into(), summary: None, by: String::new(), outlook: None, bank_apart: false, ..self.clone() };
        fingerprint(&format!("{}{}{:?}", serde_json::to_string(&own).unwrap_or_default(), positioning::basis(v), v.positioning.costs))
    }

    /// The chance that everything set to yes or no happens together.
    pub fn likelihood(&self) -> Option<i32> {
        let single: Vec<i32> = self.conditions.iter().filter(|c| c.set != Set::Either).map(|c| i32::from(if c.set == Set::Yes { c.chance } else { 10_000 - c.chance })).collect();
        chance::together(&single, self.joint.map(i32::from))
    }
}

/// A short stable mark of a text (FNV-1a).
pub(crate) fn fingerprint(text: &str) -> String {
    format!("{:016x}", text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)))
}

fn cents(v: f64) -> f64 {
    (v * 100.0).round() / 100.0 + 0.0
}

/// Tax on selling `fraction` of a symbol, oldest units first at each broker.
/// `None` when it cannot be worked out: no tax pack, no price, or a venue or
/// kind the pack does not cover.
pub fn sale_tax(v: &Vault, symbol: &str, fraction: f64, pack: Option<&JurisdictionPack>, today: NaiveDate) -> Option<f64> {
    let pack = pack?;
    let base = &v.ledger.base_currency;
    let quote = v.prices.latest(symbol)?;
    let rate = v.prices.to_base(&crate::Money::new(Decimal::ONE, quote.price.currency.clone()), base)?;
    let part = Decimal::from_f64(fraction.clamp(0.0, 1.0))?;
    let (mut ledger, mut book) = (v.ledger.clone(), v.prices.clone());
    let mut ids = BTreeSet::new();
    for x in prices::valuations(&v.ledger, &v.prices).iter().filter(|x| x.symbol == symbol && x.units > Decimal::ZERO) {
        let units = (x.units * part).round_dp(8).min(x.units);
        if units <= Decimal::ZERO {
            continue;
        }
        let account = crate::ledger::securities_account(&x.broker, symbol);
        let venue = v.ledger.entries_by_date().into_iter().rev().filter(|e| e.postings.iter().any(|p| p.account == account)).find_map(|e| e.venue.clone());
        let id = format!("simulated-{}", x.broker);
        let input = TradeInput { id, date: today, broker: x.broker.clone(), side: Side::Sell, symbol: symbol.into(), name: None, isin: None, units, price: quote.price.amount, currency: quote.price.currency.clone(), fees: vec![], venue: venue.map(|w| w.code), fx_rate: Some(rate) };
        ids.insert(trade::record(&mut ledger, &mut book, &input).ok()?.id);
    }
    let mut taxed = Decimal::ZERO;
    for r in reports::realized_gains_by(&ledger, today.year(), pack.capital_gains.cost_basis).iter().filter(|r| ids.contains(&r.entry_id)) {
        match pack.classify(r) {
            Treatment::Exempt => {}
            Treatment::Taxable => taxed += r.gain,
            // An unknown treatment of a loss still means no tax to pay.
            _ if r.gain <= Decimal::ZERO => {}
            _ => return None,
        }
    }
    pack.sale_estimate(taxed).to_f64()
}

/// One thing in the mix as the futures see it.
struct Asset {
    symbol: String,
    now: f64,
    target: f64,
    drift: f64,
    swing: f64,
    loads: [f64; 5],
    fund: f64,
    kind: String,
}

fn assets(v: &Vault, held: &[Holding], s: &Simulation) -> Result<Vec<Asset>> {
    let total: f64 = held.iter().map(|h| h.value).sum();
    let today = positioning::shares(held);
    let mut out = Vec::new();
    let make = |symbol: &str, kind: &str, single: bool, now: f64, share_now: u16, share: u16| {
        let k = assumptions::of(kind);
        let mut loads = k.loads();
        let mut swing = k.swing;
        if single {
            // A company's own swings come on top of its market's.
            swing = (k.swing * k.swing + COMPANY_SWING * COMPANY_SWING).sqrt();
            let own = COMPANY_SWING * COMPANY_SWING + (k.swing * loads[4]).powi(2);
            loads = [loads[0] * k.swing / swing, loads[1] * k.swing / swing, loads[2] * k.swing / swing, loads[3] * k.swing / swing, own.sqrt() / swing];
        }
        // An unchanged share trades nothing, whatever rounding says.
        let target = if share == share_now { now } else { total * f64::from(share) / 10_000.0 };
        let fund = v.positioning.costs.get(symbol).map_or(0.0, |c| f64::from(c.bp) / 10_000.0);
        Asset { symbol: symbol.into(), now, target, drift: (1.0 + k.growth).ln(), swing, loads, fund, kind: kind.into() }
    };
    for h in held {
        out.push(make(&h.symbol, h.kind.as_deref().unwrap_or("cash"), h.single, h.value, today.get(&h.symbol).copied().unwrap_or(0), s.shares.get(&h.symbol).copied().unwrap_or(0)));
    }
    for (symbol, share) in s.shares.iter().filter(|(x, _)| !held.iter().any(|h| h.symbol == **x)) {
        let kind = if symbol.is_empty() { "cash" } else { s.kinds.get(symbol).ok_or_else(|| Error::user("simulate.kindNeeded").arg("symbol", symbol))? };
        out.push(make(symbol, kind, false, 0.0, 0, *share));
    }
    Ok(out)
}

/// Costs known before anything happens: trades and tax.
struct Costs {
    commission: f64,
    gap: f64,
    tax: f64,
    /// Symbols whose tax or yearly cost is not known.
    tax_unknown: Vec<String>,
    fund_unknown: Vec<String>,
}

fn costs(v: &Vault, list: &[Asset], s: &Simulation, pack: Option<&JurisdictionPack>, today: NaiveDate, held: &[Holding]) -> Costs {
    let commission = to_f64(s.commission);
    let mut c = Costs { commission: 0.0, gap: 0.0, tax: 0.0, tax_unknown: vec![], fund_unknown: vec![] };
    for a in list.iter().filter(|a| !a.symbol.is_empty()) {
        let change = a.target - a.now;
        if change.abs() >= 0.01 {
            c.commission += commission * if change > 0.0 { f64::from(s.parts) } else { 1.0 };
            c.gap += change.abs() * f64::from(s.gap) / 10_000.0;
        }
        if change <= -0.01 {
            match sale_tax(v, &a.symbol, -change / a.now, pack, today) {
                Some(tax) => c.tax += tax,
                None => c.tax_unknown.push(a.symbol.clone()),
            }
        }
        let own = held.iter().find(|h| h.symbol == a.symbol);
        let fund = !own.is_some_and(|h| h.single || h.broker == metal::PHYSICAL) && !(a.kind == "crypto" && reports::is_crypto(&v.ledger, &a.symbol));
        if fund && a.now.max(a.target) > 0.0 && !v.positioning.costs.contains_key(&a.symbol) {
            c.fund_unknown.push(a.symbol.clone());
        }
    }
    c
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    sorted.get(((sorted.len() as f64 - 1.0) * q).round() as usize).copied().unwrap_or(0.0)
}

/// Runs a simulation. Money is in the base currency and today's prices.
pub fn run(v: &Vault, s: &Simulation, pack: Option<&JurisdictionPack>, today: NaiveDate) -> Result<Value> {
    s.check()?;
    run_for(v, s, s.months, pack, today)
}

/// As `run`, over any number of months (an outlook may look 20 years ahead).
pub fn run_for(v: &Vault, s: &Simulation, months: u32, pack: Option<&JurisdictionPack>, today: NaiveDate) -> Result<Value> {
    run_adding(v, s, months, 0.0, &s.shares, pack, today)
}

/// As `run_for`, with `monthly` in today's prices added each month and spread
/// by `aims` in both mixes. Its order fees and price gap come off it and are
/// not in `costs`.
pub fn run_adding(v: &Vault, s: &Simulation, months: u32, monthly: f64, aims: &BTreeMap<String, u16>, pack: Option<&JurisdictionPack>, today: NaiveDate) -> Result<Value> {
    let held = positioning::counted(v);
    let total: f64 = held.iter().map(|h| h.value).sum();
    if total <= 0.0 {
        return Err(Error::user("simulate.empty"));
    }
    let list = assets(v, &held, s)?;
    let known = costs(v, &list, s, pack, today, &held);
    let n = list.len();
    let cash = list.iter().position(|a| a.symbol.is_empty());

    // Months at first, so monthly purchases fit, then quarters.
    let mut times = vec![0u32];
    while let Some(&t) = times.last().filter(|t| **t < months) {
        times.push((t + if t < 24 { 1 } else { 3 }).min(months));
    }
    // Beyond two years only every third month exists, so mark whole years.
    let every = if months >= 120 { 12 } else { (months / 12).max(1) };
    let marks: Vec<usize> = (0..times.len()).filter(|i| times[*i] % every == 0 || *i + 1 == times.len()).collect();

    // When each condition happens and what it does to each asset.
    struct Event {
        step: usize,
        chance: f64,
        set: Set,
        yes: Vec<f64>,
        no: Vec<f64>,
    }
    let events: Vec<Event> = s
        .conditions
        .iter()
        .filter_map(|c| {
            let month = ((c.date - today).num_days().max(0) as f64 / 30.44).ceil().max(1.0) as u32;
            let step = times.iter().position(|t| *t >= month)?;
            let of = |shift: &[i16; 6]| {
                let x = shift.map(|h| f64::from(h) / 100.0);
                list.iter().map(|a| 1.0 + assumptions::effect(&a.kind, &x)).collect()
            };
            Some(Event { step, chance: f64::from(c.chance) / 10_000.0, set: c.set, yes: of(&c.shift_yes), no: of(&c.shift_no) })
        })
        .collect();
    let open = events.iter().any(|e| e.set != Set::Either);

    // Money moves: sales at once, purchases in equal monthly parts.
    let sells: Vec<f64> = list.iter().map(|a| if a.symbol.is_empty() { 0.0 } else { (a.now - a.target).max(0.0) }).collect();
    let buys: Vec<f64> = list.iter().map(|a| if a.symbol.is_empty() { 0.0 } else { (a.target - a.now).max(0.0) }).collect();
    let buying = buys.iter().filter(|b| **b >= 0.01).count() as f64;
    let (commission, gap) = (to_f64(s.commission), f64::from(s.gap) / 10_000.0);
    let start_cost = known.tax + sells.iter().map(|x| if *x >= 0.01 { x * gap + commission } else { 0.0 }).sum::<f64>();
    let changed = sells.iter().chain(&buys).any(|x| *x >= 0.01);

    // Four futures at a time: the changed and unchanged mix, under the
    // conditions as set and under all of them left open.
    let first: Vec<f64> = list.iter().map(|a| a.now).collect();
    let mut start = first.clone();
    let mut purse = cash.map_or(0.0, |c| start[c]);
    for (i, x) in sells.iter().enumerate() {
        start[i] -= x;
        purse += x;
    }
    purse -= start_cost;

    // What each unit of added money buys.
    let wanted: Vec<f64> = list.iter().map(|a| f64::from(aims.get(&a.symbol).copied().unwrap_or(0)) / 10_000.0).collect();

    let mut rng = Rng(SEED);
    let mut kept: [Vec<Vec<f64>>; 4] = std::array::from_fn(|_| vec![Vec::with_capacity(PATHS); marks.len()]);
    let mut funds = 0.0;
    let mut factors = vec![1.0; n];
    for _ in 0..PATHS {
        let luck: Vec<f64> = events.iter().map(|_| rng.next_f64()).collect();
        let mut mixes: [(Vec<f64>, f64); 4] = [(start.clone(), purse), (first.clone(), 0.0), (start.clone(), purse), (first.clone(), 0.0)];
        // Cash of the unchanged mix is an asset that never moves; of the
        // changed one it is the purse the purchases are paid from.
        if let Some(c) = cash {
            mixes[0].0[c] = 0.0;
            mixes[2].0[c] = 0.0;
        }
        let mut mark = 0;
        for (step, t) in times.iter().enumerate() {
            if step > 0 {
                let years = f64::from(t - times[step - 1]) / 12.0;
                let root = years.sqrt();
                let common: [f64; 4] = std::array::from_fn(|_| rng.normal());
                for (f, a) in factors.iter_mut().zip(&list) {
                    if a.swing == 0.0 {
                        *f = 1.0;
                        continue;
                    }
                    let z = a.loads[..4].iter().zip(&common).map(|(l, x)| l * x).sum::<f64>() + a.loads[4] * rng.normal();
                    *f = ((a.drift - a.fund) * years + a.swing * root * z).exp();
                }
                for (m, (mix, _)) in mixes.iter_mut().enumerate() {
                    for (i, x) in mix.iter_mut().enumerate() {
                        if m == 0 {
                            funds += *x * list[i].fund * years;
                        }
                        *x *= factors[i];
                    }
                    for (e, l) in events.iter().zip(&luck).filter(|(e, _)| e.step == step) {
                        let yes = match e.set {
                            Set::Yes if m < 2 => true,
                            Set::No if m < 2 => false,
                            _ => *l < e.chance,
                        };
                        for (x, k) in mix.iter_mut().zip(if yes { &e.yes } else { &e.no }) {
                            *x *= k;
                        }
                    }
                }
            }
            if step > 0 && monthly > 0.0 {
                let gone = f64::from(t - times[step - 1]);
                let added = gone * (monthly * (1.0 + INFLATION).powf(f64::from(*t) / 12.0) - commission).max(0.0) / (1.0 + gap);
                for (m, (mix, purse)) in mixes.iter_mut().enumerate() {
                    for (i, w) in wanted.iter().enumerate() {
                        if m % 2 == 0 && Some(i) == cash { *purse += added * w } else { mix[i] += added * w }
                    }
                }
            }
            if *t < s.parts && buying > 0.0 && step < s.parts as usize {
                for m in [0, 2] {
                    let (mix, purse) = &mut mixes[m];
                    let due: f64 = buys.iter().sum::<f64>() / f64::from(s.parts);
                    // Costs come out of the purchases when there is no other cash,
                    // spread evenly over those still to come.
                    let left = f64::from(s.parts) - f64::from(*t);
                    let pay = (due * (1.0 + gap) + buying * commission).min((*purse / left).max(0.0));
                    let spent = ((pay - buying * commission) / (1.0 + gap)).max(0.0);
                    for (x, b) in mix.iter_mut().zip(&buys) {
                        *x += spent * b / (due * f64::from(s.parts));
                    }
                    *purse -= pay;
                }
            }
            if marks.get(mark) == Some(&step) {
                let real = (1.0 + INFLATION).powf(-f64::from(*t) / 12.0);
                for (m, (mix, purse)) in mixes.iter().enumerate() {
                    kept[m][mark].push((mix.iter().sum::<f64>() + purse) * real);
                }
                mark += 1;
            }
        }
    }
    funds /= PATHS as f64;

    let last = marks.len() - 1;
    let better = kept[0][last].iter().zip(&kept[1][last]).filter(|(a, b)| a > b).count() as f64 / PATHS as f64;
    let fair = kept[2][last].iter().zip(&kept[3][last]).map(|(a, b)| a - b).sum::<f64>() / PATHS as f64;
    let mut bands = |m: usize| -> Vec<Value> {
        kept[m]
            .iter_mut()
            .zip(&marks)
            .map(|(all, step)| {
                all.sort_by(f64::total_cmp);
                json!({ "month": times[*step], "p10": cents(quantile(all, 0.1)), "p50": cents(quantile(all, 0.5)), "p90": cents(quantile(all, 0.9)) })
            })
            .collect()
    };
    let (mine, unchanged) = (bands(0), bands(1));
    let parts = [cents(known.commission), cents(known.gap), cents(funds), cents(known.tax)];
    let estimated: BTreeSet<&str> = list.iter().filter(|a| a.now.max(a.target) > 0.0 && !a.symbol.is_empty()).filter(|a| { let k = assumptions::of(&a.kind); !k.sourced.0 || !k.sourced.1 }).map(|a| a.kind.as_str()).collect();
    Ok(json!({
        "start": cents(total),
        "months": months,
        "monthly": cents(monthly),
        "bands": mine,
        "unchanged": unchanged,
        "same": !changed,
        "beats": if changed { json!((better * 100.0).round()) } else { Value::Null },
        // Against changing nothing, averaged over every condition by its chance.
        "average": cents(fair),
        "conditional": open,
        "likelihood": s.likelihood(),
        "likelihood_assumed": s.joint.is_none() && s.conditions.iter().filter(|c| c.set != Set::Either).count() > 1,
        "costs": { "commission": parts[0], "gap": parts[1], "fund": parts[2], "tax": parts[3], "total": cents(parts.iter().sum()), "fund_unknown": known.fund_unknown, "tax_unknown": known.tax_unknown },
        "tax_verified": pack.is_some_and(|p| p.pack.verified),
        "trades": list.iter().filter(|a| !a.symbol.is_empty() && (a.target - a.now).abs() >= 0.01).map(|a| json!({ "symbol": a.symbol, "amount": cents(a.target - a.now) })).collect::<Vec<_>>(),
        "estimated": estimated,
        "sources": [assumptions::RETURN_SOURCE.1, assumptions::SWING_SOURCE.1],
        "basis": s.basis(v),
    }))
}

/// Checks and stores a simulation, new without an id.
pub fn save(v: &mut Vault, mut s: Simulation, stamp: &str) -> Result<Simulation> {
    s.name = s.name.trim().to_owned();
    s.bank_apart = true;
    s.check()?;
    let list = &mut v.positioning.simulations;
    match list.iter().position(|x| x.id == s.id && !s.id.is_empty()) {
        Some(i) => {
            // Once changed it is the person's own, and stays.
            let same = |x: &Simulation| Simulation { summary: None, outlook: None, bank_apart: true, ..x.clone() };
            if same(&list[i]) != same(&s) {
                s.outlook = None;
            }
            list[i] = s.clone();
        }
        None if list.len() >= MOST => return Err(Error::user("simulate.tooMany").arg("most", MOST)),
        None => {
            if s.id.is_empty() {
                s.id = format!("s-{stamp}");
            }
            s.outlook = None;
            list.push(s.clone());
        }
    }
    Ok(s)
}

pub fn remove(v: &mut Vault, id: &str) {
    v.positioning.simulations.retain(|s| s.id != id);
    if v.positioning.pick.as_ref().is_some_and(|p| p.simulation == id) {
        v.positioning.pick = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 10, 25).unwrap()
    }

    fn unchanged(v: &Vault) -> Simulation {
        Simulation { id: String::new(), name: "Mine".into(), shares: positioning::shares(&positioning::counted(v)), kinds: BTreeMap::new(), conditions: vec![], months: 12, parts: 1, commission: Decimal::TWO, gap: 10, joint: None, summary: None, by: "hand".into(), outlook: None, bank_apart: true }
    }

    fn shifted(v: &Vault, from: &str, to: &str, by: u16) -> Simulation {
        let mut s = unchanged(v);
        *s.shares.get_mut(from).unwrap() -= by;
        *s.shares.entry(to.into()).or_default() += by;
        s
    }

    fn end(r: &Value, side: &str, q: &str) -> f64 {
        r[side].as_array().unwrap().last().unwrap()[q].as_f64().unwrap()
    }

    #[test]
    fn the_same_inputs_give_the_same_results_and_no_change_costs_nothing() {
        let v = crate::example::vault(today(), "en").unwrap();
        let s = unchanged(&v);
        let (a, b) = (run(&v, &s, None, today()).unwrap(), run(&v, &s, None, today()).unwrap());
        assert_eq!(a, b);
        assert_eq!(a["bands"], a["unchanged"]);
        assert_eq!(a["same"], true);
        assert!(a["beats"].is_null() && a["likelihood"].is_null());
        assert_eq!(a["costs"]["total"], 0.0);
        assert!(end(&a, "bands", "p10") < end(&a, "bands", "p50") && end(&a, "bands", "p50") < end(&a, "bands", "p90"));
    }

    #[test]
    fn costs_add_up_to_the_cent_and_lower_the_result() {
        let mut v = crate::example::vault(today(), "en").unwrap();
        v.positioning.costs.insert("VWCE".into(), positioning::FundCost { bp: 19, url: String::new() });
        let mut s = shifted(&v, "", "VWCE", 1500);
        s.parts = 6;
        for commission in ["0", "1.25", "9.99", "25"] {
            for gap in [0, 7, 35] {
                (s.commission, s.gap) = (commission.parse().unwrap(), gap);
                let c = run(&v, &s, None, today()).unwrap()["costs"].clone();
                let part = |k: &str| (c[k].as_f64().unwrap() * 100.0).round() as i64;
                assert_eq!(part("commission") + part("gap") + part("fund") + part("tax"), part("total"));
                assert_eq!(part("commission"), (to_f64(s.commission) * 600.0).round() as i64, "six purchases");
            }
        }
        let cheap = run(&v, &Simulation { commission: Decimal::ZERO, gap: 0, ..s.clone() }, None, today()).unwrap();
        let dear = run(&v, &Simulation { commission: Decimal::from(50), gap: 100, ..s }, None, today()).unwrap();
        assert!(end(&dear, "bands", "p50") < end(&cheap, "bands", "p50"));
        assert!(cheap["costs"]["fund_unknown"].as_array().unwrap().iter().any(|x| x == "AGGH"), "not known, not zero");
    }

    #[test]
    fn conditions_move_what_they_should() {
        let v = crate::example::vault(today(), "en").unwrap();
        let mut s = shifted(&v, "", "AGGH", 1500);
        s.conditions = vec![Condition { text: "Rates rise".into(), date: NaiveDate::from_ymd_opt(2027, 3, 18).unwrap(), chance: 8000, shift_yes: [0, 0, 150, 0, 0, 0], shift_no: [0, 0, -100, 0, 0, 0], set: Set::Yes }];
        let yes = run(&v, &s, None, today()).unwrap();
        s.conditions[0].set = Set::No;
        let no = run(&v, &s, None, today()).unwrap();
        assert!(end(&no, "bands", "p50") > end(&yes, "bands", "p50"));
        assert_eq!((yes["likelihood"].as_i64(), no["likelihood"].as_i64()), (Some(8000), Some(2000)));
        // Averaged over the condition, a simulation is the same whichever way it is set.
        assert_eq!(yes["average"], no["average"]);
    }

    #[test]
    fn a_sale_is_taxed_by_the_pack_or_said_to_be_unknown() {
        let v = crate::example::vault(today(), "en").unwrap();
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../jurisdictions/bg/2026.toml")).unwrap();
        let pack = JurisdictionPack::from_toml(&text).unwrap();
        // Sold on Xetra: exempt. Sold on Nasdaq at a gain: 10%.
        assert_eq!(sale_tax(&v, "VWCE", 1.0, Some(&pack), today()), Some(0.0));
        assert!(sale_tax(&v, "MSFT", 1.0, Some(&pack), today()).unwrap() > 0.0);
        assert_eq!(sale_tax(&v, "MSFT", 1.0, None, today()), None);
        let r = run(&v, &shifted(&v, "MSFT", "", 200), None, today()).unwrap();
        assert_eq!(r["costs"]["tax_unknown"], json!(["MSFT"]));
    }

    #[test]
    fn limits_hold_for_everyone() {
        let v = crate::example::vault(today(), "en").unwrap();
        let bad = |change: &dyn Fn(&mut Simulation)| {
            let mut s = unchanged(&v);
            change(&mut s);
            assert!(s.check().is_err());
        };
        bad(&|s| s.name = " ".into());
        bad(&|s| s.name = "n".repeat(61));
        bad(&|s| s.months = 9);
        bad(&|s| s.parts = 0);
        bad(&|s| s.gap = 501);
        bad(&|s| s.commission = Decimal::from(1001));
        bad(&|s| *s.shares.values_mut().next().unwrap() += 1);
        let mut v = v.clone();
        for i in 0..MOST {
            let s = unchanged(&v);
            save(&mut v, s, &i.to_string()).unwrap();
        }
        let s = unchanged(&v);
        assert!(save(&mut v, s, "x").is_err());
        remove(&mut v, "s-3");
        assert_eq!(v.positioning.simulations.len(), MOST - 1);
    }
}
