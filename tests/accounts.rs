mod common;

use dorsal_finance::{
    models::{Account, AccountKind},
    queries::{get_account_by_id, get_all_accounts, insert_account},
};
use sqlx::SqlitePool;

/// Catches the Rust enum and the SQL CHECK list drifting apart.
#[sqlx::test]
async fn every_account_kind_round_trips(pool: SqlitePool) {
    use AccountKind::*;
    let kinds = [
        TFSA,
        RRSP,
        FHSA,
        Unregistered,
        Chequing,
        Saving,
        CreditCard,
        Loan,
        Cash,
    ];
    let count = kinds.len();

    for (i, kind) in kinds.into_iter().enumerate() {
        let account = Account::new(format!("account {i}"), kind);
        let id = account.id;
        let expected = format!("{account:?}");
        insert_account(&pool, account).await.unwrap();

        let stored = get_account_by_id(&pool, id).await.unwrap().unwrap();

        assert_eq!(format!("{stored:?}"), expected);
    }
    assert_eq!(get_all_accounts(&pool).await.unwrap().len(), count);
}

#[sqlx::test]
async fn duplicate_names_are_rejected(pool: SqlitePool) {
    common::account(&pool, "Chequing").await;

    let again = Account::new("Chequing".into(), AccountKind::Saving);
    let result = insert_account(&pool, again).await;

    assert!(result.is_err());
}
