//! Colors of the approved design, reduced to what the terminal can show.

use crate::classify::Column;
use crate::ui::number::Rgb;
use ratatui::style::{Color, Modifier, Style};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    True,
    Indexed,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Red,
    Yellow,
    Green,
    Blue,
    Muted,
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub depth: Depth,
    pub ascii: bool,
}

impl Theme {
    pub fn detect(ascii: bool) -> Theme {
        let env = |k: &str| std::env::var(k).unwrap_or_default();
        Theme {
            depth: depth(&env("NO_COLOR"), &env("COLORTERM"), &env("TERM")),
            ascii,
        }
    }

    pub fn color(self, tone: Tone) -> Color {
        let ((r, g, b), index) = match tone {
            Tone::Red => ((255, 136, 136), 210),
            Tone::Yellow => ((238, 204, 136), 222),
            Tone::Green => ((119, 221, 153), 114),
            Tone::Blue => ((136, 187, 255), 111),
            Tone::Muted => ((153, 153, 153), 246),
        };
        self.shade(r, g, b, index)
    }

    /// The part of a frame that shows the place in a long lane: the color of
    /// the lane, a little brighter.
    pub fn thumb(self, tone: Tone) -> Style {
        let ((r, g, b), index) = match tone {
            Tone::Red => ((255, 200, 200), 224),
            Tone::Yellow => ((250, 232, 200), 230),
            Tone::Green => ((190, 240, 205), 194),
            Tone::Blue => ((200, 224, 255), 189),
            Tone::Muted => ((210, 210, 210), 252),
        };
        Style::new()
            .fg(self.shade(r, g, b, index))
            .add_modifier(Modifier::BOLD)
    }

    /// Any color, as close as the terminal can show it.
    pub fn rgb(self, (r, g, b): Rgb) -> Color {
        let level = |v: u8| match v {
            0..=47 => 0,
            48..=114 => 1,
            _ => (v - 35) / 40,
        };
        self.shade(r, g, b, 16 + 36 * level(r) + 6 * level(g) + level(b))
    }

    fn shade(self, r: u8, g: u8, b: u8, index: u8) -> Color {
        match self.depth {
            Depth::True => Color::Rgb(r, g, b),
            Depth::Indexed => Color::Indexed(index),
            Depth::None => Color::Reset,
        }
    }

    pub fn fg(self, tone: Tone) -> Style {
        let s = Style::new().fg(self.color(tone));
        if self.depth == Depth::None && tone == Tone::Muted {
            s.add_modifier(Modifier::DIM)
        } else {
            s
        }
    }

    pub fn lane(self, c: Column) -> Tone {
        match c {
            Column::NeedsWork => Tone::Red,
            Column::InReview => Tone::Yellow,
            Column::Ready => Tone::Green,
            Column::Merged => Tone::Blue,
        }
    }

    /// Behind a card that just moved. Sets the text color as well, so it
    /// stays readable on a light terminal.
    pub fn lit(self) -> Style {
        match self.depth {
            Depth::None => Style::new().add_modifier(Modifier::BOLD),
            _ => Style::new()
                .bg(self.shade(51, 51, 51, 236))
                .fg(self.shade(238, 238, 238, 255)),
        }
    }

    /// The title of the chosen card.
    pub fn chosen(self) -> Style {
        let s = Style::new().add_modifier(Modifier::BOLD);
        match self.depth {
            Depth::None => s.add_modifier(Modifier::REVERSED),
            _ => s
                .bg(self.shade(85, 85, 85, 240))
                .fg(self.shade(255, 255, 255, 231)),
        }
    }
}

fn depth(no_color: &str, colorterm: &str, term: &str) -> Depth {
    if !no_color.is_empty() || term == "dumb" {
        Depth::None
    } else if matches!(colorterm, "truecolor" | "24bit") || term.ends_with("-direct") {
        Depth::True
    } else {
        Depth::Indexed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_follow_the_terminal() {
        assert_eq!(depth("", "truecolor", "xterm-256color"), Depth::True);
        assert_eq!(depth("", "", "xterm-256color"), Depth::Indexed);
        assert_eq!(depth("1", "truecolor", "xterm-256color"), Depth::None);
        let plain = Theme {
            depth: Depth::None,
            ascii: false,
        };
        assert_eq!(plain.color(Tone::Red), Color::Reset);
    }
}
