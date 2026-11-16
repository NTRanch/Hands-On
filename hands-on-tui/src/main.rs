//! hands-on-tui — thin binary: parse args, build the real
//! facade over the `hands-on` library, run.
//!
//! Modes:
//! - full-screen ratatui when stdin is a TTY (the default
//!   interactive route);
//! - `--line`: the non-TTY line mode — one command per stdin
//!   line through the same execute path as the full-screen
//!   loop (also the automatic fallback when stdin is piped);
//! - `--demo`: a scripted smoke session through the shared
//!   execute path (open P2, apply its first verb, print state).
//!
//! The existing line-mode bin (`hands-on`) is untouched and
//! keeps working; this is an additional front end over the
//! same library.

#![forbid(unsafe_code)]

use std::io::{BufRead, IsTerminal, Write};

use crossterm::event::{self, Event};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use hands_on_tui::app::{App, run_line_mode};
use hands_on_tui::facade::RealFacade;
use hands_on_tui::panels::draw;
use hands_on_tui::screens::screen_lines;

fn print_screen<F: hands_on_tui::facade::HandsOnFacade>(app: &App<F>, out: &mut String) {
    for line in screen_lines(app) {
        out.push_str(&line);
        out.push('\n');
    }
}

fn demo() -> String {
    let mut app = App::new(RealFacade::new());
    let mut out = String::new();
    print_screen(&app, &mut out);
    for line in ["menu", "P2", "menu", "overview"] {
        let answer = app.execute_line(line);
        out.push_str(&format!("> {line}\n{answer}\n"));
    }
    print_screen(&app, &mut out);
    out
}

fn line_mode() -> std::io::Result<()> {
    let stdin = std::io::stdin();
    let mut app = App::new(RealFacade::new());
    let mut out = String::new();
    print_screen(&app, &mut out);
    print!("{out}");
    std::io::stdout().flush()?;
    let lines = stdin.lock().lines().map_while(Result::ok);
    let mut answers = String::new();
    run_line_mode(&mut app, lines, &mut answers);
    print!("{answers}");
    std::io::stdout().flush()?;
    Ok(())
}

fn full_screen() -> std::io::Result<()> {
    let mut app = App::new(RealFacade::new());
    enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    let result = run_loop(&mut terminal, &mut app);
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    result
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    app: &mut App<RealFacade>,
) -> std::io::Result<()> {
    while !app.should_quit() {
        terminal.draw(|frame| draw(frame, app))?;
        if event::poll(std::time::Duration::from_millis(250))?
            && let Event::Key(key) = event::read()?
        {
            app.handle_key(key);
        }
    }
    Ok(())
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--demo") {
        print!("{}", demo());
        return Ok(());
    }
    if args.iter().any(|a| a == "--line") || !std::io::stdin().is_terminal() {
        return line_mode();
    }
    full_screen()
}
