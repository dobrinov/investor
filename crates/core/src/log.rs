//! The prediction log: plain text beside the file, one JSON object a line,
//! only ever added to. It records how Claude reached each prediction and
//! suggestion so it can be judged later. The core turns entries into lines
//! and back; the desktop app writes them.

use chrono::{Months, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::assistant::Env;
use crate::outlook::{Finding, Outlook, View};
use crate::positioning;
use crate::vault::Vault;

const VERSION: u32 = 1;
/// Fewer settled predictions than this say more about luck.
pub const ENOUGH: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogSettings {
    pub on: bool,
    pub simulations: bool,
    pub talks: bool,
    pub amounts: bool,
}

impl Default for LogSettings {
    fn default() -> Self {
        Self { on: false, simulations: true, talks: false, amounts: false }
    }
}

impl LogSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// One line. What is not known here is kept in `rest`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    #[serde(default)]
    pub v: u32,
    pub id: String,
    pub kind: String,
    /// UTC time, e.g. `2027-01-02T09:14:00Z`.
    pub made: String,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

/// Hundredths of a percent as people read them.
fn pc(bp: i32) -> Value {
    if bp % 100 == 0 { json!(bp / 100) } else { json!(f64::from(bp) / 100.0) }
}

fn reasoning(view: &View, findings: &[Finding]) -> Map<String, Value> {
    let cited: Vec<&String> = view.steps.iter().flat_map(|s| &s.findings).collect();
    let mut steps: Vec<Value> = view.steps.iter().map(|s| json!({ "why": s.why, "points": pc(s.points), "findings": s.findings })).collect();
    if view.little_data != 0 {
        steps.push(json!({ "why": "little data", "points": pc(view.little_data) }));
    }
    let out = json!({
        "question": view.question, "start": pc(view.start), "start_from_record": view.from_record, "start_why": view.start_why, "years_of_record": view.years.normalize().to_string().parse::<f64>().unwrap_or(0.0),
        "adjustments": steps, "chance": pc(view.chance),
        "read": findings.iter().filter(|f| cited.contains(&&f.id)).map(|f| json!({ "id": f.id, "text": f.text, "url": f.url, "read_on": f.read_on })).collect::<Vec<_>>(),
    });
    out.as_object().cloned().unwrap_or_default()
}

/// What Claude was told about the holdings.
fn knew(v: &Vault, o: &Outlook) -> Value {
    let mut out = json!({ "horizon_years": o.horizon_years, "shares": o.suggestions.iter().filter(|s| !s.new).map(|s| (s.symbol.clone(), pc(i32::from(s.share_now)))).collect::<Map<_, _>>(), "held_since": o.suggestions.iter().filter_map(|s| Some((s.symbol.clone(), json!(s.held_since?)))).collect::<Map<_, _>>() });
    if v.positioning.log.amounts {
        // Added by the app; Claude was not sent them.
        out["amounts"] = positioning::counted(v).iter().map(|h| (h.symbol.clone(), json!((h.value * 100.0).round() / 100.0))).collect::<Map<_, _>>().into();
        out["currency"] = json!(v.ledger.base_currency.to_string());
    }
    out
}

/// The lines an event adds: none when the log, or that kind, is off.
/// `args`: `event` with its own fields, `now` (UTC time) and `model`.
pub fn lines(v: &Vault, args: &Value, env: &Env) -> Vec<String> {
    let on = &v.positioning.log;
    let event = args.get("event").and_then(Value::as_str).unwrap_or("");
    let wanted = match event {
        "simulation" => on.simulations,
        "talk" => on.talks,
        _ => true,
    };
    if !on.on || !wanted {
        return vec![];
    }
    let now = args.get("now").and_then(Value::as_str).map_or_else(|| format!("{}T00:00:00Z", env.today), str::to_owned);
    let model = args.get("model").and_then(Value::as_str).unwrap_or("Claude Code");
    let version = v.positioning.instructions.iter().find(|i| i.active).map_or(0, |i| i.number);
    let mark = format!("{}+{version}", env!("CARGO_PKG_VERSION"));
    let line = |id: String, kind: &str, mark: &str, more: Map<String, Value>| {
        let mut m = Map::new();
        for (k, x) in [("v", json!(VERSION)), ("id", json!(id)), ("kind", json!(kind)), ("made", json!(now)), ("app", json!(env!("CARGO_PKG_VERSION"))), ("model", json!(model)), ("instructions", json!(mark))] {
            m.insert(k.into(), x);
        }
        m.extend(more);
        Value::Object(m).to_string()
    };
    let given = |keys: &[&str]| -> Map<String, Value> { keys.iter().filter_map(|k| Some(((*k).to_owned(), args.get(*k)?.clone()))).collect() };
    let object = |x: Value| x.as_object().cloned().unwrap_or_default();
    match event {
        "outlook" => {
            let Some(o) = &v.positioning.outlook else { return vec![] };
            let knew = knew(v, o);
            let year = o.made.checked_add_months(Months::new(12)).unwrap_or(o.made);
            let mut out = vec![line(o.id.clone(), "outlook", &o.instructions, object(json!({ "verdict": o.verdict, "reason": o.reason, "knew": knew, "findings": o.findings, "ahead": { "short": o.ahead_short, "long": o.ahead_long }, "changes": o.changes, "dates": o.dates, "drivers": o.drivers })))];
            for p in &o.predictions {
                let mut m = reasoning(&p.view, &o.findings);
                m.extend(object(json!({ "outlook": o.id, "settles": p.settles, "rule": p.rule, "price_test": p.price_test, "symbols": p.symbols, "against": p.against, "change_mind": p.change_mind, "knew": knew })));
                out.push(line(p.id.clone(), "prediction", &o.instructions, m));
            }
            for (n, s) in o.suggestions.iter().enumerate() {
                let id = format!("{}-s{:02}", o.id, n + 1);
                out.push(line(id.clone(), "suggestion", &o.instructions, object(json!({ "outlook": o.id, "symbol": s.symbol, "share_now": pc(i32::from(s.share_now)), "share_suggested": pc(i32::from(s.share_suggested)), "aim": s.aim.map(|a| pc(i32::from(a))), "action": s.action, "cost": s.cost.map(|c| pc(i32::from(c))), "why": s.why, "with_others": s.with_others, "short": format!("{id}-short"), "long": format!("{id}-long") }))));
                for (view, name) in [(&s.short, "short"), (&s.long, "long")] {
                    let Some(view) = view else { continue };
                    let mut m = reasoning(view, &o.findings);
                    m.extend(object(json!({ "outlook": o.id, "suggestion": id, "symbols": [s.symbol], "knew": knew })));
                    // A year's view on a holding settles from its price;
                    // longer ones are recorded but not scored.
                    if name == "short" {
                        m.extend(object(json!({ "settles": year, "rule": format!("The price of {} on {year} is higher than on {}, from the prices in the file.", s.symbol, o.made), "price_test": { "symbol": s.symbol } })));
                    } else {
                        m.insert("scored".into(), json!(false));
                    }
                    out.push(line(format!("{id}-{name}"), "prediction", &o.instructions, m));
                }
            }
            out
        }
        "simulation" => {
            let id = args.get("id").and_then(Value::as_str).unwrap_or("");
            crate::outlook::simulation_for_log(v, id, env).map(|m| vec![line(format!("{id}-{}", env.stamp), "simulation", &mark, object(m))]).unwrap_or_default()
        }
        "talk" => vec![line(format!("t-{}", env.stamp), "talk", &mark, given(&["about", "question", "answer", "url"]))],
        "accepted" => vec![line(format!("a-{}", env.stamp), "accepted", &mark, given(&["outlook", "symbols", "plan"]))],
        "outcome" => vec![line(format!("e-{}", env.stamp), "outcome", &mark, given(&["prediction", "result", "evidence", "url", "review"]))],
        "instructions" => vec![line(format!("i-{}", env.stamp), "instructions", &mark, given(&["number", "text", "why", "entries"]))],
        _ => vec![],
    }
}

/// Reads a log: the entries, and how many lines could not be read.
pub fn read(text: &str) -> (Vec<Entry>, usize) {
    let mut skipped = 0;
    let entries = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| {
            let e = serde_json::from_str::<Entry>(l).ok();
            skipped += usize::from(e.is_none());
            e
        })
        .collect();
    (entries, skipped)
}

