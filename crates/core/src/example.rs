//! The example portfolio: a made-up investor with ETFs, shares, a bond fund,
//! gold on an exchange and as a coin and a bar, crypto, bank accounts and a
//! private stake, in euros, dollars, Swiss francs, Danish kroner and pounds,
//! booked through the same code as real trades. Dates count back from `today`, so prices are
//! always fresh. Every figure is invented.

use std::str::FromStr;

use chrono::{Datelike, Months, NaiveDate};
use rust_decimal::Decimal;

use crate::bank::{self, BalanceInput, NewAccount};
use crate::debt;
use crate::import::FeeKind;
use crate::ledger::{self, JournalEntry, Posting};
use crate::metal::{self, Metal, MetalInput, MetalPrice};
use crate::plan::{Goal, GoalKind, Plan, Profile, Risk};
use crate::prices::{FxQuote, Quote, QuoteSource};
use crate::private::{self, Estimate, Payout, PrivateInput};
use crate::trade::{self, Side, TradeFee, TradeInput};
use crate::vault::{Settings, Vault};
use crate::{Currency, Money, Result};

fn d(s: &str) -> Decimal {
    Decimal::from_str(s).expect("a literal decimal")
}

fn cur(code: &str) -> Currency {
    Currency::new(code).expect("a literal currency")
}

struct Book {
    vault: Vault,
    today: NaiveDate,
    next: u32,
}

impl Book {
    fn ago(&self, months: u32) -> NaiveDate {
        self.today.checked_sub_months(Months::new(months)).expect("a date in range")
    }

    fn id(&mut self) -> String {
        self.next += 1;
        format!("example-{}", self.next)
    }

    fn post(&mut self, date: NaiveDate, description: &str, postings: Vec<Posting>) -> Result<()> {
        self.vault.ledger.post(JournalEntry {
            id: String::new(),
            date,
            description: description.into(),
            postings,
            venue: None,
            source: None,
            notes: vec![],
            provisional: None,
        })?;
        Ok(())
    }

    fn deposit(&mut self, months: u32, broker: &str, euros: &str) -> Result<()> {
        let amount = d(euros);
        let eur = cur("EUR");
        self.post(self.ago(months), &format!("Deposit {amount} EUR"), vec![
            Posting::new(ledger::cash_account(broker, &eur), Money::new(amount, eur.clone()), amount),
            Posting::new(ledger::CONTRIBUTIONS, Money::new(-amount, eur), -amount),
        ])
    }

    /// Converts euros to `currency` at `rate` euros per unit.
    fn convert(&mut self, months: u32, broker: &str, currency: &str, amount: &str, rate: &str) -> Result<()> {
        let (other, eur) = (cur(currency), cur("EUR"));
        let amount = d(amount);
        let euros = (amount * d(rate)).round_dp(2);
        self.post(self.ago(months), &format!("Convert {euros} EUR to {amount} {currency}"), vec![
            Posting::new(ledger::cash_account(broker, &other), Money::new(amount, other), euros),
            Posting::new(ledger::cash_account(broker, &eur), Money::new(-euros, eur), -euros),
        ])
    }

    #[allow(clippy::too_many_arguments)]
    fn trade(&mut self, months: u32, side: Side, broker: &str, symbol: &str, name: &str, units: &str, price: &str, currency: &str, venue: Option<&str>, fx: Option<&str>) -> Result<()> {
        let input = TradeInput {
            id: self.id(),
            date: self.ago(months),
            broker: broker.into(),
            side,
            symbol: symbol.into(),
            name: Some(name.into()),
            isin: None,
            units: d(units),
            price: d(price),
            currency: cur(currency),
            fees: vec![TradeFee { kind: FeeKind::Commission, amount: if broker == "Revolut" { d("0.99") } else { d("1.25") } }],
            venue: venue.map(str::to_owned),
            fx_rate: fx.map(d),
        };
        trade::record(&mut self.vault.ledger, &mut self.vault.prices, &input)?;
        Ok(())
    }

