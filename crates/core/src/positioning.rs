//! Where the money sits against economic conditions, and which way to lean.
//!
//! Conditions are six forces (growth, inflation, real interest rates, market
//! stress, the US dollar and money printing for debt), each from -2 to +2.
//! Every kind of holding has a rule-of-thumb sensitivity to each force; its
//! fit is the sensitivities times the conditions plus a small long-run return
//! term, and the mix's fit is the average weighted by value. The reading of
//! today's conditions is kept in the file with its date and sources, so the
//! app can say when it is out of date. Nothing here knows about any market:
//! the reading comes from the person or from a model that reads the web.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::log::LogSettings;
use crate::outlook::{InstructionVersion, Outlook, Pick};
use crate::plan::to_f64;
use crate::simulate::Simulation;
use crate::vault::Vault;
use crate::{Error, Result, Money, metal, prices, private, reports};

/// The forces, in the order of every level array here.
pub const FORCES: [&str; 6] = ["growth", "inflation", "real_rates", "stress", "dollar", "printing"];

/// After this many days the reading counts as out of date.
pub const STALE_DAYS: i64 = 30;

/// What the person keeps about positioning in the file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Positioning {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reading: Option<Reading>,
    /// Symbol to kind, where the person corrected the app's guess.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub kinds: BTreeMap<String, String>,
    /// The latest outlook Claude made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outlook: Option<Outlook>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub simulations: Vec<Simulation>,
    /// The simulation Claude would pick.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<Pick>,
    /// Accepted changes to Claude's instructions, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub instructions: Vec<InstructionVersion>,
    #[serde(default, skip_serializing_if = "LogSettings::is_default")]
    pub log: LogSettings,
    /// The version of the list of what is sent that the person agreed to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consent: Option<u32>,
    /// Yearly cost of funds, by symbol.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub costs: BTreeMap<String, FundCost>,
    /// Added each month; the plan's amount is used until it is set here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly: Option<Decimal>,
}

impl Positioning {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// What a fund costs a year, in hundredths of a percent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FundCost {
    pub bp: u16,
    /// The page it was read on; empty when typed in.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
}

/// Today's conditions as read on a day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reading {
    pub date: NaiveDate,
    /// Force name to level, -2 to +2.
    pub levels: BTreeMap<String, Decimal>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Note>,
    /// Who read it: `claude` or `hand`.
    pub by: String,
}

/// Why a force has its level, with the page it was read on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub force: String,
    pub why: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
}

/// Kind, long-run return term, sensitivities to the six forces.
const KINDS: [(&str, f64, [f64; 6]); 20] = [
    ("cash", 0.0, [0.0, -0.6, 1.2, 1.2, 0.0, -0.8]),
    ("short_bonds", 0.3, [-0.3, -0.7, -0.2, 1.0, 0.0, -0.8]),
    ("gov_bonds", 0.35, [-0.8, -1.4, -1.2, 1.3, 0.0, -1.4]),
    ("long_bonds", 0.4, [-1.3, -2.0, -2.0, 1.6, 0.0, -2.0]),
    ("linkers", 0.3, [-0.3, 1.4, -1.6, 0.3, 0.0, 0.6]),
    ("corp_bonds", 0.5, [0.2, -1.2, -1.3, -0.5, 0.0, -1.0]),
    ("high_yield", 0.6, [1.2, -0.5, -0.8, -1.8, -0.3, -0.3]),
    ("em_bonds", 0.6, [1.0, -0.3, -1.0, -1.5, -1.8, 0.0]),
    ("world_stocks", 1.4, [2.0, -0.7, -1.0, -2.0, -0.3, 0.0]),
    ("us_stocks", 1.4, [2.0, -0.7, -1.2, -2.0, 0.3, 0.0]),
    ("europe_stocks", 1.3, [1.8, 0.2, -0.4, -2.0, -0.5, 0.1]),
    ("growth_stocks", 1.3, [1.5, -1.0, -2.0, -1.8, 0.0, 0.2]),
    ("value_stocks", 1.3, [1.8, 0.6, 0.4, -2.0, -0.3, 0.2]),
    ("small_caps", 1.3, [2.2, -0.3, -1.2, -2.2, -0.3, 0.0]),
    ("em_stocks", 1.3, [2.0, 0.4, -1.0, -2.0, -2.0, 0.0]),
    ("real_estate", 0.9, [1.0, 0.4, -1.8, -1.5, 0.0, 0.3]),
    ("gold", 0.2, [-0.2, 1.0, -1.3, 1.0, -1.2, 2.0]),
    ("commodities", 0.1, [1.5, 2.2, -0.3, -1.0, -0.6, 0.8]),
    ("crypto", 0.2, [1.0, 0.2, -2.0, -2.0, -1.0, 1.5]),
    ("trend", 0.4, [0.0, 0.9, 0.3, 1.2, 0.0, 0.5]),
];

