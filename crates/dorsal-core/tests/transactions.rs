mod common;

use common::{Flat, account, balance, cad, day, deposit, seed_buy};
use dorsal_core::{
    error::Error,
    models::{CashKind, Currency, Money, Opening, Position, TransactionKind},
    portfolio::{account_balance, account_holdings},
    queries::{
        create_category, get_all_transctions_in_account, insert_cash_flow, insert_conversion,
        insert_opening, insert_sell, insert_transfer, list_warnings, set_category_archived,
    },
};
use rust_decimal::{Decimal, dec};
use sqlx::SqlitePool;

#[sqlx::test]
async fn cash_kinds_move_balance_in_the_right_direction(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    let travel = create_category(&pool, None, "Travel").await.unwrap().id;
    deposit(&pool, id, dec!(100)).await;

    let steps = [
        (CashKind::Income, None, dec!(110)),
        (CashKind::Dividend, None, dec!(120)),
        (CashKind::Interest, None, dec!(130)),
        (CashKind::Refund, Some(travel), dec!(140)),
        (CashKind::Withdrawal, None, dec!(130)),
        (CashKind::Expense, Some(travel), dec!(120)),
    ];
    for (kind, category, expected) in steps {
        insert_cash_flow(&pool, id, kind, category, cad(dec!(10)), day(), None)
            .await
            .unwrap();
        assert_eq!(balance(&pool, id).await, expected, "after {kind:?}");
    }
}

#[sqlx::test]
async fn zero_and_negative_amounts_are_rejected(pool: SqlitePool) {
    let from = account(&pool, "Chequing").await;
    let to = account(&pool, "Savings").await;

    for value in [Decimal::ZERO, dec!(-1)] {
        let flow = insert_cash_flow(
            &pool,
            from,
            CashKind::Deposit,
            None,
            cad(value),
            day(),
            None,
        )
        .await;
        let moved = insert_transfer(&pool, from, to, cad(value), day(), None).await;

        assert!(matches!(flow, Err(Error::InvalidAmount)), "{value}");
        assert!(matches!(moved, Err(Error::InvalidAmount)), "{value}");
    }
}

#[sqlx::test]
async fn only_expenses_and_refunds_take_a_category(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    let category = create_category(&pool, None, "Travel").await.unwrap().id;
    let amount = cad(dec!(1));

    let missing = insert_cash_flow(&pool, id, CashKind::Expense, None, amount, day(), None).await;
    let extra = insert_cash_flow(
        &pool,
        id,
        CashKind::Income,
        Some(category),
        amount,
        day(),
        None,
    )
    .await;

    assert!(matches!(missing, Err(Error::MissingCategory)));
    assert!(matches!(extra, Err(Error::UnexpectedCategory)));
}

#[sqlx::test]
async fn archived_category_allows_refunds_but_not_expenses(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    deposit(&pool, id, dec!(100)).await;
    let category = create_category(&pool, None, "Travel").await.unwrap().id;
    set_category_archived(&pool, category, true).await.unwrap();
    let amount = cad(dec!(1));

    let expense = insert_cash_flow(
        &pool,
        id,
        CashKind::Expense,
        Some(category),
        amount,
        day(),
        None,
    )
    .await;
    let refund = insert_cash_flow(
        &pool,
        id,
        CashKind::Refund,
        Some(category),
        amount,
        day(),
        None,
    )
    .await;

    assert!(matches!(expense, Err(Error::CategoryArchived(_))));
    assert!(refund.is_ok(), "{refund:?}");
}

#[sqlx::test]
async fn transfer_moves_money_and_links_both_rows(pool: SqlitePool) {
    let from = account(&pool, "Chequing").await;
    let to = account(&pool, "Savings").await;
    deposit(&pool, from, dec!(100)).await;

    insert_transfer(&pool, from, to, cad(dec!(40)), day(), None)
        .await
        .unwrap();

    assert_eq!(balance(&pool, from).await, dec!(60));
    assert_eq!(balance(&pool, to).await, dec!(40));
    let incoming = get_all_transctions_in_account(&pool, to).await.unwrap();
    let outgoing = get_all_transctions_in_account(&pool, from).await.unwrap();
    let link = incoming[0].transfer_id;
    assert!(link.is_some());
    assert!(outgoing.iter().any(|t| t.transfer_id == link));
}

#[sqlx::test]
async fn transfer_to_the_same_account_fails(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    deposit(&pool, id, dec!(100)).await;

    let result = insert_transfer(&pool, id, id, cad(dec!(1)), day(), None).await;

    assert!(matches!(result, Err(Error::SameAccount)));
}

