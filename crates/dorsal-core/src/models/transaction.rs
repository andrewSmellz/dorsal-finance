use super::{CategoryId, Currency};
use chrono::{DateTime, Local, NaiveDate, Utc};
use rust_decimal::Decimal;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
pub struct Transaction {
    pub id: Uuid,
    pub transfer_id: Option<Uuid>,
    pub account_id: Uuid,
    pub kind: TransactionKind,
    /// Required for expense/refund, forbidden for everything else (enforced by cash_flow and a DB CHECK).
    pub category: Option<CategoryId>,
    pub amount: Money,
    pub position: Option<Position>,
    pub occurred_on: NaiveDate,
    pub created_at: DateTime<Utc>,
    pub note: Option<String>,
}

/// Everything that can be changed on a saved transaction. These replace the old values,
/// so a `None` clears the field. The kind and account are fixed: delete and re-add instead.
#[derive(Debug, Clone, PartialEq)]
pub struct TransactionEdit {
    pub amount: Money,
    pub category: Option<CategoryId>,
    pub position: Option<Position>,
    pub occurred_on: NaiveDate,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Money {
    pub value: Decimal,
    pub currency: Currency,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Position {
    pub ticker: Arc<str>,
    pub quantity: Decimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type, strum::IntoStaticStr)]
#[sqlx(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum TransactionKind {
    Deposit,
    Withdrawal,
    Income,
    Expense,
    Refund,
    OpeningBalance,
    OpeningPosition,

    Buy,
    Sell,
    Dividend,
    Interest,

    TransferOut,
    TransferIn,

    ConvertOut,
    ConvertIn,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CashKind {
    Deposit,
    Withdrawal,
    Income,
    Expense,
    Refund,
    Dividend,
    Interest,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Opening {
    Cash(Money), // negative = money owed
    Shares {
        position: Position,
        cost_basis: Money,
    },
}

impl CashKind {
    pub fn is_outflow(&self) -> bool {
        matches!(self, CashKind::Withdrawal | CashKind::Expense)
    }

    /// Expenses and refunds need a category; nothing else may have one.
    pub fn takes_category(&self) -> bool {
        matches!(self, CashKind::Expense | CashKind::Refund)
    }
}

impl From<CashKind> for TransactionKind {
    fn from(k: CashKind) -> Self {
        match k {
            CashKind::Deposit => TransactionKind::Deposit,
            CashKind::Withdrawal => TransactionKind::Withdrawal,
            CashKind::Income => TransactionKind::Income,
            CashKind::Expense => TransactionKind::Expense,
            CashKind::Refund => TransactionKind::Refund,
            CashKind::Dividend => TransactionKind::Dividend,
            CashKind::Interest => TransactionKind::Interest,
        }
    }
}

impl Money {
    pub fn new(value: Decimal, currency: Currency) -> Self {
        Money { value, currency }
    }
}

impl Position {
    pub fn new(ticker: impl AsRef<str>, quantity: Decimal) -> Self {
        Position {
            ticker: ticker.as_ref().trim().to_uppercase().into(),
            quantity,
        }
    }
}

impl std::fmt::Display for Money {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} {}", self.value, self.currency)
    }
}

impl TransactionKind {
    pub fn cash_change(self, amount: Decimal) -> Option<Decimal> {
        use TransactionKind::*;
        match self {
            Deposit | Income | Refund | OpeningBalance | Sell | Dividend | Interest
            | TransferIn | ConvertIn => Some(amount),
            Withdrawal | Expense | Buy | TransferOut | ConvertOut => Some(-amount),
            OpeningPosition => None,
        }
    }

    /// Expenses and refunds need a category; nothing else may have one.
    pub fn takes_category(self) -> bool {
        matches!(self, TransactionKind::Expense | TransactionKind::Refund)
    }

    /// These need a ticker and quantity; nothing else may have them.
    pub fn takes_position(self) -> bool {
        self.adds_shares() || matches!(self, TransactionKind::Sell)
    }

    pub fn adds_shares(self) -> bool {
        matches!(
            self,
            TransactionKind::Buy | TransactionKind::OpeningPosition
        )
    }
}

impl Transaction {
    pub fn new(account_id: Uuid, kind: TransactionKind, amount: Money) -> Self {
        Transaction {
            id: Uuid::new_v4(),
            transfer_id: None,
            account_id,
            kind,
            category: None,
            amount,
            position: None,
            occurred_on: Local::now().date_naive(),
            created_at: Utc::now(),
            note: None,
        }
    }

    pub fn with_optional_note(mut self, note: Option<&str>) -> Self {
        self.note = note
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_owned);
        self
    }

    pub fn with_category(mut self, category: CategoryId) -> Self {
        self.category = Some(category);
        self
    }

    pub fn with_position(mut self, position: Position) -> Self {
        self.position = Some(position);
        self
    }

    pub fn with_occurred_on(mut self, date: NaiveDate) -> Self {
        self.occurred_on = date;
        self
    }

    pub fn with_transfer_id(mut self, transfer_id: Uuid) -> Self {
        self.transfer_id = Some(transfer_id);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::dec;

    #[test]
    fn tickers_are_trimmed_and_uppercased() {
        let position = Position::new(" xeqt.to ", dec!(1));

        assert_eq!(&*position.ticker, "XEQT.TO");
    }
}