/// A prediction's result; a later outcome replaces an earlier one.
fn result<'a>(entries: &'a [Entry], id: &str) -> Option<&'a str> {
    entries.iter().rev().filter(|e| e.kind == "outcome").find(|e| e.rest.get("prediction").and_then(Value::as_str) == Some(id))?.rest.get("result")?.as_str()
}

/// How the predictions did, and which are ready to settle.
pub fn track_record(entries: &[Entry], today: NaiveDate) -> Value {
    struct Settled {
        chance: f64,
        history: f64,
        came: f64,
    }
    let scored = |e: &&Entry| e.kind == "prediction" && e.rest.get("scored") != Some(&json!(false));
    let mut settled = Vec::new();
    let mut due = Vec::new();
    let mut states = Map::new();
    for e in entries.iter().filter(scored) {
        let settles = e.rest.get("settles").and_then(Value::as_str).and_then(|d| d.parse::<NaiveDate>().ok());
        let state = match result(entries, &e.id) {
            Some(r @ ("yes" | "no")) => {
                let n = |k: &str| e.rest.get(k).and_then(Value::as_f64).map(|x| x / 100.0);
                if let Some(chance) = n("chance") {
                    settled.push(Settled { chance, history: n("start").unwrap_or(0.5), came: f64::from(u8::from(r == "yes")) });
                }
                r
            }
            Some(_) => "void",
            None if settles.is_some_and(|d| d <= today) => {
                due.push(e.id.clone());
                "due"
            }
            None => "open",
        };
        states.insert(e.id.clone(), json!(state));
    }
    let n = settled.len();
    let round = |x: f64| (x * 100.0).round() / 100.0;
    let miss = |of: &dyn Fn(&Settled) -> f64| round(settled.iter().map(|s| (of(s) - s.came).powi(2)).sum::<f64>() / n as f64);
    // A chance under even is read as the opposite question.
    let sure = |s: &Settled| if s.chance < 0.5 { (1.0 - s.chance, 1.0 - s.came) } else { (s.chance, s.came) };
    let groups: Vec<Value> = [(0.5, 0.6), (0.6, 0.7), (0.7, 0.8), (0.8, 0.9), (0.9, 1.01)]
        .iter()
        .map(|(from, to)| {
            let mine: Vec<(f64, f64)> = settled.iter().map(&sure).filter(|(c, _)| *c >= *from - 1e-9 && *c < *to - 1e-9).collect();
            json!({ "from": (from * 100.0_f64).round(), "count": mine.len(), "expected": (mine.iter().map(|m| m.0).sum::<f64>() * 10.0).round() / 10.0, "came_true": mine.iter().map(|m| m.1).sum::<f64>() })
        })
        .collect();
    json!({
        "settled": n, "enough": ENOUGH, "due": due, "states": states,
        "score": (n >= ENOUGH).then(|| json!({
            "claude": miss(&|s| s.chance), "history": miss(&|s| s.history), "even": 0.25,
            "right": settled.iter().map(|s| sure(s).1).sum::<f64>(), "expected": (settled.iter().map(|s| sure(s).0).sum::<f64>() * 10.0).round() / 10.0, "groups": groups,
        })),
    })
}

