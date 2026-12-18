use crate::{
    clipboard,
    database::Database,
    model::{Model, NavigationPopup, ViewState},
    storage,
    ui::UserInterface,
};
use anyhow::Result;
use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind},
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::prelude::*;
use std::io;

#[derive(Clone, Copy)]
struct PaletteCommand {
    label: &'static str,
    shortcut: &'static str,
    keywords: &'static str,
    key: KeyCode,
}

impl PaletteCommand {
    const fn new(
        label: &'static str,
        shortcut: &'static str,
        keywords: &'static str,
        key: KeyCode,
    ) -> Self {
        Self {
            label,
            shortcut,
            keywords,
            key,
        }
    }
}

#[derive(Debug)]
pub struct App<D: Database> {
    model: Model<D>,
    exit: bool,
    filter_input: Option<String>,
    filter_column_input: bool,
    query_input: Option<String>,
    query_error: Option<String>,
    command_input: Option<String>,
    command_selection: usize,
}

impl<D: Database> App<D> {
    pub async fn new(db: D) -> Result<Self> {
        let current_path = db.database_path().map(str::to_owned);
        let mut model = Model::new(db);
        model.initialize().await?;
        if let Some(path) = current_path {
            let recent = storage::record_recent_database(&path)?;
            let bookmarks = storage::load_bookmarks()?;
            model.set_navigation_data(recent, bookmarks);
        }

        Ok(App {
            model,
            exit: false,
            filter_input: None,
            filter_column_input: false,
            query_input: None,
            query_error: None,
            command_input: None,
            command_selection: 0,
        })
    }

