use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions, SqliteRow},
    AssertSqlSafe, Column, Executor, Row, SqlSafeStr, TypeInfo, ValueRef,
};

use crate::database::{
    Database, ForeignKeyTarget, HealthReport, QueryResult, RowPageRequest, SqliteDb,
};

const QUERY_ROW_LIMIT: usize = 1_000;

impl SqliteDb {
    pub async fn connect(path: &str, create_if_missing: bool) -> Result<Self> {
        let display_path = if create_if_missing {
            path.to_owned()
        } else {
            std::fs::canonicalize(path)
                .with_context(|| format!("could not resolve database path {path}"))?
                .to_string_lossy()
                .into_owned()
        };
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(create_if_missing);
        let options = if create_if_missing {
            options
        } else {
            options.read_only(true)
        };

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;

        Ok(Self {
            pool,
            path: display_path,
        })
    }

    #[cfg(test)]
    pub async fn memory() -> Result<Self> {
        let options = SqliteConnectOptions::new().in_memory(true);

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;

        Ok(Self {
            pool,
            path: String::from(":memory:"),
        })
    }
}

impl Database for SqliteDb {
    async fn tables(&self) -> Result<Vec<String>> {
        let rows = sqlx::query(
            "SELECT name FROM sqlite_master WHERE type='table' AND substr(name, 1, 7) != 'sqlite_' ORDER BY name",
        )
            .fetch_all(&self.pool)
            .await?;

        let table_names = rows
            .into_iter()
            .map(|row: SqliteRow| row.get::<String, &str>("name"))
            .collect::<Vec<String>>();

        Ok(table_names)
    }