#[sqlx::test]
async fn failed_transfer_leaves_the_source_unchanged(pool: SqlitePool) {
    let from = account(&pool, "Chequing").await;
    deposit(&pool, from, dec!(100)).await;

    // the first row is written, then the second violates the account foreign key
    let result = insert_transfer(
        &pool,
        from,
        uuid::Uuid::new_v4(),
        cad(dec!(40)),
        day(),
        None,
    )
    .await;

    assert!(matches!(result, Err(Error::AccountNotFound(_))));
    assert_eq!(balance(&pool, from).await, dec!(100));
}

#[sqlx::test]
async fn sell_adds_cash_and_reduces_the_holding(pool: SqlitePool) {
    let id = account(&pool, "TFSA").await;
    seed_buy(&pool, id, "XEQT.TO", "10", "300").await;
    deposit(&pool, id, dec!(300)).await;

    insert_sell(
        &pool,
        id,
        Position::new("xeqt.to", dec!(4)),
        cad(dec!(150)),
        day(),
        None,
    )
    .await
    .unwrap();

    let cash = account_balance(&pool, id, Currency::CAD).await.unwrap();
    assert_eq!(cash, dec!(150), "300 deposit - 300 buy + 150 sale");
    let holdings = account_holdings(&pool, id).await.unwrap();
    assert_eq!(holdings.len(), 1);
    assert_eq!(holdings[0].position.quantity, dec!(6));
    assert_eq!(holdings[0].cost_basis.value, dec!(180));
}

#[sqlx::test]
async fn sell_rejects_zero_quantity_and_zero_return(pool: SqlitePool) {
    let id = account(&pool, "TFSA").await;
    seed_buy(&pool, id, "XEQT.TO", "10", "300").await;

    for (quantity, value) in [(dec!(0), dec!(30)), (dec!(1), dec!(0))] {
        let position = Position::new("XEQT.TO", quantity);
        let result = insert_sell(&pool, id, position, cad(value), day(), None).await;

        assert!(
            matches!(result, Err(Error::InvalidAmount)),
            "{quantity} for {value}"
        );
    }
}

#[sqlx::test]
async fn convert_moves_money_between_currencies(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    deposit(&pool, id, dec!(200)).await;
    let usd = Money::new(dec!(72), Currency::USD);

    insert_conversion(&pool, id, cad(dec!(100)), usd, day(), None)
        .await
        .unwrap();

    assert_eq!(balance(&pool, id).await, dec!(100));
    let usd_balance = account_balance(&pool, id, Currency::USD).await.unwrap();
    assert_eq!(usd_balance, dec!(72));
}

#[sqlx::test]
async fn convert_rejects_same_currency_and_zero(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    deposit(&pool, id, dec!(100)).await;
    let nothing = Money::new(Decimal::ZERO, Currency::USD);

    let same = insert_conversion(&pool, id, cad(dec!(10)), cad(dec!(10)), day(), None).await;
    let zero = insert_conversion(&pool, id, cad(dec!(10)), nothing, day(), None).await;

    assert!(matches!(same, Err(Error::SameCurrency)));
    assert!(matches!(zero, Err(Error::InvalidAmount)));
}

#[sqlx::test]
async fn opening_cash_sets_the_starting_amount_once_per_currency(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    let open = |m| insert_opening(&pool, &Flat, id, Opening::Cash(m), day(), None);

    open(cad(dec!(100))).await.unwrap();
    assert_eq!(balance(&pool, id).await, dec!(100));

    let result = open(cad(dec!(5))).await;
    assert!(matches!(result, Err(Error::DuplicateOpeningBalance(_))));
    assert_eq!(balance(&pool, id).await, dec!(100));

    open(Money::new(dec!(5), Currency::USD)).await.unwrap();

    let result = open(cad(Decimal::ZERO)).await;
    assert!(matches!(result, Err(Error::InvalidAmount)));
}

#[sqlx::test]
async fn opening_cash_dated_earlier_clears_a_negative_cash_warning(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    insert_cash_flow(
        &pool,
        id,
        CashKind::Withdrawal,
        None,
        cad(dec!(50)),
        day(),
        None,
    )
    .await
    .unwrap();
    assert!(!list_warnings(&pool).await.unwrap().is_empty());

    let before = day().pred_opt().unwrap();
    insert_opening(
        &pool,
        &Flat,
        id,
        Opening::Cash(cad(dec!(100))),
        before,
        None,
    )
    .await
    .unwrap();

    assert_eq!(balance(&pool, id).await, dec!(50));
    assert!(list_warnings(&pool).await.unwrap().is_empty());
}