/// Settled predictions with their reasoning, without amounts, shares,
/// conversations or typed text, for Claude to learn from.
pub fn for_learning(entries: &[Entry]) -> Vec<Value> {
    let keep = ["question", "rule", "settles", "start", "start_from_record", "start_why", "years_of_record", "adjustments", "chance", "against", "change_mind"];
    let all: Vec<Value> = entries
        .iter()
        .filter(|e| e.kind == "prediction")
        .filter_map(|e| {
            let r = result(entries, &e.id).filter(|r| ["yes", "no"].contains(r))?;
            let mut m: Map<String, Value> = keep.iter().filter_map(|k| Some(((*k).to_owned(), e.rest.get(*k)?.clone()))).collect();
            m.insert("id".into(), json!(e.id));
            m.insert("came_true".into(), json!(r == "yes"));
            Some(Value::Object(m))
        })
        .collect();
    all[all.len().saturating_sub(100)..].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(id: &str, chance: f64, settles: &str) -> String {
        json!({ "v": 1, "id": id, "kind": "prediction", "made": "2026-01-02T09:00:00Z", "question": "Q?", "start": 60, "chance": chance, "settles": settles, "knew": { "shares": { "VWCE": 40 }, "amounts": { "VWCE": 1234.5 } } }).to_string()
    }
    fn end(id: &str, result: &str) -> String {
        json!({ "v": 1, "id": format!("e-{id}"), "kind": "outcome", "made": "2026-06-02T09:00:00Z", "prediction": id, "result": result }).to_string()
    }

    #[test]
    fn damaged_lines_are_counted_and_unknown_kinds_kept() {
        let text = format!("{}\n{{\"half\n\n{}\n", line("p1", 70.0, "2026-06-01"), json!({ "id": "x", "kind": "later-idea", "made": "2027-01-01", "new": 1 }));
        let (entries, skipped) = read(&text);
        assert_eq!((entries.len(), skipped), (2, 1));
        assert_eq!(entries[1].rest["new"], 1);
    }

    #[test]
    fn a_record_needs_ten_settled_predictions_and_groups_them() {
        let today = NaiveDate::from_ymd_opt(2026, 7, 1).unwrap();
        let mut text = String::new();
        for i in 0..9 {
            text += &format!("{}\n{}\n", line(&format!("p{i}"), if i < 5 { 72.0 } else { 28.0 }, "2026-06-01"), end(&format!("p{i}"), if i < 4 { "yes" } else { "no" }));
        }
        text += &format!("{}\n{}\n", line("due", 55.0, "2026-06-30"), line("open", 55.0, "2026-12-30"));
        let r = track_record(&read(&text).0, today);
        assert_eq!((r["settled"].as_u64(), &r["score"]), (Some(9), &Value::Null), "no score under 10 settled");
        assert_eq!(r["due"], json!(["due"]));
        // Later outcomes win: first void, then settled.
        text += &format!("{}\n{}\n", end("due", "void"), end("due", "yes"));
        let r = track_record(&read(&text).0, today);
        let s = &r["score"];
        // 28% and no counts as 72% and right: eight of nine, plus one at 55%.
        assert_eq!((s["right"].as_f64(), s["groups"][2]["count"].as_u64(), s["groups"][2]["came_true"].as_f64()), (Some(9.0), Some(9), Some(8.0)));
        assert!(s["claude"].as_f64() < s["history"].as_f64());
        let learn = json!(for_learning(&read(&text).0)).to_string();
        assert!(learn.contains("came_true") && !learn.contains("shares") && !learn.contains("1234.5"));
    }

    #[test]
    fn nothing_is_written_when_off_and_no_amounts_unless_on() {
        let today = NaiveDate::from_ymd_opt(2026, 10, 25).unwrap();
        let mut v = crate::example::vault(today, "en").unwrap();
        let env = Env { today, stamp: "1".into(), pack: &|_, _| None };
        let event = json!({ "event": "accepted", "symbols": ["VWCE"] });
        assert!(lines(&v, &event, &env).is_empty());
        v.positioning.log.on = true;
        assert_eq!(lines(&v, &event, &env).len(), 1);
        assert!(lines(&v, &json!({ "event": "talk", "question": "Q" }), &env).is_empty(), "conversations start off");
        let o = Outlook { id: "o".into(), made: today, scenarios: vec![], horizon_years: 10, verdict: "V".into(), reason: "R".into(), parts: 1, findings: vec![], suggestions: vec![], dates: vec![], predictions: vec![], notes: vec![], bank_idea: None, bank_apart: true, ahead_short: None, ahead_long: None, drivers: vec![], changes: vec![], since: None, talks: vec![], basis: String::new(), instructions: "0+0".into() };
        assert!(knew(&v, &o).get("amounts").is_none());
        v.positioning.log.amounts = true;
        assert!(knew(&v, &o)["amounts"]["VWCE"].as_f64().unwrap() > 0.0);
    }
}