/// Eight kinds of conditions to plan for.
pub const REGIMES: [(&str, [f64; 6]); 8] = [
    ("goldilocks", [1.2, -0.8, 0.0, -0.8, 0.0, 0.0]),
    ("boom", [1.4, 1.3, 0.4, -0.5, -0.5, 0.0]),
    ("stagflation", [-1.2, 1.6, -0.3, 0.8, 0.0, 0.5]),
    ("recession", [-1.6, -1.4, -0.5, 1.2, 0.8, 0.0]),
    ("rate_shock", [-0.3, 1.2, 2.0, 0.6, 1.5, 0.0]),
    ("easy_money", [0.4, -0.3, -1.5, -0.4, -0.8, 0.0]),
    ("panic", [-1.5, -0.8, 0.0, 2.0, 1.5, 0.0]),
    ("debt_printing", [0.0, 1.2, -1.5, 0.5, -1.0, 2.0]),
];

/// The names of all kinds.
pub fn kinds() -> Vec<&'static str> {
    KINDS.iter().map(|k| k.0).collect()
}

pub fn is_kind(kind: &str) -> bool {
    KINDS.iter().any(|k| k.0 == kind)
}

fn kind_of(kind: &str) -> &'static (&'static str, f64, [f64; 6]) {
    KINDS.iter().find(|k| k.0 == kind).unwrap_or(&KINDS[0])
}

/// A kind's fit in some conditions.
pub fn fit(kind: &str, x: &[f64; 6]) -> f64 {
    let (_, base, s) = kind_of(kind);
    0.6 * base + s.iter().zip(x).map(|(a, b)| a * b).sum::<f64>()
}

/// What a holding most likely is, from its symbol and name. A guess the
/// person can correct; `None` when nothing fits.
pub fn guess(symbol: &str, name: &str) -> Option<&'static str> {
    let s = symbol.to_uppercase();
    let known: &[(&[&str], &str)] = &[
        (&["VWCE", "VWRL", "VWRA", "IWDA", "SWDA", "EUNL", "XDWD", "SSAC", "IUSQ", "ACWI", "LCWD", "SPPW", "FWRA", "WEBN"], "world_stocks"),
        (&["VUAA", "VUSA", "CSPX", "SXR8", "SPY", "VOO", "IVV", "VTI", "SPXS", "XSPX", "SPYL"], "us_stocks"),
        (&["MEUD", "MEUS", "EXSA", "VEUR", "IMEU", "SMEA", "XESC", "CEU", "EXW1", "SX5E"], "europe_stocks"),
        (&["EQQQ", "CNDX", "QQQ", "SXRV", "XNAS", "IUIT"], "growth_stocks"),
        (&["VFEM", "EIMI", "IEMA", "XMME", "EMIM", "AEEM"], "em_stocks"),
        (&["XGLE", "EUNH", "IEGA", "VETY", "X13E", "SYBB", "DBXN", "IBGL", "EXX6", "AGGH", "VAGF"], "gov_bonds"),
        (&["IBGS", "SXRP", "IS0L", "XGSD", "EUN5", "CSBGE3", "XEOD", "CSH2", "XEON", "ERNE", "ZPR1"], "short_bonds"),
        (&["IBCI", "XEIN", "EXX7", "ITPS", "TIP", "IBTI"], "linkers"),
        (&["IEAC", "EUNS", "VECP", "CRPE", "LQDE", "LQD", "VCPA"], "corp_bonds"),
        (&["IHYG", "EUNW", "HYLD", "JNK", "HYG"], "high_yield"),
        (&["SGLD", "4GLD", "PHAU", "IGLN", "GZUR", "EWG2", "SGLN", "GLD", "IAU", "XAD5", "XAU"], "gold"),
        (&["CMOD", "ICOM", "BCOM", "EXXY", "AIGC", "DBC", "XAG", "XPT", "XPD"], "commodities"),
        (&["IPRP", "IWDP", "EPRA", "VNQ"], "real_estate"),
        (&["BTC", "ETH", "SOL", "IBIT", "BTCE", "VBTC", "XBTI"], "crypto"),
        (&["ZPRV", "IUSN", "WSML", "SMLE", "IWM"], "small_caps"),
        (&["IUVL", "IWVL", "XDEV", "ZPRX"], "value_stocks"),
    ];
    if let Some((_, kind)) = known.iter().find(|(list, _)| list.contains(&s.as_str())) {
        return Some(kind);
    }
    let n = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    let kind = if has(&["bitcoin", "ethereum", "crypto"]) {
        "crypto"
    } else if has(&["gold"]) {
        "gold"
    } else if has(&["commodit", "silver", "oil"]) {
        "commodities"
    } else if has(&["inflation", "linker", "tips"]) {
        "linkers"
    } else if has(&["high yield"]) {
        "high_yield"
    } else if has(&["corporate"]) {
        "corp_bonds"
    } else if has(&["1-3", "0-1", "short", "money market", "overnight", "€str", "estr"]) && has(&["bond", "treasury", "gov", "money", "rate", "overnight"]) {
        "short_bonds"
    } else if has(&["10+", "15+", "20+", "25+", "long"]) && has(&["bond", "treasury"]) {
        "long_bonds"
    } else if has(&["emerging"]) && has(&["bond"]) {
        "em_bonds"
    } else if has(&["government bond", "govt bond", "gov bond", "treasury", "sovereign", "bund"]) {
        "gov_bonds"
    } else if has(&["real estate", "reit", "property"]) {
        "real_estate"
    } else if has(&["emerging"]) {
        "em_stocks"
    } else if has(&["small cap", "smallcap", "small-cap", "russell 2000"]) {
        "small_caps"
    } else if has(&["nasdaq", "technology", "tech ", "growth"]) {
        "growth_stocks"
    } else if has(&["value", "dividend"]) {
        "value_stocks"
    } else if has(&["s&p 500", "s&p500", "usa", "u.s.", "us equity", "msci us", "america"]) {
        "us_stocks"
    } else if has(&["europe", "stoxx", "eurozone", "euro area", "dax", "cac"]) {
        "europe_stocks"
    } else if has(&["world", "acwi", "global", "all country", "ftse all"]) {
        "world_stocks"
    } else {
        return None;
    };
    Some(kind)
}

