use crate::{
    error::{Error, Result},
    models::{Currency, Money, Position},
};
use rust_decimal::Decimal;
use std::sync::Arc;

#[derive(Debug)]
pub struct Holding {
    pub position: Position,
    pub cost_basis: Money,
}

impl Holding {
    pub fn new(ticker: Arc<str>, currency: Currency) -> Self {
        Holding {
            position: Position::new(ticker, Decimal::ZERO),
            cost_basis: Money::new(Decimal::ZERO, currency),
        }
    }

    pub fn apply_buy(&mut self, quantity: Decimal, cost: Money) -> Result<()> {
        if quantity <= Decimal::ZERO {
            return Err(Error::InvalidAmount);
        }
        if cost.currency != self.cost_basis.currency {
            return Err(Error::CurrencyMismatch {
                expected: self.cost_basis.currency,
                found: cost.currency,
            });
        }
        self.position.quantity += quantity;
        self.cost_basis.value += cost.value;
        Ok(())
    }

    pub fn apply_sell(&mut self, quantity: Decimal) -> Result<()> {
        if quantity <= Decimal::ZERO {
            return Err(Error::InvalidAmount);
        }
        if quantity > self.position.quantity {
            return Err(Error::InsufficientShares {
                ticker: Arc::clone(&self.position.ticker),
                requested: quantity,
                held: self.position.quantity,
            });
        }

        let avg_cost = self.cost_basis.value / self.position.quantity;
        self.position.quantity -= quantity;

        if self.position.quantity.is_zero() {
            self.cost_basis.value = Decimal::ZERO;
        } else {
            self.cost_basis.value -= avg_cost * quantity;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::dec;

    /// 10 shares that cost $100 in total
    fn ten_shares() -> Holding {
        let mut h = Holding::new("TEST".into(), Currency::CAD);
        h.apply_buy(dec!(10), Money::new(dec!(100), Currency::CAD))
            .unwrap();
        h
    }

    #[test]
    fn buy_adds_quantity_and_cost() {
        let mut h = ten_shares();

        h.apply_buy(dec!(10), Money::new(dec!(200), Currency::CAD))
            .unwrap();

        assert_eq!(h.position.quantity, dec!(20));
        assert_eq!(h.cost_basis.value, dec!(300));
    }

    #[test]
    fn buy_in_another_currency_fails() {
        let mut h = ten_shares();

        let result = h.apply_buy(dec!(1), Money::new(dec!(10), Currency::USD));

        assert!(matches!(result, Err(Error::CurrencyMismatch { .. })));
        assert_eq!(h.position.quantity, dec!(10));
    }

    #[test]
    fn partial_sell_keeps_average_cost() {
        let mut h = ten_shares();

        h.apply_sell(dec!(4)).unwrap();

        assert_eq!(h.position.quantity, dec!(6));
        assert_eq!(h.cost_basis.value, dec!(60));
    }

    #[test]
    fn selling_everything_zeroes_cost() {
        let mut h = ten_shares();

        h.apply_sell(dec!(10)).unwrap();

        assert_eq!(h.position.quantity, Decimal::ZERO);
        assert_eq!(h.cost_basis.value, Decimal::ZERO);
    }

    #[test]
    fn overselling_fails_and_changes_nothing() {
        let mut h = ten_shares();

        let result = h.apply_sell(dec!(11));

        assert!(matches!(result, Err(Error::InsufficientShares { .. })));
        assert_eq!(h.position.quantity, dec!(10));
        assert_eq!(h.cost_basis.value, dec!(100));
    }

    #[test]
    fn selling_zero_fails() {
        let mut h = ten_shares();

        let result = h.apply_sell(Decimal::ZERO);

        assert!(matches!(result, Err(Error::InvalidAmount)));
    }
}
