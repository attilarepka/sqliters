use crate::{
    database::Database,
    model::{value_to_string, Model, NavigationPopup, ViewState, ITEM_HEIGHT, MAX_TABLE_ITEMS},
    popup::Popup,
};
use ratatui::{
    layout::{Constraint, Layout, Margin, Rect},
    style::palette::tailwind,
    style::{Modifier, Style, Stylize},
    text::{Line, Span, Text},
    widgets::{
        Block, BorderType, Cell, HighlightSpacing, Paragraph, Row, Scrollbar, ScrollbarOrientation,
        Table, Wrap,
    },
    Frame,
};

#[derive(Debug, Default)]
pub struct UserInterface;

impl UserInterface {
    pub fn run<D: Database>(
        frame: &mut Frame,
        model: &mut Model<D>,
        filter_input: Option<&str>,
        filter_column_input: bool,
        query_input: Option<&str>,
        query_error: Option<&str>,
        command_palette: Option<(&str, &[String], usize)>,
    ) {
        let schema = model.is_schema_enabled();
        let info_lines = model.get_info_text(frame.area().width).lines().count();
        let desired_footer_height = u16::try_from(info_lines)
            .unwrap_or(u16::MAX)
            .saturating_add(2);
        let max_footer_height = frame
            .area()
            .height
            .saturating_sub(5)
            .max(3)
            .min(frame.area().height);
        let footer_height = desired_footer_height.min(max_footer_height);
        let rects = Layout::vertical([
            Constraint::Length(2),
            Constraint::Min(5),
            Constraint::Length(footer_height),
        ])
        .split(frame.area());

        Self::render_header(frame, model, rects[0]);

        let content_areas = if rects[1].width >= 112 {
            Layout::horizontal([Constraint::Min(60), Constraint::Length(38)]).split(rects[1])
        } else {
            Layout::horizontal([Constraint::Percentage(100)]).split(rects[1])
        };
        model.set_visible_column_count(((content_areas[0].width as usize) / 18).clamp(1, 8));
        Self::render_table(frame, model, content_areas[0]);
        Self::render_scrollbar(frame, model, content_areas[0]);
        if content_areas.len() > 1 {
            Self::render_inspector(frame, model, content_areas[1]);
        }

        Self::render_footer(frame, model, rects[2]);

        Self::render_popup(frame, model, schema);
        if model.help_enabled() {
            Self::render_help(frame, model);
        } else if let Some((query, options, selection)) = command_palette {
            Self::render_command_palette(frame, query, options, selection);
        } else if let Some(query) = query_input {
            Self::render_query_input(frame, query, query_error);
        } else if let Some(filter) = filter_input {
            Self::render_filter_input(frame, filter, model, filter_column_input);
        } else if model.query_result().is_some() {
            Self::render_query_result(frame, model);
        } else if model.health_visible() {
            Self::render_health_report(frame, model);
        } else if model.cell_detail_enabled() {
            Self::render_cell_detail(frame, model);
        }
        if model.navigation_popup().is_some() {
            Self::render_navigation_popup(frame, model);
        }
    }

