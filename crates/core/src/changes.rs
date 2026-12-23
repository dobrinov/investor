//! How the price of each holding moved over a period, from the prices and
//! exchange rates kept in the book.
//!
//! The change is always between two kept prices, and their dates go with it:
//! prices are only as frequent as statements, trades and updates made them.
//! Nothing here says why a price moved; that comes from the person or from a
//! model that reads the web.

use std::collections::BTreeMap;

use chrono::{Duration, NaiveDate};
use rust_decimal::Decimal;
use serde_json::{Value, json};

use crate::plan::to_f64;
use crate::prices::{self, FxQuote, Quote};
use crate::vault::Vault;

/// A rate further than this from the price's day says nothing about that day.
const RATE_DAYS: i64 = 7;

fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0 + 0.0
}

/// The latest price, and the kept price nearest to `start` before it in the
/// same currency. One more than a whole period from `start` would show the
/// change of some other time, so it does not count.
fn span(quotes: &[Quote], start: NaiveDate, days: i64) -> Option<(&Quote, &Quote)> {
    let to = quotes.last()?;
    let from = quotes
        .iter()
        .filter(|q| q.date < to.date && q.price.currency == to.price.currency && q.price.amount > Decimal::ZERO && (q.date - start).num_days().abs() <= days)
        .min_by_key(|q| (q.date - start).num_days().abs())?;
    Some((from, to))
}

/// The rate nearest to a day, if one is close enough to stand for it.
fn rate_on(rates: &[FxQuote], day: NaiveDate) -> Option<&FxQuote> {
    rates
        .iter()
        .filter(|r| r.rate > Decimal::ZERO && (r.date - day).num_days().abs() <= RATE_DAYS)
        .min_by_key(|r| (r.date - day).num_days().abs())
}

