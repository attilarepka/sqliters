use anyhow::Result;
use sqlx::SqlitePool;

mod sqlite;

#[derive(Debug, Clone)]
pub struct SqliteDb {
    pool: SqlitePool,
    path: String,
}

#[derive(Debug, Clone)]
pub struct QueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<serde_json::Value>>,
    pub truncated: bool,
}

#[derive(Debug, Clone)]
pub struct ForeignKeyTarget {
    pub table: String,
    pub order_by: String,
    pub row: Vec<serde_json::Value>,
}

#[derive(Debug, Clone)]
pub struct HealthReport {
    pub table_count: usize,
    pub index_count: usize,
    pub integrity_messages: Vec<String>,
    pub foreign_key_violations: Vec<Vec<serde_json::Value>>,
}

#[derive(Debug, Clone, Copy)]
pub struct RowPageRequest<'a> {
    pub table: &'a str,
    pub offset: usize,
    pub limit: usize,
    pub filter: Option<&'a str>,
    pub filter_column: Option<&'a str>,
    pub order_by: Option<&'a str>,
    pub descending: bool,
}

pub trait Database: Clone {
    async fn tables(&self) -> Result<Vec<String>>;
    async fn schema(&self, table: &str) -> Result<String>;
    async fn columns(&self, table: &str) -> Result<Vec<String>>;
    async fn row_count(&self, table: &str, filter: Option<&str>) -> Result<usize>;
    async fn row_count_in_column(
        &self,
        table: &str,
        filter: Option<&str>,
        column: Option<&str>,
    ) -> Result<usize> {
        if column.is_some() {
            anyhow::bail!("column-specific filtering is not supported");
        }
        self.row_count(table, filter).await
    }
    async fn rows(
        &self,
        table: &str,
        offset: usize,
        limit: usize,
        filter: Option<&str>,
        order_by: Option<&str>,
        descending: bool,
    ) -> Result<Vec<Vec<serde_json::Value>>>;
    async fn rows_in_column(
        &self,
        request: RowPageRequest<'_>,
    ) -> Result<Vec<Vec<serde_json::Value>>> {
        if request.filter_column.is_some() {
            anyhow::bail!("column-specific filtering is not supported");
        }
        self.rows(
            request.table,
            request.offset,
            request.limit,
            request.filter,
            request.order_by,
            request.descending,
        )
        .await
    }
    async fn row_index(
        &self,
        table: &str,
        row: &[serde_json::Value],
        filter: Option<&str>,
        order_by: &str,
        descending: bool,
    ) -> Result<Option<usize>>;
    async fn row_index_in_column(
        &self,
        table: &str,
        row: &[serde_json::Value],
        filter: Option<&str>,
        filter_column: Option<&str>,
        order_by: &str,
        descending: bool,
    ) -> Result<Option<usize>> {
        if filter_column.is_some() {
            anyhow::bail!("column-specific filtering is not supported");
        }
        self.row_index(table, row, filter, order_by, descending)
            .await
    }
    async fn query_readonly(&self, _query: &str) -> Result<QueryResult> {
        anyhow::bail!("SQL queries are not supported by this database");
    }
    async fn health_report(&self) -> Result<HealthReport> {
        anyhow::bail!("database health checks are not supported by this database");
    }
    async fn foreign_key_target(
        &self,
        _table: &str,
        _row: &[serde_json::Value],
        _active_column: usize,
    ) -> Result<Option<ForeignKeyTarget>> {
        anyhow::bail!("foreign-key navigation is not supported by this database");
    }
    fn database_path(&self) -> Option<&str> {
        None
    }
    async fn reopen_database(&self, _path: &str) -> Result<Self>
    where
        Self: Sized,
    {
        anyhow::bail!("switching databases is not supported by this database");
    }
}
