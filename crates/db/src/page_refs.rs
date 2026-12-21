//! Which book and page each entry is on (migration 0050).

use std::collections::HashMap;

use sqlx::Row;

use crate::{Db, DbError};

/// (table, id as text) -> (sourcebook id, printed page)
pub type PageRefs = HashMap<(String, String), (i64, i64)>;

impl Db {
    pub async fn load_page_refs(&self) -> Result<PageRefs, DbError> {
        let rows = sqlx::query("SELECT kind, item_id, sourcebook_id, page FROM page_refs").fetch_all(&self.pool).await?;
        let mut out = HashMap::with_capacity(rows.len());
        for r in &rows {
            out.insert((r.try_get("kind")?, r.try_get("item_id")?), (r.try_get("sourcebook_id")?, r.try_get("page")?));
        }
        Ok(out)
    }
}
