//! State accumulation for the layout [`Pass`].
//!
//! [`Pass`]: expie_elab::Pass

use std::collections::HashMap;

use expie_elab::{EffectDialect, Host, NodeId, PassCx};
use expie_solver::SeedProvenance;

use crate::{
    Float,
    geom::{AaOffset, AaSize, Aabb},
};

/// Known length in a [`System`].
///
/// [`System`]: expie_solver::System
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KnownLength {
    /// The known value.
    pub value: Float,
    /// The provenance of the known value.
    ///
    /// See [`SeedProvenance`].
    pub provenance: SeedProvenance,
}

/// Mutable state for the layout [`Pass`].
///
/// During a pass, layout [`Term`]s contribute information to the pass's state,
/// which is used by [`LayoutHost`] to compute the final node [`Layout`].
///
/// [`Term`]: expie_elab::Term
/// [`LayoutHost`]: crate::host::LayoutHost
/// [`Layout`]: crate::geom::Layout
#[derive(Debug, Clone, Default)]
pub struct LayoutStore<'id> {
    /// Self-reported known bounding boxes for nodes.
    known: HashMap<NodeId<'id>, Aabb<Option<KnownLength>>>,
}

impl<'id> LayoutStore<'id> {
    /// Get a mutable reference to the known bounding box for a node.
    fn known_mut(&mut self, node: NodeId<'id>) -> &mut Aabb<Option<KnownLength>> {
        self.known.entry(node).or_default()
    }
}

impl<'id> IntoIterator for LayoutStore<'id> {
    type Item = (NodeId<'id>, Aabb<Option<KnownLength>>);
    type IntoIter = std::collections::hash_map::IntoIter<NodeId<'id>, Aabb<Option<KnownLength>>>;
    fn into_iter(self) -> Self::IntoIter {
        self.known.into_iter()
    }
}

/// Implement [`AsRef<Self>`] for [`LayoutPass`] usage.
impl AsRef<Self> for LayoutStore<'_> {
    fn as_ref(&self) -> &Self {
        self
    }
}

/// Implement [`AsMut<Self>`] for [`LayoutPass`] usage.
impl AsMut<Self> for LayoutStore<'_> {
    fn as_mut(&mut self) -> &mut Self {
        self
    }
}

/// Error type for attempting to bind a new value when a known bounding box was
/// already recorded for a node.
#[derive(Debug, Clone, Copy)]
pub struct KnownError<'id> {
    /// The node that the error occurred for.
    pub node: NodeId<'id>,
    /// The bounding box already recorded for the node.
    pub current: Aabb<Option<KnownLength>>,
}

/// Declare methods for recording known values.
macro_rules! declare_record_known {
    {$(
        $method:ident($arg:ident: $ty:ty) => $doctext:literal
    )+} => {$(
        #[doc = "Record a known "]
        #[doc = $doctext]
        #[doc = " of a node."]
        ///
        /// # Errors
        /// - [`KnownError`] if a known value was already recorded for the node.
        fn $method(&mut self, node: NodeId<'id>, $arg: $ty, provenance: SeedProvenance)
        -> Result<(), KnownError<'id>>;
    )+};
}

/// Extension trait for [`PassCx`] for elaborating layout constraints.
pub trait LayoutPass<'id> {
    declare_record_known! {
        record_hpos(hpos: Float) => "horizontal position"
        record_vpos(vpos: Float) => "vertical position"
        record_hsize(hsize: Float) => "horizontal size"
        record_vsize(vsize: Float) => "vertical size"
        record_pos(pos: AaOffset<Float>) => "position"
        record_size(size: AaSize<Float>) => "size"
        record_bbox(bbox: Aabb<Float>) => "bounding box"
    }
}

/// Bind a value to a slot, returning an error if the slot is already bound.
fn bind<T>(slot: &mut Option<T>, value: T) -> Result<(), ()> {
    match slot {
        None => {
            *slot = Some(value);
            Ok(())
        }
        Some(_) => Err(()),
    }
}

/// Expand [`LayoutPass`] methods that bind known slots in a single map entry.
macro_rules! impl_record_known {
    ($(
        $method:ident($arg:ident: $ty:ty) => {
            $($($dst:ident).+ => $($src:ident).+),+ $(,)?
        }
    )+) => {$(
        fn $method(&mut self, node: NodeId<'id>,$arg: $ty, provenance: SeedProvenance)
        -> Result<(), KnownError<'id>>
        {
            let known = self.store_mut().as_mut().known_mut(node);
            impl_record_known!(@bind known, provenance; $($($dst).+ => $($src).+),+)
                .map_err(|()| KnownError { node, current: *known })
        }
    )+};
    // Expand multiple into `bind` + `and_then`.
    (@bind $known:ident, $provenance:expr; $($dst:ident).+ => $($src:ident).+ $(, $($rest:tt)*)?) => {
        bind(&mut $known.$($dst).+, KnownLength { value: $($src).+, provenance: $provenance })
            $(.and_then(|()| impl_record_known!(@bind $known, $provenance; $($rest)*)))?
    };
}

impl<'id, H, D, E> LayoutPass<'id> for PassCx<'id, '_, '_, H, D, E>
where
    H: Host,
    D: EffectDialect,
    for<'a> <H as Host>::Store<'id>: AsMut<&'a mut LayoutStore<'id>>,
{
    impl_record_known! {
        record_hpos(hpos: Float) => { origin.horizontal => hpos }
        record_vpos(vpos: Float) => { origin.vertical => vpos }
        record_hsize(hsize: Float) => { size.horizontal => hsize }
        record_vsize(vsize: Float) => { size.vertical => vsize }
        record_pos(pos: AaOffset<Float>) => {
            origin.horizontal => pos.horizontal,
            origin.vertical => pos.vertical,
        }
        record_size(size: AaSize<Float>) => {
            size.horizontal => size.horizontal,
            size.vertical => size.vertical,
        }
        record_bbox(bbox: Aabb<Float>) => {
            origin.horizontal => bbox.origin.horizontal,
            origin.vertical => bbox.origin.vertical,
            size.horizontal => bbox.size.horizontal,
            size.vertical => bbox.size.vertical,
        }
    }
}