    pub async fn run(&mut self) -> Result<()> {
        let panic_hook = std::panic::take_hook();

        std::panic::set_hook(Box::new(move |panic| {
            let _ = Self::reset_terminal();
            panic_hook(panic);
        }));

        let mut terminal = Self::init_terminal()?;

        let run_result: Result<()> = async {
            while !self.exit {
                let command_labels = self
                    .filtered_palette_commands()
                    .iter()
                    .map(|command| format!("{}  [{}]", command.label, command.shortcut))
                    .collect::<Vec<_>>();
                let command_input = self.command_input.as_deref();
                let command_selection = self.command_selection;
                let command_palette = command_input
                    .map(|query| (query, command_labels.as_slice(), command_selection));
                terminal.draw(|frame| {
                    UserInterface::run(
                        frame,
                        &mut self.model,
                        self.filter_input.as_deref(),
                        self.filter_column_input,
                        self.query_input.as_deref(),
                        self.query_error.as_deref(),
                        command_palette,
                    )
                })?;
                self.handle_events().await?;
            }
            Ok(())
        }
        .await;

        match (run_result, Self::reset_terminal()) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(error), Ok(())) | (Ok(()), Err(error)) => Err(error),
            (Err(error), Err(reset_error)) => {
                Err(error.context(format!("terminal restoration also failed: {reset_error}")))
            }
        }
    }

    async fn handle_events(&mut self) -> Result<()> {
        match event::read()? {
            Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
                self.handle_key_event(key_event).await
            }
            _ => Ok(()),
        }
    }

    async fn handle_key_event(&mut self, key_event: KeyEvent) -> Result<()> {
        if self.command_input.is_some() {
            return self.handle_command_palette(key_event).await;
        }
        if self.model.navigation_popup().is_some() {
            return self.handle_navigation_popup(key_event).await;
        }
        if self.query_input.is_some() {
            return self.handle_query_input(key_event).await;
        }
        if self.filter_input.is_some() {
            return self.handle_filter_input(key_event).await;
        }
        if self.model.query_result().is_some() {
            return self.handle_query_result_input(key_event);
        }
        self.handle_default_key_event(key_event).await
    }

    async fn handle_default_key_event(&mut self, key_event: KeyEvent) -> Result<()> {
        if self.model.health_visible() {
            if matches!(key_event.code, KeyCode::Esc | KeyCode::Char('i')) {
                self.model.close_health_report();
                return Ok(());
            }
            self.model.close_health_report();
        }
        if self.model.cell_detail_enabled() {
            if matches!(key_event.code, KeyCode::Esc | KeyCode::Enter) {
                self.model.toggle_cell_detail();
                return Ok(());
            }
            if !matches!(key_event.code, KeyCode::Char('y')) {
                self.model.toggle_cell_detail();
            }
        }
        self.model.set_status_message(None);
        if self.model.help_enabled() {
            if matches!(key_event.code, KeyCode::Esc | KeyCode::Char('?')) {
                self.model.toggle_help();
                return Ok(());
            }
            self.model.toggle_help();
        }

        match key_event {
            KeyEvent {
                code: KeyCode::Esc,
                modifiers: event::KeyModifiers::NONE,
                ..
            } => self.exit(),
            KeyEvent {
                code: KeyCode::Char('q'),
                modifiers: event::KeyModifiers::NONE,
                ..
            } => {
                if self.model.view_state() == ViewState::Table {
                    self.model.switch_to_main_view().await?;
                } else {
                    self.exit();
                }
            }
            KeyEvent {
                code: KeyCode::Char('j') | KeyCode::Down,
                modifiers: event::KeyModifiers::NONE,
                ..
            } => self.model.next().await?,
            KeyEvent {
                code: KeyCode::Char('k') | KeyCode::Up,
                modifiers: event::KeyModifiers::NONE,
                ..
            } => self.model.previous().await?,
            KeyEvent {
                code: KeyCode::Char('l') | KeyCode::Right,
                modifiers: event::KeyModifiers::NONE,
                ..
            } => match self.model.view_state() {
                ViewState::Main => self.model.switch_to_table_view().await?,
                ViewState::Table => self.model.scroll_columns_right(),
            },
            KeyEvent {
                code: KeyCode::Enter,
                modifiers: event::KeyModifiers::NONE,
                ..
            } => match self.model.view_state() {
                ViewState::Main => self.model.switch_to_table_view().await?,
                ViewState::Table => self.model.toggle_cell_detail(),
            },
            KeyEvent {
                code: KeyCode::Char('h') | KeyCode::Left,
                modifiers: event::KeyModifiers::NONE,
                ..
            } if self.model.view_state() == ViewState::Table => self.model.scroll_columns_left(),
            KeyEvent {
                code: KeyCode::Char(' '),
                modifiers: event::KeyModifiers::NONE,
                ..
            } => {
                self.command_input = Some(String::new());
                self.command_selection = 0;
            }
            KeyEvent {
                code: KeyCode::Char('s'),
                modifiers: event::KeyModifiers::NONE,
                ..
            } => self.model.toggle_schema(),
            KeyEvent {
                code: KeyCode::Char('c'),
                modifiers: event::KeyModifiers::NONE,
                ..
            } => self.model.toggle_column(),
            KeyEvent {
                code: KeyCode::Char(','),
                modifiers: event::KeyModifiers::NONE,
                ..
            } => self.model.previous_column(),
            KeyEvent {
                code: KeyCode::Char('.'),
                modifiers: event::KeyModifiers::NONE,
                ..
            } => self.model.next_column(),
            KeyEvent {
                code: KeyCode::Char('y'),
                modifiers: event::KeyModifiers::NONE,
                ..
            } => {
                if let Some(value) = self.model.copy_text() {
                    clipboard::copy(&value)?;
                }
            }
            KeyEvent {
                code: KeyCode::Char('p'),
                modifiers: event::KeyModifiers::NONE,
                ..
            } => {
                self.model.toggle_schema();
                if let Some(schema) = self.model.table_schema() {
                    clipboard::copy(schema)?;
                }
            }
            KeyEvent {
                code: KeyCode::Char('/'),
                modifiers: event::KeyModifiers::NONE,
                ..
            } => self.filter_input = Some(String::new()),
            KeyEvent {
                code: KeyCode::Char('f'),
                modifiers: event::KeyModifiers::NONE,
                ..
            } if self.model.view_state() == ViewState::Table => {
                self.filter_input = Some(String::new());
                self.filter_column_input = true;
            }
            KeyEvent {
                code: KeyCode::Char('x'),
                modifiers: event::KeyModifiers::NONE,
                ..
            } if self.model.has_filter() => self.model.clear_filter().await?,
            KeyEvent {
                code: KeyCode::Char('o'),
                modifiers: event::KeyModifiers::NONE,
                ..
            } => self.model.sort_by_active_column().await?,
            KeyEvent {
                code: KeyCode::Char('g'),
                modifiers: event::KeyModifiers::NONE,
                ..
            } => {
                if !self.model.follow_foreign_key().await? {
                    self.model
                        .set_status_message(Some(String::from("No FK on active column")));
                }
            }
            KeyEvent {
                code: KeyCode::Char(':'),
                modifiers: event::KeyModifiers::NONE,
                ..
            } => {
                self.query_error = None;
                self.model.close_query_result();
                self.query_input = Some(String::new());
            }
            KeyEvent {
                code: KeyCode::Char('i'),
                modifiers: event::KeyModifiers::NONE,
                ..
            } => self.model.refresh_health_report().await?,
            KeyEvent {
                code: KeyCode::Char('m'),
                modifiers: event::KeyModifiers::NONE,
                ..
            } => {
                let was_bookmarked = self.model.is_current_bookmarked();
                if self.model.toggle_bookmark() {
                    storage::save_bookmarks(self.model.bookmarks())?;
                    self.model.set_status_message(Some(if was_bookmarked {
                        String::from("Bookmark removed")
                    } else {
                        String::from("Bookmark saved")
                    }));
                }
            }
            KeyEvent {
                code: KeyCode::Char('b'),
                modifiers: event::KeyModifiers::NONE,
                ..
            } => self.model.open_navigation_popup(NavigationPopup::Bookmarks),
            KeyEvent {
                code: KeyCode::Char('r'),
                modifiers: event::KeyModifiers::NONE,
                ..
            } => self
                .model
                .open_navigation_popup(NavigationPopup::RecentDatabases),
            KeyEvent {
                code: KeyCode::Char('?'),
                ..
            } => self.model.toggle_help(),
            _ => {}
        }
        Ok(())
    }

    async fn handle_command_palette(&mut self, key_event: KeyEvent) -> Result<()> {
        match key_event.code {
            KeyCode::Esc => self.command_input = None,
            KeyCode::Enter => {
                let command = self
                    .filtered_palette_commands()
                    .get(self.command_selection)
                    .copied();
                self.command_input = None;
                if let Some(command) = command {
                    return self
                        .handle_default_key_event(KeyEvent::new(
                            command.key,
                            event::KeyModifiers::NONE,
                        ))
                        .await;
                }
            }
            KeyCode::Up => {
                let count = self.filtered_palette_commands().len();
                if count > 0 {
                    self.command_selection = if self.command_selection == 0 {
                        count - 1
                    } else {
                        self.command_selection - 1
                    };
                }
            }
            KeyCode::Down => {
                let count = self.filtered_palette_commands().len();
                if count > 0 {
                    self.command_selection = (self.command_selection + 1) % count;
                }
            }
            KeyCode::Backspace => {
                if let Some(input) = &mut self.command_input {
                    input.pop();
                }
                self.command_selection = 0;
            }
            KeyCode::Char(character)
                if !key_event
                    .modifiers
                    .intersects(event::KeyModifiers::CONTROL | event::KeyModifiers::ALT) =>
            {
                if let Some(input) = &mut self.command_input {
                    input.push(character);
                }
                self.command_selection = 0;
            }
            _ => {}
        }
        Ok(())
    }

    fn filtered_palette_commands(&self) -> Vec<PaletteCommand> {
        let query = self
            .command_input
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        self.palette_commands()
            .into_iter()
            .filter(|command| {
                query.is_empty()
                    || command.label.to_lowercase().contains(&query)
                    || command.keywords.to_lowercase().contains(&query)
            })
            .collect()
    }

    fn palette_commands(&self) -> Vec<PaletteCommand> {
        let mut commands = match self.model.view_state() {
            ViewState::Main => vec![
                PaletteCommand::new(
                    "Open selected table",
                    "Enter",
                    "browse table",
                    KeyCode::Enter,
                ),
                PaletteCommand::new("Filter tables", "/", "search", KeyCode::Char('/')),
                PaletteCommand::new("Sort tables by column", "o", "order", KeyCode::Char('o')),
                PaletteCommand::new("Show or hide schema", "s", "structure", KeyCode::Char('s')),
                PaletteCommand::new("Run SQL query", ":", "sql workbench", KeyCode::Char(':')),
                PaletteCommand::new(
                    "Run database health checks",
                    "i",
                    "integrity foreign key",
                    KeyCode::Char('i'),
                ),
                PaletteCommand::new(
                    "Bookmark selected table",
                    "m",
                    "save favorite",
                    KeyCode::Char('m'),
                ),
                PaletteCommand::new(
                    "Browse bookmarks",
                    "b",
                    "saved favorites",
                    KeyCode::Char('b'),
                ),
                PaletteCommand::new(
                    "Browse recent databases",
                    "r",
                    "history files",
                    KeyCode::Char('r'),
                ),
                PaletteCommand::new(
                    "Highlight active column",
                    "c",
                    "column focus",
                    KeyCode::Char('c'),
                ),
                PaletteCommand::new("Copy selected value", "y", "clipboard", KeyCode::Char('y')),
                PaletteCommand::new(
                    "Show and copy table schema",
                    "p",
                    "structure clipboard",
                    KeyCode::Char('p'),
                ),
                PaletteCommand::new(
                    "Show keyboard help",
                    "?",
                    "shortcuts keys",
                    KeyCode::Char('?'),
                ),
                PaletteCommand::new("Quit", "q", "exit close", KeyCode::Char('q')),
            ],
            ViewState::Table => vec![
                PaletteCommand::new("Return to table list", "q", "back", KeyCode::Char('q')),
                PaletteCommand::new("Filter rows", "/", "search", KeyCode::Char('/')),
                PaletteCommand::new(
                    "Filter by active column",
                    "f",
                    "search column",
                    KeyCode::Char('f'),
                ),
                PaletteCommand::new("Sort by active column", "o", "order", KeyCode::Char('o')),
                PaletteCommand::new(
                    "Inspect selected cell",
                    "Enter",
                    "details value",
                    KeyCode::Enter,
                ),
                PaletteCommand::new(
                    "Follow foreign key",
                    "g",
                    "relation reference",
                    KeyCode::Char('g'),
                ),
                PaletteCommand::new(
                    "Bookmark selected row",
                    "m",
                    "save favorite",
                    KeyCode::Char('m'),
                ),
                PaletteCommand::new(
                    "Browse bookmarks",
                    "b",
                    "saved favorites",
                    KeyCode::Char('b'),
                ),
                PaletteCommand::new(
                    "Browse recent databases",
                    "r",
                    "history files",
                    KeyCode::Char('r'),
                ),
                PaletteCommand::new(
                    "Highlight active column",
                    "c",
                    "column focus",
                    KeyCode::Char('c'),
                ),
                PaletteCommand::new("Show or hide schema", "s", "structure", KeyCode::Char('s')),
                PaletteCommand::new("Run SQL query", ":", "sql workbench", KeyCode::Char(':')),
                PaletteCommand::new(
                    "Run database health checks",
                    "i",
                    "integrity foreign key",
                    KeyCode::Char('i'),
                ),
                PaletteCommand::new("Copy selected value", "y", "clipboard", KeyCode::Char('y')),
                PaletteCommand::new(
                    "Show and copy table schema",
                    "p",
                    "structure clipboard",
                    KeyCode::Char('p'),
                ),
                PaletteCommand::new(
                    "Show keyboard help",
                    "?",
                    "shortcuts keys",
                    KeyCode::Char('?'),
                ),
                PaletteCommand::new("Quit", "Esc", "exit close", KeyCode::Esc),
            ],
        };
        if self.model.has_filter() {
            commands.push(PaletteCommand::new(
                "Clear current filter",
                "x",
                "remove reset",
                KeyCode::Char('x'),
            ));
        }
        if self.model.is_column_enabled() {
            commands.extend([
                PaletteCommand::new(
                    "Select previous column",
                    ",",
                    "column left",
                    KeyCode::Char(','),
                ),
                PaletteCommand::new(
                    "Select next column",
                    ".",
                    "column right",
                    KeyCode::Char('.'),
                ),
            ]);
        }
        commands
    }

    async fn handle_filter_input(&mut self, key_event: KeyEvent) -> Result<()> {
        match key_event.code {
            KeyCode::Esc => {
                self.filter_input = None;
                self.filter_column_input = false;
            }
            KeyCode::Enter => {
                let filter = self.filter_input.take().unwrap_or_default();
                if self.filter_column_input {
                    self.model.set_column_filter(filter).await?;
                } else {
                    self.model.set_filter(filter).await?;
                }
                self.filter_column_input = false;
            }
            KeyCode::Backspace => {
                if let Some(input) = &mut self.filter_input {
                    input.pop();
                }
            }
            KeyCode::Char(character)
                if !key_event
                    .modifiers
                    .intersects(event::KeyModifiers::CONTROL | event::KeyModifiers::ALT) =>
            {
                if let Some(input) = &mut self.filter_input {
                    input.push(character);
                }
            }
            _ => {}
        }
        Ok(())
    }

    async fn handle_query_input(&mut self, key_event: KeyEvent) -> Result<()> {
        match key_event.code {
            KeyCode::Esc => {
                self.query_input = None;
                self.query_error = None;
            }
            KeyCode::Enter => {
                let query = self.query_input.as_deref().unwrap_or_default();
                match self.model.execute_query(query).await {
                    Ok(()) => {
                        self.query_input = None;
                        self.query_error = None;
                    }
                    Err(error) => self.query_error = Some(format!("{error:#}")),
                }
            }
            KeyCode::Backspace => {
                if let Some(input) = &mut self.query_input {
                    input.pop();
                }
            }
            KeyCode::Char(character)
                if !key_event
                    .modifiers
                    .intersects(event::KeyModifiers::CONTROL | event::KeyModifiers::ALT) =>
            {
                if let Some(input) = &mut self.query_input {
                    input.push(character);
                }
                self.query_error = None;
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_query_result_input(&mut self, key_event: KeyEvent) -> Result<()> {
        match key_event.code {
            KeyCode::Esc | KeyCode::Char('q') => self.model.close_query_result(),
            KeyCode::Up | KeyCode::Char('k') => self.model.move_query_selection(false),
            KeyCode::Down | KeyCode::Char('j') => self.model.move_query_selection(true),
            KeyCode::Char('y') => {
                if let Some(value) = self.model.query_copy_text() {
                    clipboard::copy(&value)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    async fn handle_navigation_popup(&mut self, key_event: KeyEvent) -> Result<()> {
        match key_event.code {
            KeyCode::Esc | KeyCode::Char('q') => self.model.close_navigation_popup(),
            KeyCode::Up | KeyCode::Char('k') => {
                self.model.move_navigation_selection(false);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.model.move_navigation_selection(true);
            }
            KeyCode::Enter => match self.model.activate_navigation_selection().await {
                Ok(Some(path)) => {
                    let recent = storage::record_recent_database(&path)?;
                    self.model.set_recent_databases(recent);
                }
                Ok(None) => {}
                Err(error) => self.model.set_navigation_error(format!("{error:#}")),
            },
            KeyCode::Char('m')
                if self.model.navigation_popup() == Some(NavigationPopup::Bookmarks) =>
            {
                let index = self.model.navigation_selection();
                if let Some(bookmark) = self
                    .model
                    .bookmarks()
                    .iter()
                    .filter(|bookmark| {
                        self.model.database_path() == Some(bookmark.database.as_str())
                    })
                    .nth(index)
                    .cloned()
                {
                    let mut bookmarks = self.model.bookmarks().to_vec();
                    bookmarks.retain(|saved| saved != &bookmark);
                    storage::save_bookmarks(&bookmarks)?;
                    self.model.close_navigation_popup();
                    self.model
                        .set_navigation_data(storage::load_recent_databases()?, bookmarks);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn exit(&mut self) {
        self.exit = true;
    }

    fn init_terminal() -> Result<Terminal<CrosstermBackend<io::Stdout>>> {
        crossterm::execute!(io::stdout(), EnterAlternateScreen)?;
        enable_raw_mode()?;

        let backend = CrosstermBackend::new(io::stdout());

        let mut terminal = Terminal::new(backend)?;
        terminal.hide_cursor()?;

        Ok(terminal)
    }

    fn reset_terminal() -> Result<()> {
        disable_raw_mode()?;
        crossterm::execute!(io::stdout(), LeaveAlternateScreen)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ViewState;

    #[derive(Clone)]
    struct MockDb;

    impl MockDb {
        fn new() -> Self {
            MockDb
        }
    }
    impl Database for MockDb {
        async fn tables(&self) -> Result<Vec<String>> {
            Ok(vec!["test".into(), "test2".into()])
        }

        async fn schema(&self, _table: &str) -> Result<String> {
            Ok(String::new())
        }

        async fn columns(&self, _table: &str) -> Result<Vec<String>> {
            Ok(vec!["id".into()])
        }

        async fn row_count(&self, _table: &str, filter: Option<&str>) -> Result<usize> {
            Ok(if filter.is_some() { 1 } else { 3 })
        }

        async fn rows(
            &self,
            _table: &str,
            offset: usize,
            limit: usize,
            filter: Option<&str>,
            _order_by: Option<&str>,
            _descending: bool,
        ) -> Result<Vec<Vec<serde_json::Value>>> {
            let row_count = if filter.is_some() { 1 } else { 3 };
            Ok((offset..(offset + limit).min(row_count))
                .map(|index| vec![serde_json::Value::from(index.to_string())])
                .collect())
        }

        async fn row_index(
            &self,
            _table: &str,
            _row: &[serde_json::Value],
            _filter: Option<&str>,
            _order_by: &str,
            _descending: bool,
        ) -> Result<Option<usize>> {
            Ok(None)
        }

        async fn query_readonly(&self, query: &str) -> Result<crate::database::QueryResult> {
            if !query.starts_with("SELECT") {
                anyhow::bail!("query mode accepts SELECT statements");
            }
            Ok(crate::database::QueryResult {
                columns: vec!["value".into()],
                rows: vec![vec![serde_json::json!(1)]],
                truncated: false,
            })
        }
    }

    #[tokio::test]
    async fn handle_key_events() {
        let db = MockDb::new();
        let mut app = App::new(db).await.unwrap();

        app.handle_key_event(KeyEvent::new(KeyCode::Char('q'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert!(app.exit);

        app.handle_key_event(KeyEvent::new(KeyCode::Char('j'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert_eq!(app.model.state().selected().unwrap(), 1);

        app.handle_key_event(KeyEvent::new(KeyCode::Char('k'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert_eq!(app.model.state().selected().unwrap(), 0);

        app.handle_key_event(KeyEvent::new(KeyCode::Char('l'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert_eq!(app.model.view_state(), ViewState::Table);

        app.handle_key_event(KeyEvent::new(KeyCode::Char('q'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert_eq!(app.model.view_state(), ViewState::Main);

        app.handle_key_event(KeyEvent::new(KeyCode::Char('s'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert!(app.model.is_schema_enabled());

        app.handle_key_event(KeyEvent::new(KeyCode::Char('c'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert!(app.model.is_column_enabled());

        app.handle_key_event(KeyEvent::new(KeyCode::Char('.'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert_eq!(app.model.active_column(), 1);

        app.handle_key_event(KeyEvent::new(KeyCode::Char(','), event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert_eq!(app.model.active_column(), 0);

        app.handle_key_event(KeyEvent::new(KeyCode::Esc, event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert!(app.exit);
    }

    #[tokio::test]
    async fn filter_prompt_and_help_keys_work() {
        let mut app = App::new(MockDb::new()).await.unwrap();
        app.handle_key_event(KeyEvent::new(KeyCode::Char('l'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        app.handle_key_event(KeyEvent::new(KeyCode::Char('/'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        app.handle_key_event(KeyEvent::new(KeyCode::Char('x'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        app.handle_key_event(KeyEvent::new(KeyCode::Enter, event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert_eq!(app.model.selected_table_row_count(), 1);
        assert!(app.model.has_filter());
        assert!(app.filter_input.is_none());

        app.handle_key_event(KeyEvent::new(KeyCode::Char('x'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert_eq!(app.model.selected_table_row_count(), 3);
        assert!(!app.model.has_filter());

        app.handle_key_event(KeyEvent::new(
            KeyCode::Char('?'),
            event::KeyModifiers::SHIFT,
        ))
        .await
        .unwrap();
        assert!(app.model.help_enabled());
        app.handle_key_event(KeyEvent::new(KeyCode::Char('x'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert!(!app.model.help_enabled());
    }

    #[tokio::test]
    async fn command_palette_filters_and_runs_commands() {
        let mut app = App::new(MockDb::new()).await.unwrap();
        app.handle_key_event(KeyEvent::new(KeyCode::Char(' '), event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert!(app.command_input.is_some());
        assert!(!app.model.is_schema_enabled());

        for character in "sql".chars() {
            app.handle_key_event(KeyEvent::new(
                KeyCode::Char(character),
                event::KeyModifiers::NONE,
            ))
            .await
            .unwrap();
        }
        assert_eq!(
            app.filtered_palette_commands()
                .iter()
                .map(|command| command.label)
                .collect::<Vec<_>>(),
            vec!["Run SQL query"]
        );

        app.handle_key_event(KeyEvent::new(KeyCode::Enter, event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert!(app.command_input.is_none());
        assert!(app.query_input.is_some());
    }

    #[tokio::test]
    async fn sql_workbench_executes_query_and_keeps_errors_editable() {
        let mut app = App::new(MockDb::new()).await.unwrap();
        app.handle_key_event(KeyEvent::new(KeyCode::Char(':'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        for character in "SELECT 1".chars() {
            app.handle_key_event(KeyEvent::new(
                KeyCode::Char(character),
                event::KeyModifiers::NONE,
            ))
            .await
            .unwrap();
        }
        app.handle_key_event(KeyEvent::new(KeyCode::Enter, event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert!(app.query_input.is_none());
        assert_eq!(
            app.model.query_result().unwrap().rows,
            vec![vec![serde_json::json!(1)]]
        );

        app.handle_key_event(KeyEvent::new(KeyCode::Char('q'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        app.handle_key_event(KeyEvent::new(KeyCode::Char(':'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        for character in "UPDATE".chars() {
            app.handle_key_event(KeyEvent::new(
                KeyCode::Char(character),
                event::KeyModifiers::NONE,
            ))
            .await
            .unwrap();
        }
        app.handle_key_event(KeyEvent::new(KeyCode::Enter, event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert!(app.query_input.is_some());
        assert!(app.query_error.is_some());
    }

    #[tokio::test]
    async fn main_view_filter_prompt_and_clear_work() {
        let mut app = App::new(MockDb::new()).await.unwrap();
        app.handle_key_event(KeyEvent::new(KeyCode::Char('/'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        for character in "test2".chars() {
            app.handle_key_event(KeyEvent::new(
                KeyCode::Char(character),
                event::KeyModifiers::NONE,
            ))
            .await
            .unwrap();
        }
        app.handle_key_event(KeyEvent::new(KeyCode::Enter, event::KeyModifiers::NONE))
            .await
            .unwrap();

        assert!(app.model.has_filter());
        assert_eq!(app.model.visible_main_table_indices(), vec![1]);

        app.handle_key_event(KeyEvent::new(KeyCode::Char('x'), event::KeyModifiers::NONE))
            .await
            .unwrap();
        assert!(!app.model.has_filter());
        assert_eq!(app.model.visible_main_table_indices(), vec![0, 1]);
    }

    #[tokio::test]
    async fn help_overlay_does_not_consume_navigation_keys() {
        let mut app = App::new(MockDb::new()).await.unwrap();
        app.model.switch_to_table_view().await.unwrap();
        app.model.toggle_help();

        app.handle_key_event(KeyEvent::new(KeyCode::Char('q'), event::KeyModifiers::NONE))
            .await
            .unwrap();

        assert!(!app.model.help_enabled());
        assert_eq!(app.model.view_state(), ViewState::Main);
    }

    #[tokio::test]
    async fn schema_key_still_works_when_dismissing_help() {
        let mut app = App::new(MockDb::new()).await.unwrap();
        app.model.toggle_help();

        app.handle_key_event(KeyEvent::new(KeyCode::Char('p'), event::KeyModifiers::NONE))
            .await
            .unwrap();

        assert!(!app.model.help_enabled());
        assert!(app.model.is_schema_enabled());
    }
}
