# sqliters

**sqliters is a TUI application, which allows you to browse SQLite databases directly from the terminal.**

[![Build status](https://github.com/attilarepka/sqliters/actions/workflows/tests.yml/badge.svg)](https://github.com/attilarepka/sqliters/actions)

Built with [ratatui](https://github.com/ratatui-org/ratatui).

## Demo

![sqliters demo](vhs/demo.gif)

## Features

- Responsive master-detail browser with contextual row inspection.
- Search all columns or filter only the active column; sort without losing selection.
- Follow foreign keys, inspect full cell values, and bookmark useful tables or rows.
- Run bounded, read-only `SELECT`/`WITH` queries and inspect database integrity.
- Reopen recent databases, copy cells or schemas, and export tables as CSV/JSON.
- NULLs and mixed SQLite storage classes are displayed without crashing.

## Keyboard shortcuts

| Key | Action |
| --- | --- |
| `↑` / `↓`, `j` / `k` | Move through tables or rows |
| `Enter` / `→` | Open a table; inspect the selected cell in a table |
| `Space` | Open the searchable command palette |
| `/` | Filter tables or rows across all columns |
| `f` | Filter rows by the active column |
| `x` | Clear the current filter |
| `o` | Sort by the active column |
| `g` | Follow the active cell's foreign-key reference |
| `:` | Open the read-only SQL workbench |
| `i` | Run integrity and foreign-key checks |
| `m` / `b` | Save or browse table/row bookmarks |
| `r` | Browse recent databases |
| `y` / `p` | Copy the selected value or view/copy schema |
| `s` | Show or hide schema |
| `?` | Show contextual help |
| `q` / `Esc` | Go back or quit |

The command palette lists actions for the current view. Type to filter commands,
use `↑` / `↓` to select one, and press `Enter` to run it; existing direct
shortcuts remain available.

Query mode accepts a single `SELECT` or `WITH` statement and shows up to 1,000
rows. Database connections are opened read-only. Bookmarks and recent database
paths are stored under `$XDG_DATA_HOME/sqliters` (or `~/.local/share/sqliters`).

## Usage

```shell
Usage: sqliters [OPTIONS] <INPUT>

Arguments:
  <INPUT>  Input sqlite file

Options:
      --export <EXPORT>  Export a table instead of opening the TUI [possible values: csv, json]
      --table <TABLE>    Table to export
      --output <OUTPUT>  Output file (must not already exist)
  -h, --help             Print help
  -V, --version          Print version
```

## Contributing

Contributions are welcome! Open a GitHub issue or pull request.

## License

This project is licensed under the [MIT license](LICENSE)
