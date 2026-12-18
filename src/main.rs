mod app;
mod cli;
mod clipboard;
mod database;
mod export;
mod model;
mod popup;
mod storage;
mod ui;

use anyhow::Result;
use clap::Parser;

use crate::database::SqliteDb;

#[tokio::main]
async fn main() -> Result<()> {
    let args = cli::Args::parse();
    let db = SqliteDb::connect(&args.input, false).await?;

    if let Some(format) = args.export {
        let table = args
            .table
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("--table is required with --export"))?;
        let output = args
            .output
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("--output is required with --export"))?;
        export::export_table(&db, table, output, format).await?;
        return Ok(());
    }

    let mut app = app::App::new(db).await?;
    app.run().await?;

    Ok(())
}
