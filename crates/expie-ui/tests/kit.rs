//! Verify that an app can combine terms of `expie` with those of other crates.

use expie_elab::{Effects, Host, PassCx, Term, trait_prelude::*};
use expie_input::{
    InputResponse, InputStore,
    event::{Event, Handler},
    term_prelude::*,
};
use expie_layout::{LayoutStore, term_prelude::*};
use expie_mouse::{Mouse, MouseBinding, term_prelude::*};
use expie_paint::{PaintStore, kurbo::Point};
use expie_text::{TextStore, term_prelude::*};
use expie_ui::{AllInputs, AllInputsStore, Kit, UiDialect, UiFrame, UiHost, UiStore, View};

/// Position of a dial on a hardware controller, kept in the store.
#[derive(Debug, Clone, Copy, Default)]
struct Dial(i32);

/// Event of turning the dial by a number of steps.
struct Turn(i32);

/// Handler of any event of the controller.
enum ControllerBinding<E> {
    /// Handler of [`Turn`].
    Turn(Handler<Turn, E>),
}

impl Event for Turn {
    type Binding<E: 'static> = ControllerBinding<E>;

    fn bind<E: 'static>(handler: Handler<Self, E>) -> Self::Binding<E> {
        ControllerBinding::Turn(handler)
    }

    fn handler<E: 'static>(binding: &Self::Binding<E>) -> Option<&Handler<Self, E>> {
        let ControllerBinding::Turn(handler) = binding;
        Some(handler)
    }
}

/// Frame that is as wide as the position of the dial.
struct Meter;

impl<'id, H, D, E> Term<'id, H, D, E> for Meter
where
    H: Host,
    H::Store<'id>: AsRef<Dial> + AsRef<LayoutStore<'id>> + AsMut<LayoutStore<'id>>,
    D: expie_elab::EffectDialect,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>) {
        let Dial(position) = *cx.store().as_ref();
        frame(position, 10).child(()).lower(cx);
    }
}

/// Kit of an app that uses the controller.
#[derive(Default)]
struct Rack {
    /// Devices supported by `expie`.
    inputs: AllInputs,
    /// Position of the dial, copied to the store of each pass.
    dial: Dial,
}

/// Store of the [`Rack`].
struct RackStore<'id> {
    /// Parts used by `expie`.
    ui: AllInputsStore<'id>,
    /// Part used by the controller.
    dial: Dial,
}

impl<'id> From<RackStore<'id>> for UiStore<'id> {
    fn from(RackStore { ui, dial: _ }: RackStore<'id>) -> Self {
        ui.into()
    }
}

impl<'id> AsRef<LayoutStore<'id>> for RackStore<'id> {
    fn as_ref(&self) -> &LayoutStore<'id> {
        self.ui.as_ref()
    }
}

impl<'id> AsMut<LayoutStore<'id>> for RackStore<'id> {
    fn as_mut(&mut self) -> &mut LayoutStore<'id> {
        self.ui.as_mut()
    }
}

impl<'id> AsRef<PaintStore<'id>> for RackStore<'id> {
    fn as_ref(&self) -> &PaintStore<'id> {
        self.ui.as_ref()
    }
}

impl<'id> AsMut<PaintStore<'id>> for RackStore<'id> {
    fn as_mut(&mut self) -> &mut PaintStore<'id> {
        self.ui.as_mut()
    }
}

impl AsRef<TextStore> for RackStore<'_> {
    fn as_ref(&self) -> &TextStore {
        self.ui.as_ref()
    }
}

impl AsRef<InputStore> for RackStore<'_> {
    fn as_ref(&self) -> &InputStore {
        self.ui.as_ref()
    }
}

impl AsMut<InputStore> for RackStore<'_> {
    fn as_mut(&mut self) -> &mut InputStore {
        self.ui.as_mut()
    }
}

impl AsRef<Mouse> for RackStore<'_> {
    fn as_ref(&self) -> &Mouse {
        self.ui.as_ref()
    }
}

impl AsRef<Dial> for RackStore<'_> {
    fn as_ref(&self) -> &Dial {
        &self.dial
    }
}

/// Binding of the [`Rack`].
enum RackBinding<E> {
    /// Handler of a mouse event.
    Mouse(MouseBinding<E>),
    /// Handler of an event of the controller.
    Controller(ControllerBinding<E>),
}

