//! A row of faders.
//!
//! - Drag or scroll to move a fader. Hold Shift for smaller steps.
//! - Double click a fader to reset it.
//! - Right click a fader to mute it.

use expie_app::{AppWindow, run, window};
use expie_elab::trait_prelude::*;
use expie_input::{Modifiers, term_prelude::*};
use expie_layout::term_prelude::*;
use expie_mouse::{event::WheelDelta, term_prelude::*};
use expie_paint::{kurbo::Rect, peniko::color::palette::css, term_prelude::*};
use expie_ui::{Ui, View, WindowInfo};

/// Distance between the lowest and highest position of the handle.
const TRAVEL: f32 = 240.;

/// Distance that a fader moves for each step of the mouse wheel.
const STEP: f64 = 12.;

/// Height of the handle.
const HANDLE: f32 = 28.;

/// Message of a [`Channel`].
#[derive(Debug, Clone, Copy)]
enum FaderMsg {
    /// Change the value by an amount.
    Move(f32),
    /// Go back to the initial value.
    Reset,
    /// Mute or unmute.
    ToggleMute,
}

/// Value that can be changed using a fader.
#[derive(Debug, Clone, Copy)]
struct Channel {
    /// Position of the fader, from 0 to 1.
    value: f32,
    /// Whether the fader has no effect.
    muted: bool,
}

/// Get how much the value of a fader changes when its handle moves down by a
/// distance.
fn change(distance: f64, fader: Rect, modifiers: Modifiers) -> f32 {
    #[expect(clippy::cast_possible_truncation, reason = "values use f32")]
    let change = -(distance / (fader.height() - f64::from(HANDLE))) as f32;
    let speed = if modifiers.shift { 0.1 } else { 1. };
    speed * change
}

impl Channel {
    /// Change the channel in response to a message.
    fn update(&mut self, msg: FaderMsg) {
        match msg {
            FaderMsg::Move(delta) => self.value = (self.value + delta).clamp(0., 1.),
            FaderMsg::Reset => self.value = 0.5,
            FaderMsg::ToggleMute => self.muted = !self.muted,
        }
    }

    /// Show the channel as a fader.
    fn view<'id>(&self) -> impl View<'id, FaderMsg> {
        let Self { value, muted } = *self;
        let contents = move |mouse: MouseState| {
            let track = if muted {
                css::DARK_RED
            } else {
                css::DARK_SLATE_GRAY
            };
            let color = match mouse {
                MouseState { pressed: true, .. } => css::GOLD,
                MouseState { hovered: true, .. } => css::WHITE,
                _ => css::LIGHT_GRAY,
            };
            let handle = frame(56, HANDLE).child(rounded(6).fill(color));
            (
                rounded(8).fill(track),
                Array::vertical().child((frame(56, (1. - value) * TRAVEL), handle)),
            )
        };
        let area = area()
            .contents(contents)
            .with(MouseDragThreshold(2.))
            .on_mouse_double_click(FaderMsg::Reset)
            .on_mouse_press_with(MouseButton::Secondary, |_| FaderMsg::ToggleMute)
            .on_mouse_drag(move |drag| {
                FaderMsg::Move(change(drag.delta.y, drag.area, drag.modifiers))
            })
            .on_mouse_wheel(move |wheel| {
                let distance = match wheel.delta {
                    WheelDelta::Steps(steps) => steps.y * STEP,
                    WheelDelta::Distance(distance) => distance.y,
                };
                FaderMsg::Move(change(distance, wheel.area, wheel.modifiers))
            });
        frame(56, TRAVEL + HANDLE).child(area)
    }
}

/// State of the window.
struct Mixer {
    /// Channels shown as faders.
    channels: [Channel; 4],
}

/// Message of a [`Mixer`].
#[derive(Debug, Clone, Copy)]
enum Msg {
    /// Message of the fader with the given index.
    Fader(usize, FaderMsg),
}

impl Ui for Mixer {
    type Msg = Msg;

    fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Fader(index, msg) => self.channels[index].update(msg),
        }
    }

    fn view<'id>(&self, _window: &WindowInfo) -> impl View<'id, Msg> {
        let faders = std::array::from_fn::<_, 4, _>(|index| {
            let fader = self.channels[index].view();
            fader.map_effect(move |msg| Msg::Fader(index, msg))
        });
        align().child(Array::horizontal().gap(24).child(faders))
    }
}

/// Describe the window of the app.
fn mixer() -> AppWindow<Mixer> {
    let channels = [0.25, 0.5, 0.75, 1.].map(|value| Channel {
        value,
        muted: false,
    });
    window(move |_| Mixer { channels }).title("faders")
}

fn main() -> miette::Result<()> {
    run(mixer)?;
    Ok(())
}