    async fn schema(&self, table: &str) -> Result<String> {
        let rows = sqlx::query_scalar::<_, String>(
            r"
            SELECT sql
            FROM sqlite_schema
            WHERE tbl_name = ?1
              AND sql IS NOT NULL
            ORDER BY type = 'table' DESC, type, name
            ",
        )
        .bind(table)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.join(";\n"))
    }

    async fn columns(&self, table: &str) -> Result<Vec<String>> {
        let query = format!("PRAGMA table_info({})", quote_identifier(table));

        let rows = sqlx::query(AssertSqlSafe(query.as_str()))
            .fetch_all(&self.pool)
            .await?;

        Ok(rows
            .into_iter()
            .map(|r| r.try_get::<String, _>("name"))
            .collect::<Result<_, _>>()?)
    }

    async fn row_count(&self, table: &str, filter: Option<&str>) -> Result<usize> {
        self.row_count_in_column(table, filter, None).await
    }

    async fn row_count_in_column(
        &self,
        table: &str,
        filter: Option<&str>,
        column: Option<&str>,
    ) -> Result<usize> {
        let (where_clause, patterns) = self.search_clause(table, filter, column).await?;
        let query = format!(
            "SELECT COUNT(*) FROM {}{where_clause}",
            quote_identifier(table)
        );
        let mut query = sqlx::query_scalar::<_, i64>(AssertSqlSafe(query.as_str()));
        for pattern in patterns {
            query = query.bind(pattern);
        }
        let count = query.fetch_one(&self.pool).await?;

        Ok(usize::try_from(count)?)
    }

    async fn rows(
        &self,
        table: &str,
        offset: usize,
        limit: usize,
        filter: Option<&str>,
        order_by: Option<&str>,
        descending: bool,
    ) -> Result<Vec<Vec<Value>>> {
        self.rows_in_column(RowPageRequest {
            table,
            offset,
            limit,
            filter,
            filter_column: None,
            order_by,
            descending,
        })
        .await
    }

    async fn rows_in_column(&self, request: RowPageRequest<'_>) -> Result<Vec<Vec<Value>>> {
        let RowPageRequest {
            table,
            offset,
            limit,
            filter,
            filter_column,
            order_by,
            descending,
        } = request;
        let (where_clause, patterns) = self.search_clause(table, filter, filter_column).await?;
        let order_clause = if let Some(column) = order_by {
            let columns = self.columns(table).await?;
            format!(" {}", order_by_clause(&columns, column, descending))
        } else {
            String::new()
        };
        let query = format!(
            "SELECT * FROM {}{where_clause}{order_clause} LIMIT ? OFFSET ?",
            quote_identifier(table)
        );
        let mut query = sqlx::query(AssertSqlSafe(query.as_str()));
        for pattern in patterns {
            query = query.bind(pattern);
        }
        let rows = query
            .bind(i64::try_from(limit)?)
            .bind(i64::try_from(offset)?)
            .fetch_all(&self.pool)
            .await?;

        let mut result: Vec<Vec<Value>> = Vec::with_capacity(rows.len());

        for row in rows {
            result.push(sqlite_row_values(&row)?);
        }

        Ok(result)
    }

    async fn row_index(
        &self,
        table: &str,
        row: &[Value],
        filter: Option<&str>,
        order_by: &str,
        descending: bool,
    ) -> Result<Option<usize>> {
        self.row_index_in_column(table, row, filter, None, order_by, descending)
            .await
    }

    async fn row_index_in_column(
        &self,
        table: &str,
        row: &[Value],
        filter: Option<&str>,
        filter_column: Option<&str>,
        order_by: &str,
        descending: bool,
    ) -> Result<Option<usize>> {
        let columns = self.columns(table).await?;
        if columns.len() != row.len() {
            return Err(anyhow!(
                "selected row has {} values but table {table} has {} columns",
                row.len(),
                columns.len()
            ));
        }

        let (where_clause, patterns) = self.search_clause(table, filter, filter_column).await?;
        let order_clause = order_by_clause(&columns, order_by, descending);
        let mut position_alias = String::from("__sqliters_position");
        while columns
            .iter()
            .any(|column| column.eq_ignore_ascii_case(&position_alias))
        {
            position_alias.push('_');
        }
        let position_identifier = quote_identifier(&position_alias);
        let row_match = columns
            .iter()
            .zip(row)
            .map(|(column, value)| {
                let column = format!("ordered.{}", quote_identifier(column));
                if value.is_string() {
                    format!(
                        "({column} IS ? OR (typeof({column}) = 'blob' AND lower(hex({column})) = lower(?)))"
                    )
                } else {
                    format!("{column} IS ?")
                }
            })
            .collect::<Vec<_>>()
            .join(" AND ");
        let query = format!(
            "SELECT ordered.{position_identifier} FROM (\
                SELECT ROW_NUMBER() OVER ({order_clause}) - 1 AS {position_identifier}, * \
                FROM {}{where_clause}\
            ) AS ordered WHERE {row_match} LIMIT 1",
            quote_identifier(table)
        );
        let mut query = sqlx::query_scalar::<_, i64>(AssertSqlSafe(query.as_str()));
        for pattern in patterns {
            query = query.bind(pattern);
        }
        for value in row {
            query = match value {
                Value::Null => query.bind(Option::<String>::None),
                Value::Bool(value) => query.bind(i64::from(*value)),
                Value::Number(value) => {
                    if let Some(value) = value.as_i64() {
                        query.bind(value)
                    } else if let Some(value) = value.as_f64() {
                        query.bind(value)
                    } else {
                        return Err(anyhow!("selected row contains an unsupported number"));
                    }
                }
                Value::String(value) => query.bind(value.clone()),
                Value::Array(_) | Value::Object(_) => {
                    return Err(anyhow!("selected row contains a non-SQLite value"));
                }
            };
            if let Value::String(value) = value {
                query = query.bind(value.clone());
            }
        }

        query
            .fetch_optional(&self.pool)
            .await?
            .map(usize::try_from)
            .transpose()
            .map_err(Into::into)
    }

    async fn query_readonly(&self, query: &str) -> Result<QueryResult> {
        let query = query.trim().trim_end_matches(';').trim();
        let keyword = query
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        if query.is_empty() || !matches!(keyword.as_str(), "SELECT" | "WITH") {
            bail!("query mode accepts one read-only SELECT or WITH statement");
        }

        let bounded_query = format!(
            "SELECT * FROM ({query}) AS __sqliters_result LIMIT {}",
            QUERY_ROW_LIMIT + 1
        );
        let description = self
            .pool
            .describe(AssertSqlSafe(bounded_query.as_str()).into_sql_str())
            .await?;
        let columns = description
            .columns()
            .iter()
            .map(|column| column.name().to_owned())
            .collect();
        let mut rows = sqlx::query(AssertSqlSafe(bounded_query.as_str()))
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(sqlite_row_values)
            .collect::<Result<Vec<_>>>()?;
        let truncated = rows.len() > QUERY_ROW_LIMIT;
        rows.truncate(QUERY_ROW_LIMIT);
        Ok(QueryResult {
            columns,
            rows,
            truncated,
        })
    }

    async fn health_report(&self) -> Result<HealthReport> {
        let table_count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM sqlite_schema WHERE type = 'table' AND substr(name, 1, 7) != 'sqlite_'",
        )
        .fetch_one(&self.pool)
        .await?;
        let index_count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM sqlite_schema WHERE type = 'index' AND substr(name, 1, 7) != 'sqlite_'",
        )
        .fetch_one(&self.pool)
        .await?;
        let integrity_messages = sqlx::query_scalar::<_, String>("PRAGMA quick_check")
            .fetch_all(&self.pool)
            .await?;
        let foreign_key_violations = sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(sqlite_row_values)
            .collect::<Result<Vec<_>>>()?;
        Ok(HealthReport {
            table_count: usize::try_from(table_count)?,
            index_count: usize::try_from(index_count)?,
            integrity_messages,
            foreign_key_violations,
        })
    }

    async fn foreign_key_target(
        &self,
        table: &str,
        row: &[Value],
        active_column: usize,
    ) -> Result<Option<ForeignKeyTarget>> {
        let source_columns = self.columns(table).await?;
        let Some(source_column) = source_columns.get(active_column) else {
            return Ok(None);
        };
        let foreign_keys_query = format!("PRAGMA foreign_key_list({})", quote_identifier(table));
        let foreign_keys = sqlx::query(AssertSqlSafe(foreign_keys_query.as_str()))
            .fetch_all(&self.pool)
            .await?;
        let Some(active_key) = foreign_keys.iter().find(|key| {
            key.try_get::<String, _>("from")
                .is_ok_and(|column| column == *source_column)
        }) else {
            return Ok(None);
        };
        let key_id = active_key.try_get::<i64, _>("id")?;
        let target_table = active_key.try_get::<String, _>("table")?;
        let key_columns = foreign_keys
            .iter()
            .filter(|key| key.try_get::<i64, _>("id").is_ok_and(|id| id == key_id))
            .map(|key| {
                Ok((
                    key.try_get::<i64, _>("seq")?,
                    key.try_get::<String, _>("from")?,
                    key.try_get::<Option<String>, _>("to")?.unwrap_or_default(),
                ))
            })
            .collect::<Result<Vec<_>>>()?;
        let mut key_columns = key_columns;
        key_columns.sort_by_key(|(sequence, _, _)| *sequence);
        let target_columns = if key_columns.iter().all(|(_, _, target)| target.is_empty()) {
            let query = format!("PRAGMA table_info({})", quote_identifier(&target_table));
            let target_info = sqlx::query(AssertSqlSafe(query.as_str()))
                .fetch_all(&self.pool)
                .await?;
            let mut primary_key_columns = target_info
                .iter()
                .filter_map(|column| {
                    let sequence = column.try_get::<i64, _>("pk").ok()?;
                    (sequence > 0).then(|| Ok((sequence, column.try_get::<String, _>("name")?)))
                })
                .collect::<Result<Vec<_>>>()?;
            primary_key_columns.sort_by_key(|(sequence, _)| *sequence);
            primary_key_columns
                .into_iter()
                .map(|(_, column)| column)
                .collect::<Vec<_>>()
        } else {
            key_columns
                .iter()
                .map(|(_, _, target)| target.clone())
                .collect()
        };
        if target_columns.len() != key_columns.len() {
            return Ok(None);
        }
        let mut target_values = Vec::with_capacity(key_columns.len());
        for (_, source, _) in key_columns {
            let Some(source_index) = source_columns.iter().position(|column| column == &source)
            else {
                return Ok(None);
            };
            let Some(value) = row.get(source_index) else {
                return Ok(None);
            };
            if value.is_null() {
                return Ok(None);
            }
            target_values.push(value);
        }
        let primary_key_query = format!("PRAGMA table_info({})", quote_identifier(&target_table));
        let target_info = sqlx::query(AssertSqlSafe(primary_key_query.as_str()))
            .fetch_all(&self.pool)
            .await?;
        let order_by = target_info
            .iter()
            .filter_map(|column| {
                let sequence = column.try_get::<i64, _>("pk").ok()?;
                (sequence > 0).then(|| Ok((sequence, column.try_get::<String, _>("name")?)))
            })
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .min_by_key(|(sequence, _)| *sequence)
            .map(|(_, column)| column)
            .or_else(|| target_columns.first().cloned())
            .ok_or_else(|| anyhow!("referenced table {target_table} has no columns"))?;
        let predicate = target_columns
            .iter()
            .map(|column| format!("{} IS ?", quote_identifier(column)))
            .collect::<Vec<_>>()
            .join(" AND ");
        let target_query = format!(
            "SELECT * FROM {} WHERE {predicate} LIMIT 1",
            quote_identifier(&target_table)
        );
        let mut target_query = sqlx::query(AssertSqlSafe(target_query.as_str()));
        for value in target_values {
            target_query = match value {
                Value::Null => target_query.bind(Option::<String>::None),
                Value::Bool(value) => target_query.bind(i64::from(*value)),
                Value::Number(value) => {
                    if let Some(value) = value.as_i64() {
                        target_query.bind(value)
                    } else if let Some(value) = value.as_f64() {
                        target_query.bind(value)
                    } else {
                        bail!("referenced row contains an unsupported number");
                    }
                }
                Value::String(value) => target_query.bind(value.clone()),
                Value::Array(_) | Value::Object(_) => {
                    bail!("referenced row contains a non-SQLite value");
                }
            };
        }
        let Some(target_row) = target_query.fetch_optional(&self.pool).await? else {
            return Ok(None);
        };
        Ok(Some(ForeignKeyTarget {
            table: target_table,
            order_by,
            row: sqlite_row_values(&target_row)?,
        }))
    }

    fn database_path(&self) -> Option<&str> {
        Some(&self.path)
    }

    async fn reopen_database(&self, path: &str) -> Result<Self> {
        Self::connect(path, false).await
    }
}

