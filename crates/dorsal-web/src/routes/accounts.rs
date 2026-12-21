use crate::{error::AppError, state::AppState};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use dorsal_core::{
    error::Error as CoreError,
    models::{Account, AccountKind},
    queries::{get_account_by_id, get_all_accounts, insert_account},
};
use serde::{Deserialize, Serialize};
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
    kind: String,
    allow_negative: bool,
}

impl From<Account> for AccountDto {
    fn from(a: Account) -> Self {
        AccountDto {
            id: a.id,
            name: a.name,
            kind: format!("{:?}", a.kind),
            allow_negative: a.allow_negative,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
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
    Path(id): Path<Uuid>,
) -> Result<Json<AccountDto>, AppError> {
    let account = get_account_by_id(&s.pool, id)
        .await?
        .ok_or(CoreError::AccountNotFound(id))?;
    Ok(Json(account.into()))
}

async fn create(
    State(s): State<AppState>,
    Json(body): Json<NewAccount>,
) -> Result<(StatusCode, Json<AccountDto>), AppError> {
    let mut account = Account::new(body.name, body.kind.into());
    if let Some(allow) = body.allow_negative {
        account = account.with_allow_negative(allow);
    }
    let dto = AccountDto {
        id: account.id,
        name: account.name.clone(),
        kind: format!("{:?}", account.kind),
        allow_negative: account.allow_negative,
    };
    insert_account(&s.pool, account).await?;
    Ok((StatusCode::CREATED, Json(dto)))
}
