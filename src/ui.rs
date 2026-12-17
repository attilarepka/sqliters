use crate::{
    database::Database,
    model::{value_to_string, Model, ViewState, ITEM_HEIGHT, MAX_TABLE_ITEMS},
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
    pub fn run<D: Database>(frame: &mut Frame, model: &mut Model<D>, filter_input: Option<&str>) {
        model.set_visible_column_count(((frame.area().width as usize) / 18).clamp(1, 8));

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
        let rects = Layout::vertical([Constraint::Min(5), Constraint::Length(footer_height)])
            .split(frame.area());

        Self::render_table(frame, model, rects[0]);

        Self::render_scrollbar(frame, model, rects[0]);

        Self::render_footer(frame, model, rects[1]);

        Self::render_popup(frame, model, schema);
        if model.help_enabled() {
            Self::render_help(frame, model);
        } else if let Some(filter) = filter_input {
            Self::render_filter_input(frame, filter, model.view_state());
        }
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
                .hint("s / Space / p close  ·  y copy schema")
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
                    Self::help_row("/", "Filter tables by any column", key_style, label_style),
                    Self::help_row("x", "Clear active table filter", key_style, label_style),
                    Self::help_row("Space / s", "Show or hide schema", key_style, label_style),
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
                    Line::from(""),
                    Self::help_section("FILTER & SORT", section_style),
                    Self::help_row("/", "Filter rows by any column", key_style, label_style),
                    Self::help_row(
                        "Enter",
                        "Apply filter; empty clears it",
                        key_style,
                        label_style,
                    ),
                    Self::help_row("x", "Clear active filter", key_style, label_style),
                    Self::help_row("o", "Sort by selected column", key_style, label_style),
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

    fn render_filter_input(frame: &mut Frame, filter: &str, view_state: ViewState) {
        let popup_area = Self::centered_popup_area(frame.area(), 72, 10);
        let title = match view_state {
            ViewState::Main => "FILTER TABLES",
            ViewState::Table => "FILTER ROWS",
        };
        let popup = Popup::default()
            .content(Text::from(filter.to_owned()))
            .hint("Enter apply  ·  Esc cancel")
            .style(
                Style::new()
                    .fg(tailwind::SLATE.c200)
                    .bg(tailwind::SLATE.c950),
            )
            .title(title.to_owned())
            .title_style(Style::new().fg(tailwind::TEAL.c300))
            .border_style(Style::new().fg(tailwind::TEAL.c500));
        frame.render_widget(popup, popup_area);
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
