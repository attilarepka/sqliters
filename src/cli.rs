use clap::{Parser, ValueEnum};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum ExportFormat {
    Csv,
    Json,
}

#[derive(Parser, Debug)]
#[command(author, version, about = "sqliters", long_about = None)]
pub struct Args {
    /// Input sqlite file
    #[arg(index = 1)]
    pub input: String,

    /// Export a table instead of opening the TUI
    #[arg(long, value_enum, requires_all = ["table", "output"])]
    pub export: Option<ExportFormat>,

    /// Table to export
    #[arg(long, requires = "export")]
    pub table: Option<String>,

    /// Output file (must not already exist)
    #[arg(long, requires = "export")]
    pub output: Option<PathBuf>,
}
