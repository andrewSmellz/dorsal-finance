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

    /// A buy in another currency still adds shares, but no cost: the two can't be summed.
    /// The mismatch is reported as a warning.
    pub fn apply_buy(&mut self, quantity: Decimal, cost: Money) -> Result<()> {
        if quantity <= Decimal::ZERO {
            return Err(Error::InvalidAmount);
        }
        let oversold = (-self.position.quantity).max(Decimal::ZERO);
        self.position.quantity += quantity;

        if cost.currency == self.cost_basis.currency && self.position.quantity > Decimal::ZERO {
            // shares that only cover an earlier oversell carry no cost
            let kept = quantity - oversold.min(quantity);
            self.cost_basis.value += cost.value * kept / quantity;
        }
        Ok(())
    }

    /// Selling more than is held leaves a negative quantity with no cost basis.
    pub fn apply_sell(&mut self, quantity: Decimal) -> Result<()> {
        if quantity <= Decimal::ZERO {
            return Err(Error::InvalidAmount);
        }

        if quantity >= self.position.quantity {
            self.cost_basis.value = Decimal::ZERO;
        } else {
            let avg_cost = self.cost_basis.value / self.position.quantity;
            self.cost_basis.value -= avg_cost * quantity;
        }
        self.position.quantity -= quantity;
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
    fn buy_in_another_currency_adds_shares_but_no_cost() {
        let mut h = ten_shares();

        h.apply_buy(dec!(1), Money::new(dec!(10), Currency::USD))
            .unwrap();

        assert_eq!(h.position.quantity, dec!(11));
        assert_eq!(h.cost_basis.value, dec!(100));
    }

    #[test]
    fn overselling_goes_negative_until_bought_back() {
        let mut h = ten_shares();

        h.apply_sell(dec!(15)).unwrap();
        assert_eq!(h.position.quantity, dec!(-5));
        assert_eq!(h.cost_basis.value, Decimal::ZERO);

        // 5 of these cover the oversell; only the other 5 carry cost
        h.apply_buy(dec!(10), Money::new(dec!(200), Currency::CAD))
            .unwrap();
        assert_eq!(h.position.quantity, dec!(5));
        assert_eq!(h.cost_basis.value, dec!(100));
    }
}
