//! Verify that an app can combine terms of `expie` with those of other crates.

use expie_elab::{Effects, Host, PassCx, Term, trait_prelude::*};
use expie_input::{InputStore, term_prelude::*};
use expie_layout::{LayoutStore, term_prelude::*};
use expie_mouse::{Mouse, MouseBinding, term_prelude::*};
use expie_paint::{PaintStore, kurbo::Point};
use expie_text::{TextStore, term_prelude::*};
use expie_ui::{AllInputs, AllInputsStore, Kit, UiDialect, UiHost, UiStore, View};

/// Position of a dial on a hardware controller, kept in the store.
#[derive(Debug, Clone, Copy, Default)]
struct Dial(i32);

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

impl Kit for Rack {
    type Store<'id> = RackStore<'id>;
    type Binding<E> = MouseBinding<E>;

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
        binding.map(map)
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

/// View that needs the position of the dial.
fn dial<'id>() -> impl View<'id, i32, Rack> {
    let area = area().contents(|()| Meter);
    (Array::horizontal()).child((area, button("Reset")))
}

#[test]
fn kits_can_be_extended() {
    let mut host = UiHost::<Rack>::default();
    host.kit.dial = Dial(30);
    let frame = host.scope(|mut pass, mut effects: Effects<UiDialect<Rack>, _>| {
        pass.cx(&mut effects, |mut cx| dial().lower(&mut cx));
        pass.finalize(effects)
    });
    let frame = frame.expect("frame");
    assert!(frame.areas.at(Point::new(29., 5.)).is_some());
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
