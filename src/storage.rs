use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

const RECENT_LIMIT: usize = 12;

#[derive(Debug, Clone, PartialEq)]
pub struct Bookmark {
    pub database: String,
    pub table: String,
    pub row: Option<Vec<Value>>,
}

pub fn load_recent_databases() -> Result<Vec<String>> {
    let entries = read_list(&data_file("recent.json")?)?;
    entries
        .into_iter()
        .map(|entry| {
            entry
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| anyhow::anyhow!("recent database entry must be a path string"))
        })
        .collect()
}

pub fn record_recent_database(path: &str) -> Result<Vec<String>> {
    let canonical_path = fs::canonicalize(path)
        .with_context(|| format!("could not resolve database path {path}"))?
        .to_string_lossy()
        .into_owned();
    let file = data_file("recent.json")?;
    let mut recent = read_list(&file)?
        .into_iter()
        .map(|entry| {
            entry
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| anyhow::anyhow!("recent database entry must be a path string"))
        })
        .collect::<Result<Vec<_>>>()?;
    recent.retain(|entry| entry != &canonical_path);
    recent.insert(0, canonical_path);
    recent.truncate(RECENT_LIMIT);
    write_list(&file, recent.iter().map(|path| json!(path)).collect())?;
    Ok(recent)
}

pub fn load_bookmarks() -> Result<Vec<Bookmark>> {
    parse_bookmarks(read_list(&data_file("bookmarks.json")?)?)
}

pub fn save_bookmarks(bookmarks: &[Bookmark]) -> Result<()> {
    let file = data_file("bookmarks.json")?;
    write_list(&file, bookmarks_to_values(bookmarks))
}

fn data_file(filename: &str) -> Result<PathBuf> {
    let root = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .ok_or_else(|| anyhow::anyhow!("could not determine the sqliters data directory"))?;
    Ok(root.join("sqliters").join(filename))
}

fn read_list(file: &Path) -> Result<Vec<Value>> {
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(error).with_context(|| format!("could not read {}", file.display()));
        }
    };
    serde_json::from_slice::<Vec<Value>>(&bytes)
        .with_context(|| format!("invalid sqliters data in {}", file.display()))
}

fn write_list(file: &Path, entries: Vec<Value>) -> Result<()> {
    let parent = file
        .parent()
        .ok_or_else(|| anyhow::anyhow!("data file has no parent directory"))?;
    fs::create_dir_all(parent).with_context(|| format!("could not create {}", parent.display()))?;
    let temporary = file.with_extension(format!("tmp-{}", std::process::id()));
    let data = serde_json::to_vec_pretty(&entries)?;
    fs::write(&temporary, data)
        .with_context(|| format!("could not write {}", temporary.display()))?;
    if let Err(error) = fs::rename(&temporary, file) {
        let _ = fs::remove_file(&temporary);
        return Err(error).with_context(|| {
            format!(
                "could not replace {} with {}",
                file.display(),
                temporary.display()
            )
        });
    }
    Ok(())
}

fn parse_bookmarks(entries: Vec<Value>) -> Result<Vec<Bookmark>> {
    entries
        .into_iter()
        .map(|entry| {
            let object = entry
                .as_object()
                .ok_or_else(|| anyhow::anyhow!("bookmark entry must be an object"))?;
            let database = object
                .get("database")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow::anyhow!("bookmark is missing its database path"))?
                .to_owned();
            let table = object
                .get("table")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow::anyhow!("bookmark is missing its table name"))?
                .to_owned();
            let row = match object.get("row") {
                Some(Value::Array(values)) => Some(values.clone()),
                Some(Value::Null) => None,
                _ => bail!("bookmark row must be an array or null"),
            };
            Ok(Bookmark {
                database,
                table,
                row,
            })
        })
        .collect()
}

fn bookmarks_to_values(bookmarks: &[Bookmark]) -> Vec<Value> {
    bookmarks
        .iter()
        .map(|bookmark| {
            json!({
                "database": bookmark.database,
                "table": bookmark.table,
                "row": bookmark.row,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarks_round_trip_with_complete_row_values() {
        let bookmarks = vec![
            Bookmark {
                database: "/tmp/example.sqlite".into(),
                table: "albums".into(),
                row: Some(vec![json!(7), json!("Soft Geometry"), Value::Null]),
            },
            Bookmark {
                database: "/tmp/example.sqlite".into(),
                table: "artists".into(),
                row: None,
            },
        ];

        assert_eq!(
            parse_bookmarks(bookmarks_to_values(&bookmarks)).unwrap(),
            bookmarks
        );
    }

    #[test]
    fn malformed_bookmarks_return_an_error() {
        assert!(parse_bookmarks(vec![json!({"table": "albums"})]).is_err());
    }
}
