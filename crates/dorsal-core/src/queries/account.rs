use crate::error::Result;
use crate::models::{Account, AccountKind};
use uuid::Uuid;

pub async fn insert_account<'e, E>(exec: E, account: Account) -> Result<()>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    sqlx::query!(
        "INSERT INTO accounts (id, name, kind, allow_negative) VALUES (?, ?, ?, ?)",
        account.id,
        account.name,
        account.kind,
        account.allow_negative,
    )
    .execute(exec)
    .await?;

    Ok(())
}

//QUERIES SHOULD BE DONE VIA ID AND NOT ACCOUNT NAME
pub async fn get_account_by_name<'e, E>(exec: E, account_name: String) -> Result<Option<Account>>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    Ok(sqlx::query_as!(
        Account,
        r#"SELECT id as "id!: Uuid",
     name as "name!",
     kind as "kind!: AccountKind",
     allow_negative as "allow_negative!: bool"
     FROM accounts WHERE name = ?"#,
        account_name
    )
    .fetch_optional(exec)
    .await?)
}

//QUERIES SHOULD BE DONE VIA ID AND NOT ACCOUNT NAME
pub async fn get_account_by_id<'e, E>(exec: E, account_id: Uuid) -> Result<Option<Account>>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    Ok(sqlx::query_as!(
        Account,
        r#"SELECT id as "id!: Uuid",
     name as "name!",
     kind as "kind!: AccountKind",
     allow_negative as "allow_negative!: bool"
     FROM accounts WHERE id = ?"#,
        account_id
    )
    .fetch_optional(exec)
    .await?)
}

pub async fn get_all_accounts<'e, E>(exec: E) -> Result<Vec<Account>>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    Ok(sqlx::query_as!(
        Account,
        r#"SELECT id as "id!: Uuid",
            name as "name!",
            kind as "kind!: AccountKind",
            allow_negative as "allow_negative!: bool"
            FROM accounts
            ORDER BY name COLLATE NOCASE, name
        "#
    )
    .fetch_all(exec)
    .await?)
}
