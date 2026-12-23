//! Image [`Term`].

use std::panic::Location;

use expie_elab::{EffectDialect, Host, Marker, PassCx, Term};
use expie_layout::{
    LayoutPass, LayoutStore, Sizing, TermInfo, helpers,
    primitive::{Axes, aa_size},
};
use expie_solver::SeedProvenance;

use crate::{
    PaintPass,
    image::{Fit, ImagePaint, Scaling},
    peniko::ImageBrush,
};

/// Image [`Term`].
#[derive(Debug)]
pub struct Image<'id> {
    /// The image to draw.
    pub brush: ImageBrush,
    /// How to fit the image into the parent term, or [`None`] to use the size
    /// of the image.
    pub fit: Option<Fit>,
    /// Identity marker for this occurrence.
    pub marker: Option<Marker<'id>>,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
}

/// Build an [`Image`].
///
/// # Image
/// A layout and paint [`Term`] that takes the size of its image, where each
/// pixel is one scene unit. Use [`Image::contain`], [`Image::cover`] or
/// [`Image::stretch`] to fit the image into the parent term instead.
///
/// Accepts decoded [`ImageData`] of up to 8192 pixels on each side. The data is
/// sent to the GPU when it is first drawn, so keep it between passes and pass a
/// clone, which shares the pixels.
///
/// [`ImageData`]: crate::peniko::ImageData
#[must_use = "constructor"]
#[track_caller]
pub fn image<'id>(image: impl Into<ImageBrush>) -> Image<'id> {
    Image {
        brush: image.into(),
        fit: None,
        marker: None,
        location: Location::caller(),
    }
}

impl<'id> Image<'id> {
    /// Fill the parent term, changing the proportions of the image.
    #[must_use = "builder"]
    pub const fn stretch(self) -> Self {
        self.fit(Fit::Stretch)
    }

    /// Fill the parent term, showing the whole image in the center.
    #[must_use = "builder"]
    pub const fn contain(self) -> Self {
        self.fit(Fit::Contain)
    }

    /// Fill the parent term, leaving out edges of the image that don't fit.
    #[must_use = "builder"]
    pub const fn cover(self) -> Self {
        self.fit(Fit::Cover)
    }

    /// Fill the parent term, using the given way to fit the image.
    #[must_use = "builder"]
    pub const fn fit(mut self, fit: Fit) -> Self {
        self.fit = Some(fit);
        self
    }

    /// Set how to compute the colors of the image when it is drawn at a
    /// different size.
    ///
    /// Defaults to [`Scaling::Linear`].
    #[must_use = "builder"]
    pub const fn scaling(mut self, scaling: Scaling) -> Self {
        self.brush.sampler.quality = scaling.to_quality();
        self
    }

    /// Attach a [`Marker`] for this occurrence.
    #[must_use = "builder"]
    pub const fn mark(mut self, marker: Marker<'id>) -> Self {
        self.marker = Some(marker);
        self
    }
}

impl<'id, H, D, E> Term<'id, H, D, E> for Image<'id>
where
    H: Host,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id> + PaintPass<'id>,
    H::Store<'id>: AsMut<LayoutStore<'id>>,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        D: EffectDialect,
    {
        let Self {
            brush,
            fit,
            marker,
            location,
        } = self;
        cx.register(marker, |cx, node| {
            let sizing = fit.map_or(Sizing::Own, |_| Sizing::Fill);
            cx.register_layout(
                node,
                TermInfo::new("image", location, Axes::uniform(sizing)),
            );
            if fit.is_some() {
                let (store, hierarchy, ..) = cx.split_borrow();
                helpers::fill_parent_give(store.as_mut(), hierarchy, node);
            } else {
                let size = aa_size(brush.image.width, brush.image.height)
                    .map(|side| i32::try_from(side).unwrap_or(i32::MAX));
                helpers::bind_take_to_size(cx, node, size, SeedProvenance::Authorative);
            }
            let fit = fit.unwrap_or(Fit::Stretch);
            let paint = ImagePaint {
                brush,
                fit,
                location,
            };
            cx.push_image(Some(node), paint);
        });
    }
}