    fn dividend(&mut self, months: u32, broker: &str, symbol: &str, dollars: &str, withheld: &str, rate: &str) -> Result<()> {
        let usd = cur("USD");
        let cash = ledger::cash_account(broker, &usd);
        let (gross, tax) = (d(dollars), d(withheld));
        let (gross_eur, tax_eur) = ((gross * d(rate)).round_dp(2), (tax * d(rate)).round_dp(2));
        let date = self.ago(months);
        self.post(date, &format!("Dividend {symbol} {gross} USD"), vec![
            Posting::new(cash.clone(), Money::new(gross, usd.clone()), gross_eur),
            Posting::new(ledger::dividends_account(symbol), Money::new(-gross, usd.clone()), -gross_eur),
        ])?;
        self.post(date, &format!("Withholding tax {symbol} {tax} USD"), vec![
            Posting::new(ledger::WITHHOLDING_TAX, Money::new(tax, usd.clone()), tax_eur),
            Posting::new(cash, Money::new(-tax, usd), -tax_eur),
        ])
    }

    fn price(&mut self, symbol: &str, amount: &str, currency: &str) {
        let date = self.today - chrono::Days::new(1);
        self.vault.prices.add_quote(symbol, Quote { date, price: Money::new(d(amount), cur(currency)), source: QuoteSource::Statement, url: None });
    }
}

/// The example's own names in `language`: savings account, startup stake,
/// its condition, where it was paid from, a gold bar, the two goals, a car loan
/// and an investment plan.
fn words(language: &str) -> [&'static str; 9] {
    match language {
        "bg" => ["Спестовна сметка", "Дял в стартъп (ангелски кръг)", "При продажба на компанията", "Банка", "Кюлче", "Авариен фонд", "Първоначална вноска за жилище", "Кредит за кола", "Инвестиране на годишния бонус"],
        "de" => ["Sparkonto", "Startup-Beteiligung (Angel-Runde)", "Beim Verkauf des Unternehmens", "Bank", "Barren", "Notgroschen", "Eigenkapital fürs Eigenheim", "Autokredit", "Den Jahresbonus anlegen"],
        "el" => ["Λογαριασμός ταμιευτηρίου", "Μερίδιο σε startup (angel γύρος)", "Όταν πουληθεί η εταιρεία", "Τράπεζα", "Ράβδος", "Ταμείο έκτακτης ανάγκης", "Προκαταβολή για σπίτι", "Δάνειο αυτοκινήτου", "Επένδυση του ετήσιου μπόνους"],
        "es" => ["Cuenta de ahorro", "Participación en startup (ronda ángel)", "Cuando se venda la empresa", "Banco", "Lingote", "Fondo de emergencia", "Entrada para la casa", "Préstamo del coche", "Invertir el bonus anual"],
        "fr" => ["Livret d’épargne", "Part de startup (tour business angels)", "À la vente de l’entreprise", "Banque", "Lingot", "Épargne de précaution", "Apport pour la maison", "Crédit auto", "Investir la prime de fin d’année"],
        "it" => ["Conto deposito", "Quota in startup (round angel)", "Alla vendita della società", "Banca", "Lingotto", "Fondo di emergenza", "Anticipo per la casa", "Prestito auto", "Investire il bonus annuale"],
        "nl" => ["Spaarrekening", "Belang in start-up (angelronde)", "Bij verkoop van het bedrijf", "Bank", "Baar", "Buffer", "Eigen inbreng voor een huis", "Autolening", "De jaarbonus beleggen"],
        "pl" => ["Konto oszczędnościowe", "Udział w startupie (runda anielska)", "Przy sprzedaży firmy", "Bank", "Sztabka", "Fundusz awaryjny", "Wkład własny na mieszkanie", "Kredyt samochodowy", "Inwestycja rocznej premii"],
        "pt" => ["Conta poupança", "Participação em startup (ronda angel)", "Quando a empresa for vendida", "Banco", "Barra", "Fundo de emergência", "Entrada para a casa", "Crédito automóvel", "Investir o bónus anual"],
        "ro" => ["Cont de economii", "Participație la startup (rundă angel)", "La vânzarea companiei", "Bancă", "Lingou", "Fond de urgență", "Avans pentru casă", "Credit auto", "Investirea bonusului anual"],
        "uk" => ["Ощадний рахунок", "Частка в стартапі (ангельський раунд)", "Під час продажу компанії", "Банк", "Злиток", "Резервний фонд", "Перший внесок за житло", "Автокредит", "Інвестувати річну премію"],
        _ => ["Savings account", "Startup stake (angel round)", "When the company is sold", "Bank", "Bar", "Emergency fund", "House deposit", "Car loan", "Invest the year-end bonus"],
    }
}