impl<E> From<MouseBinding<E>> for RackBinding<E> {
    fn from(binding: MouseBinding<E>) -> Self {
        Self::Mouse(binding)
    }
}

impl<E> From<ControllerBinding<E>> for RackBinding<E> {
    fn from(binding: ControllerBinding<E>) -> Self {
        Self::Controller(binding)
    }
}

impl<'a, E> TryFrom<&'a RackBinding<E>> for &'a ControllerBinding<E> {
    type Error = ();

    fn try_from(binding: &'a RackBinding<E>) -> Result<Self, ()> {
        match binding {
            RackBinding::Mouse(_) => Err(()),
            RackBinding::Controller(binding) => Ok(binding),
        }
    }
}

impl Kit for Rack {
    type Store<'id> = RackStore<'id>;
    type Binding<E> = RackBinding<E>;
    type Input = i32;

    fn store<'id>(&self, ui: UiStore<'id>) -> Self::Store<'id> {
        let ui = self.inputs.store(ui);
        let dial = self.dial;
        RackStore { ui, dial }
    }

    fn map_effect<Old, New, F>(binding: Self::Binding<Old>, map: F) -> Self::Binding<New>
    where
        Old: 'static,
        New: 'static,
        F: Clone + Fn(Old) -> New + 'static,
    {
        match binding {
            RackBinding::Mouse(binding) => RackBinding::Mouse(binding.map(map)),
            RackBinding::Controller(ControllerBinding::Turn(handler)) => {
                RackBinding::Controller(ControllerBinding::Turn(handler.map(map)))
            }
        }
    }

    fn handle_input<E: 'static>(
        &mut self,
        steps: i32,
        shown: &UiFrame<Self::Binding<E>>,
    ) -> InputResponse<E> {
        let area = shown.areas.at(Point::new(1., 1.));
        let effect = area.and_then(|area| shown.areas.send(&shown.bindings, area, &Turn(steps)));
        InputResponse {
            effects: effect.into_iter().collect(),
            redraw: true,
        }
    }

    fn continue_input<E: 'static>(&mut self, _shown: &UiFrame<Self::Binding<E>>) -> Vec<E> {
        Vec::new()
    }

    fn replace_frame<E: 'static>(
        &mut self,
        _shown: Option<&UiFrame<Self::Binding<E>>>,
        _next: &UiFrame<Self::Binding<E>>,
    ) -> InputResponse<E> {
        InputResponse {
            effects: Vec::new(),
            redraw: false,
        }
    }
}

/// View for all kits that have a mouse.
fn button<'id, K>(label: &'static str) -> impl View<'id, i32, K>
where
    K: Kit<Binding<i32>: From<MouseBinding<i32>>>,
    K::Store<'id>: AsRef<Mouse>,
{
    let label = move |_: MouseState| text(label);
    frame(40, 20).child(area().contents(label).on_mouse_click(1))
}

/// View that needs the controller.
fn dial<'id>() -> impl View<'id, i32, Rack> {
    let area = area().contents(|()| Meter);
    (Array::horizontal()).child((area.on(|Turn(steps): &Turn| *steps), button("Reset")))
}

#[test]
fn kits_can_be_extended() {
    let mut host = UiHost::<Rack>::default();
    host.kit.dial = Dial(30);
    let frame = host.scope(|mut pass, mut effects: Effects<UiDialect<Rack>, _>| {
        let dial = dial().map_effect(|steps| steps * 10);
        pass.cx(&mut effects, |mut cx| dial.lower(&mut cx));
        pass.finalize(effects)
    });
    let frame = frame.expect("frame");
    assert!(frame.areas.at(Point::new(29., 5.)).is_some());
    assert_eq!(host.kit.handle_input(2, &frame).effects, [20]);
}

#[test]
fn views_can_be_used_with_different_kits() {
    let host = UiHost::<AllInputs>::default();
    let frame = host.scope(|mut pass, mut effects: Effects<UiDialect, _>| {
        pass.cx(&mut effects, |mut cx| button("Reset").lower(&mut cx));
        pass.finalize(effects)
    });
    let frame = frame.expect("frame");
    assert!(frame.areas.at(Point::new(39., 19.)).is_some());
    assert_eq!(frame.bindings.len(), 1);
}
