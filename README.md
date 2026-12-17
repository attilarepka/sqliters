# sqliters

**sqliters is a TUI application, which allows you to browse SQLite databases directly from the terminal.**

[![Build status](https://github.com/attilarepka/sqliters/actions/workflows/tests.yml/badge.svg)](https://github.com/attilarepka/sqliters/actions)

Built with [ratatui](https://github.com/ratatui-org/ratatui).

## Demo

![sqliters demo](vhs/demo.gif)

## Features

- Table Navigation: Easily browse tables and data.
- Schema View: Toggle display of table schemas.
- Keyboard Shortcuts: Quick navigation and actions.
- Dynamic Layout: Adapts to terminal sizes.
- Search and Sort: Filter table rows and sort by the selected column.
- Copy and Export: Copy cells/schema or export tables as CSV/JSON.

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
