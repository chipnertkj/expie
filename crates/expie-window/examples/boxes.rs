//! Boxes that follow the size of the window.
//!
//! Shows how an app connects layout, paint and a window: [`BoxesHost`] turns a
//! tree of terms into a scene, and [`App`] presents it when asked to redraw.

use std::sync::Arc;

use expie_elab::{EffectDialect, Effects, Hierarchy, Host, NoEffects, trait_prelude::*};
use expie_layout::{
    LayoutStore,
    primitive::{
        IntoLength as _,
        unit::{Ppi, SceneMetrics, SceneScale},
    },
    term_prelude::*,
};
use expie_paint::{PaintStore, Scene, peniko::color::palette::css, term_prelude::*};
use expie_solver::Tolerance;
use expie_window::{
    Renderer, Surface,
    winit::{
        application::ApplicationHandler,
        dpi::PhysicalSize,
        event::WindowEvent,
        event_loop::{ActiveEventLoop, EventLoop},
        window::{Window, WindowId},
    },
};

/// Host that solves layout, then draws paints using the result.
struct BoxesHost {
    /// Metrics used for both layout and paint.
    scene_metrics: SceneMetrics,
}

/// Store of the [`BoxesHost`].
struct BoxesStore<'id> {
    /// Layout part of the store.
    layout: LayoutStore<'id>,
    /// Paint part of the store.
    paint: PaintStore<'id>,
}

impl<'id> AsRef<LayoutStore<'id>> for BoxesStore<'id> {
    fn as_ref(&self) -> &LayoutStore<'id> {
        &self.layout
    }
}

impl<'id> AsMut<LayoutStore<'id>> for BoxesStore<'id> {
    fn as_mut(&mut self) -> &mut LayoutStore<'id> {
        &mut self.layout
    }
}

impl<'id> AsMut<PaintStore<'id>> for BoxesStore<'id> {
    fn as_mut(&mut self) -> &mut PaintStore<'id> {
        &mut self.paint
    }
}

impl Host for BoxesHost {
    type Store<'id> = BoxesStore<'id>;
    type Output<'id, D: EffectDialect + 'id, E: 'id> = Scene;

    fn new_store<'id>(&self) -> Self::Store<'id> {
        BoxesStore {
            layout: LayoutStore::new(self.scene_metrics),
            paint: PaintStore::default(),
        }
    }

    fn finalize_pass<'id, D: EffectDialect + 'id, E: 'id>(
        &self,
        hierarchy: Hierarchy<'id>,
        store: Self::Store<'id>,
        _effects: Effects<'id, D, E>,
    ) -> Self::Output<'id, D, E> {
        let BoxesStore { layout, paint } = store;
        let layout = layout
            .solve(&hierarchy, Tolerance::default())
            .expect("layout");
        paint
            .render(&hierarchy, &layout, self.scene_metrics)
            .expect("paint")
    }
}

/// Build the contents of a window.
fn draw(size: PhysicalSize<u32>, scale: f64) -> Scene {
    #[allow(clippy::cast_possible_truncation, reason = "layout uses f32")]
    let scale = scale as f32;
    let scene_metrics = SceneMetrics {
        scene_scale: SceneScale(scale),
        ppi: Ppi(96. * scale),
    };
    let [width, height] = [size.width, size.height].map(|v| i32::try_from(v).expect("size"));
    let host = BoxesHost { scene_metrics };
    host.scope(|mut pass, mut effects: NoEffects| {
        pass.cx(&mut effects, |mut cx| {
            // Sidebar with a fixed width, next to cards which share the rest.
            let columns = Flex::horizontal().items(|items| {
                items.fit(frame(160, height.px()).child(Inset::uniform(8).child((
                    content().fill(css::DARK_SLATE_BLUE),
                    align().child(frame(80, 80).child(rounded(40).fill(css::GOLD))),
                ))));
                for (weight, color) in [(1., css::TOMATO), (2., css::TEAL), (1., css::ORCHID)] {
                    items.grow_by(
                        weight,
                        Inset::uniform(8).child(align().child((
                            rounded(16).fill(color).stroke(css::BLACK, 2),
                            // Too large on purpose, to be cut off by the card.
                            clip(rounded(16)).child(align().child(
                                frame(240, 48).child(opacity(0.5).child(full().fill(css::WHITE))),
                            )),
                        ))),
                    );
                }
            });
            frame(width.px(), height.px()).child(columns).lower(&mut cx);
        });
        pass.finalize(effects)
    })
}

/// App with a single window.
struct App {
    /// Graphics state.
    renderer: Renderer,
    /// Contents of the window, once it is open.
    surface: Option<Surface>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.surface.is_none() {
            let attributes = Window::default_attributes().with_title("boxes");
            let window = event_loop.create_window(attributes).expect("window");
            let surface = self.renderer.create_surface(Arc::new(window));
            self.surface = Some(surface.expect("surface"));
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(surface) = &mut self.surface else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(_) | WindowEvent::Occluded(false) => {
                surface.window().request_redraw();
            }
            WindowEvent::RedrawRequested => {
                let window = surface.window();
                let scene = draw(window.inner_size(), window.scale_factor());
                self.renderer
                    .present(surface, &scene, css::WHITE_SMOKE)
                    .expect("present");
            }
            _ => {}
        }
    }
}

fn main() {
    let mut app = App {
        renderer: Renderer::new().expect("renderer"),
        surface: None,
    };
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.run_app(&mut app).expect("run");
}
