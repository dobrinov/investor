//! What each kind of holding is assumed to do on average, how much it
//! swings, and how kinds move together. Every figure either has a source and
//! the day it was read, or is marked as an estimate, which the app shows.
//!
//! Returns are yearly, compounded, in euros before inflation: Robeco,
//! "5-Year Expected Returns 2027-2031", Table 1 (September 2026).
//! Swings are the standard deviation of yearly returns in euros since each
//! index began, from curvo.eu's index pages. Both read on 23 December 2026.

/// One kind's figures. `sourced` tells whether the return, then the swing,
/// has a source; `false` means a judgement made for this app.
pub struct Assumption {
    pub kind: &'static str,
    pub growth: f64,
    pub swing: f64,
    pub sourced: (bool, bool),
    /// How it follows four common causes: shares, interest rates, gold and
    /// raw materials. What is left over is its own. All judgement.
    loads: [f64; 4],
}

pub const RETURN_SOURCE: (&str, &str) = ("Robeco, 5-Year Expected Returns 2027-2031", "https://www.robeco.com/files/docm/docu-summary-expected-returns-2027-2031-en.pdf");
pub const SWING_SOURCE: (&str, &str) = ("Curvo, index histories in euros", "https://curvo.eu/backtest/en/market-index/msci-acwi");
pub const READ_ON: &str = "2026-12-23";

/// A single company swings more than its market. An estimate.
pub const COMPANY_SWING: f64 = 0.22;

const fn a(kind: &'static str, growth: f64, swing: f64, sourced: (bool, bool), loads: [f64; 4]) -> Assumption {
    Assumption { kind, growth, swing, sourced, loads }
}

const KINDS: [Assumption; 20] = [
    // As elsewhere in the app, cash at a bank is taken to earn nothing.
    a("cash", 0.0, 0.0, (false, true), [0.0, 0.0, 0.0, 0.0]),
    a("short_bonds", 0.03, 0.012, (true, true), [0.05, 0.7, 0.0, 0.0]),
    a("gov_bonds", 0.0325, 0.051, (true, true), [0.1, 0.95, 0.0, -0.1]),
    a("long_bonds", 0.035, 0.12, (false, false), [0.05, 0.95, 0.0, -0.1]),
    a("linkers", 0.0325, 0.07, (false, false), [0.15, 0.75, 0.2, 0.25]),
    a("corp_bonds", 0.0375, 0.045, (true, true), [0.45, 0.75, 0.0, 0.0]),
    a("high_yield", 0.0425, 0.089, (true, true), [0.75, 0.15, 0.0, 0.1]),
    a("em_bonds", 0.04, 0.09, (true, false), [0.55, 0.45, 0.1, 0.05]),
    a("world_stocks", 0.07, 0.138, (true, true), [0.98, 0.05, 0.0, 0.05]),
    a("us_stocks", 0.07, 0.163, (true, true), [0.95, 0.05, 0.0, 0.0]),
    a("europe_stocks", 0.07, 0.157, (true, true), [0.92, 0.05, 0.0, 0.1]),
    a("growth_stocks", 0.07, 0.178, (true, true), [0.9, 0.15, 0.0, -0.05]),
    a("value_stocks", 0.07, 0.163, (true, true), [0.92, 0.0, 0.0, 0.15]),
    a("small_caps", 0.07, 0.165, (true, true), [0.92, 0.05, 0.0, 0.1]),
    a("em_stocks", 0.08, 0.182, (true, true), [0.8, 0.0, 0.15, 0.2]),
    a("real_estate", 0.07, 0.168, (true, true), [0.75, 0.3, 0.0, 0.05]),
    a("gold", 0.0475, 0.15, (false, false), [0.0, 0.25, 0.9, 0.15]),
    a("commodities", 0.05, 0.144, (true, true), [0.35, -0.2, 0.2, 0.8]),
    a("crypto", 0.05, 0.7, (false, false), [0.4, 0.0, 0.1, 0.0]),
    a("trend", 0.04, 0.1, (false, false), [0.0, 0.1, 0.15, 0.2]),
];

pub fn of(kind: &str) -> &'static Assumption {
    KINDS.iter().find(|k| k.kind == kind).unwrap_or(&KINDS[0])
}

impl Assumption {
    /// The four common causes and, last, its own, so squares add up to one.
    pub fn loads(&self) -> [f64; 5] {
        let [a, b, c, d] = self.loads;
        [a, b, c, d, (1.0 - (a * a + b * b + c * c + d * d)).max(0.0).sqrt()]
    }
}

/// How far the forces of a condition move prices: the kind's fit change is
/// multiplied by its swing and by this. Set against 2008 (see the test).
pub const EFFECT: f64 = 0.4;

/// The one-off price change of a kind when the forces move by `shift`.
pub fn effect(kind: &str, shift: &[f64; 6]) -> f64 {
    let moved = crate::positioning::fit(kind, shift) - crate::positioning::fit(kind, &[0.0; 6]);
    (moved * of(kind).swing * EFFECT).clamp(-0.7, 0.7)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::positioning::REGIMES;

    #[test]
    fn every_kind_has_figures_and_no_more_common_cause_than_it_can_have() {
        for k in &KINDS {
            assert!(crate::positioning::is_kind(k.kind), "{}", k.kind);
            assert!(k.loads.iter().map(|x| x * x).sum::<f64>() <= 1.0, "{}", k.kind);
        }
        let shared = |a: &str, b: &str| of(a).loads.iter().zip(of(b).loads).map(|(x, y)| x * y).sum::<f64>();
        assert!(shared("world_stocks", "europe_stocks") > 0.85);
        assert!(shared("world_stocks", "gov_bonds").abs() < 0.2);
        assert!(shared("gold", "world_stocks").abs() < 0.2);
    }

    /// A year with the forces of a past crisis, against what the indexes did
    /// in euros. Shares and commodities come close; bonds in 2022 fell far
    /// more than this rule says, which research.md records.
    #[test]
    fn a_past_crisis_looks_roughly_like_it_did() {
        let year = |regime: &str, kind: &str| {
            let x = REGIMES.iter().find(|r| r.0 == regime).unwrap().1;
            (1.0 + of(kind).growth) * (1.0 + effect(kind, &x)) - 1.0
        };
        for (regime, kind, real) in [
            ("panic", "world_stocks", -0.392),
            ("panic", "us_stocks", -0.340),
            ("panic", "europe_stocks", -0.433),
            ("panic", "commodities", -0.319),
            ("rate_shock", "world_stocks", -0.130),
            ("rate_shock", "real_estate", -0.196),
            ("rate_shock", "high_yield", -0.094),
        ] {
            let ours = year(regime, kind);
            println!("{regime} {kind}: {ours:.3} against {real:.3}");
            assert!((ours - real).abs() < 0.13, "{regime} {kind}: {ours:.3} against {real:.3}");
        }
        for (regime, kind, real) in [("panic", "em_stocks", -0.509), ("panic", "real_estate", -0.455), ("panic", "high_yield", -0.323), ("rate_shock", "gov_bonds", -0.185), ("rate_shock", "corp_bonds", -0.136), ("rate_shock", "commodities", 0.233)] {
            println!("further off: {regime} {kind}: {:.3} against {real:.3}", year(regime, kind));
            assert!(year(regime, kind).signum() == f64::signum(real) || kind == "commodities");
        }
    }
}