/// A single company's shares, by where it is listed: a guess from its name
/// (Inc., plc, N.V. and the like) and the currency it trades in.
pub fn company(name: &str, currency: Option<&str>) -> Option<&'static str> {
    let n = format!(" {} ", name.to_lowercase().replace([',', '.'], " "));
    let marks = [" inc ", " corp ", " corporation ", " plc ", " ag ", " sa ", " s a ", " nv ", " n v ", " a/s ", " ab ", " asa ", " se ", " spa ", " ltd ", " limited ", " holding ", " holdings ", " group ", " co "];
    if !marks.iter().any(|m| n.contains(m)) {
        return None;
    }
    Some(match currency {
        Some("USD") => "us_stocks",
        Some("EUR" | "GBP" | "CHF" | "DKK" | "SEK" | "NOK" | "PLN" | "CZK" | "HUF" | "RON" | "BGN") => "europe_stocks",
        _ => "world_stocks",
    })
}

/// The levels of a reading, in force order.
pub fn levels(reading: &Reading) -> [f64; 6] {
    let mut x = [0.0; 6];
    for (i, f) in FORCES.iter().enumerate() {
        x[i] = reading.levels.get(*f).map(|d| to_f64(*d)).unwrap_or(0.0);
    }
    x
}

/// Saves a reading after checking every force is there and in range.
pub fn set_reading(v: &mut Vault, reading: Reading) -> Result<()> {
    for f in FORCES {
        let level = reading.levels.get(f).ok_or_else(|| Error::user("positioning.missingForce").arg("force", f))?;
        if *level < Decimal::from(-2) || *level > Decimal::from(2) {
            return Err(Error::user("positioning.outOfRange").arg("force", f));
        }
    }
    if let Some(key) = reading.levels.keys().find(|k| !FORCES.contains(&k.as_str())) {
        return Err(Error::user("positioning.unknownForce").arg("force", key.clone()));
    }
    v.positioning.reading = Some(reading);
    Ok(())
}

/// Sets what a holding counts as; `None` goes back to the app's guess.
pub fn set_kind(v: &mut Vault, symbol: &str, kind: Option<&str>) -> Result<()> {
    match kind {
        Some(k) if !is_kind(k) => Err(Error::user("positioning.unknownKind").arg("kind", k)),
        Some(k) => {
            v.positioning.kinds.insert(symbol.to_owned(), k.to_owned());
            Ok(())
        }
        None => {
            v.positioning.kinds.remove(symbol);
            Ok(())
        }
    }
}

