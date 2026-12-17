use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions, SqliteRow},
    AssertSqlSafe, Column, Row, TypeInfo, ValueRef,
};

use crate::database::{Database, SqliteDb};

impl SqliteDb {
    pub async fn connect(path: &str, create_if_missing: bool) -> Result<Self> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(create_if_missing);

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;

        Ok(Self { pool })
    }

    #[cfg(test)]
    pub async fn memory() -> Result<Self> {
        let options = SqliteConnectOptions::new().in_memory(true);

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;

        Ok(Self { pool })
    }
}

impl Database for SqliteDb {
    async fn tables(&self) -> Result<Vec<String>> {
        let rows = sqlx::query("SELECT name FROM sqlite_master WHERE type='table'")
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
        let (where_clause, patterns) = self.search_clause(table, filter).await?;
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
        let (where_clause, patterns) = self.search_clause(table, filter).await?;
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
                            ))
                        }
                    }
                };
                values.push(value);
            }
            result.push(values);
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
        let columns = self.columns(table).await?;
        if columns.len() != row.len() {
            return Err(anyhow!(
                "selected row has {} values but table {table} has {} columns",
                row.len(),
                columns.len()
            ));
        }

        let (where_clause, patterns) = self.search_clause(table, filter).await?;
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
}

impl SqliteDb {
    async fn search_clause(
        &self,
        table: &str,
        filter: Option<&str>,
    ) -> Result<(String, Vec<String>)> {
        let Some(filter) = filter.filter(|filter| !filter.is_empty()) else {
            return Ok((String::new(), Vec::new()));
        };
        let columns = self.columns(table).await?;
        if columns.is_empty() {
            return Ok((String::from(" WHERE 0"), Vec::new()));
        }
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
