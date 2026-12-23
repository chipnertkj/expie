//! Translucent group [`Term`].

use expie_elab::{EffectDialect, Host, PassCx, Term};

use crate::PaintPass;

/// Translucent group [`Term`].
#[derive(Debug, Clone)]
pub struct Opacity<C = ()> {
    /// Opacity of the group, from 0 to 1.
    pub alpha: f32,
    /// Nested child term.
    pub child: C,
}

/// Build an [`Opacity`], blending its child as a single image.
///
/// # Opacity
/// A paint [`Term`] that affects all paints inside of its child, no matter how
/// deep they are. The paints are first drawn over each other as usual, then the
/// result is made translucent as a whole.
///
/// Values of `alpha` outside of the range from 0 to 1 are clamped.
///
/// The child is laid out as if it was placed directly in the surrounding term.
#[must_use = "constructor"]
pub const fn opacity(alpha: f32) -> Opacity {
    Opacity { alpha, child: () }
}

impl Opacity {
    /// Attach a child term.
    #[must_use = "builder"]
    pub const fn child<C>(self, child: C) -> Opacity<C> {
        let Self { alpha, child: () } = self;
        Opacity { alpha, child }
    }
}

impl<'id, H, D, E, C> Term<'id, H, D, E> for Opacity<C>
where
    H: Host,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: PaintPass<'id>,
    C: Term<'id, H, D, E>,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        D: EffectDialect,
    {
        cx.with_opacity(self.alpha, |cx| self.child.lower(cx));
    }
}