pub(crate) struct Holding {
    pub symbol: String,
    pub name: String,
    /// Where most of it is held, for a sale; empty for cash.
    pub broker: String,
    pub kind: Option<String>,
    pub guessed: bool,
    /// Guessed as one company's shares: never suggested to buy more of
    /// as if it were a whole kind.
    pub single: bool,
    pub value: f64,
    /// Valued at a price rather than at what was paid.
    pub priced: bool,
}

/// Cash in the base currency at today's rates: what waits at brokers, which
/// is part of the mix, and what is in bank accounts. Money at a bank is a
/// reserve rather than a position and would outweigh the rest, so it is kept
/// apart and only named beside the mix.
pub(crate) fn cash(v: &Vault) -> (f64, f64) {
    let (mut brokers, mut banks) = (Decimal::ZERO, Decimal::ZERO);
    for c in reports::cash(&v.ledger) {
        let value = v.prices.to_base(&Money::new(c.amount, c.currency.clone()), &v.ledger.base_currency).unwrap_or(c.booked);
        *if v.banks.iter().any(|b| b.id == c.broker) { &mut banks } else { &mut brokers } += value;
    }
    (to_f64(brokers).max(0.0), to_f64(banks).max(0.0))
}

/// Brings what was saved when bank money still counted as cash in the mix to
/// shares without it, once.
pub(crate) fn set_bank_apart(v: &mut Vault) {
    let old = v.positioning.outlook.iter().any(|o| !o.bank_apart) || v.positioning.simulations.iter().any(|s| !s.bank_apart);
    if !old {
        return;
    }
    let bank = cash(v).1;
    let positions: f64 = counted(v).iter().map(|h| h.value).sum();
    let part = if bank > 0.0 { bank / (bank + positions) * 10_000.0 } else { 0.0 };
    let without = |shares: &BTreeMap<String, u16>| -> BTreeMap<String, u16> {
        let left: Vec<f64> = shares.iter().map(|(s, x)| if s.is_empty() { (f64::from(*x) - part).max(0.0) } else { f64::from(*x) }).collect();
        if part <= 0.0 || left.iter().sum::<f64>() <= 0.0 { shares.clone() } else { shares.keys().cloned().zip(whole(&left)).collect() }
    };
    if let Some(o) = v.positioning.outlook.as_mut().filter(|o| !o.bank_apart) {
        let now = without(&o.suggestions.iter().map(|s| (s.symbol.clone(), s.share_now)).collect());
        let suggested = without(&o.suggestions.iter().map(|s| (s.symbol.clone(), s.share_suggested)).collect());
        for s in &mut o.suggestions {
            (s.share_now, s.share_suggested) = (now[&s.symbol], suggested[&s.symbol]);
            s.action = crate::outlook::action(s.share_now, s.share_suggested);
        }
        o.suggestions.retain(|s| !s.symbol.is_empty() || s.share_now + s.share_suggested > 0);
        if part > 0.0 {
            // Its words were written for the other mix: shown as out of date.
            o.basis = String::new();
        }
        o.bank_apart = true;
    }
    for s in v.positioning.simulations.iter_mut().filter(|s| !s.bank_apart) {
        s.shares = without(&s.shares);
        s.bank_apart = true;
    }
}

/// What an outlook and a simulation work with: everything with a price and
/// a kind, and cash at brokers.
pub(crate) fn counted(v: &Vault) -> Vec<Holding> {
    holdings(v).into_iter().filter(|h| h.kind.is_some() && h.priced && h.value > 0.0).collect()
}

/// Each holding's share in hundredths of a percent, adding up to exactly
/// 10000: what rounding leaves goes to the largest remainders.
pub(crate) fn shares(held: &[Holding]) -> BTreeMap<String, u16> {
    held.iter().map(|h| h.symbol.clone()).zip(whole(&held.iter().map(|h| h.value).collect::<Vec<_>>())).collect()
}

fn whole(values: &[f64]) -> Vec<u16> {
    let total: f64 = values.iter().sum();
    if total <= 0.0 {
        return vec![];
    }
    let exact: Vec<f64> = values.iter().map(|x| x / total * 10_000.0).collect();
    let mut out: Vec<u16> = exact.iter().map(|x| x.floor() as u16).collect();
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|a, b| (exact[*b] - exact[*b].floor()).total_cmp(&(exact[*a] - exact[*a].floor())));
    let short = 10_000 - out.iter().map(|x| u32::from(*x)).sum::<u32>();
    for i in order.into_iter().cycle().take(short as usize) {
        out[i] += 1;
    }
    out
}

