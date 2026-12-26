//! Colors of the approved design, reduced to what the terminal can show.

use crate::classify::Column;
use crate::ui::number::Rgb;
use ratatui::style::{Color, Modifier, Style};

/// A color, and the closest one of the 256 for terminals without all colors.
type Swatch = (Rgb, u8);

// The palette. Every color of the screen is here, and nowhere else.
const RED: Swatch = ((255, 136, 136), 210);
const YELLOW: Swatch = ((238, 204, 136), 222);
const GREEN: Swatch = ((119, 221, 153), 114);
const BLUE: Swatch = ((136, 187, 255), 111);
const MUTED: Swatch = ((153, 153, 153), 246);
const RED_BRIGHT: Swatch = ((255, 200, 200), 224);
const YELLOW_BRIGHT: Swatch = ((250, 232, 200), 230);
const GREEN_BRIGHT: Swatch = ((190, 240, 205), 194);
const BLUE_BRIGHT: Swatch = ((200, 224, 255), 189);
const MUTED_BRIGHT: Swatch = ((210, 210, 210), 252);
const LIT_BACK: Swatch = ((51, 51, 51), 236);
const LIT_TEXT: Swatch = ((238, 238, 238), 255);
const CHOSEN_BACK: Swatch = ((85, 85, 85), 240);
const CHOSEN_TEXT: Swatch = ((255, 255, 255), 231);
/// The open pull requests, green as on GitHub. The merged ones never are.
pub const NUMBER_GREEN: Rgb = GREEN.0;
/// The merged ones, beginning with the color of their lane.
pub const NUMBER_BLUE: Rgb = BLUE.0;
pub const NUMBER_PURPLE: Rgb = (200, 162, 255);
pub const NUMBER_PINK: Rgb = (255, 160, 215);
pub const NUMBER_GOLD: Rgb = (255, 200, 80);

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
        self.shade(match tone {
            Tone::Red => RED,
            Tone::Yellow => YELLOW,
            Tone::Green => GREEN,
            Tone::Blue => BLUE,
            Tone::Muted => MUTED,
        })
    }

    /// The part of a frame that shows the place in a long lane: the color of
    /// the lane, a little brighter.
    pub fn thumb(self, tone: Tone) -> Style {
        let bright = match tone {
            Tone::Red => RED_BRIGHT,
            Tone::Yellow => YELLOW_BRIGHT,
            Tone::Green => GREEN_BRIGHT,
            Tone::Blue => BLUE_BRIGHT,
            Tone::Muted => MUTED_BRIGHT,
        };
        Style::new()
            .fg(self.shade(bright))
            .add_modifier(Modifier::BOLD)
    }

    /// Any color, as close as the terminal can show it.
    pub fn rgb(self, (r, g, b): Rgb) -> Color {
        let level = |v: u8| match v {
            0..=47 => 0,
            48..=114 => 1,
            _ => (v - 35) / 40,
        };
        let index = 16 + 36 * level(r) + 6 * level(g) + level(b);
        self.shade(((r, g, b), index))
    }

    fn shade(self, ((r, g, b), index): Swatch) -> Color {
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
                .bg(self.shade(LIT_BACK))
                .fg(self.shade(LIT_TEXT)),
        }
    }

    /// Muted text on `lit`, where the usual gray has too little contrast.
    pub fn lit_muted(self) -> Style {
        match self.depth {
            Depth::None => self.fg(Tone::Muted),
            _ => Style::new().fg(self.shade(MUTED_BRIGHT)),
        }
    }

    /// The title of the chosen card.
    pub fn chosen(self) -> Style {
        let s = Style::new().add_modifier(Modifier::BOLD);
        match self.depth {
            Depth::None => s.add_modifier(Modifier::REVERSED),
            _ => s.bg(self.shade(CHOSEN_BACK)).fg(self.shade(CHOSEN_TEXT)),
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