    fn render_header<D: Database>(frame: &mut Frame, model: &Model<D>, area: Rect) {
        let title = model.selected_table_name().unwrap_or("DATABASE");
        let context = match model.view_state() {
            ViewState::Main => "TABLES",
            ViewState::Table => "ROWS",
        };
        let position = model.state().selected().map_or_else(
            || String::from("0 selected"),
            |index| format!("{} selected", index + 1),
        );
        let bookmark_marker = if model.is_current_bookmarked() {
            "  [SAVED]"
        } else {
            ""
        };
        let right = if let Some(message) = model.status_message() {
            message.to_owned()
        } else if let Some(column) = model.filter_column() {
            format!("filter: {column}")
        } else {
            match model.view_state() {
                ViewState::Main => format!("{} tables", model.visible_main_table_indices().len()),
                ViewState::Table => format!("{} rows", model.selected_table_row_count()),
            }
        };
        let database = model
            .database_path()
            .and_then(|path| std::path::Path::new(path).file_name())
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let header = Layout::horizontal([Constraint::Min(1), Constraint::Length(30)]).split(area);
        let left = Paragraph::new(Line::from(vec![
            Span::styled(
                " SQLITERS ",
                Style::new()
                    .fg(tailwind::SLATE.c950)
                    .bg(tailwind::TEAL.c300)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("  {context}  /  {title}{bookmark_marker}"),
                Style::new()
                    .fg(tailwind::SLATE.c100)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("  ·  {database}"),
                Style::new().fg(tailwind::SLATE.c400),
            ),
        ]))
        .style(Style::new().bg(tailwind::SLATE.c900));
        frame.render_widget(left, header[0]);

        let right_text = Paragraph::new(format!("{right}  ·  {position}"))
            .style(
                Style::new()
                    .fg(tailwind::SLATE.c300)
                    .bg(tailwind::SLATE.c900),
            )
            .right_aligned();
        frame.render_widget(right_text, header[1]);
    }

    fn render_inspector<D: Database>(frame: &mut Frame, model: &Model<D>, area: Rect) {
        let title = match model.view_state() {
            ViewState::Main => " TABLE ",
            ViewState::Table => " ROW INSPECTOR ",
        };
        let mut lines = Vec::new();
        match model.view_state() {
            ViewState::Main => {
                if let Some(table_name) = model.selected_table_name() {
                    lines.push(Line::from(Span::styled(
                        table_name.to_owned(),
                        Style::new()
                            .fg(tailwind::TEAL.c300)
                            .add_modifier(Modifier::BOLD),
                    )));
                    lines.push(Line::from(""));
                    lines.push(Line::from(format!(
                        "Rows       {}",
                        model.selected_table_row_count()
                    )));
                    lines.push(Line::from(format!(
                        "Columns    {}",
                        model.selected_table_columns().len()
                    )));
                    lines.push(Line::from(""));
                    lines.push(Line::from(Span::styled(
                        "Columns",
                        Style::new().fg(tailwind::SLATE.c400),
                    )));
                    lines.extend(
                        model
                            .selected_table_columns()
                            .iter()
                            .take(14)
                            .map(|column| Line::from(format!("  {column}"))),
                    );
                } else {
                    lines.push(Line::from("No tables match the current filter."));
                }
            }
            ViewState::Table => {
                if let Some(row) = model.selected_row() {
                    lines.extend(model.get_table_columns().iter().zip(row).flat_map(
                        |(column, value)| {
                            [
                                Line::from(Span::styled(
                                    column.clone(),
                                    Style::new().fg(tailwind::TEAL.c300),
                                )),
                                Line::from(format!("  {}", value_to_string(value))),
                            ]
                        },
                    ));
                } else {
                    lines.push(Line::from("No row selected."));
                }
            }
        }
        let inspector = Paragraph::new(Text::from(lines))
            .style(
                Style::new()
                    .fg(tailwind::SLATE.c200)
                    .bg(tailwind::SLATE.c950),
            )
            .wrap(Wrap { trim: true })
            .block(
                Block::bordered()
                    .title(title)
                    .border_type(BorderType::Rounded)
                    .border_style(Style::new().fg(tailwind::SLATE.c700)),
            );
        frame.render_widget(inspector, area);
    }

    fn visible_range(index: usize, total: usize) -> (usize, usize) {
        let half = MAX_TABLE_ITEMS / 2;
        let start = index.saturating_sub(half);
        let end = (start + MAX_TABLE_ITEMS).min(total);
        (start, end)
    }

