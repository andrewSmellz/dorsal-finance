use crate::{
    error::AppError,
    extract::{ApiJson, ApiPath},
    state::AppState,
};
use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use dorsal_core::{
    error::Error as CoreError,
    models::{Account, AccountKind},
    queries::{get_account_by_id, get_all_accounts, insert_account},
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/accounts", get(list).post(create))
        .route("/accounts/{id}", get(get_one))
}

#[derive(Serialize)]
struct AccountDto {
    id: Uuid,
    name: String,
    kind: KindDto,
    allow_negative: bool,
}

impl From<Account> for AccountDto {
    fn from(a: Account) -> Self {
        AccountDto {
            id: a.id,
            name: a.name,
            kind: a.kind.into(),
            allow_negative: a.allow_negative,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum KindDto {
    Tfsa,
    Rrsp,
    Fhsa,
    Unregistered,
    Chequing,
    Saving,
    CreditCard,
    Loan,
    Cash,
}

impl From<KindDto> for AccountKind {
    fn from(k: KindDto) -> Self {
        match k {
            KindDto::Tfsa => AccountKind::TFSA,
            KindDto::Rrsp => AccountKind::RRSP,
            KindDto::Fhsa => AccountKind::FHSA,
            KindDto::Unregistered => AccountKind::Unregistered,
            KindDto::Chequing => AccountKind::Chequing,
            KindDto::Saving => AccountKind::Saving,
            KindDto::CreditCard => AccountKind::CreditCard,
            KindDto::Loan => AccountKind::Loan,
            KindDto::Cash => AccountKind::Cash,
        }
    }
}

impl From<AccountKind> for KindDto {
    fn from(k: AccountKind) -> Self {
        match k {
            AccountKind::TFSA => KindDto::Tfsa,
            AccountKind::RRSP => KindDto::Rrsp,
            AccountKind::FHSA => KindDto::Fhsa,
            AccountKind::Unregistered => KindDto::Unregistered,
            AccountKind::Chequing => KindDto::Chequing,
            AccountKind::Saving => KindDto::Saving,
            AccountKind::CreditCard => KindDto::CreditCard,
            AccountKind::Loan => KindDto::Loan,
            AccountKind::Cash => KindDto::Cash,
        }
    }
}

#[derive(Deserialize)]
struct NewAccount {
    name: String,
    kind: KindDto,
    allow_negative: Option<bool>,
}

async fn list(State(s): State<AppState>) -> Result<Json<Vec<AccountDto>>, AppError> {
    let accounts = get_all_accounts(&s.pool).await?;
    Ok(Json(accounts.into_iter().map(Into::into).collect()))
}

async fn get_one(
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<AccountDto>, AppError> {
    Ok(Json(require_account(&s.pool, id).await?.into()))
}

async fn create(
    State(s): State<AppState>,
    ApiJson(body): ApiJson<NewAccount>,
) -> Result<(StatusCode, Json<AccountDto>), AppError> {
    let mut account = Account::new(body.name, body.kind.into());
    if let Some(allow) = body.allow_negative {
        account = account.with_allow_negative(allow);
    }
    let account = insert_account(&s.pool, account).await?;
    Ok((StatusCode::CREATED, Json(account.into())))
}

pub async fn require_account(pool: &SqlitePool, id: Uuid) -> Result<Account, AppError> {
    let account = get_account_by_id(pool, id).await?;
    Ok(account.ok_or(CoreError::AccountNotFound(id))?)
}
