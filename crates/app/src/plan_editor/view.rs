//! Which part of the plan is visible: zooming and panning.

use floor_core::Point;

/// Height of the drawing area divided by its width. `style.css` uses the same
/// shape, so the picture is never stretched.
pub const ASPECT: f64 = 0.7;

const MIN_WIDTH_MM: f64 = 1_000.0;
const MAX_WIDTH_MM: f64 = 200_000.0;

/// The visible rectangle of the plan, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
}

impl Default for ViewBox {
    /// An empty plan shows 8 metres, with (0, 0) near the top left.
    fn default() -> Self {
        Self {
            x: -500.0,
            y: -500.0,
            width: 8_000.0,
        }
    }
}

impl ViewBox {
    pub fn height(&self) -> f64 {
        self.width * ASPECT
    }

    /// Turns a position on screen into a position on the plan. The screen
    /// position is a fraction: (0, 0) is the top left, (1, 1) the bottom right.
    pub fn to_plan(self, fraction_x: f64, fraction_y: f64) -> Point {
        Point::new(
            self.x + fraction_x * self.width,
            self.y + fraction_y * self.height(),
        )
    }

    /// Zooms so that `anchor` stays where it is on screen. A factor below 1
    /// zooms in.
    pub fn zoom(&mut self, factor: f64, anchor: Point) {
        let width = (self.width * factor).clamp(MIN_WIDTH_MM, MAX_WIDTH_MM);
        let ratio = width / self.width;
        self.x = anchor.x - (anchor.x - self.x) * ratio;
        self.y = anchor.y - (anchor.y - self.y) * ratio;
        self.width = width;
    }

    /// The point in the middle of the view.
    pub fn centre(&self) -> Point {
        self.to_plan(0.5, 0.5)
    }

    /// Moves the picture with the mouse, by a fraction of the view size.
    pub fn pan(&mut self, fraction_x: f64, fraction_y: f64) {
        self.x -= fraction_x * self.width;
        self.y -= fraction_y * self.height();
    }

    /// A view that shows all the points with some space around them.
    pub fn fit(points: &[Point]) -> Self {
        let Some(first) = points.first() else {
            return Self::default();
        };
        let (mut low, mut high) = (*first, *first);
        for p in points {
            low = Point::new(low.x.min(p.x), low.y.min(p.y));
            high = Point::new(high.x.max(p.x), high.y.max(p.y));
        }
        // Wide enough for both directions, plus 15 % margin.
        let needed = (high.x - low.x).max((high.y - low.y) / ASPECT) * 1.15;
        let width = needed.clamp(MIN_WIDTH_MM, MAX_WIDTH_MM);
        Self {
            x: (low.x + high.x - width) / 2.0,
            y: (low.y + high.y - width * ASPECT) / 2.0,
            width,
        }
    }

    /// How close the mouse must be to count as "on" something.
    pub fn tolerance(&self) -> f64 {
        self.width * 0.012
    }

    /// Text height that looks the same at every zoom level.
    pub fn text_size(&self) -> f64 {
        self.width * 0.016
    }
}

// Tests are in `view/tests.rs`.
#[cfg(test)]
mod tests;
