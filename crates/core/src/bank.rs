//! Bank accounts kept by hand: there is no statement to import, so the user
//! types the balance now and then. Each account is ordinary cash in the books
//! (`Assets:Cash:<id>:<currency>`), so goals, net worth and projections count
//! it like cash at a broker. The first balance is an opening balance; every
//! later one books only the difference, as money added or taken out.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::ledger::{self, JournalEntry, Posting, Source};
use crate::prices::{FxQuote, QuoteSource};
use crate::trade::MANUAL;
use crate::vault::Vault;
use crate::{Currency, Error, Money, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankAccount {
    /// Account segment, made from the name, e.g. `UBB`.
    pub id: String,
    pub name: String,
    pub currency: Currency,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BalanceInput {
    /// Chosen when the form opens, so saving the same balance twice books it once.
    pub entry_id: String,
    pub date: NaiveDate,
    /// The whole balance on `date`, in the account's currency.
    pub balance: Decimal,
    /// Base currency for one unit of the account's currency; the latest known rate when missing.
    #[serde(default)]
    pub fx_rate: Option<Decimal>,
}

/// Where a change in the balance came from, or went to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Funding {
    /// Money from or to an account outside the books: a contribution or a withdrawal.
    #[default]
    Outside,
    /// Interest the bank paid.
    Interest,
    /// A fee the bank took.
    Fees,
    /// Moved from or to another cash account in the books, in the same currency.
    /// It moves at what it was booked at, so it is not a sale of the currency.
    Transfer { account: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewAccount {
    pub name: String,
    pub currency: Currency,
    #[serde(flatten)]
    pub balance: BalanceInput,
}

/// An account with its balance, for display.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BankBalance {
    #[serde(flatten)]
    pub account: BankAccount,
    /// In the account's currency.
    pub balance: Decimal,
    /// The balance in the base currency at the latest rate, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Decimal>,
    /// The date of the latest balance.
    pub updated: Option<NaiveDate>,
}


const FEES: &str = "Expenses:Fees:Other";

fn fingerprint(entry_id: &str) -> String {
    format!("{MANUAL}:bank:{entry_id}")
}

fn account(vault: &Vault, id: &str) -> Result<BankAccount> {
    vault.banks.iter().find(|a| a.id == id).cloned().ok_or_else(|| Error::user("bank.unknown").arg("id", id))
}

/// Adds an account with its balance today. Returns the opening entry, if the balance is not zero.
pub fn add(vault: &mut Vault, input: &NewAccount) -> Result<Option<JournalEntry>> {
    let id = ledger::slug(&input.name);
    if id.is_empty() {
        return Err(Error::user("name.empty"));
    }
    if vault.banks.iter().any(|a| a.id == id) {
        return Err(Error::user("bank.exists").arg("id", id));
    }
    let prefix = format!("Assets:Cash:{id}:");
    if vault.ledger.entries.iter().flat_map(|e| &e.postings).any(|p| p.account.starts_with(&prefix)) {
        return Err(Error::user("bank.brokerClash").arg("id", id));
    }
    // Book on a copy so a refused balance leaves no account behind.
    let mut copy = vault.clone();
    copy.banks.push(BankAccount { id: id.clone(), name: input.name.trim().to_owned(), currency: input.currency.clone() });
    let entry = set_balance(&mut copy, &id, &input.balance)?;
    *vault = copy;
    Ok(entry)
}

/// Records the balance on a date. Books the difference from the balance the
/// books already hold, as money added or taken out; returns `None` when there is none.
pub fn set_balance(vault: &mut Vault, id: &str, input: &BalanceInput) -> Result<Option<JournalEntry>> {
    set_balance_from(vault, id, input, &Funding::Outside)
}

/// What a cash account holds: units of its currency and their booked base value.
fn holding(vault: &Vault, cash: &str) -> (Decimal, Decimal) {
    vault.ledger.entries.iter().flat_map(|e| &e.postings).filter(|p| p.account == cash).fold((Decimal::ZERO, Decimal::ZERO), |(a, b), p| (a + p.amount.amount, b + p.base))
}

/// A cash account's name as people know it: the bank's name, else the broker's.
fn display(vault: &Vault, cash: &str) -> String {
    let id = cash.split(':').nth(2).unwrap_or(cash);
    vault.banks.iter().find(|a| a.id == id).map(|a| a.name.clone()).unwrap_or_else(|| id.to_owned())
}

/// Records the balance on a date, with where the difference came from or went.
pub fn set_balance_from(vault: &mut Vault, id: &str, input: &BalanceInput, from: &Funding) -> Result<Option<JournalEntry>> {
    let account = account(vault, id)?;
    if input.balance < Decimal::ZERO {
        return Err(Error::user("bank.negative"));
    }
    if vault.ledger.contains_fingerprint(&fingerprint(&input.entry_id)) {
        return Err(Error::user("bank.recorded"));
    }
    let cash = ledger::cash_account(id, &account.currency);
    let held: Decimal = vault.ledger.entries.iter().flat_map(|e| &e.postings).filter(|p| p.account == cash).map(|p| p.amount.amount).sum();
    let opening = !vault.ledger.entries.iter().any(|e| e.postings.iter().any(|p| p.account == cash));
    let diff = input.balance - held;
    if diff.is_zero() {
        return Ok(None);
    }

    let base = vault.ledger.base_currency.clone();
    let rate = if account.currency == base {
        Decimal::ONE
    } else {
        input
            .fx_rate
            .or_else(|| vault.prices.latest_fx(&account.currency).map(|q| q.rate))
            .ok_or_else(|| Error::user("fx.missing").arg("base", &base).arg("currency", &account.currency))?
    };
    if rate <= Decimal::ZERO {
        return Err(Error::user("fx.notPositive"));
    }
    let mut value = (diff * rate).round_dp(2);
    let balance = Money::new(input.balance, account.currency.clone());
    let moved = Money::new(diff.abs(), account.currency.clone());
    let (other, description) = match from {
        Funding::Outside if opening => (Posting::new(ledger::OPENING_BALANCES, Money::new(-value, base.clone()), -value), format!("{}: opening balance {balance}", account.name)),
        Funding::Outside => (Posting::new(ledger::CONTRIBUTIONS, Money::new(-value, base.clone()), -value), format!("{}: balance now {balance}", account.name)),
        Funding::Interest => {
            if diff < Decimal::ZERO {
                return Err(Error::user("bank.interestDown"));
            }
            (Posting::new(ledger::INTEREST_INCOME, Money::new(-diff, account.currency.clone()), -value), format!("Interest {moved}"))
        }
        Funding::Fees => {
            if diff > Decimal::ZERO {
                return Err(Error::user("bank.feeUp"));
            }
            (Posting::new(FEES, Money::new(-diff, account.currency.clone()), -value), format!("Fee {moved}"))
        }
        Funding::Transfer { account: source } => {
            let currency = format!(":{}", account.currency);
            if source == &cash || !source.starts_with("Assets:Cash:") || !source.ends_with(&currency) {
                return Err(Error::user("bank.transferAccount").arg("currency", &account.currency));
            }
            // The money keeps what it was booked at where it comes from, so
            // moving it between your own accounts makes no currency gain.
            let giver = if diff > Decimal::ZERO { source.as_str() } else { cash.as_str() };
            let (units, booked) = holding(vault, giver);
            if account.currency != base && units > Decimal::ZERO && booked > Decimal::ZERO {
                value = (diff * booked / units).round_dp(2);
            }
            let (a, b) = if diff > Decimal::ZERO { (display(vault, source), account.name.clone()) } else { (account.name.clone(), display(vault, source)) };
            (Posting::new(source.clone(), Money::new(-diff, account.currency.clone()), -value), format!("Transfer {moved} from {a} to {b}"))
        }
    };
    let entry = JournalEntry {
        id: String::new(),
        date: input.date,
        description,
        postings: vec![Posting::new(cash, Money::new(diff, account.currency.clone()), value), other],
        venue: None,
        source: Some(Source { broker: MANUAL.into(), file: MANUAL.into(), line: 0, fingerprint: fingerprint(&input.entry_id) }),
        notes: vec![],
        provisional: None,
    };
    let entry = vault.ledger.post(entry)?.clone();
    if account.currency != base && input.fx_rate.is_some() {
        vault.prices.add_fx(account.currency.clone(), FxQuote { date: input.date, rate, source: QuoteSource::Manual, url: None });
    }
    Ok(Some(entry))
}

/// Gives an account a new name. Its account in the books keeps the id it got
/// when it was added, so history and balances stay as they are.
pub fn rename(vault: &mut Vault, id: &str, name: &str) -> Result<()> {
    let name = name.trim();
    if ledger::slug(name).is_empty() {
        return Err(Error::user("name.empty"));
    }
    if vault.banks.iter().any(|a| a.id != id && a.name.eq_ignore_ascii_case(name)) {
        return Err(Error::user("bank.exists").arg("id", name));
    }
    let account = vault.banks.iter_mut().find(|a| a.id == id).ok_or_else(|| Error::user("bank.unknown").arg("id", id))?;
    account.name = name.to_owned();
    Ok(())
}

/// Removes an account and every entry that touches it.
pub fn remove(vault: &mut Vault, id: &str) -> Result<()> {
    let account = account(vault, id)?;
    let cash = ledger::cash_account(id, &account.currency);
    vault.ledger.entries.retain(|e| !e.postings.iter().any(|p| p.account == cash));
    vault.banks.retain(|a| a.id != id);
    Ok(())
}

pub fn balances(vault: &Vault) -> Vec<BankBalance> {
    vault
        .banks
        .iter()
        .map(|a| {
            let cash = ledger::cash_account(&a.id, &a.currency);
            let postings = || vault.ledger.entries.iter().filter(|e| e.postings.iter().any(|p| p.account == cash));
            let balance: Decimal = postings().flat_map(|e| &e.postings).filter(|p| p.account == cash).map(|p| p.amount.amount).sum();
            let value = vault.prices.to_base(&Money::new(balance, a.currency.clone()), &vault.ledger.base_currency).map(|v| v.round_dp(2));
            BankBalance { balance, value, updated: postings().map(|e| e.date).max(), account: a.clone() }
        })
        .collect()
}
