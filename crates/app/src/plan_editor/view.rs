//! Which part of the plan is visible: zooming and panning.

use floor_core::Point;

const MIN_WIDTH_MM: f64 = 1_000.0;
const MAX_WIDTH_MM: f64 = 200_000.0;
/// Height divided by width of the drawing area before it has been measured.
const START_ASPECT: f64 = 0.7;
/// Width in pixels before the drawing area has been measured (about a full HD window).
const START_PIXELS: f64 = 1_300.0;
/// Text on the plan is this many pixels high, however small the window is.
const TEXT_PX: f64 = 10.0;

/// The visible rectangle of the plan, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    /// Height divided by width of the drawing area on screen. The picture is
    /// never stretched, so the view has the same shape.
    pub aspect: f64,
    /// Width of the drawing area on screen in pixels, used to keep text readable.
    pub pixels: f64,
}

impl Default for ViewBox {
    /// An empty plan shows 8 metres, with (0, 0) near the top left.
    fn default() -> Self {
        Self {
            x: -500.0,
            y: -500.0,
            width: 8_000.0,
            aspect: START_ASPECT,
            pixels: START_PIXELS,
        }
    }
}

impl ViewBox {
    pub fn height(&self) -> f64 {
        self.width * self.aspect
    }

    /// Takes the shape of the drawing area, keeping the middle of the view where
    /// it is. Does nothing for nonsense values.
    pub fn set_aspect(&mut self, aspect: f64) {
        if !aspect.is_finite() || aspect <= 0.01 || (aspect - self.aspect).abs() < 1e-3 {
            return;
        }
        let centre = self.centre();
        self.aspect = aspect;
        self.y = centre.y - self.height() / 2.0;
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

    /// A view that shows all the points with some space around them, in a
    /// drawing area of the given shape.
    pub fn fit(points: &[Point], aspect: f64) -> Self {
        Self::fit_with_space(points, aspect, 1.15)
    }

    /// Like [`Self::fit`], with the view `space` times as large as the points
    /// need. More space leaves room for things floating over the picture.
    pub fn fit_with_space(points: &[Point], aspect: f64, space: f64) -> Self {
        let Some(first) = points.first() else {
            return Self {
                aspect,
                ..Self::default()
            };
        };
        let (mut low, mut high) = (*first, *first);
        for p in points {
            low = Point::new(low.x.min(p.x), low.y.min(p.y));
            high = Point::new(high.x.max(p.x), high.y.max(p.y));
        }
        // Wide enough for both directions, plus the space around.
        let needed = (high.x - low.x).max((high.y - low.y) / aspect) * space;
        let width = needed.clamp(MIN_WIDTH_MM, MAX_WIDTH_MM);
        Self {
            x: (low.x + high.x - width) / 2.0,
            y: (low.y + high.y - width * aspect) / 2.0,
            width,
            aspect,
            pixels: START_PIXELS,
        }
    }

    /// How close the mouse must be to count as "on" something.
    pub fn tolerance(&self) -> f64 {
        self.width * 0.012
    }

    /// Remembers how wide the drawing area is on screen.
    pub fn set_pixels(&mut self, pixels: f64) {
        if pixels.is_finite() && pixels > 50.0 {
            self.pixels = pixels;
        }
    }

    /// Text height that looks the same at every zoom level: a fixed size on
    /// screen (never smaller than on a full HD window), so a small window does
    /// not shrink the text.
    pub fn text_size(&self) -> f64 {
        self.width * TEXT_PX / self.pixels
    }
}

// Tests are in `view/tests.rs`.
#[cfg(test)]
mod tests;
