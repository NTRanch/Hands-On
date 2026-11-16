//! Pure ratatui widget constructors.
//!
//! Panels take the app state and an area and produce widgets /
//! draw into a `Frame` without touching the facade or any I/O,
//! so they are tested through ratatui's `TestBackend`. All text
//! comes from [`crate::screens`], bounded there.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};

use crate::app::App;
use crate::facade::HandsOnFacade;
use crate::screens::screen_lines;

/// Build the paragraph widget for the app's active screen.
#[must_use]
pub fn screen_panel<F>(app: &App<F>) -> Paragraph<'static>
where
    F: HandsOnFacade,
{
    let lines: Vec<Line<'static>> = screen_lines(app).into_iter().map(Line::from).collect();
    Paragraph::new(lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!(" Hands-On · {} ", app.screen().title())),
        )
        .wrap(Wrap { trim: false })
}

/// Draw the active screen into `frame` (full area).
pub fn draw<F>(frame: &mut Frame, app: &App<F>)
where
    F: HandsOnFacade,
{
    let area: Rect = frame.area();
    frame.render_widget(screen_panel(app), area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Command;
    use crate::facade::FakeFacade;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect()
    }

    #[test]
    fn first_screen_renders_under_test_backend() {
        let app = App::new(FakeFacade::demo());
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).expect("test terminal");
        terminal.draw(|frame| draw(frame, &app)).expect("draws");
        let text = buffer_text(&terminal);
        assert!(text.contains("Hands-On"), "{text}");
        assert!(text.contains("Overview"), "{text}");
        assert!(text.contains("Betsy"), "{text}");
    }

    #[test]
    fn menu_screen_renders_tracks_under_test_backend() {
        let mut app = App::new(FakeFacade::demo());
        app.dispatch(Command::ShowMenu);
        let backend = TestBackend::new(100, 24);
        let mut terminal = Terminal::new(backend).expect("test terminal");
        terminal.draw(|frame| draw(frame, &app)).expect("draws");
        let text = buffer_text(&terminal);
        assert!(text.contains("Playroom"), "{text}");
        assert!(text.contains("Study"), "{text}");
        assert!(text.contains("Sable"), "{text}");
    }

    #[test]
    fn level_screen_renders_evaluation_under_test_backend() {
        let mut app = App::new(FakeFacade::demo());
        app.execute_line("P2");
        let backend = TestBackend::new(100, 24);
        let mut terminal = Terminal::new(backend).expect("test terminal");
        terminal.draw(|frame| draw(frame, &app)).expect("draws");
        let text = buffer_text(&terminal);
        assert!(text.contains("NOT STARTED"), "{text}");
        assert!(text.contains("fake panel"), "{text}");
    }
}