impl SqliteDb {
    async fn search_clause(
        &self,
        table: &str,
        filter: Option<&str>,
        filter_column: Option<&str>,
    ) -> Result<(String, Vec<String>)> {
        let Some(filter) = filter.filter(|filter| !filter.is_empty()) else {
            return Ok((String::new(), Vec::new()));
        };
        let columns = self.columns(table).await?;
        if columns.is_empty() {
            return Ok((String::from(" WHERE 0"), Vec::new()));
        }
        let columns = if let Some(column) = filter_column {
            let Some(column) = columns
                .iter()
                .find(|candidate| candidate.eq_ignore_ascii_case(column))
            else {
                bail!("unknown filter column {column} in table {table}");
            };
            vec![column]
        } else {
            columns.iter().collect()
        };
        let matches = columns
            .iter()
            .map(|column| {
                format!(
                    "CAST({} AS TEXT) LIKE ? ESCAPE '\\'",
                    quote_identifier(column)
                )
            })
            .collect::<Vec<_>>()
            .join(" OR ");
        let escaped = filter
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let pattern = format!("%{escaped}%");
        Ok((format!(" WHERE ({matches})"), vec![pattern; columns.len()]))
    }
}

fn sqlite_row_values(row: &SqliteRow) -> Result<Vec<Value>> {
    let mut values = Vec::with_capacity(row.columns().len());
    for column in row.columns() {
        let ordinal = column.ordinal();
        let raw_value = row.try_get_raw(ordinal)?;
        let value_type = raw_value.type_info();
        let type_name = value_type.name();
        let value = if raw_value.is_null() {
            Value::Null
        } else {
            match type_name {
                "INTEGER" => json!(row.get::<i64, _>(ordinal)),
                "REAL" => json!(row.get::<f64, _>(ordinal)),
                "TEXT" | "DATETIME" => json!(row.get::<String, _>(ordinal).clone()),
                "BLOB" => json!(hex::encode(row.get::<Vec<u8>, _>(ordinal)).clone()),
                other => {
                    return Err(anyhow!(
                        "unsupported SQLite runtime type {other} in column {}",
                        column.name()
                    ));
                }
            }
        };
        values.push(value);
    }
    Ok(values)
}