/// A mark of what is held, that changes with a purchase or sale but not
/// with a price.
pub(crate) fn basis(v: &Vault) -> String {
    let mut units: BTreeMap<String, Decimal> = BTreeMap::new();
    for x in prices::valuations(&v.ledger, &v.prices).into_iter().filter(|x| x.units > Decimal::ZERO) {
        *units.entry(x.symbol).or_default() += x.units;
    }
    let text: String = units.iter().map(|(s, u)| format!("{s}:{};", u.normalize())).collect();
    crate::simulate::fingerprint(&text)
}

pub(crate) fn holdings(v: &Vault) -> Vec<Holding> {
    let mut by_symbol: BTreeMap<String, (Holding, f64)> = BTreeMap::new();
    for x in prices::valuations(&v.ledger, &v.prices) {
        if x.units <= Decimal::ZERO {
            continue;
        }
        let value = to_f64(x.value.unwrap_or(x.cost));
        let name = v.ledger.instruments.get(&x.symbol).and_then(|i| i.name.clone()).unwrap_or_default();
        let own = v.positioning.kinds.get(&x.symbol).cloned();
        let fallback = if x.broker == metal::PHYSICAL {
            Some(if x.symbol == "XAU" { "gold" } else { "commodities" })
        } else if x.crypto {
            Some("crypto")
        } else {
            guess(&x.symbol, &name)
        };
        let currency = x.quote.as_ref().map(|q| q.price.currency.to_string()).or_else(|| v.ledger.instruments.get(&x.symbol).and_then(|i| i.currency.as_ref()).map(|c| c.to_string()));
        let single = fallback.is_none() && company(&name, currency.as_deref()).is_some();
        let fallback = fallback.or_else(|| company(&name, currency.as_deref()));
        let guessed = own.is_none();
        let kind = own.or(fallback.map(str::to_owned));
        let entry = by_symbol.entry(x.symbol.clone()).or_insert_with(|| (Holding { symbol: x.symbol.clone(), name, broker: x.broker.clone(), kind, guessed, single, value: 0.0, priced: true }, 0.0));
        entry.0.value += value;
        entry.0.priced &= x.value.is_some();
        if value > entry.1 {
            entry.1 = value;
            entry.0.broker = x.broker.clone();
        }
    }
    let mut out: Vec<Holding> = by_symbol.into_values().map(|(h, _)| h).collect();
    let (cash, _) = cash(v);
    if cash > 0.0 {
        out.push(Holding { symbol: String::new(), name: String::new(), broker: String::new(), kind: Some("cash".into()), guessed: false, single: false, value: cash, priced: true });
    }
    out.sort_by(|a, b| b.value.total_cmp(&a.value));
    out
}

fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0 + 0.0
}

/// Value-weighted fit of (kind, value) pairs.
fn mix(parts: &[(String, f64)], x: &[f64; 6]) -> f64 {
    let total: f64 = parts.iter().map(|p| p.1).sum();
    if total <= 0.0 {
        return 0.0;
    }
    parts.iter().map(|(k, w)| w / total * fit(k, x)).sum()
}

