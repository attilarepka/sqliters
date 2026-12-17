use crate::{
    cli::ExportFormat,
    database::Database,
    model::{value_to_string, PAGE_SIZE},
};
use anyhow::{Context, Result};
use serde_json::{Map, Value};
use std::{
    fs::OpenOptions,
    io::{BufWriter, Write},
    path::Path,
};

pub async fn export_table<D: Database>(
    db: &D,
    table: &str,
    output: &Path,
    format: ExportFormat,
) -> Result<()> {
    let columns = db.columns(table).await?;
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .with_context(|| format!("creating export file {}", output.display()))?;
    let mut writer = BufWriter::new(file);

    match format {
        ExportFormat::Csv => {
            write_csv_record(&mut writer, columns.iter().cloned())?;
            let mut offset = 0;
            loop {
                let rows = db.rows(table, offset, PAGE_SIZE, None, None, false).await?;
                if rows.is_empty() {
                    break;
                }
                for row in &rows {
                    write_csv_record(
                        &mut writer,
                        row.iter().map(|value| match value {
                            Value::Null => String::new(),
                            value => value_to_string(value),
                        }),
                    )?;
                }
                offset += rows.len();
            }
        }
        ExportFormat::Json => {
            writer.write_all(b"[\n")?;
            let mut offset = 0;
            let mut first = true;
            loop {
                let rows = db.rows(table, offset, PAGE_SIZE, None, None, false).await?;
                if rows.is_empty() {
                    break;
                }
                for row in &rows {
                    if !first {
                        writer.write_all(b",\n")?;
                    }
                    first = false;
                    let mut record = Map::new();
                    for (column, value) in columns.iter().zip(row) {
                        record.insert(column.clone(), value.clone());
                    }
                    serde_json::to_writer(&mut writer, &record)?;
                }
                offset += rows.len();
            }
            writer.write_all(b"\n]\n")?;
        }
    }

    writer.flush()?;
    Ok(())
}

fn write_csv_record<I, S>(writer: &mut impl Write, fields: I) -> Result<()>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut first = true;
    for field in fields {
        if !first {
            writer.write_all(b",")?;
        }
        first = false;
        let field = field.as_ref();
        if field
            .chars()
            .any(|character| matches!(character, ',' | '"' | '\r' | '\n'))
        {
            writer.write_all(b"\"")?;
            writer.write_all(field.replace('"', "\"\"").as_bytes())?;
            writer.write_all(b"\"")?;
        } else {
            writer.write_all(field.as_bytes())?;
        }
    }
    writer.write_all(b"\r\n")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_escapes_quotes_commas_and_line_breaks() {
        let mut output = Vec::new();
        write_csv_record(&mut output, ["simple", "two,fields", "say \"hi\""]).unwrap();
        assert_eq!(
            String::from_utf8(output).unwrap(),
            "simple,\"two,fields\",\"say \"\"hi\"\"\"\r\n"
        );
    }
}
