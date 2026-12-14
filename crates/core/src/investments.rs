//! Investment plans: what the person means to buy or sell, as a series of
//! trades they place over time. Each trade is ticked off once it is placed,
//! usually with the journal entry that records it, and the plan is marked
//! done when they are finished. Everything stays editable, because prices
//! and minds change between planning and buying.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::trade::Side;
use crate::{Currency, Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Investment {
    pub id: String,
    pub name: String,
    /// Why, and anything to keep in mind.
    #[serde(default)]
    pub note: String,
    pub created: NaiveDate,
    /// When it was marked done; none while it is open.
    #[serde(default)]
    pub done: Option<NaiveDate>,
    #[serde(default)]
    pub steps: Vec<Step>,
}

/// One planned trade. Units or an amount, or both; the price is what was
/// expected when planning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub id: String,
    pub side: Side,
    pub broker: String,
    pub symbol: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub isin: Option<String>,
    #[serde(default)]
    pub units: Option<Decimal>,
    #[serde(default)]
    pub amount: Option<Decimal>,
    #[serde(default)]
    pub currency: Option<Currency>,
    #[serde(default)]
    pub price: Option<Decimal>,
    /// When it is meant to happen.
    #[serde(default)]
    pub when: Option<NaiveDate>,
    #[serde(default)]
    pub note: String,
    /// Placed (ticked off).
    #[serde(default)]
    pub checked: bool,
    /// The journal entry that records it, once recorded.
    #[serde(default)]
    pub entry: Option<String>,
}

fn invalid(detail: String) -> Error {
    Error::user("investment.invalid").arg("detail", detail)
}

/// Checks a plan and fills in what can be worked out: step ids, upper-case
/// symbols, and that a recorded step is ticked off.
pub fn tidy(mut plan: Investment, entries: &[&str]) -> Result<Investment> {
    plan.name = plan.name.trim().to_owned();
    if plan.name.is_empty() {
        return Err(invalid("a plan needs a name".into()));
    }
    let mut n = plan.steps.iter().filter_map(|s| s.id.rsplit('-').next()?.parse::<u32>().ok()).max().unwrap_or(0);
    let mut seen = Vec::new();
    for step in &mut plan.steps {
        step.symbol = step.symbol.trim().to_uppercase();
        step.broker = step.broker.trim().to_owned();
        if step.symbol.is_empty() || step.broker.is_empty() {
            return Err(invalid("every trade needs a broker and a symbol".into()));
        }
        for (what, v) in [("units", step.units), ("amount", step.amount), ("price", step.price)] {
            if v.is_some_and(|v| v <= Decimal::ZERO) {
                return Err(invalid(format!("{what} of {} must be more than zero", step.symbol)));
            }
        }
        if step.id.trim().is_empty() || seen.contains(&step.id) {
            n += 1;
            step.id = format!("{}-{n}", plan.id);
        }
        seen.push(step.id.clone());
        if let Some(e) = &step.entry {
            if !entries.contains(&e.as_str()) {
                return Err(invalid(format!("there is no journal entry {e}")));
            }
            step.checked = true;
        }
    }
    Ok(plan)
}

/// Puts a plan in the list, replacing the one with the same id.
pub fn save(list: &mut Vec<Investment>, plan: Investment) {
    match list.iter_mut().find(|p| p.id == plan.id) {
        Some(old) => *old = plan,
        None => list.push(plan),
    }
}

/// Ticks off a step, with the entry that records it.
pub fn check(list: &mut [Investment], plan: &str, step: &str, entry: Option<&str>) -> Result<()> {
    let p = list.iter_mut().find(|p| p.id == plan).ok_or_else(|| invalid(format!("no plan {plan}")))?;
    let s = p.steps.iter_mut().find(|s| s.id == step).ok_or_else(|| invalid(format!("{plan} has no trade {step}")))?;
    s.checked = true;
    if let Some(e) = entry {
        s.entry = Some(e.to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(id: &str) -> Step {
        Step { id: id.into(), side: Side::Buy, broker: "IBKR".into(), symbol: " vwce ".into(), name: None, isin: None, units: None, amount: Some(Decimal::from(500)), currency: None, price: None, when: None, note: String::new(), checked: false, entry: None }
    }

    fn plan(steps: Vec<Step>) -> Investment {
        Investment { id: "inv-1".into(), name: " Start ".into(), note: String::new(), created: NaiveDate::from_ymd_opt(2026, 12, 14).unwrap(), done: None, steps }
    }

    #[test]
    fn a_plan_gets_its_ids_and_checks_recorded_steps() {
        let mut recorded = step("");
        recorded.entry = Some("JE-00001".into());
        let p = tidy(plan(vec![step(""), step("inv-1-1"), recorded]), &["JE-00001"]).unwrap();
        assert_eq!(p.name, "Start");
        let ids: Vec<_> = p.steps.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["inv-1-2", "inv-1-1", "inv-1-3"], "new ids never clash with kept ones");
        assert_eq!(p.steps[0].symbol, "VWCE");
        assert!(p.steps[2].checked);
    }

    #[test]
    fn nonsense_is_refused() {
        assert!(tidy(Investment { name: " ".into(), ..plan(vec![]) }, &[]).is_err());
        let mut bad = step("");
        bad.units = Some(Decimal::ZERO);
        assert!(tidy(plan(vec![bad]), &[]).is_err());
        let mut ghost = step("");
        ghost.entry = Some("JE-9".into());
        assert!(tidy(plan(vec![ghost]), &[]).is_err());
    }

    #[test]
    fn steps_are_ticked_off_and_plans_replaced() {
        let mut list = vec![tidy(plan(vec![step("")]), &[]).unwrap()];
        check(&mut list, "inv-1", "inv-1-1", Some("JE-00002")).unwrap();
        assert!(list[0].steps[0].checked);
        assert!(check(&mut list, "inv-1", "nope", None).is_err());
        let mut renamed = list[0].clone();
        renamed.name = "Renamed".into();
        save(&mut list, renamed);
        assert_eq!((list.len(), list[0].name.as_str()), (1, "Renamed"));
    }
}
