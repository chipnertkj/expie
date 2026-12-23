//! Faders that are moved using the mouse.
//!
//! Drag a fader to move it, hold Shift to move it slower, and click it to reset
//! it.
//!
//! Shows how an app connects a [`Mouse`] to a window: [`MouseListener`]
//! receives input from the system, and [`App`] uses it with the [`Frame`] that
//! is currently shown.

use std::sync::Arc;

use expie_elab::{EffectDialect, Effects, Hierarchy, Host, Term, trait_prelude::*};
use expie_input::{Areas, InputStore, term_prelude::*};
use expie_layout::{
    LayoutStore,
    primitive::{
        IntoLength as _,
        unit::{Ppi, SceneMetrics, SceneScale},
    },
    term_prelude::*,
};
use expie_mouse::{Mouse, MouseBinding, MouseDialect, MouseListener, term_prelude::*};
use expie_paint::{PaintStore, Scene, peniko::color::palette::css, term_prelude::*};
use expie_solver::Tolerance;
use expie_window::{
    Renderer, Surface,
    winit::{
        application::ApplicationHandler,
        event::WindowEvent,
        event_loop::{ActiveEventLoop, EventLoop},
        window::{Window, WindowId},
    },
};

/// Host that draws a scene and finds its areas.
struct FadersHost {
    /// Metrics used for both layout and paint.
    scene_metrics: SceneMetrics,
    /// The mouse read by areas.
    mouse: Mouse,
}

/// Store of the [`FadersHost`].
struct FadersStore<'id> {
    /// Layout part of the store.
    layout: LayoutStore<'id>,
    /// Paint part of the store.
    paint: PaintStore<'id>,
    /// Input part of the store.
    input: InputStore,
    /// Mouse part of the store.
    mouse: Mouse,
}

/// Implement access to a part of the [`FadersStore`].
macro_rules! impl_store {
    ($field:ident: $part:ty) => {
        impl<'id> AsRef<$part> for FadersStore<'id> {
            fn as_ref(&self) -> &$part {
                &self.$field
            }
        }

        impl<'id> AsMut<$part> for FadersStore<'id> {
            fn as_mut(&mut self) -> &mut $part {
                &mut self.$field
            }
        }
    };
}

impl_store!(layout: LayoutStore<'id>);
impl_store!(paint: PaintStore<'id>);
impl_store!(input: InputStore);
impl_store!(mouse: Mouse);

impl Host for FadersHost {
    type Store<'id> = FadersStore<'id>;
    type Output<'id, D: EffectDialect + 'id, E: 'id> = (Scene, Areas, Effects<D, E>);

    fn new_store<'id>(&self) -> Self::Store<'id> {
        FadersStore {
            layout: LayoutStore::new(self.scene_metrics),
            paint: PaintStore::default(),
            input: InputStore::default(),
            mouse: self.mouse.clone(),
        }
    }

    fn finalize_pass<'id, D: EffectDialect + 'id, E: 'id>(
        &self,
        hierarchy: Hierarchy<'id>,
        store: Self::Store<'id>,
        effects: Effects<D, E>,
    ) -> Self::Output<'id, D, E> {
        let FadersStore {
            layout,
            paint,
            input,
            mouse: _,
        } = store;
        let layout = layout
            .solve(&hierarchy, Tolerance::default())
            .expect("layout");
        let regions = paint
            .regions(&hierarchy, &layout, self.scene_metrics)
            .expect("regions");
        let scene = paint
            .render(&hierarchy, &layout, self.scene_metrics)
            .expect("paint");
        (scene, input.finish(regions), effects)
    }
}

/// Distance between the lowest and highest position of the handle.
const TRAVEL: f32 = 240.;

/// Message of a [`fader`].
#[derive(Debug, Clone, Copy)]
enum FaderMsg {
    /// Change the value by an amount.
    Move(f32),
    /// Go back to the initial value.
    Reset,
}

/// Fader that shows a `value` from 0 to 1.
fn fader<'id>(value: f32, scale: f32) -> impl Term<'id, FadersHost, MouseDialect, FaderMsg> {
    let contents = move |mouse: MouseState| {
        let color = match mouse {
            MouseState { dragged: true, .. } => css::GOLD,
            MouseState { hovered: true, .. } => css::WHITE,
            _ => css::LIGHT_GRAY,
        };
        let handle = frame(56, 28).child(rounded(6).fill(color));
        (
            rounded(8).fill(css::DARK_SLATE_GRAY),
            Array::vertical().child((frame(56, (1. - value) * TRAVEL), handle)),
        )
    };
    let area = area_with(contents)
        .with(MouseDragThreshold(f64::from(2. * scale)))
        .on_mouse_click(FaderMsg::Reset)
        .on_mouse_drag(move |drag| {
            #[expect(clippy::cast_possible_truncation, reason = "values use f32")]
            let delta = -drag.delta.y as f32 / (TRAVEL * scale);
            let speed = if drag.modifiers.shift { 0.1 } else { 1. };
            FaderMsg::Move(speed * delta)
        });
    frame(56, TRAVEL + 28.).child(area)
}

