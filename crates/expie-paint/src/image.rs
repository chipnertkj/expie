//! Painted images.

use std::panic::Location;

use crate::{
    kurbo::{Affine, Rect, Size, Vec2},
    peniko::{ImageBrush, ImageQuality},
};

/// How to fit an image into an area with a different shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// Change the proportions of the image to cover exactly the area.
    Stretch,
    /// Show the whole image as large as possible, centered in the area.
    Contain,
    /// Cover the whole area, leaving out edges of the image that are outside of
    /// it.
    Cover,
}

/// How to compute the colors of an image drawn at a different size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scaling {
    /// Use the closest pixel, which keeps the edges of enlarged pixels sharp.
    Nearest,
    /// Blend the 4 closest pixels.
    Linear,
    /// Blend the 16 closest pixels, which is smoother but slower.
    Cubic,
}

impl Scaling {
    /// Get the matching setting of an [`ImageBrush`].
    #[must_use = "conversion"]
    pub(crate) const fn to_quality(self) -> ImageQuality {
        match self {
            Self::Nearest => ImageQuality::Low,
            Self::Linear => ImageQuality::Medium,
            Self::Cubic => ImageQuality::High,
        }
    }
}

/// An image placed in the area of the layout term.
#[derive(Debug, Clone)]
pub struct ImagePaint {
    /// The image to draw.
    pub brush: ImageBrush,
    /// How to fit the image into the area.
    pub fit: Fit,
    /// Source location to report in errors.
    pub location: &'static Location<'static>,
}

impl ImagePaint {
    /// Get the part of `area` to draw, and the transform that places the image
    /// in it.
    ///
    /// Returns [`None`] if there is nothing to draw.
    pub(crate) fn place(&self, area: Rect) -> Option<(Rect, Affine)> {
        let image = &self.brush.image;
        let size = Size::new(image.width.into(), image.height.into());
        if size.is_zero_area() || area.is_zero_area() {
            return None;
        }
        let scale = Vec2::new(area.width() / size.width, area.height() / size.height);
        let scale = match self.fit {
            Fit::Stretch => scale,
            Fit::Contain => Vec2::splat(scale.x.min(scale.y)),
            Fit::Cover => Vec2::splat(scale.x.max(scale.y)),
        };
        let size = Size::new(size.width * scale.x, size.height * scale.y);
        let placed = Rect::from_center_size(area.center(), size);
        let transform =
            Affine::scale_non_uniform(scale.x, scale.y).then_translate(placed.origin().to_vec2());
        Some((placed.intersect(area), transform))
    }
}