/// A complete example book as of `today`, in `language`.
pub fn vault(today: NaiveDate, language: &str) -> Result<Vault> {
    let settings = Settings { base_currency: cur("EUR"), language: language.into(), tax_residency: "BG".into() };
    let [savings, stake, condition, bank, bar, emergency, house, car, bonus] = words(language);
    let mut b = Book { vault: Vault::new(settings), today, next: 0 };
    use Side::{Buy, Sell};

    // Interactive Brokers: index funds, shares, bonds and gold.
    b.deposit(30, "IBKR", "12000")?;
    b.convert(29, "IBKR", "USD", "5500", "0.92")?;
    b.trade(29, Buy, "IBKR", "VWCE", "Vanguard FTSE All-World UCITS ETF (Acc)", "40", "98.00", "EUR", Some("XETR"), None)?;
    b.trade(29, Buy, "IBKR", "AAPL", "Apple Inc.", "15", "175.00", "USD", Some("NASDAQ"), Some("0.92"))?;
    b.trade(28, Buy, "IBKR", "EUNL", "iShares Core MSCI World UCITS ETF", "30", "80.00", "EUR", Some("XETR"), None)?;
    b.trade(27, Buy, "IBKR", "MSFT", "Microsoft Corp.", "6", "410.00", "USD", Some("NASDAQ"), Some("0.93"))?;
    b.trade(24, Buy, "IBKR", "4GLD", "Xetra-Gold (physical gold)", "25", "68.00", "EUR", Some("XETR"), None)?;
    b.deposit(18, "IBKR", "6000")?;
    b.trade(17, Buy, "IBKR", "VWCE", "Vanguard FTSE All-World UCITS ETF (Acc)", "15", "112.00", "EUR", Some("XETR"), None)?;
    b.trade(16, Buy, "IBKR", "AGGH", "iShares Core Global Aggregate Bond UCITS ETF (EUR hedged)", "300", "4.85", "EUR", Some("XETR"), None)?;
    b.trade(14, Buy, "IBKR", "ASML", "ASML Holding N.V.", "3", "640.00", "EUR", Some("XAMS"), None)?;
    // Shares priced in Swiss francs and Danish kroner.
    b.convert(12, "IBKR", "CHF", "1000", "1.06")?;
    b.trade(12, Buy, "IBKR", "NESN", "Nestlé S.A.", "10", "88.00", "CHF", Some("XSWX"), Some("1.06"))?;
    b.convert(11, "IBKR", "DKK", "5200", "0.134")?;
    b.trade(11, Buy, "IBKR", "NOVO-B", "Novo Nordisk A/S", "8", "640.00", "DKK", Some("XCSE"), Some("0.134"))?;
    b.dividend(8, "IBKR", "AAPL", "3.75", "0.56", "0.90")?;
    b.deposit(6, "IBKR", "4000")?;
    // A taxable sale in the US and a sale on an EU regulated market.
    b.trade(4, Sell, "IBKR", "AAPL", "Apple Inc.", "5", "240.00", "USD", Some("NASDAQ"), Some("0.87"))?;
    b.trade(3, Sell, "IBKR", "VWCE", "Vanguard FTSE All-World UCITS ETF (Acc)", "10", "128.00", "EUR", Some("XETR"), None)?;

    // Revolut: a little crypto.
    b.deposit(20, "Revolut", "4000")?;
    b.trade(20, Buy, "Revolut", "BTC", "Bitcoin", "0.05", "38000", "EUR", None, None)?;
    b.trade(19, Buy, "Revolut", "ETH", "Ether", "0.8", "2300", "EUR", None, None)?;
    // This year: some Bitcoin sold at a gain, some Ether at a loss.
    b.trade(2, Sell, "Revolut", "BTC", "Bitcoin", "0.01", "84000", "EUR", None, None)?;
    b.trade(1, Sell, "Revolut", "ETH", "Ether", "0.3", "2100", "EUR", None, None)?;

    // A savings account and a private stake.
    let savings = NewAccount {
        name: savings.into(),
        currency: cur("EUR"),
        balance: BalanceInput { entry_id: "example-bank".into(), date: b.ago(1), balance: d("14000"), fx_rate: None },
    };
    bank::add(&mut b.vault, &savings)?;
    // Pounds kept at Wise for trips to London.
    let pounds = NewAccount {
        name: "Wise GBP".into(),
        currency: cur("GBP"),
        balance: BalanceInput { entry_id: "example-wise".into(), date: b.ago(1), balance: d("2500"), fx_rate: Some(d("1.15")) },
    };
    bank::add(&mut b.vault, &pounds)?;
    // A car loan, paid down each month.
    let loan = debt::NewDebt {
        terms: debt::Terms { name: car.into(), kind: debt::DebtKind::Car, rate: Some(d("0.069")), monthly: Some(d("310")) },
        currency: cur("EUR"),
        owed: BalanceInput { entry_id: "example-car".into(), date: b.ago(10), balance: d("11000"), fx_rate: None },
    };
    debt::add(&mut b.vault, &loan)?;
    let now = BalanceInput { entry_id: "example-car-now".into(), date: b.ago(1), balance: d("8400"), fx_rate: None };
    debt::set_owed(&mut b.vault, &ledger::slug(car), &now)?;
    let stake = PrivateInput {
        entry_id: "example-private".into(),
        name: stake.into(),
        date: b.ago(15),
        amount: d("5000"),
        currency: cur("EUR"),
        fx_rate: None,
        paid_from: bank.into(),
        payout: Payout::CapitalGains,
        condition: condition.into(),
    };
    private::add(&mut b.vault, &stake)?;
    let id = b.vault.private[0].id.clone();
    let estimate = Estimate { date: b.ago(2), amount: d("8000") };
    private::set_estimate(&mut b.vault, &id, Some(estimate))?;

    // A gold coin and a small bar, kept at home.
    for (id, months, grams, paid, what) in [("example-coin", 18, "31.1035", "2410", "Krugerrand 1 oz"), ("example-bar", 7, "20", "2140", bar)] {
        let input = MetalInput { entry_id: id.into(), date: b.ago(months), metal: Metal::Gold, grams: d(grams), amount: d(paid), currency: cur("EUR"), fx_rate: None, description: what.into() };
        metal::buy(&mut b.vault, &input)?;
    }
    let price = MetalPrice { date: today - chrono::Days::new(1), metal: Metal::Gold, per_gram: d("118.20"), currency: cur("EUR"), fx_rate: None };
    metal::set_price(&mut b.vault, &price)?;

    // Today's prices.
    for (symbol, amount, currency) in [
        ("VWCE", "131.40", "EUR"),
        ("EUNL", "104.60", "EUR"),
        ("AGGH", "4.95", "EUR"),
        ("4GLD", "118.20", "EUR"),
        ("ASML", "718.00", "EUR"),
        ("AAPL", "246.00", "USD"),
        ("MSFT", "512.00", "USD"),
        ("NESN", "84.50", "CHF"),
        ("NOVO-B", "410.00", "DKK"),
        ("BTC", "88400", "EUR"),
        ("ETH", "3120", "EUR"),
    ] {
        b.price(symbol, amount, currency);
    }
    for (currency, rate) in [("USD", "0.86"), ("CHF", "1.07"), ("DKK", "0.134"), ("GBP", "1.15")] {
        b.vault.prices.add_fx(cur(currency), FxQuote { date: today - chrono::Days::new(1), rate: d(rate), source: QuoteSource::Statement, url: None });
    }

    b.vault.plan = Plan {
        profile: Some(Profile {
            birth_year: Some(today.year() - 36),
            monthly_spending: Some(d("2500")),
            monthly_investing: Some(d("800")),
            risk: Risk::Balanced,
            retirement_age: Some(60),
            pension_age: Some(65),
            monthly_pension: Some(d("700")),
            retirement_spending: Some(d("2200")),
        }),
        goals: vec![
            Goal { id: "example-emergency".into(), name: emergency.into(), kind: GoalKind::EmergencyFund, target: d("6"), year: None, monthly: Decimal::ZERO },
            Goal { id: "example-house".into(), name: house.into(), kind: GoalKind::Savings, target: d("40000"), year: Some(today.year() + 4), monthly: d("500") },
        ],
        what_if: vec![],
        investments: vec![crate::investments::Investment {
            id: "example-bonus".into(),
            name: bonus.into(),
            note: String::new(),
            created: today - chrono::Days::new(10),
            done: None,
            steps: [("example-bonus-1", "1000", true), ("example-bonus-2", "1000", false)]
                .into_iter()
                .map(|(id, amount, checked)| crate::investments::Step {
                    id: id.into(),
                    side: crate::trade::Side::Buy,
                    broker: "IBKR".into(),
                    symbol: "VWCE".into(),
                    name: None,
                    isin: None,
                    units: None,
                    amount: Some(d(amount)),
                    currency: Some(cur("EUR")),
                    price: None,
                    when: None,
                    note: String::new(),
                    checked,
                    entry: None,
                })
                .collect(),
        }],
    };
    Ok(b.vault)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{prices, reports};

    #[test]
    fn the_example_holds_a_bit_of_everything_and_balances() {
        let today = NaiveDate::from_ymd_opt(2026, 10, 25).unwrap();
        let v = vault(today, "en").unwrap();
        let symbols: Vec<String> = prices::valuations(&v.ledger, &v.prices).into_iter().map(|x| x.symbol).collect();
        for s in ["VWCE", "EUNL", "AGGH", "4GLD", "ASML", "AAPL", "MSFT", "NESN", "NOVO-B", "BTC", "ETH"] {
            assert!(symbols.contains(&s.to_string()), "{s} missing");
        }
        assert!(reports::cash(&v.ledger).iter().all(|c| c.amount >= Decimal::ZERO), "no cash goes negative");
        assert_eq!(reports::realized_gains(&v.ledger, 2026).len(), 4);
        assert_eq!((v.banks.len(), v.debts.len(), v.private.len(), v.plan.goals.len()), (2, 1, 1, 2));
        let currencies: std::collections::BTreeSet<String> = reports::cash(&v.ledger).into_iter().map(|c| c.currency.to_string()).collect();
        assert_eq!(currencies.into_iter().collect::<Vec<_>>(), ["CHF", "DKK", "EUR", "GBP", "USD"]);
        assert!(prices::valuations(&v.ledger, &v.prices).iter().all(|x| x.value.is_some()), "every holding has a value in EUR");
        assert_eq!(metal::holdings(&v)[0].value, Some(d("6040.43")));
    }
}
