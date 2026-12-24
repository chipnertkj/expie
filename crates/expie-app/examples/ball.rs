//! A bouncing ball.
//!
//! Click the ball to stop it, and click it again to let it continue.

use std::time::Duration;

use expie_app::{AppWindow, run, window};
use expie_input::term_prelude::*;
use expie_layout::term_prelude::*;
use expie_mouse::term_prelude::*;
use expie_paint::{peniko::color::palette::css, term_prelude::*};
use expie_ui::{Ui, View, WindowInfo};

/// Width and height of the ball.
const SIZE: f32 = 64.;

/// Height that the ball bounces to.
const HEIGHT: f32 = 240.;

/// Time from one bounce to the next.
const PERIOD: Duration = Duration::from_millis(1100);

/// State of the window.
struct Ball {
    /// Time since the last bounce.
    time: Duration,
    /// Whether the ball is moving.
    is_moving: bool,
}

impl Ball {
    /// Move the ball. Returns `true` while the ball is moving.
    fn advance(&mut self, elapsed: Duration) -> bool {
        if self.is_moving {
            self.time += elapsed;
            while self.time >= PERIOD {
                self.time -= PERIOD;
            }
        }
        self.is_moving
    }

    /// Get the distance between the ball and the highest point of its bounce.
    fn distance(&self) -> f32 {
        // From -0.5 at one bounce to 0.5 at the next.
        let time = self.time.div_duration_f32(PERIOD) - 0.5;
        4. * HEIGHT * time * time
    }
}

/// Message of a [`Ball`].
#[derive(Debug, Clone, Copy)]
enum Msg {
    /// Stop the ball, or let it continue.
    Toggle,
}

impl Ui for Ball {
    type Msg = Msg;

    fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Toggle => self.is_moving = !self.is_moving,
        }
    }

    fn view<'id>(&self, _window: &WindowInfo) -> impl View<'id, Msg> {
        let contents = |mouse: MouseState| {
            let color = if mouse.hovered {
                css::GOLD
            } else {
                css::ORANGE
            };
            rounded(SIZE / 2.).fill(color)
        };
        let ball = area().contents(contents).on_mouse_click(Msg::Toggle);
        let ball = frame(SIZE, SIZE).child(ball);
        let column = Array::vertical().child((frame(SIZE, self.distance()), ball));
        align().child(frame(SIZE, HEIGHT + SIZE).child(column))
    }
}

/// Describe the window of the app.
fn ball() -> AppWindow<Ball> {
    let ball = Ball {
        time: Duration::ZERO,
        is_moving: true,
    };
    window(|_| ball).title("ball").on_frame(Ball::advance)
}

fn main() -> miette::Result<()> {
    run(ball)?;
    Ok(())
}
