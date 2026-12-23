use crate::{
    error::AppError,
    extract::{ApiJson, ApiPath, ApiQuery},
    state::AppState,
};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, put},
};
use dorsal_core::{
    error::Error as CoreError,
    models::{Category, CategoryId},
    queries::{
        create_category, delete_category, get_all_categories, get_category_by_id, move_category,
        rename_category, set_category_archived,
    },
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/categories", get(list).post(create))
        .route("/categories/{id}", get(get_one).delete(remove))
        .route("/categories/{id}/name", put(rename))
        .route("/categories/{id}/parent", put(set_parent))
        .route("/categories/{id}/archived", put(set_archived))
}

#[derive(Serialize)]
struct CategoryDto {
    id: Uuid,
    parent_id: Option<Uuid>,
    name: String,
    archived: bool,
}

impl From<Category> for CategoryDto {
    fn from(c: Category) -> Self {
        CategoryDto {
            id: c.id.0,
            parent_id: c.parent_id.map(|p| p.0),
            name: c.name,
            archived: c.archived,
        }
    }
}

#[derive(Deserialize)]
struct ListQuery {
    #[serde(default)]
    include_archived: bool,
}

#[derive(Deserialize)]
struct NewCategory {
    name: String,
    parent_id: Option<Uuid>,
}

#[derive(Deserialize)]
struct NameBody {
    name: String,
}

#[derive(Deserialize)]
struct ParentBody {
    // null means top level. Must be sent, so a typo in the key can't move a category there.
    #[serde(deserialize_with = "Option::deserialize")]
    parent_id: Option<Uuid>,
}

#[derive(Deserialize)]
struct ArchivedBody {
    archived: bool,
}

async fn load(pool: &SqlitePool, id: Uuid) -> Result<Json<CategoryDto>, AppError> {
    let category = get_category_by_id(pool, CategoryId(id))
        .await?
        .ok_or(CoreError::CategoryNotFound(id))?;
    Ok(Json(category.into()))
}

async fn list(
    State(s): State<AppState>,
    ApiQuery(q): ApiQuery<ListQuery>,
) -> Result<Json<Vec<CategoryDto>>, AppError> {
    let categories = get_all_categories(&s.pool, q.include_archived).await?;
    Ok(Json(categories.into_iter().map(Into::into).collect()))
}

async fn get_one(
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<CategoryDto>, AppError> {
    load(&s.pool, id).await
}

async fn create(
    State(s): State<AppState>,
    ApiJson(body): ApiJson<NewCategory>,
) -> Result<(StatusCode, Json<CategoryDto>), AppError> {
    let category = create_category(&s.pool, body.parent_id.map(CategoryId), &body.name).await?;
    Ok((StatusCode::CREATED, Json(category.into())))
}

async fn rename(
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<NameBody>,
) -> Result<Json<CategoryDto>, AppError> {
    rename_category(&s.pool, CategoryId(id), &body.name).await?;
    load(&s.pool, id).await
}

async fn set_parent(
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<ParentBody>,
) -> Result<Json<CategoryDto>, AppError> {
    move_category(&s.pool, CategoryId(id), body.parent_id.map(CategoryId)).await?;
    load(&s.pool, id).await
}

async fn set_archived(
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<ArchivedBody>,
) -> Result<Json<CategoryDto>, AppError> {
    set_category_archived(&s.pool, CategoryId(id), body.archived).await?;
    load(&s.pool, id).await
}

async fn remove(
    State(s): State<AppState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<StatusCode, AppError> {
    delete_category(&s.pool, CategoryId(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}