fn quote_identifier(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

fn order_by_clause(columns: &[String], column: &str, descending: bool) -> String {
    let mut order = vec![format!(
        "{} {}",
        quote_identifier(column),
        if descending { "DESC" } else { "ASC" }
    )];
    order.extend(
        columns
            .iter()
            .filter(|candidate| candidate.as_str() != column)
            .map(|candidate| format!("{} ASC", quote_identifier(candidate))),
    );
    format!("ORDER BY {}", order.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn test_db() -> SqliteDb {
        SqliteDb::memory().await.unwrap()
    }

    #[tokio::test]
    async fn test_db_init() {
        let db = test_db().await;
        assert_eq!(db.tables().await.unwrap().len(), 0);
    }

    #[tokio::test]
    async fn test_db_table_schema_unhappy() {
        let db = test_db().await;
        assert!(db.schema("users").await.is_ok());
    }

    #[tokio::test]
    async fn column_filter_only_matches_the_selected_column() {
        let db = test_db().await;
        sqlx::query("CREATE TABLE items (id INTEGER, name TEXT)")
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO items VALUES (1, 'blue'), (2, '2 blue')")
            .execute(&db.pool)
            .await
            .unwrap();

        assert_eq!(
            db.row_count_in_column("items", Some("blue"), Some("id"))
                .await
                .unwrap(),
            0
        );
        assert_eq!(
            db.rows_in_column(RowPageRequest {
                table: "items",
                offset: 0,
                limit: 10,
                filter: Some("blue"),
                filter_column: Some("name"),
                order_by: None,
                descending: false,
            })
            .await
            .unwrap()
            .len(),
            2
        );
        assert!(db
            .row_count_in_column("items", Some("blue"), Some("missing"))
            .await
            .is_err());
    }

    #[tokio::test]
    async fn query_mode_is_read_only_bounded_and_reports_empty_result_columns() {
        let db = test_db().await;
        sqlx::query("CREATE TABLE items (id INTEGER)")
            .execute(&db.pool)
            .await
            .unwrap();

        let empty = db
            .query_readonly("SELECT id FROM items WHERE 0")
            .await
            .unwrap();
        assert_eq!(empty.columns, vec!["id"]);
        assert!(empty.rows.is_empty());
        assert!(db.query_readonly("DELETE FROM items").await.is_err());
        assert!(db.query_readonly("SELECT 1; SELECT 2").await.is_err());

        let bounded = db
            .query_readonly(
                "WITH RECURSIVE n(value) AS (SELECT 1 UNION ALL SELECT value + 1 FROM n WHERE value < 1005) SELECT value FROM n",
            )
            .await
            .unwrap();
        assert_eq!(bounded.rows.len(), QUERY_ROW_LIMIT);
        assert!(bounded.truncated);
    }

    #[tokio::test]
    async fn health_checks_and_foreign_key_navigation_report_database_state() {
        let db = test_db().await;
        sqlx::query("PRAGMA foreign_keys = ON")
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query("CREATE TABLE people (id INTEGER PRIMARY KEY, name TEXT)")
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query(
            "CREATE TABLE orders (id INTEGER PRIMARY KEY, person_id INTEGER REFERENCES people)",
        )
        .execute(&db.pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO people VALUES (4, 'Ada')")
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO orders VALUES (12, 4)")
            .execute(&db.pool)
            .await
            .unwrap();

        let target = db
            .foreign_key_target("orders", &[json!(12), json!(4)], 1)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(target.table, "people");
        assert_eq!(target.order_by, "id");
        assert_eq!(target.row, vec![json!(4), json!("Ada")]);

        let report = db.health_report().await.unwrap();
        assert_eq!(report.table_count, 2);
        assert_eq!(report.index_count, 0);
        assert_eq!(report.integrity_messages, vec!["ok"]);
        assert!(report.foreign_key_violations.is_empty());
    }

    #[tokio::test]
    async fn file_connections_are_read_only_and_can_be_reopened() -> Result<()> {
        let path = std::env::temp_dir().join(format!(
            "sqliters-readonly-test-{}.sqlite",
            std::process::id()
        ));
        let path_text = path.to_string_lossy().into_owned();
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        let writable = SqliteDb::connect(&path_text, true).await?;
        sqlx::query("CREATE TABLE sample (id INTEGER)")
            .execute(&writable.pool)
            .await?;
        writable.pool.close().await;

        let read_only = SqliteDb::connect(&path_text, false).await?;
        assert!(read_only.database_path().unwrap().ends_with(".sqlite"));
        assert_eq!(read_only.row_count("sample", None).await?, 0);
        assert!(sqlx::query("INSERT INTO sample VALUES (1)")
            .execute(&read_only.pool)
            .await
            .is_err());
        let reopened = read_only.reopen_database(&path_text).await?;
        assert_eq!(reopened.row_count("sample", None).await?, 0);
        reopened.pool.close().await;
        read_only.pool.close().await;
        std::fs::remove_file(path)?;
        Ok(())
    }

    #[tokio::test]
    async fn rows_and_counts_support_quoted_identifiers_and_sqlite_values() {
        let db = test_db().await;
        sqlx::query(
            r#"CREATE TABLE "order table" (
                "row id" INTEGER,
                note TEXT,
                payload BLOB
            )"#,
        )
        .execute(&db.pool)
        .await
        .unwrap();
        sqlx::query(r#"INSERT INTO "order table" VALUES (?, ?, ?)"#)
            .bind(1_i64)
            .bind(None::<String>)
            .bind(vec![0, 255])
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query(r#"INSERT INTO "order table" VALUES (?, ?, ?)"#)
            .bind(2_i64)
            .bind("quoted, \"text\"")
            .bind(None::<Vec<u8>>)
            .execute(&db.pool)
            .await
            .unwrap();

        assert_eq!(
            db.columns("order table").await.unwrap(),
            vec!["row id", "note", "payload"]
        );
        assert_eq!(db.row_count("order table", None).await.unwrap(), 2);
        assert_eq!(
            db.rows("order table", 0, 1, None, None, false)
                .await
                .unwrap(),
            vec![vec![json!(1), Value::Null, json!("00ff")]]
        );
        assert_eq!(
            db.rows("order table", 1, 1, None, None, false)
                .await
                .unwrap(),
            vec![vec![json!(2), json!("quoted, \"text\""), Value::Null]]
        );
        assert_eq!(
            db.row_count("order table", Some("QUOTED")).await.unwrap(),
            1
        );
        assert_eq!(
            db.rows("order table", 0, 10, Some("quoted"), Some("row id"), true)
                .await
                .unwrap(),
            vec![vec![json!(2), json!("quoted, \"text\""), Value::Null]]
        );
        assert_eq!(db.row_count("order table", Some("%")).await.unwrap(), 0);
        assert!(db
            .rows("order table", 2, 1, None, None, false)
            .await
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn row_index_tracks_the_same_row_after_sorting() {
        let db = test_db().await;
        sqlx::query("CREATE TABLE records (id INTEGER PRIMARY KEY, name TEXT, payload BLOB)")
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO records VALUES (5, 'delta', x'00ff'), (2, 'alpha', NULL), (9, 'charlie', NULL)")
            .execute(&db.pool)
            .await
            .unwrap();

        let selected_row = vec![json!(5), json!("delta"), json!("00ff")];
        assert_eq!(
            db.row_index("records", &selected_row, None, "name", false)
                .await
                .unwrap(),
            Some(2)
        );
        let sorted_rows = db
            .rows("records", 0, 10, None, Some("name"), false)
            .await
            .unwrap();
        assert_eq!(sorted_rows[2], selected_row);

        assert_eq!(
            db.row_index("records", &selected_row, None, "name", true)
                .await
                .unwrap(),
            Some(0)
        );
        assert_eq!(
            db.row_index("records", &selected_row, Some("delta"), "name", false)
                .await
                .unwrap(),
            Some(0)
        );
    }

    #[tokio::test]
    async fn empty_table_has_zero_rows() {
        let db = test_db().await;
        sqlx::query("CREATE TABLE empty (id INTEGER)")
            .execute(&db.pool)
            .await
            .unwrap();

        assert_eq!(db.row_count("empty", None).await.unwrap(), 0);
        assert!(db
            .rows("empty", 0, 100, None, None, false)
            .await
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn untyped_columns_decode_all_sqlite_storage_classes() {
        let db = test_db().await;
        sqlx::query("CREATE TABLE dynamic_values (value)")
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO dynamic_values VALUES (NULL), (10), ('text'), (x'00ff'), (3.5)")
            .execute(&db.pool)
            .await
            .unwrap();

        assert_eq!(
            db.rows("dynamic_values", 0, 10, None, None, false)
                .await
                .unwrap(),
            vec![
                vec![Value::Null],
                vec![json!(10)],
                vec![json!("text")],
                vec![json!("00ff")],
                vec![json!(3.5)],
            ]
        );
    }
}
