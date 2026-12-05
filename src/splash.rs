//! Start-up splash screen

use std::time::{Duration, Instant};

use color_eyre::Result;
use figlet_rs::FIGlet;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::prelude::*;
use ratatui::widgets::Paragraph;

use crate::theme::Theme;
use crate::ui::{MIN_HEIGHT, MIN_WIDTH};

const TOTAL_DURATION: u128 = 1000;
const FRAME: Duration = Duration::from_millis(40);
const TITLE: &str = "Probe";
const MESSAGE: &str = "A System Monitor";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Played to the end, or the terminal was too small to bother.
    Done,
    /// The user pressed a key.
    Skipped,
    /// The user press `Ctrl_C`; leave the program.
    Quit,
}

/// Draw the splash
pub fn draw(frame: &mut Frame, theme: &Theme) {
    let area = frame.area();
    let Ok(font) = FIGlet::slant() else {
        return;
    };
    let Some(figure) = font.convert(TITLE) else {
        return;
    };
    let mut art = figure.to_string();
    art.push_str(format!("{}\n", MESSAGE).as_str());
    art.push_str(
        format!(
            "v{}.{}",
            env!("CARGO_PKG_VERSION_MAJOR"),
            env!("CARGO_PKG_VERSION_MINOR")
        )
        .as_str(),
    );

    let height = art.lines().count() as u16;
    let width = art
        .lines()
        .map(|l| l.chars().count() as u16)
        .max()
        .unwrap_or(0);

    let area = centered_rect(width, height, area);
    let logo = Paragraph::new(Text::from(art))
        .style(Style::new().fg(theme.accent).bold())
        .alignment(Alignment::Center);

    frame.render_widget(logo, area);
}

/// Play the splash. It reads the keyboard itself, so call it before the
/// input thread starts.
pub fn run(terminal: &mut DefaultTerminal, theme: &Theme) -> Result<Outcome> {
    let size = terminal.size()?;
    if size.width < MIN_WIDTH || size.height < MIN_HEIGHT {
        return Ok(Outcome::Done);
    }

    let start = Instant::now();
    while start.elapsed().as_millis() < TOTAL_DURATION {
        terminal.draw(|frame| draw(frame, theme))?;

        if event::poll(FRAME)?
            && let Event::Key(key) = event::read()?
            && key.kind != KeyEventKind::Release
        {
            let ctrl_c =
                key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c');
            return Ok(if ctrl_c {
                Outcome::Quit
            } else {
                Outcome::Skipped
            });
        }
    }
    Ok(Outcome::Done)
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_banner() {
        let Ok(font) = FIGlet::slant() else {
            return;
        };
        let Some(figure) = font.convert(TITLE) else {
            return;
        };
        let mut art = figure.to_string();
        art.push_str(format!("{}\n", MESSAGE).as_str());
        art.push_str(
            format!(
                "v{}.{}",
                env!("CARGO_PKG_VERSION_MAJOR"),
                env!("CARGO_PKG_VERSION_MINOR")
            )
            .as_str(),
        );
        assert!(art.contains("System Monitor"));
        println!("{art}");
    }
}