    fn render_table<D: Database>(frame: &mut Frame, model: &Model<D>, area: Rect) {
        let header_style = Style::default().bg(model.colors().header_bg);
        let selected_style = Style::default()
            .add_modifier(Modifier::REVERSED)
            .fg(model.colors().selected_style_fg);
        let highlight_column_style = Style::default()
            .add_modifier(Modifier::REVERSED)
            .fg(model.colors().highlight_column_fg);

        let columns = model.get_table_columns();
        let max_visible_columns = ((area.width as usize) / 18).clamp(1, 8);
        let column_offset = model
            .horizontal_offset()
            .min(columns.len().saturating_sub(max_visible_columns));
        let column_end = (column_offset + max_visible_columns).min(columns.len());
        let cells = columns
            .iter()
            .enumerate()
            .skip(column_offset)
            .take(column_end - column_offset)
            .map(|(i, header)| {
                let header_style = if model.is_column_enabled() && i == model.active_column() {
                    Style::default().fg(model.colors().header_fg)
                } else {
                    Style::default().fg(model.colors().selected_style_fg)
                };

                let label = model.sort_direction(i).map_or_else(
                    || header.clone(),
                    |descending| format!("{header} {}", if descending { "↓" } else { "↑" }),
                );
                Cell::from(Text::from(label).centered()).style(header_style)
            });
        let header = Row::new(cells).style(header_style).height(1);

        let mut table_state = *model.state();
        let index = model.state().selected().unwrap_or(0);
        let local_index = match model.view_state() {
            ViewState::Main => index,
            ViewState::Table => {
                let page_index = index.saturating_sub(model.page_start());
                let (start, _) = Self::visible_range(page_index, model.get_table_rows().len());
                page_index - start
            }
        };

        table_state.select(
            if model.view_state() == ViewState::Table && model.get_table_rows().is_empty() {
                None
            } else {
                Some(local_index)
            },
        );
        let rows = match model.view_state() {
            ViewState::Main => {
                let visible_tables = model.visible_main_table_indices();
                Self::render_rows(
                    model,
                    visible_tables
                        .iter()
                        .enumerate()
                        .map(|(index, &table_id)| (index, model.tables()[table_id].summary())),
                    highlight_column_style,
                    column_offset,
                    column_end,
                )
            }
            ViewState::Table => {
                let rows = model.get_table_rows();
                let page_index = index.saturating_sub(model.page_start());
                let (start, end) = Self::visible_range(page_index, rows.len());
                Self::render_rows(
                    model,
                    rows.iter()
                        .enumerate()
                        .skip(start)
                        .take(end - start)
                        .map(|(index, row)| (index, row.as_slice())),
                    highlight_column_style,
                    column_offset,
                    column_end,
                )
            }
        };

        let constraints: Vec<_> = (column_offset..column_end)
            .map(|column| {
                if model.is_column_enabled() && column == model.active_column() {
                    Constraint::Min(model.longest_in_column())
                } else {
                    Constraint::Min(5)
                }
            })
            .collect();
        let bar = " █ ";
        let t = Table::new(rows, constraints)
            .header(header)
            .row_highlight_style(selected_style)
            .highlight_symbol(Text::from(vec![
                "".into(),
                bar.into(),
                bar.into(),
                "".into(),
            ]))
            .bg(model.colors().buffer_bg)
            .highlight_spacing(HighlightSpacing::Always);
        frame.render_stateful_widget(t, area, &mut table_state);
    }