/// Message of the app, with the index of a fader.
#[derive(Debug, Clone, Copy)]
struct Msg {
    /// The fader that sent the message.
    index: usize,
    /// The message of the fader.
    msg: FaderMsg,
}

/// Result of a pass, kept for as long as it is shown.
struct Frame {
    /// The contents of the window.
    scene: Scene,
    /// Used to find what is under the mouse.
    areas: Areas,
    /// Handlers of the areas.
    bindings: Vec<MouseBinding<Msg>>,
}

/// State of the app, shown by its window.
struct State {
    /// Values of the faders, from 0 to 1.
    values: [f32; 4],
    /// The mouse of the window.
    mouse: Mouse,
}

impl State {
    /// Change the state in response to a message.
    fn update(&mut self, Msg { index, msg }: Msg) {
        let value = &mut self.values[index];
        *value = match msg {
            FaderMsg::Move(delta) => (*value + delta).clamp(0., 1.),
            FaderMsg::Reset => 0.5,
        };
    }

    /// Build the contents of a window.
    fn build(&self, window: &Window) -> Frame {
        #[expect(clippy::cast_possible_truncation, reason = "layout uses f32")]
        let scale = window.scale_factor() as f32;
        let host = FadersHost {
            scene_metrics: SceneMetrics {
                scene_scale: SceneScale(scale),
                ppi: Ppi(96. * scale),
            },
            mouse: self.mouse.clone(),
        };
        let size = window.inner_size();
        let [width, height] = [size.width, size.height].map(|v| i32::try_from(v).expect("size"));
        host.scope(|mut pass, mut effects: Effects<MouseDialect, Msg>| {
            let mut index = 0;
            let faders = self.values.map(|value| {
                let fader = fader(value, scale).map_effect(move |msg| Msg { index, msg });
                index += 1;
                fader
            });
            pass.cx(&mut effects, |mut cx| {
                let row = Array::horizontal().gap(24).child(faders);
                frame(width.px(), height.px())
                    .child(align().child(row))
                    .lower(&mut cx);
            });
            let (scene, areas, effects) = pass.finalize(effects);
            Frame {
                scene,
                areas,
                bindings: effects.into_vec(),
            }
        })
    }
}

/// Open window of the [`App`].
struct AppWindow {
    /// Contents of the window.
    surface: Surface,
    /// Receives mouse input of the window.
    listener: MouseListener,
    /// What the window shows, once it was drawn.
    shown: Option<Frame>,
}

/// App with a single window.
struct App {
    /// Graphics state.
    renderer: Renderer,
    /// The window, once it is open.
    window: Option<AppWindow>,
    /// State shown by the window.
    state: State,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let attributes = Window::default_attributes().with_title("faders");
            let window = Arc::new(event_loop.create_window(attributes).expect("window"));
            let listener = MouseListener::new(&window, event_loop.owned_display_handle());
            let listener = listener.expect("listener");
            let surface = self.renderer.create_surface(window).expect("surface");
            self.window = Some(AppWindow {
                surface,
                listener,
                shown: None,
            });
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Self {
            renderer,
            window: Some(window),
            state,
        } = self
        else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(_) | WindowEvent::Occluded(false) => {
                window.surface.window().request_redraw();
            }
            WindowEvent::RedrawRequested => {
                // All movement since the last frame is a single message.
                let shown = window.shown.as_ref();
                if let Some(msg) = shown.and_then(|shown| state.mouse.drag(&shown.bindings)) {
                    state.update(msg);
                }
                let mut next = state.build(window.surface.window());
                // The new layout may have a different area under the mouse.
                if state.mouse.update(&next.areas) {
                    next = state.build(window.surface.window());
                }
                renderer
                    .present(&mut window.surface, &next.scene, css::BLACK)
                    .expect("present");
                window.shown = Some(next);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        let Self {
            window: Some(window),
            state,
            ..
        } = self
        else {
            return;
        };
        let Some(shown) = &window.shown else {
            return;
        };
        let scale = window.surface.window().scale_factor();
        for input in window.listener.inputs(scale) {
            let response = state.mouse.handle(input, &shown.areas, &shown.bindings);
            if let Some(msg) = response.effect {
                state.update(msg);
            }
            if response.redraw {
                window.surface.window().request_redraw();
            }
        }
    }
}

fn main() {
    let mut app = App {
        renderer: Renderer::new().expect("renderer"),
        window: None,
        state: State {
            values: [0.25, 0.5, 0.75, 1.],
            mouse: Mouse::default(),
        },
    };
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.run_app(&mut app).expect("run");
}
