mod common;

use common::{account, cad, deposit};
use dorsal_finance::{
    error::Error,
    models::{CashKind, Category, CategoryId, category::category_path},
    queries::{
        category::{
            create_category, delete_category, get_all_categories, move_category, rename_category,
            set_category_archived,
        },
        transaction::insert_cash_flow,
    },
};
use rust_decimal::dec;
use sqlx::SqlitePool;

async fn create(pool: &SqlitePool, parent: Option<CategoryId>, name: &str) -> CategoryId {
    create_category(pool, parent, name).await.unwrap().id
}

async fn find(pool: &SqlitePool, id: CategoryId) -> Category {
    let all = get_all_categories(pool, true).await.unwrap();
    all.into_iter().find(|c| c.id == id).unwrap()
}

#[sqlx::test]
async fn sibling_names_are_unique_ignoring_case(pool: SqlitePool) {
    let travel = create(&pool, None, "Travel").await;
    let work = create(&pool, None, "Work").await;
    create(&pool, Some(travel), "Meals").await;

    let duplicate = create_category(&pool, Some(travel), "meals").await;
    let elsewhere = create_category(&pool, Some(work), "Meals").await;

    assert!(matches!(duplicate, Err(Error::DuplicateCategory(_))));
    assert!(elsewhere.is_ok(), "{elsewhere:?}");
}

#[sqlx::test]
async fn path_follows_the_parent_chain(pool: SqlitePool) {
    let travel = create(&pool, None, "Travel").await;
    let hotels = create(&pool, Some(travel), "  Hotels ").await;

    let all = get_all_categories(&pool, true).await.unwrap();

    assert_eq!(
        category_path(&all, hotels).as_deref(),
        Some("Travel/Hotels")
    );
}

#[sqlx::test]
async fn cannot_move_a_category_under_its_descendant(pool: SqlitePool) {
    let a = create(&pool, None, "A").await;
    let b = create(&pool, Some(a), "B").await;
    let c = create(&pool, Some(b), "C").await;

    let result = move_category(&pool, a, Some(c)).await;

    assert!(matches!(result, Err(Error::CategoryCycle)));
    assert_eq!(find(&pool, a).await.parent_id, None);
}

#[sqlx::test]
async fn archiving_a_parent_archives_descendants(pool: SqlitePool) {
    let a = create(&pool, None, "A").await;
    let b = create(&pool, Some(a), "B").await;
    let c = create(&pool, Some(b), "C").await;

    set_category_archived(&pool, a, true).await.unwrap();

    assert!(find(&pool, b).await.archived);
    assert!(find(&pool, c).await.archived);
    let child_first = set_category_archived(&pool, b, false).await;
    assert!(matches!(child_first, Err(Error::CategoryArchived(_))));
}

#[sqlx::test]
async fn cannot_delete_a_category_with_children(pool: SqlitePool) {
    let a = create(&pool, None, "A").await;
    create(&pool, Some(a), "B").await;

    let result = delete_category(&pool, a).await;

    assert!(matches!(result, Err(Error::CategoryHasChildren(_))));
}

#[sqlx::test]
async fn cannot_delete_a_used_category(pool: SqlitePool) {
    let id = account(&pool, "Chequing").await;
    deposit(&pool, id, dec!(100)).await;
    let a = create(&pool, None, "A").await;
    insert_cash_flow(&pool, id, CashKind::Expense, Some(a), cad(dec!(1)), None)
        .await
        .unwrap();

    let result = delete_category(&pool, a).await;

    assert!(matches!(result, Err(Error::CategoryInUse(_))));
}

#[sqlx::test]
async fn unused_category_can_be_deleted(pool: SqlitePool) {
    let a = create(&pool, None, "A").await;

    delete_category(&pool, a).await.unwrap();

    let all = get_all_categories(&pool, true).await.unwrap();
    assert!(all.iter().all(|c| c.id != a));
}

#[sqlx::test]
async fn rename_changes_the_name_unless_a_sibling_has_it(pool: SqlitePool) {
    let a = create(&pool, None, "A").await;
    create(&pool, None, "B").await;

    rename_category(&pool, a, "C").await.unwrap();
    let clash = rename_category(&pool, a, "b").await;

    assert!(matches!(clash, Err(Error::DuplicateCategory(_))));
    assert_eq!(find(&pool, a).await.name, "C");
}

#[sqlx::test]
async fn renaming_a_missing_category_fails(pool: SqlitePool) {
    let a = create(&pool, None, "A").await;
    delete_category(&pool, a).await.unwrap();

    let result = rename_category(&pool, a, "B").await;

    assert!(matches!(result, Err(Error::CategoryNotFound(_))));
}

#[sqlx::test]
async fn move_changes_the_parent(pool: SqlitePool) {
    let a = create(&pool, None, "A").await;
    let b = create(&pool, None, "B").await;

    move_category(&pool, b, Some(a)).await.unwrap();

    assert_eq!(find(&pool, b).await.parent_id, Some(a));
}

#[sqlx::test]
async fn unarchive_restores_a_category(pool: SqlitePool) {
    let a = create(&pool, None, "A").await;
    set_category_archived(&pool, a, true).await.unwrap();

    set_category_archived(&pool, a, false).await.unwrap();

    assert!(!find(&pool, a).await.archived);
}
