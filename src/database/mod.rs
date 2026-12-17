use anyhow::Result;
use sqlx::SqlitePool;

mod sqlite;

#[derive(Debug, Clone)]
pub struct SqliteDb {
    pool: SqlitePool,
}

pub trait Database: Clone {
    async fn tables(&self) -> Result<Vec<String>>;
    async fn schema(&self, table: &str) -> Result<String>;
    async fn columns(&self, table: &str) -> Result<Vec<String>>;
    async fn row_count(&self, table: &str, filter: Option<&str>) -> Result<usize>;
    async fn rows(
        &self,
        table: &str,
        offset: usize,
        limit: usize,
        filter: Option<&str>,
        order_by: Option<&str>,
        descending: bool,
    ) -> Result<Vec<Vec<serde_json::Value>>>;
    async fn row_index(
        &self,
        table: &str,
        row: &[serde_json::Value],
        filter: Option<&str>,
        order_by: &str,
        descending: bool,
    ) -> Result<Option<usize>>;
}