fn worst(parts: &[(String, f64)]) -> (&'static str, f64) {
    REGIMES.iter().map(|(id, x)| (*id, mix(parts, x))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or(("", 0.0))
}

/// The mix after buying more or selling some of what is held. Purchases are
/// paid from the sales, then from cash at brokers, then from bank accounts,
/// and the rest is new money; what sales leave over goes to cash.
fn attempt(held: &[&Holding], bank: f64, changes: &BTreeMap<String, f64>, x: &[f64; 6]) -> Result<Value> {
    if let Some(symbol) = changes.keys().find(|s| s.is_empty() || !held.iter().any(|h| h.symbol == **s)) {
        return Err(Error::user("positioning.notHeld").arg("symbol", symbol));
    }
    let mut after: Vec<(&str, &str, f64)> = Vec::new();
    let mut net = 0.0;
    let mut cash = 0.0;
    for h in held {
        if h.symbol.is_empty() {
            cash = h.value;
            continue;
        }
        // No more can be sold than is held.
        let change = changes.get(&h.symbol).copied().unwrap_or(0.0).max(-h.value);
        net += change;
        after.push((&h.symbol, h.kind.as_deref().unwrap_or(""), h.value + change));
    }
    let from_cash = net.min(cash);
    let from_bank = (net - from_cash).min(bank);
    after.push(("", "cash", cash - from_cash));
    let parts: Vec<(String, f64)> = after.iter().map(|(_, k, w)| ((*k).to_owned(), *w)).collect();
    let total: f64 = parts.iter().map(|p| p.1).sum();
    Ok(json!({
        "total": round(total),
        "fit": round(mix(&parts, x)),
        "from_cash": round(from_cash),
        "from_bank": round(from_bank),
        "new_money": round(net - from_cash - from_bank),
        "holdings": after.iter().map(|(s, _, w)| json!({ "symbol": s, "value": round(*w), "share": round(if total > 0.0 { w / total * 100.0 } else { 0.0 }) })).collect::<Vec<_>>(),
        "regimes": REGIMES.iter().map(|(id, rx)| json!({ "id": id, "fit": round(mix(&parts, rx)) })).collect::<Vec<_>>(),
        "weakest": worst(&parts).0,
    }))
}

/// The positioning page in one value: the conditions used, each holding's
/// fit, the mix in each regime, and up to two moves of `share` percent.
/// `regime` picks one of the eight instead of today's reading; `given`
/// overrides the levels outright. `changes` are amounts to try more or less
/// of, by symbol: `tried` then has the mix after them, next to today's.
pub fn analyse(v: &Vault, regime: Option<&str>, given: Option<[f64; 6]>, share: f64, changes: &BTreeMap<String, f64>, today: NaiveDate) -> Result<Value> {
    let reading = v.positioning.reading.as_ref();
    let x = match (given, regime) {
        (Some(x), _) => x,
        (None, Some(r)) if r != "now" => REGIMES.iter().find(|(id, _)| *id == r).map(|(_, x)| *x).ok_or_else(|| Error::user("positioning.unknownRegime").arg("regime", r))?,
        _ => reading.map(levels).unwrap_or([0.0; 6]),
    };
    let all = holdings(v);
    let bank = cash(v).1;
    let counted: Vec<&Holding> = all.iter().filter(|h| h.kind.is_some()).collect();
    let parts: Vec<(String, f64)> = counted.iter().map(|h| (h.kind.clone().unwrap_or_default(), h.value)).collect();
    let total: f64 = parts.iter().map(|p| p.1).sum();
    let now = mix(&parts, &x);
    let regimes: Vec<(&str, f64)> = REGIMES.iter().map(|(id, rx)| (*id, mix(&parts, rx))).collect();
    let best = regimes.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|r| r.0);
    let (weak, weak_fit) = worst(&parts);
    let weak_x = REGIMES.iter().find(|r| r.0 == weak).map(|r| r.1).unwrap_or([0.0; 6]);

    let tried = (!changes.is_empty()).then(|| attempt(&counted, bank, changes, &x)).transpose()?;

    // Moves: sell part of one holding, buy one kind.
    let step = if total < 20_000.0 { 100.0 } else { 500.0 };
    let size = ((total * share / 100.0 / step).round() * step).max(step);
    let move_of = |key: &str, sell: &Holding, buy: &str| -> Value {
        let amount = size.min((sell.value / step).floor() * step).max(0.0);
        let mut after = parts.clone();
        if let Some(i) = counted.iter().position(|h| h.symbol == sell.symbol) {
            after[i].1 -= amount;
        }
        after.push((buy.to_owned(), amount));
        let (_, weak_after) = worst(&after);
        // A holding of the bought kind at a broker, to buy more of it.
        let into = counted.iter().filter(|h| h.kind.as_deref() == Some(buy) && !h.single && !h.broker.is_empty() && h.broker != metal::PHYSICAL).max_by(|a, b| a.value.total_cmp(&b.value));
        let broker = if sell.broker.is_empty() || sell.broker == metal::PHYSICAL { counted.iter().find(|h| !h.broker.is_empty() && h.broker != metal::PHYSICAL).map(|h| h.broker.clone()).unwrap_or_default() } else { sell.broker.clone() };
        json!({
            "kind": key,
            "amount": amount,
            "sell": { "symbol": sell.symbol, "name": sell.name, "kind": sell.kind, "broker": sell.broker, "value": round(sell.value) },
            "buy": { "kind": buy, "symbol": into.map(|h| h.symbol.clone()), "name": into.map(|h| h.name.clone()), "broker": into.map(|h| h.broker.clone()).unwrap_or(broker) },
            "fit_now": { "before": round(now), "after": round(mix(&after, &x)) },
            "fit_weakest": { "regime": weak, "before": round(weak_fit), "after": round(weak_after) },
        })
    };
    let mut moves = Vec::new();
    let sellable = |h: &&&Holding| h.value >= step;
    let lowest = |cx: &[f64; 6], skip: &str| counted.iter().filter(sellable).filter(|h| h.kind.as_deref() != Some(skip)).min_by(|a, b| fit(a.kind.as_deref().unwrap_or(""), cx).total_cmp(&fit(b.kind.as_deref().unwrap_or(""), cx))).copied();
    let mut lean_buy = "";
    if total > 0.0 {
        let top = KINDS.iter().max_by(|a, b| fit(a.0, &x).total_cmp(&fit(b.0, &x))).map(|k| k.0).unwrap_or("cash");
        if let Some(sell) = lowest(&x, top)
            && fit(top, &x) > fit(sell.kind.as_deref().unwrap_or(""), &x) + 0.5
        {
            lean_buy = top;
            moves.push(move_of("lean", sell, top));
        }
        let held: Vec<&str> = counted.iter().filter_map(|h| h.kind.as_deref()).collect();
        let cover = KINDS.iter().filter(|k| k.0 != lean_buy && !held.contains(&k.0)).max_by(|a, b| fit(a.0, &weak_x).total_cmp(&fit(b.0, &weak_x))).map(|k| k.0);
        if let Some(buy) = cover
            && let Some(sell) = lowest(&weak_x, buy)
            && fit(buy, &weak_x) > fit(sell.kind.as_deref().unwrap_or(""), &weak_x) + 0.5
        {
            moves.push(move_of("cover", sell, buy));
        }
    }

    let reading_out = reading.map(|r| {
        let age = (today - r.date).num_days();
        json!({ "date": r.date, "age_days": age, "stale": age > STALE_DAYS, "by": r.by, "levels": levels(r).map(round), "notes": r.notes })
    });
    let left_out: Vec<Value> = private::valuations(v).into_iter().filter(|p| p.open).map(|p| json!({ "name": p.holding.name, "value": round(to_f64(p.value.unwrap_or(p.cost))) })).collect();
    Ok(json!({
        "forces": FORCES,
        "levels": x.map(round),
        "regime": regime.unwrap_or("now"),
        "reading": reading_out,
        "stale_after_days": STALE_DAYS,
        "total": round(total),
        "fit": round(now),
        "holdings": counted.iter().map(|h| json!({ "symbol": h.symbol, "name": h.name, "broker": h.broker, "kind": h.kind, "guessed": h.guessed, "value": round(h.value), "share": round(if total > 0.0 { h.value / total * 100.0 } else { 0.0 }), "fit": round(fit(h.kind.as_deref().unwrap_or(""), &x)) })).collect::<Vec<_>>(),
        "unclassified": all.iter().filter(|h| h.kind.is_none()).map(|h| json!({ "symbol": h.symbol, "name": h.name, "value": round(h.value) })).collect::<Vec<_>>(),
        "left_out": left_out,
        "bank": round(bank),
        "regimes": regimes.iter().map(|(id, f)| json!({ "id": id, "fit": round(*f), "levels": REGIMES.iter().find(|r| r.0 == *id).map(|r| r.1) })).collect::<Vec<_>>(),
        "best": best,
        "weakest": weak,
        "moves": moves,
        "step": step,
        "tried": tried,
        "kinds": KINDS.iter().map(|k| k.0).collect::<Vec<_>>(),
        "note": "Fit is a rule of thumb from -3 (poor) to +3 (strong): each kind's sensitivity to the six forces times the conditions, plus a small long-run return term; the mix is weighted by value. Sensitivities are judgement, not fitted to data, and ignore valuations. Private holdings are left out, and so is money in bank accounts (`bank`): it is a reserve, not a position.",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_common_funds() {
        assert_eq!(guess("VWCE", ""), Some("world_stocks"));
        assert_eq!(guess("XYZ", "Xtrackers II Eurozone Government Bond UCITS ETF"), Some("gov_bonds"));
        assert_eq!(guess("ABC", "iShares $ Treasury Bond 1-3yr"), Some("short_bonds"));
        assert_eq!(guess("ABC", "Physical Gold ETC"), Some("gold"));
        assert_eq!(guess("ABC", "Some company plc"), None);
        assert_eq!(company("Microsoft Corp.", Some("USD")), Some("us_stocks"));
        assert_eq!(company("Novo Nordisk A/S", Some("DKK")), Some("europe_stocks"));
        assert_eq!(company("Vanguard FTSE All-World", Some("EUR")), None);
    }

    #[test]
    fn tried_changes_show_the_mix_after_and_who_pays() {
        let day = NaiveDate::from_ymd_opt(2026, 10, 25).unwrap();
        let v = crate::example::vault(day, "en").unwrap();
        let run = |c: &[(&str, f64)]| analyse(&v, Some("recession"), None, 5.0, &c.iter().map(|(s, a)| ((*s).to_owned(), *a)).collect(), day);
        let of = |list: &Value, symbol: &str| list.as_array().unwrap().iter().find(|h| h["symbol"] == symbol).map(|h| h["value"].as_f64().unwrap()).unwrap();
        let now = run(&[]).unwrap();
        assert!(now["tried"].is_null());
        let (total, cash, vwce) = (now["total"].as_f64().unwrap(), of(&now["holdings"], ""), of(&now["holdings"], "VWCE"));

        // A sale goes to cash: the same money, a better fit in a recession.
        let t = run(&[("VWCE", -1000.0)]).unwrap()["tried"].clone();
        assert!((of(&t["holdings"], "VWCE") - (vwce - 1000.0)).abs() < 0.02);
        assert!((of(&t["holdings"], "") - (cash + 1000.0)).abs() < 0.02);
        assert!((t["total"].as_f64().unwrap() - total).abs() < 0.02);
        assert_eq!(t["from_cash"], -1000.0);
        assert!(t["fit"].as_f64() > now["fit"].as_f64());

        // More than the cash at brokers comes from the bank, then from new money.
        let bank = now["bank"].as_f64().unwrap();
        assert!(bank > 1000.0);
        let t = run(&[("VWCE", cash + 500.0)]).unwrap()["tried"].clone();
        assert_eq!((of(&t["holdings"], ""), t["from_bank"].as_f64(), t["new_money"].as_f64()), (0.0, Some(500.0), Some(0.0)));
        let t = run(&[("VWCE", cash + bank + 500.0)]).unwrap()["tried"].clone();
        assert_eq!(of(&t["holdings"], ""), 0.0);
        assert!((t["new_money"].as_f64().unwrap() - 500.0).abs() < 0.02);
        assert!((t["total"].as_f64().unwrap() - total - bank - 500.0).abs() < 0.02);

        // No more can be sold than is held, and only what is held can change.
        let t = run(&[("VWCE", -1e9)]).unwrap()["tried"].clone();
        assert_eq!(of(&t["holdings"], "VWCE"), 0.0);
        assert!((t["total"].as_f64().unwrap() - total).abs() < 0.02);
        assert!(run(&[("NOPE", 1.0)]).is_err());
    }

    #[test]
    fn money_in_bank_accounts_does_not_move_the_mix() {
        let day = NaiveDate::from_ymd_opt(2026, 10, 25).unwrap();
        let mut v = crate::example::vault(day, "en").unwrap();
        let all = crate::whatif::starting_point(&v.ledger, &v.prices).0;
        let (brokers, bank) = cash(&v);
        assert!(bank > 0.0 && (brokers + bank - all).abs() < 0.01);
        let run = |v: &Vault| analyse(v, Some("recession"), None, 5.0, &BTreeMap::new(), day).unwrap();
        let before = run(&v);
        let account = crate::bank::NewAccount {
            name: "More".into(), currency: v.ledger.base_currency.clone(),
            balance: crate::bank::BalanceInput { entry_id: "more".into(), date: day, balance: Decimal::from(500_000), fx_rate: None },
        };
        crate::bank::add(&mut v, &account).unwrap();
        let after = run(&v);
        assert!((after["bank"].as_f64().unwrap() - before["bank"].as_f64().unwrap() - 500_000.0).abs() < 0.02);
        for key in ["total", "fit", "holdings", "regimes", "weakest", "moves"] {
            assert_eq!(before[key], after[key], "{key}");
        }
    }

    #[test]
    fn stocks_fit_goldilocks_and_bonds_fit_recessions() {
        let g = REGIMES[0].1;
        let r = REGIMES[3].1;
        assert!(fit("world_stocks", &g) > fit("gov_bonds", &g));
        assert!(fit("gov_bonds", &r) > fit("world_stocks", &r));
    }
}
