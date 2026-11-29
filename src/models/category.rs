use crate::error::{Error, Result};
use uuid::Uuid;

/// Only used to write and display paths like "Food/Groceries". Names themselves can't contain it.
pub const CATEGORY_DELIMITER: char = '/';

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub struct CategoryId(pub Uuid);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub id: CategoryId,
    /// None for top-level categories
    pub parent_id: Option<CategoryId>,
    /// this level only, e.g. "Groceries", not "Food/Groceries"
    pub name: String,
    pub archived: bool,
}

/// One level of a category name: trimmed, non-empty, no delimiter.
pub fn validate_name(raw: &str) -> Result<String> {
    let name = raw.trim();
    if name.is_empty() || name.contains(CATEGORY_DELIMITER) {
        return Err(Error::InvalidCategoryName(raw.to_string()));
    }
    Ok(name.to_string())
}

/// Builds "Food/Groceries" by walking up the parent chain.
/// Pass the full list (including archived), or an archived ancestor makes this return None.
pub fn category_path(all: &[Category], id: CategoryId) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    let mut current = Some(id);
    while let Some(cid) = current {
        if parts.len() > all.len() {
            return None; // would only happen with a cycle, which the queries prevent
        }
        let c = all.iter().find(|c| c.id == cid)?;
        parts.push(&c.name);
        current = c.parent_id;
    }
    parts.reverse();
    Some(parts.join(&CATEGORY_DELIMITER.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn category(parent_id: Option<CategoryId>, name: &str) -> Category {
        Category {
            id: CategoryId(Uuid::new_v4()),
            parent_id,
            name: name.into(),
            archived: false,
        }
    }

    #[test]
    fn names_are_trimmed() {
        assert_eq!(validate_name("  Food ").unwrap(), "Food");
    }

    #[test]
    fn blank_names_and_slashes_are_rejected() {
        for raw in ["", "   ", "Food/Groceries"] {
            let result = validate_name(raw);
            assert!(
                matches!(result, Err(Error::InvalidCategoryName(_))),
                "{raw:?} gave {result:?}"
            );
        }
    }

    #[test]
    fn path_joins_ancestors() {
        let food = category(None, "Food");
        let groceries = category(Some(food.id), "Groceries");
        let id = groceries.id;

        let path = category_path(&[food, groceries], id);

        assert_eq!(path.as_deref(), Some("Food/Groceries"));
    }

    #[test]
    fn path_is_none_when_a_parent_is_missing() {
        let orphan = category(Some(CategoryId(Uuid::new_v4())), "Groceries");
        let id = orphan.id;

        assert_eq!(category_path(&[orphan], id), None);
    }

    #[test]
    fn path_is_none_for_a_cycle() {
        let mut a = category(None, "A");
        let b = category(Some(a.id), "B");
        a.parent_id = Some(b.id);
        let id = a.id;

        assert_eq!(category_path(&[a, b], id), None);
    }
}
