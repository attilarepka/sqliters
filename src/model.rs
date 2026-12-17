use anyhow::Result;
use ratatui::{
    prelude::*,
    widgets::{ScrollbarState, TableState},
};
use serde_json::Value;
use std::cmp::Ordering;
use style::{palette::tailwind, Color};

use crate::database::Database;

pub const ITEM_HEIGHT: u16 = 4;
pub const MAX_TABLE_ITEMS: usize = 100;
pub const PAGE_SIZE: usize = 100;

#[derive(Debug, Clone, PartialEq)]
pub struct TableColors {
    pub buffer_bg: Color,
    pub header_bg: Color,
    pub header_fg: Color,
    pub row_fg: Color,
    pub selected_style_fg: Color,
    pub normal_row_color: Color,
    pub alt_row_color: Color,
    pub footer_border_color: Color,
    pub highlight_column_fg: Color,
}

impl TableColors {
    const fn new(color: &tailwind::Palette) -> Self {
        Self {
            buffer_bg: tailwind::SLATE.c950,
            header_bg: color.c900,
            header_fg: tailwind::SLATE.c200,
            row_fg: tailwind::SLATE.c200,
            selected_style_fg: color.c600,
            normal_row_color: tailwind::SLATE.c950,
            alt_row_color: tailwind::SLATE.c900,
            footer_border_color: color.c400,
            highlight_column_fg: color.c800,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Table {
    name: String,
    columns: Vec<String>,
    rows: Vec<Vec<Value>>,
    summary: Vec<Value>,
    row_count: usize,
    page_start: usize,
    filter: Option<String>,
    sort_column: Option<String>,
    descending: bool,
    schema: String,
}

impl Table {
    pub fn new(
        name: String,
        columns: Vec<String>,
        summary: Vec<Value>,
        row_count: usize,
        schema: String,
    ) -> Self {
        Self {
            name,
            columns,
            rows: Vec::new(),
            summary,
            row_count,
            page_start: 0,
            filter: None,
            sort_column: None,
            descending: false,
            schema,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn rows(&self) -> &[Vec<Value>] {
        &self.rows
    }

    pub fn summary(&self) -> &[Value] {
        &self.summary
    }

    pub fn row_count(&self) -> usize {
        self.row_count
    }

    pub fn page_start(&self) -> usize {
        self.page_start
    }

    pub fn schema(&self) -> &str {
        &self.schema
    }

    pub fn set_page(&mut self, page_start: usize, rows: Vec<Vec<Value>>) {
        self.page_start = page_start;
        self.rows = rows;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewState {
    Main,
    Table,
}

#[derive(Debug, Clone)]
pub struct Model<D: Database> {
    tables: Vec<Table>,
    selected_table_id: usize,
    state: TableState,
    scroll_state: ScrollbarState,
    active_column: usize,
    horizontal_offset: usize,
    visible_column_count: usize,
    colors: TableColors,
    view_state: ViewState,
    summary_columns: Vec<String>,
    schema: bool,
    column: bool,
    help: bool,
    main_filter: Option<String>,
    main_sort_column: Option<usize>,
    main_sort_descending: bool,
    db: D,
}

impl<D: Database> Model<D> {
    pub fn new(db: D) -> Self {
        Model {
            tables: Vec::new(),
            selected_table_id: 0,
            state: TableState::default().with_selected(0),
            scroll_state: ScrollbarState::default(),
            active_column: 0,
            horizontal_offset: 0,
            visible_column_count: 8,
            colors: TableColors::new(&tailwind::TEAL),
            view_state: ViewState::Main,
            summary_columns: ["#", "Table", "Columns", "Rows"]
                .into_iter()
                .map(String::from)
                .collect(),
            schema: false,
            column: false,
            help: false,
            main_filter: None,
            main_sort_column: None,
            main_sort_descending: false,
            db,
        }
    }
    pub async fn initialize(&mut self) -> Result<()> {
        let tables = self.db.tables().await?;
        let items_future: Vec<_> = tables
            .into_iter()
            .enumerate()
            .map(|(id, table)| {
                let db = self.db.clone();
                async move {
                    let columns = db.columns(&table).await?;
                    let row_count = db.row_count(&table, None).await?;
                    let schema = db.schema(table.as_str()).await?;
                    let summary = vec![
                        Value::from((id + 1).to_string()),
                        Value::from(table.clone()),
                        Value::from(columns.len().to_string()),
                        Value::from(row_count.to_string()),
                    ];
                    Ok::<Table, anyhow::Error>(Table::new(
                        table, columns, summary, row_count, schema,
                    ))
                }
            })
            .collect();
        let items: Vec<Result<Table, _>> = futures::future::join_all(items_future).await;
        self.tables = items.into_iter().collect::<Result<Vec<Table>>>()?;
        self.scroll_state = self.scroll_state_for_main();

        Ok(())
    }

    pub async fn next(&mut self) -> Result<()> {
        let total = self.item_count();
        if total == 0 {
            return Ok(());
        }
        let current = self.state.selected().unwrap_or(0);
        let i = if current >= total - 1 { 0 } else { current + 1 };
        self.state.select(Some(i));
        self.scroll_state = self
            .scroll_state
            .position(Self::calculate_scroll_position(i, ITEM_HEIGHT));
        self.load_page_for(i).await
    }

    pub async fn previous(&mut self) -> Result<()> {
        let total = self.item_count();
        if total == 0 {
            return Ok(());
        }
        let current = self.state.selected().unwrap_or(0);
        let i = if current == 0 { total - 1 } else { current - 1 };
        self.state.select(Some(i));
        self.scroll_state = self
            .scroll_state
            .position(Self::calculate_scroll_position(i, ITEM_HEIGHT));
        self.load_page_for(i).await
    }

    pub async fn switch_to_table_view(&mut self) -> Result<()> {
        if self.view_state == ViewState::Main {
            let Some(selected_table_id) = self
                .state
                .selected()
                .and_then(|selected| self.visible_main_table_indices().get(selected).copied())
            else {
                return Ok(());
            };
            self.schema = false;
            self.column = false;
            self.active_column = 0;
            self.horizontal_offset = 0;
            self.selected_table_id = selected_table_id;
            self.state = TableState::default().with_selected(0);
            self.view_state = ViewState::Table;
            self.scroll_state = self.scroll_state_for_table();
            self.load_page_for(0).await?;
        }
        Ok(())
    }

    pub async fn switch_to_main_view(&mut self) -> Result<()> {
        if self.view_state == ViewState::Table {
            self.column = false;
            self.active_column = 0;
            self.horizontal_offset = 0;
            self.view_state = ViewState::Main;
            let selected = self
                .visible_main_table_indices()
                .iter()
                .position(|&table_id| table_id == self.selected_table_id);
            self.state = TableState::default().with_selected(selected);
            self.scroll_state = self.scroll_state_for_main();
        }
        Ok(())
    }

    pub fn tables(&self) -> &[Table] {
        &self.tables
    }

    pub fn table_schema(&self) -> Option<&str> {
        let selected_table_id = match self.view_state {
            ViewState::Main => self
                .visible_main_table_indices()
                .get(self.state.selected()?)?
                .to_owned(),
            ViewState::Table => self.selected_table_id,
        };
        self.tables.get(selected_table_id).map(Table::schema)
    }

    pub fn selected_cell(&self) -> Option<String> {
        let row = match self.view_state {
            ViewState::Main => self
                .visible_main_table_indices()
                .get(self.state.selected()?)
                .and_then(|&table_id| self.tables.get(table_id))?
                .summary(),
            ViewState::Table => {
                let selected = self.state.selected()?.checked_sub(self.page_start())?;
                self.get_table_rows().get(selected)?
            }
        };
        row.get(self.active_column).map(value_to_string)
    }

    pub fn visible_main_table_indices(&self) -> Vec<usize> {
        let Some(filter) = self.main_filter.as_deref() else {
            return (0..self.tables.len()).collect();
        };
        let filter = filter.to_lowercase();
        self.tables
            .iter()
            .enumerate()
            .filter(|(_, table)| {
                table
                    .summary()
                    .iter()
                    .any(|value| value_to_string(value).to_lowercase().contains(&filter))
            })
            .map(|(index, _)| index)
            .collect()
    }

    pub fn copy_text(&self) -> Option<String> {
        if self.schema {
            self.table_schema().map(str::to_owned)
        } else {
            self.selected_cell()
        }
    }

    pub fn get_table_columns(&self) -> &[String] {
        match self.view_state {
            ViewState::Main => &self.summary_columns,
            ViewState::Table => self
                .tables
                .get(self.selected_table_id)
                .map_or(&[], |table| table.columns.as_slice()),
        }
    }

    pub fn get_table_rows(&self) -> &[Vec<Value>] {
        self.tables
            .get(self.selected_table_id)
            .map_or(&[], Table::rows)
    }

    pub fn selected_table_row_count(&self) -> usize {
        self.tables
            .get(self.selected_table_id)
            .map_or(0, Table::row_count)
    }

    pub fn page_start(&self) -> usize {
        self.tables
            .get(self.selected_table_id)
            .map_or(0, Table::page_start)
    }

    pub fn longest_in_column(&self) -> u16 {
        if let Some(column_name) = self.get_table_columns().get(self.active_column) {
            let header_len = column_name.as_str().len();

            let selected = self.state.selected().unwrap_or(0);
            let row_index = selected.saturating_sub(self.page_start());
            let cell_len = self
                .get_table_rows()
                .get(row_index)
                .and_then(|row| row.get(self.active_column))
                .map(value_to_string)
                .map_or(0, |value| value.len());

            return u16::try_from(header_len.max(cell_len)).unwrap_or(0);
        }
        0
    }

    pub fn view_state(&self) -> ViewState {
        self.view_state
    }

    pub fn colors(&self) -> &TableColors {
        &self.colors
    }

    pub fn state(&self) -> &TableState {
        &self.state
    }

    pub fn scroll_state(&self) -> &ScrollbarState {
        &self.scroll_state
    }

    pub fn is_schema_enabled(&self) -> bool {
        self.schema
    }

    pub fn toggle_schema(&mut self) {
        self.schema = !self.schema;
    }

    pub fn is_column_enabled(&self) -> bool {
        self.column
    }

    pub fn toggle_column(&mut self) {
        self.column = !self.column;
    }

    pub fn active_column(&self) -> usize {
        self.active_column
    }

    pub fn sort_direction(&self, column: usize) -> Option<bool> {
        match self.view_state {
            ViewState::Main => {
                (self.main_sort_column == Some(column)).then_some(self.main_sort_descending)
            }
            ViewState::Table => {
                let column_name = self.get_table_columns().get(column)?;
                self.tables.get(self.selected_table_id).and_then(|table| {
                    (table.sort_column.as_deref() == Some(column_name)).then_some(table.descending)
                })
            }
        }
    }

    pub fn horizontal_offset(&self) -> usize {
        self.horizontal_offset
    }

    pub fn set_visible_column_count(&mut self, count: usize) {
        self.visible_column_count = count.max(1);
        self.horizontal_offset = self.horizontal_offset.min(
            self.get_table_columns()
                .len()
                .saturating_sub(self.visible_column_count),
        );
    }

    pub fn scroll_columns_left(&mut self) {
        self.horizontal_offset = self.horizontal_offset.saturating_sub(1);
    }

    pub fn scroll_columns_right(&mut self) {
        self.horizontal_offset = (self.horizontal_offset + 1).min(
            self.get_table_columns()
                .len()
                .saturating_sub(self.visible_column_count),
        );
    }

    pub fn next_column(&mut self) {
        let count = self.get_table_columns().len();
        if self.is_column_enabled() && count > 0 {
            self.active_column = (self.active_column + 1) % count;
            self.ensure_active_column_visible();
        }
    }

    pub fn previous_column(&mut self) {
        let count = self.get_table_columns().len();
        if self.is_column_enabled() && count > 0 {
            self.active_column = if self.active_column == 0 {
                count - 1
            } else {
                self.active_column - 1
            };
            self.ensure_active_column_visible();
        }
    }

    pub fn toggle_help(&mut self) {
        self.help = !self.help;
    }

    pub fn help_enabled(&self) -> bool {
        self.help
    }

    pub fn has_filter(&self) -> bool {
        match self.view_state {
            ViewState::Main => self.main_filter.is_some(),
            ViewState::Table => self
                .tables
                .get(self.selected_table_id)
                .is_some_and(|table| table.filter.is_some()),
        }
    }

    pub async fn set_filter(&mut self, filter: String) -> Result<()> {
        if self.view_state == ViewState::Main {
            self.main_filter = (!filter.is_empty()).then_some(filter);
            let selected = (!self.visible_main_table_indices().is_empty()).then_some(0);
            self.state = TableState::default().with_selected(selected);
            self.scroll_state = self.scroll_state_for_main();
            return Ok(());
        }
        if self.view_state != ViewState::Table {
            return Ok(());
        }
        let filter = (!filter.is_empty()).then_some(filter);
        let table_name = self.tables[self.selected_table_id].name().to_owned();
        let row_count = self.db.row_count(&table_name, filter.as_deref()).await?;
        let table = &mut self.tables[self.selected_table_id];
        table.filter = filter;
        table.row_count = row_count;
        table.set_page(0, Vec::new());
        self.state = TableState::default().with_selected((row_count > 0).then_some(0));
        self.scroll_state = self.scroll_state_for_table();
        if row_count > 0 {
            self.load_page_for(0).await?;
        }
        Ok(())
    }

    pub async fn clear_filter(&mut self) -> Result<()> {
        self.set_filter(String::new()).await
    }

    pub async fn sort_by_active_column(&mut self) -> Result<()> {
        if self.view_state == ViewState::Main {
            self.sort_tables_by_active_column();
            return Ok(());
        }
        if self.view_state != ViewState::Table {
            return Ok(());
        }
        let selected_index = self.state.selected().unwrap_or(0);
        let selected_row = self
            .get_table_rows()
            .get(selected_index.saturating_sub(self.page_start()))
            .cloned();
        let (table_name, filter, sort_column, descending, row_count) = {
            let table = &mut self.tables[self.selected_table_id];
            let Some(column) = table.columns.get(self.active_column).cloned() else {
                return Ok(());
            };
            if table.sort_column.as_deref() == Some(&column) {
                table.descending = !table.descending;
            } else {
                table.sort_column = Some(column.clone());
                table.descending = false;
            }
            table.set_page(0, Vec::new());
            (
                table.name().to_owned(),
                table.filter.clone(),
                column,
                table.descending,
                table.row_count,
            )
        };
        let selected_index = if let Some(row) = selected_row {
            self.db
                .row_index(
                    &table_name,
                    &row,
                    filter.as_deref(),
                    &sort_column,
                    descending,
                )
                .await?
                .unwrap_or(selected_index)
        } else {
            selected_index
        };
        let selected_index =
            (row_count > 0).then_some(selected_index.min(row_count.saturating_sub(1)));
        self.state = TableState::default().with_selected(selected_index);
        self.scroll_state = self.scroll_state_for_table();
        if let Some(selected_index) = selected_index {
            self.load_page_for(selected_index).await?;
        }
        Ok(())
    }

    fn sort_tables_by_active_column(&mut self) {
        let Some(selected_table_name) = self
            .state
            .selected()
            .and_then(|index| self.visible_main_table_indices().get(index).copied())
            .and_then(|table_id| self.tables.get(table_id))
            .map(|table| table.name().to_owned())
        else {
            return;
        };
        let sort_column = self.active_column;
        if sort_column >= self.summary_columns.len() {
            return;
        }
        if self.main_sort_column == Some(sort_column) {
            self.main_sort_descending = !self.main_sort_descending;
        } else {
            self.main_sort_column = Some(sort_column);
            self.main_sort_descending = false;
        }
        let descending = self.main_sort_descending;
        self.tables.sort_by(|left, right| {
            let ordering = compare_summary_values(
                sort_column,
                &left.summary()[sort_column],
                &right.summary()[sort_column],
            );
            if descending {
                ordering.reverse()
            } else {
                ordering
            }
        });
        let visible_tables = self.visible_main_table_indices();
        if let Some(selected_index) = visible_tables
            .iter()
            .position(|&table_id| self.tables[table_id].name() == selected_table_name)
        {
            self.state.select(Some(selected_index));
            self.scroll_state = self.scroll_state_for_main();
        }
    }

    pub fn get_info_text(&self, width: u16) -> String {
        let quit_keys = if self.view_state == ViewState::Main {
            "(q/Esc) quit"
        } else {
            "(Esc) quit"
        };
        let mut result =
            format!("{quit_keys} | (↑) move up | (↓) move down | (c) highlight column");
        match self.view_state {
            ViewState::Main => {
                result.push_str(" | (Space) toggle schema (→) table view | (/) filter | (o) sort");
                if self.has_filter() {
                    result.push_str(" | (x) clear filter");
                }
            }
            ViewState::Table => {
                result.push_str(" | (q) back | (/) filter | (o) sort | (←/→) columns");
                if self.has_filter() {
                    result.push_str(" | (x) clear filter");
                }
            }
        }

        if self.is_column_enabled() {
            result.push_str(" | (,) previous column | (.) next column");
        }
        result.push_str(" | (y) copy cell | (p) view/copy schema | (?) help");

        wrap_info_text(&result, width.saturating_sub(4).max(1) as usize)
    }

    fn item_count(&self) -> usize {
        match self.view_state {
            ViewState::Main => self.visible_main_table_indices().len(),
            ViewState::Table => self.selected_table_row_count(),
        }
    }

    async fn load_page_for(&mut self, index: usize) -> Result<()> {
        if self.view_state != ViewState::Table {
            return Ok(());
        }
        let page_start = index / PAGE_SIZE * PAGE_SIZE;
        let Some(table) = self.tables.get(self.selected_table_id) else {
            return Ok(());
        };
        if table.page_start() == page_start && (!table.rows().is_empty() || table.row_count() == 0)
        {
            return Ok(());
        }
        let name = table.name().to_owned();
        let filter = table.filter.clone();
        let sort_column = table.sort_column.clone();
        let descending = table.descending;
        let rows = self
            .db
            .rows(
                &name,
                page_start,
                PAGE_SIZE,
                filter.as_deref(),
                sort_column.as_deref(),
                descending,
            )
            .await?;
        if let Some(table) = self.tables.get_mut(self.selected_table_id) {
            table.set_page(page_start, rows);
        }
        Ok(())
    }

    fn scroll_state_for_main(&self) -> ScrollbarState {
        let selected = self.state.selected().unwrap_or(0);
        ScrollbarState::new(Self::calculate_scroll_position(
            self.visible_main_table_indices().len().saturating_sub(1),
            ITEM_HEIGHT,
        ))
        .position(Self::calculate_scroll_position(selected, ITEM_HEIGHT))
    }

    fn scroll_state_for_table(&self) -> ScrollbarState {
        let selected = self.state.selected().unwrap_or(0);
        ScrollbarState::new(Self::calculate_scroll_position(
            self.selected_table_row_count().saturating_sub(1),
            ITEM_HEIGHT,
        ))
        .position(Self::calculate_scroll_position(selected, ITEM_HEIGHT))
    }

    fn ensure_active_column_visible(&mut self) {
        if self.active_column < self.horizontal_offset {
            self.horizontal_offset = self.active_column;
        } else if self.active_column >= self.horizontal_offset + self.visible_column_count {
            self.horizontal_offset = self.active_column + 1 - self.visible_column_count;
        }
    }

    fn calculate_scroll_position(index: usize, item_height: u16) -> usize {
        index.saturating_mul(item_height as usize)
    }
}

pub fn value_to_string(value: &Value) -> String {
    match value {
        Value::Null => String::from("NULL"),
        Value::String(value) => value.clone(),
        value => value.to_string(),
    }
}

fn compare_summary_values(column: usize, left: &Value, right: &Value) -> Ordering {
    let left = value_to_string(left);
    let right = value_to_string(right);
    if column == 1 {
        return left.cmp(&right);
    }
    match (left.parse::<u128>(), right.parse::<u128>()) {
        (Ok(left), Ok(right)) => left.cmp(&right),
        _ => left.cmp(&right),
    }
}

fn wrap_info_text(info: &str, width: usize) -> String {
    let mut lines = Vec::new();
    let mut line = String::new();
    for segment in info.split(" | ") {
        let separator_width = if line.is_empty() { 0 } else { 3 };
        if !line.is_empty()
            && line.chars().count() + separator_width + segment.chars().count() <= width
        {
            line.push_str(" | ");
            line.push_str(segment);
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }

        if segment.chars().count() <= width {
            line.push_str(segment);
            continue;
        }

        for word in segment.split_whitespace() {
            let separator_width = if line.is_empty() { 0 } else { 1 };
            if !line.is_empty()
                && line.chars().count() + separator_width + word.chars().count() > width
            {
                lines.push(std::mem::take(&mut line));
            } else if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone)]
    struct MockDb {
        row_count: usize,
    }

    impl MockDb {
        fn new() -> Self {
            MockDb { row_count: 3 }
        }
    }
    impl Database for MockDb {
        async fn tables(&self) -> Result<Vec<String>> {
            Ok(vec!["test".into(), "test2".into()])
        }

        async fn schema(&self, _table: &str) -> Result<String> {
            Ok(String::from("CREATE TABLE test (id INTEGER)"))
        }

        async fn columns(&self, _table: &str) -> Result<Vec<String>> {
            Ok(vec!["id".into()])
        }

        async fn row_count(&self, _table: &str, filter: Option<&str>) -> Result<usize> {
            Ok(if filter.is_some() { 1 } else { self.row_count })
        }

        async fn rows(
            &self,
            _table: &str,
            offset: usize,
            limit: usize,
            filter: Option<&str>,
            order_by: Option<&str>,
            descending: bool,
        ) -> Result<Vec<Vec<serde_json::Value>>> {
            let rows = if filter.is_some() {
                vec![1]
            } else if order_by.is_some() && descending {
                (1..=self.row_count).rev().collect()
            } else if order_by.is_some() {
                (1..=self.row_count).collect()
            } else {
                (1..=self.row_count).rev().collect()
            };
            Ok(rows
                .into_iter()
                .skip(offset)
                .take(limit)
                .map(|id| vec![serde_json::Value::from(id)])
                .collect())
        }

        async fn row_index(
            &self,
            _table: &str,
            row: &[serde_json::Value],
            filter: Option<&str>,
            _order_by: &str,
            descending: bool,
        ) -> Result<Option<usize>> {
            let Some(id) = row
                .first()
                .and_then(serde_json::Value::as_u64)
                .and_then(|id| usize::try_from(id).ok())
            else {
                return Ok(None);
            };
            let row_count = if filter.is_some() { 1 } else { self.row_count };
            let position = if descending {
                row_count.saturating_sub(id)
            } else {
                id.saturating_sub(1)
            };
            Ok((position < row_count).then_some(position))
        }
    }

    #[tokio::test]
    async fn initialize_main_view() {
        let db = MockDb::new();
        let mut model = Model::new(db);
        assert!(model.initialize().await.is_ok());
        assert!(!model.is_schema_enabled());
        assert!(!model.is_column_enabled());
        assert_eq!(model.tables().len(), 2);
        assert_eq!(model.view_state(), ViewState::Main);
        assert_eq!(model.selected_table_id, 0);
        assert_eq!(model.state().selected(), Some(0));
        assert_eq!(model.scroll_state(), &ScrollbarState::new(4));
        assert_eq!(model.colors(), &TableColors::new(&tailwind::TEAL));
        assert_eq!(model.longest_in_column(), 1);
        assert_eq!(model.active_column(), 0);
    }

    #[tokio::test]
    async fn initialize_table_view() {
        let db = MockDb::new();
        let mut model = Model::new(db);
        model.initialize().await.unwrap();
        model.switch_to_table_view().await.unwrap();
        assert_eq!(model.view_state(), ViewState::Table);
        assert_eq!(model.selected_table_id, 0);
        assert_eq!(model.state().selected(), Some(0));
        assert_eq!(model.scroll_state(), &ScrollbarState::new(8));
        assert_eq!(model.colors(), &TableColors::new(&tailwind::TEAL));
        assert_eq!(model.longest_in_column(), 2);
        assert!(!model.is_schema_enabled());
        assert!(!model.is_column_enabled());
    }

    #[tokio::test]
    async fn main_view_next() {
        let db = MockDb::new();
        let mut model = Model::new(db);
        assert!(model.initialize().await.is_ok());
        model.next().await.unwrap();
        assert_eq!(model.state().selected(), Some(1));
        assert_eq!(model.scroll_state(), &ScrollbarState::new(4).position(4));
    }

    #[tokio::test]
    async fn main_view_sort_keeps_selected_table() {
        let mut model = Model::new(MockDb::new());
        model.initialize().await.unwrap();
        model.next().await.unwrap();
        assert_eq!(model.selected_cell().as_deref(), Some("2"));

        model.sort_by_active_column().await.unwrap();
        model.sort_by_active_column().await.unwrap();

        assert_eq!(model.state().selected(), Some(0));
        assert_eq!(model.tables()[0].name(), "test2");
        assert_eq!(model.selected_cell().as_deref(), Some("2"));
        assert_eq!(model.sort_direction(0), Some(true));
        assert!(model.get_info_text(80).contains("(o) sort"));
    }

    #[tokio::test]
    async fn copy_text_uses_visible_schema_instead_of_selected_cell() {
        let mut model = Model::new(MockDb::new());
        model.initialize().await.unwrap();

        assert_eq!(model.copy_text().as_deref(), Some("1"));
        model.toggle_schema();
        assert_eq!(
            model.copy_text().as_deref(),
            Some("CREATE TABLE test (id INTEGER)")
        );
    }

    #[tokio::test]
    async fn table_view_next() {
        let db = MockDb::new();
        let mut model = Model::new(db);
        assert!(model.initialize().await.is_ok());
        model.switch_to_table_view().await.unwrap();
        model.next().await.unwrap();
        assert_eq!(model.state().selected(), Some(1));
        assert_eq!(model.scroll_state(), &ScrollbarState::new(8).position(4));
    }

    #[tokio::test]
    async fn table_view_loads_next_page_on_demand() {
        let db = MockDb {
            row_count: PAGE_SIZE + 1,
        };
        let mut model = Model::new(db);
        model.initialize().await.unwrap();
        model.switch_to_table_view().await.unwrap();

        assert_eq!(model.get_table_rows().len(), PAGE_SIZE);
        for _ in 0..PAGE_SIZE {
            model.next().await.unwrap();
        }

        assert_eq!(model.state().selected(), Some(PAGE_SIZE));
        assert_eq!(model.page_start(), PAGE_SIZE);
        assert_eq!(model.get_table_rows().len(), 1);
    }

    #[tokio::test]
    async fn filtering_resets_selection_and_empty_filter_clears_it() {
        let mut model = Model::new(MockDb::new());
        model.initialize().await.unwrap();
        model.switch_to_table_view().await.unwrap();
        model.next().await.unwrap();

        model.set_filter("match".into()).await.unwrap();
        assert_eq!(model.selected_table_row_count(), 1);
        assert_eq!(model.state().selected(), Some(0));
        assert_eq!(model.get_table_rows().len(), 1);
        assert!(model.get_info_text(200).contains("(x) clear filter"));

        model.clear_filter().await.unwrap();
        assert_eq!(model.selected_table_row_count(), 3);
        assert_eq!(model.state().selected(), Some(0));
        assert!(!model.has_filter());
    }

    #[tokio::test]
    async fn main_view_filter_selects_matching_tables_and_opens_the_right_one() {
        let mut model = Model::new(MockDb::new());
        model.initialize().await.unwrap();
        model.next().await.unwrap();

        model.set_filter("test2".into()).await.unwrap();

        assert!(model.has_filter());
        assert_eq!(model.visible_main_table_indices(), vec![1]);
        assert_eq!(model.state().selected(), Some(0));
        assert_eq!(model.selected_cell().as_deref(), Some("2"));
        assert!(model.get_info_text(200).contains("(x) clear filter"));

        model.switch_to_table_view().await.unwrap();
        assert_eq!(model.selected_table_id, 1);
        model.switch_to_main_view().await.unwrap();
        assert_eq!(model.state().selected(), Some(0));

        model.clear_filter().await.unwrap();
        assert!(!model.has_filter());
        assert_eq!(model.visible_main_table_indices(), vec![0, 1]);
    }

    #[tokio::test]
    async fn sorting_keeps_selected_row_and_reloads_its_page() {
        let mut model = Model::new(MockDb {
            row_count: PAGE_SIZE + 10,
        });
        model.initialize().await.unwrap();
        model.switch_to_table_view().await.unwrap();
        let selected_index = PAGE_SIZE + 5;
        model.state.select(Some(selected_index));
        model.load_page_for(selected_index).await.unwrap();
        assert_eq!(model.selected_cell().as_deref(), Some("5"));

        model.sort_by_active_column().await.unwrap();

        assert_eq!(model.state().selected(), Some(4));
        assert_eq!(model.selected_cell().as_deref(), Some("5"));
        assert_eq!(model.sort_direction(0), Some(false));
        assert_eq!(model.page_start(), 0);

        model.sort_by_active_column().await.unwrap();

        assert_eq!(model.state().selected(), Some(selected_index));
        assert_eq!(model.selected_cell().as_deref(), Some("5"));
        assert_eq!(model.sort_direction(0), Some(true));
        assert_eq!(model.page_start(), PAGE_SIZE);
        assert_eq!(model.get_table_rows().len(), 10);
    }

    #[tokio::test]
    async fn compact_table_footer_shows_sort_shortcut_with_or_without_filter() {
        let mut model = Model::new(MockDb::new());
        model.initialize().await.unwrap();
        model.switch_to_table_view().await.unwrap();

        assert!(model.get_info_text(80).contains("(o) sort"));
        model.set_filter("match".into()).await.unwrap();
        assert!(model.get_info_text(80).contains("(o) sort"));
    }

    #[tokio::test]
    async fn narrow_footer_wraps_all_commands_without_dropping_them() {
        let mut model = Model::new(MockDb::new());
        model.initialize().await.unwrap();
        let footer = model.get_info_text(60);

        assert!(footer.lines().count() > 1);
        assert!(footer.contains("(o) sort"));
        assert!(footer.contains("(y) copy cell"));
        assert!(footer.contains("(p) view/copy schema"));
        assert!(footer.contains("(?) help"));
        assert!(footer.lines().all(|line| line.chars().count() <= 56));
    }

    #[tokio::test]
    async fn horizontal_scroll_and_help_state_are_available() {
        let mut model = Model::new(MockDb::new());
        model.initialize().await.unwrap();
        model.set_visible_column_count(2);
        model.scroll_columns_right();
        model.scroll_columns_right();
        assert_eq!(model.horizontal_offset(), 2);

        assert!(!model.help_enabled());
        model.toggle_help();
        assert!(model.help_enabled());
    }

    #[tokio::test]
    async fn empty_table_navigation_is_safe() {
        let mut model = Model::new(MockDb { row_count: 0 });
        model.initialize().await.unwrap();
        model.switch_to_table_view().await.unwrap();
        model.next().await.unwrap();
        model.previous().await.unwrap();
        assert_eq!(model.selected_table_row_count(), 0);
    }

    #[tokio::test]
    async fn main_view_previous() {
        let db = MockDb::new();
        let mut model = Model::new(db);
        assert!(model.initialize().await.is_ok());
        model.previous().await.unwrap();
        assert_eq!(model.state().selected(), Some(1));
        assert_eq!(model.scroll_state(), &ScrollbarState::new(4).position(4));
    }

    #[tokio::test]
    async fn table_view_previous() {
        let db = MockDb::new();
        let mut model = Model::new(db);
        assert!(model.initialize().await.is_ok());
        model.switch_to_table_view().await.unwrap();
        model.previous().await.unwrap();
        assert_eq!(model.state().selected(), Some(2));
        assert_eq!(model.scroll_state(), &ScrollbarState::new(8).position(8));
    }

    #[tokio::test]
    async fn switch_to_main_view() {
        let db = MockDb::new();
        let mut model = Model::new(db);
        assert!(model.initialize().await.is_ok());
        model.switch_to_table_view().await.unwrap();
        assert_eq!(model.view_state(), ViewState::Table);
        assert_eq!(model.selected_table_id, 0);
        assert_eq!(model.state().selected(), Some(0));
        assert_eq!(model.scroll_state(), &ScrollbarState::new(8));
        assert_eq!(model.colors(), &TableColors::new(&tailwind::TEAL));
        assert_eq!(model.longest_in_column(), 2);
        model.switch_to_main_view().await.unwrap();
        assert_eq!(model.view_state(), ViewState::Main);
        assert_eq!(model.selected_table_id, 0);
        assert_eq!(model.state().selected(), Some(0));
        assert_eq!(model.scroll_state(), &ScrollbarState::new(4));
        assert_eq!(model.colors(), &TableColors::new(&tailwind::TEAL));
        assert_eq!(model.longest_in_column(), 1);
    }

    #[tokio::test]
    async fn toggle_schema_main_view() {
        let db = MockDb::new();
        let mut model = Model::new(db);
        assert!(model.initialize().await.is_ok());
        assert!(!model.is_schema_enabled());
        model.toggle_schema();
        assert!(model.is_schema_enabled());
    }

    #[tokio::test]
    async fn toggle_schema_table_view() {
        let db = MockDb::new();
        let mut model = Model::new(db);
        assert!(model.initialize().await.is_ok());
        model.switch_to_table_view().await.unwrap();
        assert!(!model.is_schema_enabled());
        model.toggle_schema();
        assert!(model.is_schema_enabled());
    }

    #[tokio::test]
    async fn toggle_column_main_view() {
        let db = MockDb::new();
        let mut model = Model::new(db);
        assert!(model.initialize().await.is_ok());
        assert!(!model.is_column_enabled());
        model.toggle_column();
        assert!(model.is_column_enabled());
    }

    #[tokio::test]
    async fn toggle_column_table_view() {
        let db = MockDb::new();
        let mut model = Model::new(db);
        assert!(model.initialize().await.is_ok());
        assert!(!model.is_column_enabled());
        model.toggle_column();
        assert!(model.is_column_enabled());
    }

    #[tokio::test]
    async fn info_text_main_view() {
        let db = MockDb::new();
        let mut model = Model::new(db);
        assert!(model.initialize().await.is_ok());
        assert_eq!(
            model.get_info_text(200),
            "(q/Esc) quit | (↑) move up | (↓) move down | (c) highlight column | (Space) toggle schema (→) table view | (/) filter | (o) sort | (y) copy cell | (p) view/copy schema | (?) help"
        );
    }
    #[tokio::test]
    async fn info_text_with_column_main_view() {
        let db = MockDb::new();
        let mut model = Model::new(db);
        assert!(model.initialize().await.is_ok());
        model.toggle_column();
        assert_eq!(
            model.get_info_text(250),
            "(q/Esc) quit | (↑) move up | (↓) move down | (c) highlight column | (Space) toggle schema (→) table view | (/) filter | (o) sort | (,) previous column | (.) next column | (y) copy cell | (p) view/copy schema | (?) help"
        );
    }

    #[tokio::test]
    async fn info_text_table_view() {
        let db = MockDb::new();
        let mut model = Model::new(db);
        assert!(model.initialize().await.is_ok());
        model.switch_to_table_view().await.unwrap();
        assert_eq!(
            model.get_info_text(200),
            "(Esc) quit | (↑) move up | (↓) move down | (c) highlight column | (q) back | (/) filter | (o) sort | (←/→) columns | (y) copy cell | (p) view/copy schema | (?) help"
        );
    }

    #[tokio::test]
    async fn info_text_column_table_view() {
        let db = MockDb::new();
        let mut model = Model::new(db);
        assert!(model.initialize().await.is_ok());
        model.switch_to_table_view().await.unwrap();
        model.toggle_column();
        assert_eq!(
            model.get_info_text(300),
            "(Esc) quit | (↑) move up | (↓) move down | (c) highlight column | (q) back | (/) filter | (o) sort | (←/→) columns | (,) previous column | (.) next column | (y) copy cell | (p) view/copy schema | (?) help"
        );
    }
}
