use serde::{Deserialize, Serialize};

/// Where the badge floats while Tom records.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BadgePosition {
    TopLeft,
    Top,
    #[default]
    TopRight,
    BottomLeft,
    Bottom,
    BottomRight,
}

/// A part of the screen, with y growing downwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

const MARGIN: f64 = 12.0;
const GAP: f64 = 6.0;

impl BadgePosition {
    pub const ALL: [Self; 6] =
        [Self::TopLeft, Self::Top, Self::TopRight, Self::BottomLeft, Self::Bottom, Self::BottomRight];
    pub const BADGE_HEIGHT: f64 = 24.0;

    pub fn name(self) -> &'static str {
        match self {
            Self::TopLeft => "Top left",
            Self::Top => "Top",
            Self::TopRight => "Top right",
            Self::BottomLeft => "Bottom left",
            Self::Bottom => "Bottom",
            Self::BottomRight => "Bottom right",
        }
    }

    pub fn is_at_top(self) -> bool {
        matches!(self, Self::TopLeft | Self::Top | Self::TopRight)
    }

    /// How far to the right it is, from 0 to 1.
    pub fn alignment(self) -> f64 {
        match self {
            Self::TopLeft | Self::BottomLeft => 0.0,
            Self::Top | Self::Bottom => 0.5,
            Self::TopRight | Self::BottomRight => 1.0,
        }
    }

    /// The upper left corner of a badge, on a screen without its bars. A second badge goes in row 1, further from the edge.
    pub fn origin(self, width: f64, area: Area, row: u8) -> (f64, f64) {
        let x = area.x + MARGIN + self.alignment() * (area.width - 2.0 * MARGIN - width);
        let distance = MARGIN + f64::from(row) * (Self::BADGE_HEIGHT + GAP);
        let from_top = if self.is_at_top() { distance } else { area.height - distance - Self::BADGE_HEIGHT };
        (x, area.y + from_top)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second screen, to the right of the first one.
    const AREA: Area = Area { x: 2000.0, y: 100.0, width: 1000.0, height: 600.0 };

    #[test]
    fn stays_on_its_screen_and_leaves_room_for_a_second_badge() {
        for position in BadgePosition::ALL {
            let origins = [0, 1].map(|row| position.origin(214.0, AREA, row));
            for (x, y) in origins {
                assert!(
                    (2000.0..=3000.0 - 214.0).contains(&x)
                        && (100.0..=700.0 - BadgePosition::BADGE_HEIGHT).contains(&y)
                );
            }
            assert!((origins[0].1 - origins[1].1).abs() >= BadgePosition::BADGE_HEIGHT);
        }
        assert_eq!(BadgePosition::TopRight.origin(200.0, AREA, 0), (2788.0, 112.0));
        assert_eq!(BadgePosition::Bottom.origin(200.0, AREA, 0), (2400.0, 664.0));
    }
}
