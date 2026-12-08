mod common;

use common::{account, balance, cad, day, deposit, seed_buy};
use dorsal_finance::{
    error::Error,
    models::{Account, AccountKind, CashKind, Currency, Money, Position},
    portfolio::{account_balance, account_holdings},
    queries::{
        create_category, get_all_transctions_in_account, insert_account, insert_cash_flow,
        insert_conversion, insert_sell, insert_transfer, set_category_archived,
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
async fn can_spend_the_exact_balance_but_not_more(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    deposit(&pool, id, dec!(100)).await;

    let amount = cad(dec!(100.01));
    let result = insert_cash_flow(&pool, id, CashKind::Withdrawal, None, amount, day(), None).await;
    assert!(matches!(result, Err(Error::InsufficientFunds)));
    assert_eq!(balance(&pool, id).await, dec!(100));

    let amount = cad(dec!(100));
    insert_cash_flow(&pool, id, CashKind::Withdrawal, None, amount, day(), None)
        .await
        .unwrap();
    assert_eq!(balance(&pool, id).await, Decimal::ZERO);
}

#[sqlx::test]
async fn cad_does_not_cover_a_usd_withdrawal(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    deposit(&pool, id, dec!(100)).await;

    let amount = Money::new(dec!(1), Currency::USD);
    let result = insert_cash_flow(&pool, id, CashKind::Withdrawal, None, amount, day(), None).await;

    assert!(matches!(result, Err(Error::InsufficientFunds)));
}

#[sqlx::test]
async fn allow_negative_overrides_the_account_kind(pool: SqlitePool) {
    let chequing =
        Account::new("Overdraft".into(), AccountKind::Chequing).with_allow_negative(true);
    let card = Account::new("Card".into(), AccountKind::CreditCard).with_allow_negative(false);
    let (chequing_id, card_id) = (chequing.id, card.id);
    insert_account(&pool, chequing).await.unwrap();
    insert_account(&pool, card).await.unwrap();
    let amount = cad(dec!(5));

    insert_cash_flow(
        &pool,
        chequing_id,
        CashKind::Withdrawal,
        None,
        amount,
        day(),
        None,
    )
    .await
    .unwrap();
    let blocked = insert_cash_flow(
        &pool,
        card_id,
        CashKind::Withdrawal,
        None,
        amount,
        day(),
        None,
    )
    .await;

    assert_eq!(balance(&pool, chequing_id).await, dec!(-5));
    assert!(matches!(blocked, Err(Error::InsufficientFunds)));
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

    assert!(matches!(result, Err(Error::Db(_))));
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
async fn cannot_sell_shares_held_in_another_account(pool: SqlitePool) {
    let tfsa = account(&pool, "TFSA").await;
    let rrsp = account(&pool, "RRSP").await;
    seed_buy(&pool, tfsa, "XEQT.TO", "10", "300").await;

    let result = insert_sell(
        &pool,
        rrsp,
        Position::new("XEQT.TO", dec!(1)),
        cad(dec!(30)),
        day(),
        None,
    )
    .await;

    assert!(matches!(result, Err(Error::InsufficientShares { .. })));
}

#[sqlx::test]
async fn cannot_sell_the_same_shares_twice(pool: SqlitePool) {
    let id = account(&pool, "TFSA").await;
    seed_buy(&pool, id, "XEQT.TO", "10", "300").await;
    let ten = Position::new("XEQT.TO", dec!(10));
    insert_sell(&pool, id, ten, cad(dec!(300)), day(), None)
        .await
        .unwrap();

    let one = Position::new("XEQT.TO", dec!(1));
    let result = insert_sell(&pool, id, one, cad(dec!(30)), day(), None).await;

    assert!(matches!(result, Err(Error::InsufficientShares { .. })));
    assert!(account_holdings(&pool, id).await.unwrap().is_empty());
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
async fn cannot_transfer_more_than_the_balance(pool: SqlitePool) {
    let from = account(&pool, "Chequing").await;
    let to = account(&pool, "Savings").await;
    deposit(&pool, from, dec!(100)).await;

    let result = insert_transfer(&pool, from, to, cad(dec!(100.01)), day(), None).await;

    assert!(matches!(result, Err(Error::InsufficientFunds)));
    assert_eq!(balance(&pool, from).await, dec!(100));
    assert_eq!(balance(&pool, to).await, Decimal::ZERO);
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
async fn cannot_convert_more_than_the_balance(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    deposit(&pool, id, dec!(50)).await;
    let usd = Money::new(dec!(72), Currency::USD);

    let result = insert_conversion(&pool, id, cad(dec!(100)), usd, day(), None).await;

    assert!(matches!(result, Err(Error::InsufficientFunds)));
    assert_eq!(
        get_all_transctions_in_account(&pool, id)
            .await
            .unwrap()
            .len(),
        1
    );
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
async fn opening_balance_sets_the_starting_amount_once(pool: SqlitePool) {
    use dorsal_finance::queries::insert_opening_balance;
    let id = account(&pool, "Chequing").await;

    insert_opening_balance(&pool, id, cad(dec!(100)), day(), None)
        .await
        .unwrap();
    assert_eq!(balance(&pool, id).await, dec!(100));

    let result = insert_opening_balance(&pool, id, cad(dec!(5)), day(), None).await;
    assert!(matches!(result, Err(Error::DuplicateOpeningBalance(_))));
    assert_eq!(balance(&pool, id).await, dec!(100));

    // one per currency
    let usd = Money::new(dec!(5), Currency::USD);
    insert_opening_balance(&pool, id, usd, day(), None)
        .await
        .unwrap();

    let result = insert_opening_balance(&pool, id, cad(Decimal::ZERO), day(), None).await;
    assert!(matches!(result, Err(Error::InvalidAmount)));
}

#[sqlx::test]
async fn only_accounts_that_allow_it_can_open_in_debt(pool: SqlitePool) {
    use dorsal_finance::queries::insert_opening_balance;
    let chequing = account(&pool, "Chequing").await;
    let loan = Account::new("Loan".into(), AccountKind::Loan);
    let loan_id = loan.id;
    insert_account(&pool, loan).await.unwrap();

    let result = insert_opening_balance(&pool, chequing, cad(dec!(-1)), day(), None).await;
    assert!(matches!(result, Err(Error::InsufficientFunds)));

    insert_opening_balance(&pool, loan_id, cad(dec!(-500)), day(), None)
        .await
        .unwrap();
    assert_eq!(balance(&pool, loan_id).await, dec!(-500));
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

    let saved = dorsal_finance::queries::get_transaction_by_id(&pool, made)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(saved.occurred_on, day());
    assert_eq!(saved.note.as_deref(), Some("pay"));
}

#[sqlx::test]
async fn backdated_sells_cannot_use_shares_not_yet_held(pool: SqlitePool) {
    let id = account(&pool, "TFSA").await;
    seed_buy(&pool, id, "XEQT.TO", "10", "300").await; // 2026-01-01
    let ten = || Position::new("XEQT.TO", dec!(10));

    let before_buy = chrono::NaiveDate::from_ymd_opt(2025, 12, 31).unwrap();
    let result = insert_sell(&pool, id, ten(), cad(dec!(300)), before_buy, None).await;
    assert!(matches!(result, Err(Error::InsufficientShares { .. })));

    // already sold in June, so an earlier sale of the same shares must fail too
    insert_sell(&pool, id, ten(), cad(dec!(300)), day(), None)
        .await
        .unwrap();
    let march = chrono::NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
    let result = insert_sell(&pool, id, ten(), cad(dec!(300)), march, None).await;
    assert!(matches!(result, Err(Error::InsufficientShares { .. })));
}
