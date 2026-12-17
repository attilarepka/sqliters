use ratatui::{
    buffer::Buffer,
    layout::Rect,
    prelude::*,
    style::{Modifier, Style},
    widgets::{Block, BorderType, Clear, Padding, Paragraph, Wrap},
};

#[derive(Debug, Default)]
pub struct Popup {
    title: String,
    content: Text<'static>,
    hint: String,
    border_style: Style,
    title_style: Style,
    style: Style,
}

impl Popup {
    pub fn title(mut self, title: String) -> Self {
        self.title = title;
        self
    }
    pub fn content(mut self, content: impl Into<Text<'static>>) -> Self {
        self.content = content.into();
        self
    }
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }
    pub fn border_style(mut self, style: Style) -> Self {
        self.border_style = style;
        self
    }
    pub fn title_style(mut self, style: Style) -> Self {
        self.title_style = style;
        self
    }
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }
}

impl Widget for Popup {
    fn render(self, area: Rect, buf: &mut Buffer) {
        Clear.render(area, buf);
        let title = Line::from(vec![
            Span::raw(" "),
            Span::styled(self.title, self.title_style.add_modifier(Modifier::BOLD)),
            Span::raw(" "),
        ]);
        let hint = Line::from(vec![
            Span::raw(" "),
            Span::styled(self.hint, self.title_style),
            Span::raw(" "),
        ])
        .alignment(Alignment::Right);
        let block = Block::bordered()
            .title(title)
            .title_bottom(hint)
            .title_alignment(Alignment::Left)
            .title_style(self.title_style)
            .border_type(BorderType::Rounded)
            .border_style(self.border_style)
            .style(self.style)
            .padding(Padding::new(2, 2, 1, 1));
        Paragraph::new(self.content)
            .wrap(Wrap { trim: true })
            .style(self.style)
            .block(block)
            .render(area, buf);
    }
}