/// Every open holding's price change over about the last `days` days, the
/// largest effect first, and the holdings it cannot say it for.
pub fn changes(v: &Vault, days: i64, today: NaiveDate) -> Value {
    let base = &v.ledger.base_currency;
    let start = today - Duration::days(days);
    let mut units: BTreeMap<String, Decimal> = BTreeMap::new();
    for x in prices::valuations(&v.ledger, &v.prices) {
        *units.entry(x.symbol).or_default() += x.units;
    }

    let mut moved = Vec::new();
    let mut unknown = Vec::new();
    for (symbol, units) in units.into_iter().filter(|(_, u)| *u > Decimal::ZERO) {
        let instrument = v.ledger.instruments.get(&symbol);
        let name = instrument.and_then(|i| i.name.clone()).unwrap_or_default();
        let quotes = v.prices.quotes.get(&symbol).map(Vec::as_slice).unwrap_or_default();
        let last = quotes.last().map(|q| q.date);
        // A price from before the period says nothing about the period.
        let Some((from, to)) = span(quotes, start, days).filter(|(_, to)| to.date > start) else {
            unknown.push(json!({ "symbol": symbol, "name": name, "last_price": last }));
            continue;
        };
        let currency = &to.price.currency;
        let (p0, p1, held) = (to_f64(from.price.amount), to_f64(to.price.amount), to_f64(units));
        let price_pct = (p1 / p0 - 1.0) * 100.0;
        // The currency's own part, when a rate is known near both days.
        let rates = v.prices.fx.get(currency).map(Vec::as_slice).unwrap_or_default();
        let fx = if currency == base {
            Some((1.0, 1.0))
        } else {
            rate_on(rates, from.date)
                .zip(rate_on(rates, to.date))
                .filter(|(a, b)| a.date < b.date)
                .map(|(a, b)| (to_f64(a.rate), to_f64(b.rate)))
        };
        let effect = match fx {
            Some((r0, r1)) => Some(held * (p1 * r1 - p0 * r0)),
            // Without both rates, the price's part alone at the latest rate.
            None => v.prices.latest_fx(currency).map(|r| held * (p1 - p0) * to_f64(r.rate)),
        };
        moved.push((
            effect.unwrap_or(0.0).abs(),
            json!({
                "symbol": symbol,
                "name": name,
                "isin": instrument.and_then(|i| i.isin.clone()),
                "currency": currency,
                "from": { "date": from.date, "price": from.price.amount },
                "to": { "date": to.date, "price": to.price.amount },
                "price_pct": round(price_pct),
                "currency_pct": fx.filter(|_| currency != base).map(|(r0, r1)| round((r1 / r0 - 1.0) * 100.0)),
                "effect": effect.map(round),
                "effect_has_currency": fx.is_some(),
            }),
        ));
    }
    moved.sort_by(|a, b| b.0.total_cmp(&a.0));
    json!({
        "days": days,
        "since": start,
        "base_currency": base,
        "holdings": moved.into_iter().map(|(_, h)| h).collect::<Vec<_>>(),
        "unknown": unknown,
        "note": "Each change is between two prices kept in the file; `from` is the one nearest to `since`, so read its date. price_pct is in the holding's own currency and currency_pct is that currency against the base. effect is on the units held now, in the base currency; without effect_has_currency it leaves the currency's part out. The file does not know why a price moved.",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prices::QuoteSource;
    use crate::{Currency, Money};

    fn day(m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, d).unwrap()
    }

    fn quote(date: NaiveDate, price: i64, currency: &str) -> Quote {
        Quote { date, price: Money::new(Decimal::from(price), Currency::new(currency).unwrap()), source: QuoteSource::Statement, url: None }
    }

    fn fx(date: NaiveDate, cents: i64) -> FxQuote {
        FxQuote { date, rate: Decimal::new(cents, 2), source: QuoteSource::Statement, url: None }
    }

    /// The example book with only the prices and rates given.
    fn book(symbol: &str, quotes: Vec<Quote>, usd: Vec<FxQuote>) -> Vault {
        let mut v = crate::example::vault(day(10, 25), "en").unwrap();
        v.prices = Default::default();
        v.prices.quotes.insert(symbol.into(), quotes);
        v.prices.fx.insert(Currency::new("USD").unwrap(), usd);
        v
    }

    fn held(v: &Vault, symbol: &str) -> f64 {
        prices::valuations(&v.ledger, &v.prices).iter().filter(|x| x.symbol == symbol).map(|x| to_f64(x.units)).sum()
    }

    #[test]
    fn takes_the_kept_price_nearest_the_start_and_says_when() {
        let v = book("VWCE", vec![quote(day(6, 1), 80, "EUR"), quote(day(9, 24), 100, "EUR"), quote(day(10, 24), 110, "EUR")], vec![]);
        let out = changes(&v, 30, day(10, 25));
        let h = &out["holdings"][0];
        assert_eq!(h["from"]["date"], "2026-09-24");
        assert_eq!(h["to"]["date"], "2026-10-24");
        assert_eq!(h["price_pct"], 10.0);
        assert!(h["currency_pct"].is_null(), "no currency part in the base currency");
        assert_eq!(h["effect"].as_f64().unwrap(), round(held(&v, "VWCE") * 10.0));
        assert_eq!(changes(&v, 365, day(10, 25))["holdings"][0]["from"]["date"], "2026-06-01");
    }

    #[test]
    fn splits_the_currency_from_the_price() {
        let v = book("AAPL", vec![quote(day(9, 25), 200, "USD"), quote(day(10, 24), 220, "USD")], vec![fx(day(9, 24), 100), fx(day(10, 24), 90)]);
        let h = changes(&v, 30, day(10, 25))["holdings"][0].clone();
        assert_eq!(h["price_pct"], 10.0);
        assert_eq!(h["currency_pct"], -10.0);
        assert_eq!(h["effect"].as_f64().unwrap(), round(held(&v, "AAPL") * (220.0 * 0.9 - 200.0)));
        assert_eq!(h["effect_has_currency"], true);
    }

    #[test]
    fn one_rate_is_not_a_currency_change() {
        // The same rate near both days, or one far from the first: unknown, not zero.
        for rates in [vec![fx(day(10, 23), 90)], vec![fx(day(6, 1), 100), fx(day(10, 24), 90)]] {
            let v = book("AAPL", vec![quote(day(9, 25), 200, "USD"), quote(day(10, 24), 220, "USD")], rates);
            let h = changes(&v, 30, day(10, 25))["holdings"][0].clone();
            assert!(h["currency_pct"].is_null());
            assert_eq!(h["effect_has_currency"], false);
            assert_eq!(h["effect"].as_f64().unwrap(), round(held(&v, "AAPL") * 20.0 * 0.9));
        }
    }

    #[test]
    fn says_what_it_cannot_tell() {
        // One price, only old prices, a first price from long before the
        // period, or prices in two currencies.
        for quotes in [
            vec![quote(day(10, 24), 100, "EUR")],
            vec![quote(day(5, 1), 90, "EUR"), quote(day(6, 1), 100, "EUR")],
            vec![quote(day(5, 1), 90, "EUR"), quote(day(10, 24), 100, "EUR")],
            vec![quote(day(9, 25), 90, "USD"), quote(day(10, 24), 100, "EUR")],
        ] {
            let v = book("VWCE", quotes, vec![]);
            let out = changes(&v, 30, day(10, 25));
            assert!(out["holdings"].as_array().unwrap().is_empty());
            assert!(out["unknown"].as_array().unwrap().iter().any(|u| u["symbol"] == "VWCE"));
        }
    }
}