#[sqlx::test]
async fn date_note_and_id_are_saved(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;

    let made = insert_cash_flow(
        &pool,
        id,
        CashKind::Income,
        None,
        cad(dec!(5)),
        day(),
        Some("pay"),
    )
    .await
    .unwrap();

    let saved = dorsal_core::queries::get_transaction_by_id(&pool, made)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(saved.occurred_on, day());
    assert_eq!(saved.note.as_deref(), Some("pay"));
}

#[sqlx::test]
async fn convert_is_stored_as_a_convert_pair(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    deposit(&pool, id, dec!(200)).await;
    let usd = Money::new(dec!(72), Currency::USD);

    let pair = insert_conversion(&pool, id, cad(dec!(100)), usd, day(), None)
        .await
        .unwrap();

    let txs = get_all_transctions_in_account(&pool, id).await.unwrap();
    let mut legs: Vec<_> = txs.iter().filter(|t| t.transfer_id == Some(pair)).collect();
    legs.sort_by_key(|t| t.amount.currency);
    let kinds: Vec<_> = legs.iter().map(|t| t.kind).collect();
    assert_eq!(kinds.len(), 2);
    assert!(kinds.contains(&TransactionKind::ConvertOut));
    assert!(kinds.contains(&TransactionKind::ConvertIn));
}

#[sqlx::test]
async fn opening_shares_add_to_the_holding_but_not_to_cash(pool: SqlitePool) {
    let id = account(&pool, "TFSA").await;
    let opening = Opening::Shares {
        position: Position::new("XEQT.TO", dec!(100)),
        cost_basis: cad(dec!(2500)),
    };

    insert_opening(&pool, &Flat, id, opening, day(), None)
        .await
        .unwrap();

    let balances = dorsal_core::portfolio::account_balance_by_currency(&pool, id)
        .await
        .unwrap();
    assert!(balances.is_empty());
    let holdings = account_holdings(&pool, id).await.unwrap();
    assert_eq!(holdings.len(), 1);
    assert_eq!(holdings[0].position.quantity, dec!(100));
    assert_eq!(holdings[0].cost_basis.value, dec!(2500));
    assert!(list_warnings(&pool).await.unwrap().is_empty());
}

#[sqlx::test]
async fn selling_part_of_opening_shares_uses_their_average_cost(pool: SqlitePool) {
    let id = account(&pool, "TFSA").await;
    let opening = Opening::Shares {
        position: Position::new("XEQT.TO", dec!(100)),
        cost_basis: cad(dec!(2500)),
    };
    insert_opening(&pool, &Flat, id, opening, day(), None)
        .await
        .unwrap();

    let later = day().succ_opt().unwrap();
    insert_sell(
        &pool,
        id,
        Position::new("XEQT.TO", dec!(40)),
        cad(dec!(1200)),
        later,
        None,
    )
    .await
    .unwrap();

    let holdings = account_holdings(&pool, id).await.unwrap();
    assert_eq!(holdings[0].position.quantity, dec!(60));
    assert_eq!(holdings[0].cost_basis.value, dec!(1500));
    assert_eq!(balance(&pool, id).await, dec!(1200));
    assert!(list_warnings(&pool).await.unwrap().is_empty());
}

#[sqlx::test]
async fn opening_shares_reject_bad_input(pool: SqlitePool) {
    let id = account(&pool, "TFSA").await;
    let shares = |q, cost| Opening::Shares {
        position: Position::new("XEQT.TO", q),
        cost_basis: cost,
    };
    let open = |account, o| insert_opening(&pool, &Flat, account, o, day(), None);

    let zero = open(id, shares(dec!(0), cad(dec!(1)))).await;
    let negative_cost = open(id, shares(dec!(1), cad(dec!(-1)))).await;
    let wrong_currency = open(id, shares(dec!(1), Money::new(dec!(10), Currency::USD))).await;
    let no_account = open(uuid::Uuid::new_v4(), shares(dec!(1), cad(dec!(10)))).await;

    assert!(matches!(zero, Err(Error::InvalidAmount)));
    assert!(matches!(negative_cost, Err(Error::InvalidAmount)));
    assert!(matches!(
        wrong_currency,
        Err(Error::CurrencyMismatch { .. })
    ));
    assert!(matches!(no_account, Err(Error::AccountNotFound(_))));
}