    fn render_rows<'a, D, I>(
        model: &Model<D>,
        rows: I,
        highlight_column_style: Style,
        column_offset: usize,
        column_end: usize,
    ) -> Vec<Row<'a>>
    where
        D: Database,
        I: Iterator<Item = (usize, &'a [serde_json::Value])>,
    {
        rows.map(|(row_index, row)| {
            let color = if row_index % 2 == 0 {
                model.colors().normal_row_color
            } else {
                model.colors().alt_row_color
            };

            let cells = row
                .iter()
                .enumerate()
                .skip(column_offset)
                .take(column_end - column_offset)
                .map(|(i, cell)| {
                    let cell_style = if model.is_column_enabled() && i == model.active_column() {
                        highlight_column_style
                    } else {
                        Style::default().fg(model.colors().row_fg).bg(color)
                    };

                    Cell::from(Text::from(format!("\n{}\n", value_to_string(cell))).centered())
                        .style(cell_style)
                });

            Row::new(cells)
                .style(Style::default().fg(model.colors().row_fg).bg(color))
                .height(ITEM_HEIGHT)
        })
        .collect()
    }

    fn render_scrollbar<D: Database>(frame: &mut Frame, model: &Model<D>, area: Rect) {
        frame.render_stateful_widget(
            Scrollbar::default()
                .orientation(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None),
            area.inner(Margin {
                vertical: 1,
                horizontal: 1,
            }),
            &mut model.scroll_state().clone(),
        );
    }

    fn render_footer<D: Database>(frame: &mut Frame, model: &Model<D>, area: Rect) {
        let info_footer = Paragraph::new(model.get_info_text(area.width))
            .style(
                Style::new()
                    .fg(model.colors().row_fg)
                    .bg(model.colors().buffer_bg),
            )
            .centered()
            .wrap(Wrap { trim: true })
            .block(
                Block::bordered()
                    .border_type(BorderType::Double)
                    .border_style(Style::new().fg(model.colors().footer_border_color)),
            );
        frame.render_widget(info_footer, area);
    }

    fn render_popup<D: Database>(frame: &mut Frame, model: &Model<D>, schema: bool) {
        if !schema {
            return;
        }
        if let Some(schema_text) = model.table_schema() {
            let content_width = 96_usize.saturating_sub(6).max(1);
            let content_height = schema_text
                .lines()
                .map(|line| line.chars().count().max(1).div_ceil(content_width))
                .sum::<usize>()
                .max(1);
            let popup_height = content_height.saturating_add(4).clamp(10, 28) as u16;
            let popup_area = Self::centered_popup_area(frame.area(), 96, popup_height);
            let popup = Popup::default()
                .content(Text::from(schema_text.to_owned()))
                .hint("s / p close  ·  y copy schema")
                .style(
                    Style::new()
                        .fg(tailwind::SLATE.c200)
                        .bg(tailwind::SLATE.c950),
                )
                .title("TABLE SCHEMA".to_owned())
                .title_style(Style::new().fg(tailwind::TEAL.c300))
                .border_style(Style::new().fg(tailwind::TEAL.c500));
            frame.render_widget(popup, popup_area);
        }
    }

    fn render_help<D: Database>(frame: &mut Frame, model: &Model<D>) {
        let key_style = Style::new()
            .fg(tailwind::TEAL.c300)
            .add_modifier(Modifier::BOLD);
        let label_style = Style::new().fg(tailwind::SLATE.c200);
        let section_style = Style::new()
            .fg(tailwind::SLATE.c400)
            .add_modifier(Modifier::BOLD);
        let mut lines = Vec::new();

        match model.view_state() {
            ViewState::Main => {
                lines.extend([
                    Self::help_section("BROWSE", section_style),
                    Self::help_row("↑/↓  j/k", "Select a table", key_style, label_style),
                    Self::help_row("→  l", "Open the selected table", key_style, label_style),
                    Self::help_row(
                        "Space",
                        "Search and run any command",
                        key_style,
                        label_style,
                    ),
                    Self::help_row("/", "Filter tables by any column", key_style, label_style),
                    Self::help_row("x", "Clear active table filter", key_style, label_style),
                    Self::help_row("s", "Show or hide schema", key_style, label_style),
                    Self::help_row(":", "Open read-only SQL workbench", key_style, label_style),
                    Self::help_row(
                        "i",
                        "Run integrity and foreign-key checks",
                        key_style,
                        label_style,
                    ),
                    Self::help_row("m", "Bookmark selected table", key_style, label_style),
                    Self::help_row(
                        "b / r",
                        "Browse bookmarks or recent databases",
                        key_style,
                        label_style,
                    ),
                    Self::help_row(
                        "o",
                        "Sort tables by selected column",
                        key_style,
                        label_style,
                    ),
                    Self::help_row("q", "Quit", key_style, label_style),
                    Line::from(""),
                    Self::help_section("COPY", section_style),
                    Self::help_row(
                        "y",
                        "Copy visible schema or selected value",
                        key_style,
                        label_style,
                    ),
                    Self::help_row("p", "Show and copy table schema", key_style, label_style),
                ]);
            }
            ViewState::Table => {
                lines.extend([
                    Self::help_section("NAVIGATION", section_style),
                    Self::help_row("↑/↓  j/k", "Move through rows", key_style, label_style),
                    Self::help_row("←/→  h/l", "Scroll columns", key_style, label_style),
                    Self::help_row(
                        "Space",
                        "Search and run any command",
                        key_style,
                        label_style,
                    ),
                    Line::from(""),
                    Self::help_section("FILTER & SORT", section_style),
                    Self::help_row("/", "Filter rows by any column", key_style, label_style),
                    Self::help_row("f", "Filter by the selected column", key_style, label_style),
                    Self::help_row(
                        "Enter",
                        "Apply filter; empty clears it",
                        key_style,
                        label_style,
                    ),
                    Self::help_row("x", "Clear active filter", key_style, label_style),
                    Self::help_row("o", "Sort by selected column", key_style, label_style),
                    Self::help_row(
                        "Enter",
                        "Inspect full selected cell value",
                        key_style,
                        label_style,
                    ),
                    Self::help_row("g", "Follow selected foreign key", key_style, label_style),
                    Self::help_row("s", "Show or hide schema", key_style, label_style),
                    Self::help_row("m", "Bookmark selected row", key_style, label_style),
                    Self::help_row(
                        "b / r",
                        "Browse bookmarks or recent databases",
                        key_style,
                        label_style,
                    ),
                    Line::from(""),
                    Self::help_section("ACTIONS", section_style),
                    Self::help_row("q", "Return to table list", key_style, label_style),
                    Self::help_row("Esc", "Quit", key_style, label_style),
                    Self::help_row(
                        "y",
                        "Copy visible schema or selected value",
                        key_style,
                        label_style,
                    ),
                    Self::help_row("p", "Show and copy table schema", key_style, label_style),
                ]);
            }
        }

        let popup_height = (lines.len() as u16 + 4).clamp(12, 24);
        let popup_area = Self::centered_popup_area(frame.area(), 78, popup_height);
        let popup = Popup::default()
            .content(Text::from(lines))
            .hint("Esc / ? close  ·  other keys close and run their action")
            .style(
                Style::new()
                    .fg(tailwind::SLATE.c200)
                    .bg(tailwind::SLATE.c950),
            )
            .title("KEYBOARD SHORTCUTS".to_owned())
            .title_style(Style::new().fg(tailwind::TEAL.c300))
            .border_style(Style::new().fg(tailwind::TEAL.c500));
        frame.render_widget(popup, popup_area);
    }

    fn render_filter_input<D: Database>(
        frame: &mut Frame,
        filter: &str,
        model: &Model<D>,
        column_only: bool,
    ) {
        let popup_area = Self::centered_popup_area(frame.area(), 72, 10);
        let title = match model.view_state() {
            ViewState::Main => "FILTER TABLES",
            ViewState::Table if column_only => "FILTER COLUMN",
            ViewState::Table => "FILTER ROWS",
        };
        let title = if column_only {
            model
                .get_table_columns()
                .get(model.active_column())
                .map_or_else(|| title.to_owned(), |column| format!("{title}: {column}"))
        } else {
            title.to_owned()
        };
        let popup = Popup::default()
            .content(Text::from(filter.to_owned()))
            .hint("Enter apply  ·  Esc cancel")
            .style(
                Style::new()
                    .fg(tailwind::SLATE.c200)
                    .bg(tailwind::SLATE.c950),
            )
            .title(title)
            .title_style(Style::new().fg(tailwind::TEAL.c300))
            .border_style(Style::new().fg(tailwind::TEAL.c500));
        frame.render_widget(popup, popup_area);
    }

    fn render_command_palette(
        frame: &mut Frame,
        query: &str,
        options: &[String],
        selection: usize,
    ) {
        let key_style = Style::new()
            .fg(tailwind::TEAL.c300)
            .add_modifier(Modifier::BOLD);
        let selected_style = Style::new()
            .fg(tailwind::SLATE.c950)
            .bg(tailwind::TEAL.c300)
            .add_modifier(Modifier::BOLD);
        let label_style = Style::new().fg(tailwind::SLATE.c200);
        let mut lines = vec![
            Line::from(vec![
                Span::styled("> ", key_style),
                Span::styled(query.to_owned(), label_style),
            ]),
            Line::from(""),
        ];

        if options.is_empty() {
            lines.push(Line::from("  No matching commands."));
        } else {
            let visible_count = 10;
            let start = selection
                .saturating_sub(visible_count / 2)
                .min(options.len().saturating_sub(visible_count));
            let end = (start + visible_count).min(options.len());
            for (index, option) in options.iter().enumerate().take(end).skip(start) {
                let style = if index == selection {
                    selected_style
                } else {
                    label_style
                };
                lines.push(Line::from(Span::styled(format!("  {option}"), style)));
            }
        }

        let popup_height = (lines.len() as u16 + 4).clamp(8, 18);
        let popup = Popup::default()
            .content(Text::from(lines))
            .hint("Type to search  ·  ↑/↓ select  ·  Enter run  ·  Esc close")
            .style(
                Style::new()
                    .fg(tailwind::SLATE.c200)
                    .bg(tailwind::SLATE.c950),
            )
            .title("COMMAND PALETTE".to_owned())
            .title_style(Style::new().fg(tailwind::TEAL.c300))
            .border_style(Style::new().fg(tailwind::TEAL.c500));
        frame.render_widget(
            popup,
            Self::centered_popup_area(frame.area(), 78, popup_height),
        );
    }

    fn render_query_input(frame: &mut Frame, query: &str, error: Option<&str>) {
        let mut lines = vec![Line::from(query.to_owned())];
        if let Some(error) = error {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                error.to_owned(),
                Style::new().fg(tailwind::RED.c300),
            )));
        }
        let popup = Popup::default()
            .content(Text::from(lines))
            .hint("Enter run  ·  Esc cancel  ·  read-only SELECT/WITH")
            .style(
                Style::new()
                    .fg(tailwind::SLATE.c200)
                    .bg(tailwind::SLATE.c950),
            )
            .title("SQL WORKBENCH".to_owned())
            .title_style(Style::new().fg(tailwind::TEAL.c300))
            .border_style(Style::new().fg(tailwind::TEAL.c500));
        frame.render_widget(popup, Self::centered_popup_area(frame.area(), 100, 14));
    }

    fn render_query_result<D: Database>(frame: &mut Frame, model: &Model<D>) {
        let Some(result) = model.query_result() else {
            return;
        };
        let selected = model.query_selection();
        let start = selected.saturating_sub(5);
        let end = (start + 12).min(result.rows.len());
        let mut lines = vec![Line::from(Span::styled(
            result.columns.join(" | "),
            Style::new()
                .fg(tailwind::TEAL.c300)
                .add_modifier(Modifier::BOLD),
        ))];
        lines.push(Line::from(
            "─".repeat(result.columns.join(" | ").chars().count().min(104)),
        ));
        for (index, row) in result.rows.iter().enumerate().skip(start).take(end - start) {
            let values = row
                .iter()
                .map(|value| Self::truncate_cell(&value_to_string(value), 24))
                .collect::<Vec<_>>()
                .join(" | ");
            let style = if index == selected {
                Style::new()
                    .fg(tailwind::SLATE.c950)
                    .bg(tailwind::TEAL.c300)
            } else {
                Style::new().fg(tailwind::SLATE.c200)
            };
            lines.push(Line::from(Span::styled(values, style)));
        }
        if result.rows.is_empty() {
            lines.push(Line::from("Query returned no rows."));
        }
        let hint = if result.truncated {
            "1,000-row display limit  ·  ↑/↓ move  ·  y copy row  ·  q close"
        } else {
            "↑/↓ move  ·  y copy row  ·  q close"
        };
        let height = u16::try_from(lines.len().saturating_add(4))
            .unwrap_or(u16::MAX)
            .clamp(10, 24);
        let popup = Popup::default()
            .content(Text::from(lines))
            .hint(hint)
            .style(
                Style::new()
                    .fg(tailwind::SLATE.c200)
                    .bg(tailwind::SLATE.c950),
            )
            .title(format!("QUERY RESULTS  ·  {} rows", result.rows.len()))
            .title_style(Style::new().fg(tailwind::TEAL.c300))
            .border_style(Style::new().fg(tailwind::TEAL.c500));
        frame.render_widget(popup, Self::centered_popup_area(frame.area(), 112, height));
    }

    fn render_health_report<D: Database>(frame: &mut Frame, model: &Model<D>) {
        let Some(report) = model.health_report() else {
            return;
        };
        let integrity_ok = report
            .integrity_messages
            .iter()
            .all(|message| message == "ok");
        let mut lines = vec![
            Line::from(format!(
                "TABLES  {}    INDEXES  {}    ROWS  {}",
                report.table_count,
                report.index_count,
                model
                    .tables()
                    .iter()
                    .map(|table| table.total_row_count())
                    .sum::<usize>()
            )),
            Line::from(""),
            Line::from(Span::styled(
                "INTEGRITY CHECK",
                Style::new()
                    .fg(tailwind::TEAL.c300)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(if integrity_ok {
                "  OK"
            } else {
                "  Issues found"
            }),
        ];
        if !integrity_ok {
            lines.extend(
                report
                    .integrity_messages
                    .iter()
                    .map(|message| Line::from(format!("  {message}"))),
            );
        }
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!(
                "FOREIGN-KEY CHECK  ·  {} violation(s)",
                report.foreign_key_violations.len()
            ),
            Style::new()
                .fg(tailwind::TEAL.c300)
                .add_modifier(Modifier::BOLD),
        )));
        lines.extend(
            report
                .foreign_key_violations
                .iter()
                .take(20)
                .map(|violation| {
                    Line::from(format!(
                        "  {}",
                        violation
                            .iter()
                            .map(value_to_string)
                            .collect::<Vec<_>>()
                            .join(" | ")
                    ))
                }),
        );
        let height = u16::try_from(lines.len().saturating_add(4))
            .unwrap_or(u16::MAX)
            .clamp(10, 24);
        let popup = Popup::default()
            .content(Text::from(lines))
            .hint("i / Esc close")
            .style(
                Style::new()
                    .fg(tailwind::SLATE.c200)
                    .bg(tailwind::SLATE.c950),
            )
            .title("DATABASE HEALTH".to_owned())
            .title_style(Style::new().fg(tailwind::TEAL.c300))
            .border_style(Style::new().fg(tailwind::TEAL.c500));
        frame.render_widget(popup, Self::centered_popup_area(frame.area(), 90, height));
    }

    fn render_cell_detail<D: Database>(frame: &mut Frame, model: &Model<D>) {
        let column = model
            .get_table_columns()
            .get(model.active_column())
            .map_or("Cell", String::as_str);
        let value = model
            .selected_cell()
            .unwrap_or_else(|| "No value selected".into());
        let popup = Popup::default()
            .content(Text::from(value))
            .hint("Enter / Esc close  ·  y copy")
            .style(
                Style::new()
                    .fg(tailwind::SLATE.c200)
                    .bg(tailwind::SLATE.c950),
            )
            .title(format!("CELL DETAIL  ·  {column}"))
            .title_style(Style::new().fg(tailwind::TEAL.c300))
            .border_style(Style::new().fg(tailwind::TEAL.c500));
        frame.render_widget(popup, Self::centered_popup_area(frame.area(), 100, 18));
    }

    fn render_navigation_popup<D: Database>(frame: &mut Frame, model: &Model<D>) {
        let Some(kind) = model.navigation_popup() else {
            return;
        };
        let items = model.navigation_items();
        let selected = model.navigation_selection();
        let start = selected.saturating_sub(5);
        let end = (start + 12).min(items.len());
        let mut lines = items
            .iter()
            .enumerate()
            .skip(start)
            .take(end.saturating_sub(start))
            .map(|(index, item)| {
                let marker = if index == selected { "› " } else { "  " };
                let style = if index == selected {
                    Style::new()
                        .fg(tailwind::SLATE.c950)
                        .bg(tailwind::TEAL.c300)
                } else {
                    Style::new().fg(tailwind::SLATE.c200)
                };
                Line::from(Span::styled(
                    format!("{marker}{}", Self::truncate_cell(item, 76)),
                    style,
                ))
            })
            .collect::<Vec<_>>();
        if items.is_empty() {
            lines.push(Line::from(match kind {
                NavigationPopup::Bookmarks => "No bookmarks for this database.",
                NavigationPopup::RecentDatabases => "No recent databases.",
            }));
        }
        if let Some(error) = model.navigation_error() {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                error.to_owned(),
                Style::new().fg(tailwind::RED.c300),
            )));
        }
        let (title, hint) = match kind {
            NavigationPopup::Bookmarks => (
                "BOOKMARKS",
                "↑/↓ move  ·  Enter open  ·  m remove  ·  q close",
            ),
            NavigationPopup::RecentDatabases => {
                ("RECENT DATABASES", "↑/↓ move  ·  Enter open  ·  q close")
            }
        };
        let height = u16::try_from(lines.len().saturating_add(4))
            .unwrap_or(u16::MAX)
            .clamp(8, 24);
        let popup = Popup::default()
            .content(Text::from(lines))
            .hint(hint)
            .style(
                Style::new()
                    .fg(tailwind::SLATE.c200)
                    .bg(tailwind::SLATE.c950),
            )
            .title(title.to_owned())
            .title_style(Style::new().fg(tailwind::TEAL.c300))
            .border_style(Style::new().fg(tailwind::TEAL.c500));
        frame.render_widget(popup, Self::centered_popup_area(frame.area(), 96, height));
    }

    fn truncate_cell(value: &str, limit: usize) -> String {
        if value.chars().count() <= limit {
            value.to_owned()
        } else {
            format!(
                "{}…",
                value
                    .chars()
                    .take(limit.saturating_sub(1))
                    .collect::<String>()
            )
        }
    }

    fn centered_popup_area(area: Rect, max_width: u16, max_height: u16) -> Rect {
        let width = area.width.min(max_width);
        let height = area.height.min(max_height);
        Rect::new(
            area.x + (area.width - width) / 2,
            area.y + (area.height - height) / 2,
            width,
            height,
        )
    }

    fn help_section(title: &'static str, style: Style) -> Line<'static> {
        Line::from(Span::styled(format!("  {title}"), style))
    }

    fn help_row(
        keys: &'static str,
        description: &'static str,
        key_style: Style,
        label_style: Style,
    ) -> Line<'static> {
        Line::from(vec![
            Span::styled(format!("  {keys:<12}"), key_style),
            Span::styled(description, label_style),
        ])
    }
}
