//! Linear packing and take-AABB hug for a node's children.

use delegate_match::delegate_match;
use expie_elab::{Hierarchy, NodeId};
use expie_solver::{LinearEq, LinearEqTerm, Max, Seed, SeedProvenance};

use crate::{
    LayoutPass, LayoutVar, helpers,
    primitive::{AaSize, Aabb, Axis, CrossAlign, Extent, Float, Length, LinearDirection},
};

/// Lowering state for packing the children of one node along an axis.
#[derive(derive_more::Debug)]
pub struct LinearPack<'id, 'pass, P> {
    /// Layout pass context.
    cx: &'pass mut P,
    /// Hierarchy for this pass.
    hierarchy: &'pass Hierarchy<'id>,
    /// Owner node whose children are packed.
    node: NodeId<'id>,
    /// Packing axis used for children.
    /// The children are packed along this axis.
    axis: Axis,
    /// Travel direction along the packing axis.
    /// If reversed, so will be the order of children.
    direction: LinearDirection,
    /// Bound gap length, present when the node has two or more children.
    gap: Option<LayoutVar<'id>>,
    /// Placement of each child on the packing cross-axis.
    cross_align: CrossAlign,
}

impl<'id, 'pass, P> LinearPack<'id, 'pass, P>
where
    P: LayoutPass<'id>,
{
    /// Prepares state required for a linear pack of the children of `node`
    /// along an axis.
    ///
    /// When `node` has two or more children, `gap` is bound as a shared
    /// local variable (`pack-gap`) on `node`.
    #[must_use = "constructor"]
    pub fn begin(
        cx: &'pass mut P,
        hierarchy: &'pass Hierarchy<'id>,
        node: NodeId<'id>,
        gap: impl Into<Length<'id>>,
        provenance: SeedProvenance,
    ) -> Self {
        let child_count = hierarchy
            .children_of(node)
            .filter(|&child| cx.is_layout(child))
            .count();
        let gap = bind_shared_gap(cx, node, child_count, gap, provenance);
        Self {
            cx,
            hierarchy,
            node,
            axis: Axis::default(),
            direction: LinearDirection::default(),
            gap,
            cross_align: CrossAlign::default(),
        }
    }

    /// Set the main packing axis used for child placement.
    #[must_use = "builder"]
    pub const fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Set the travel order along the main packing axis.
    #[must_use = "builder"]
    pub const fn direction(mut self, direction: LinearDirection) -> Self {
        self.direction = direction;
        self
    }

    /// Set how each child is placed on the packing cross-axis.
    #[must_use = "builder"]
    pub const fn cross_align(mut self, cross_align: CrossAlign) -> Self {
        self.cross_align = cross_align;
        self
    }

    /// Place the children of the target node, then size `target` AABB from
    /// their take-AABB sizes.
    pub fn apply(mut self, target: Aabb<LayoutVar<'id>>) {
        self.pack();
        self.hug(target);
    }

    /// Place each child along the packing axis in travel order.
    /// Behavior:
    /// 1. The take-AABB start of the first child in travel order is placed at
    ///    the give-AABB origin of the owner node on the packing axis.
    /// 2. Each later child take-AABB start is placed at the take-AABB far edge
    ///    of the previous child plus the bound gap.
    /// 3. Placement on the packing cross-axis is done in accordance with the
    ///    configured [`CrossAlign`] against the owner give-AABB.
    fn pack(&mut self) {
        let n = self.track_node_count();
        if n == 0 {
            return;
        }
        // Place the first child in travel order at the owner give-AABB origin.
        let first = self.track_at(0);
        self.place_first(first);
        // `gap` is bound when the owner has two or more children.
        let Some(gap) = self.gap else {
            return;
        };
        // Place each later child after the previous take-AABB far edge plus
        // gap.
        let mut previous = first;
        for i in 1..n {
            let next = self.track_at(i);
            self.place_after(previous, next, gap);
            previous = next;
        }
    }

    /// Size `target` from the take-AABB sizes of the owner node's children.
    ///
    /// Behavior depends on child count `n`:
    /// - `n > 1`: the length of `target` on the packing axis is the sum of
    ///   child take-AABB lengths on that axis, plus `gap` between neighbors.
    ///   The length of `target` on the packing cross-axis is the largest child
    ///   take-AABB length on that cross-axis.
    /// - `n = 1`: `target` size equals the child take-AABB size.
    /// - `n = 0`: `target` size is zero.
    fn hug(&mut self, target: Aabb<LayoutVar<'id>>) {
        match self.track_node_count() {
            0 => self.hug_empty(target),
            1 => self.hug_single(target, self.track_at(0)),
            _ => self.hug_folded(target),
        }
    }

    /// Place the take-AABB start of the first child in travel order on the
    /// packing axis at the owner give-AABB origin, then place that child on
    /// the packing cross-axis.
    fn place_first(&mut self, child: NodeId<'id>) {
        self.pin_main_start(child);
        self.place_cross_align(child);
    }

    /// Place the take-AABB start of `next` on the packing axis after the
    /// take-AABB far edge of `previous` plus `gap`, then place `next` on the
    /// packing cross-axis.
    fn place_after(&mut self, previous: NodeId<'id>, next: NodeId<'id>, gap: LayoutVar<'id>) {
        self.pin_main_after(previous, next, gap);
        self.place_cross_align(next);
    }

    /// Constrain the take-AABB start of `child` on the packing axis to the
    /// give-AABB origin of the owner node on that axis.
    fn pin_main_start(&mut self, child: NodeId<'id>) {
        let parent = helpers::give_extent(self.node, self.axis);
        let child = helpers::take_extent(child, self.axis);
        let eq = LinearEq::between(child.start, parent.start);
        self.cx.push_constraint(eq);
    }

    /// Constrain the take-AABB start of `next` on the packing axis to the
    /// take-AABB far edge of `previous` on that axis plus `gap`.
    fn pin_main_after(&mut self, previous: NodeId<'id>, next: NodeId<'id>, gap: LayoutVar<'id>) {
        let previous = helpers::take_extent(previous, self.axis);
        let next = helpers::take_extent(next, self.axis);
        let eq = LinearEq::eq_sum(next.start, [previous.start, previous.length, gap]);
        self.cx.push_constraint(eq);
    }

    /// Seed `target` AABB size to zero.
    fn hug_empty(&mut self, target: Aabb<LayoutVar<'id>>) {
        let eqs = target.size.merge(AaSize::uniform(0.), Seed::authorative);
        self.cx.extend_constraints(eqs);
    }

    /// Constrain `target` AABB size to the single child take-AABB size.
    fn hug_single(&mut self, target: Aabb<LayoutVar<'id>>, child: NodeId<'id>) {
        let child_size = LayoutVar::size_take(child);
        let eqs = target.size.merge(child_size, LinearEq::between);
        self.cx.extend_constraints(eqs);
    }

    /// Size `target` for an owner with two or more children.
    ///
    /// The packing-axis length of `target` is the sum of child take-AABB
    /// lengths on that axis, plus `gap` between neighbors. The packing
    /// cross-axis length of `target` is the largest child take-AABB length
    /// on that axis.
    ///
    /// # Panics
    /// Panics when `gap` is unbound.
    fn hug_folded(&mut self, target: Aabb<LayoutVar<'id>>) {
        let gap = self.gap.expect("gap bound for two or more children");
        // Sum child take-AABB lengths on the packing axis, plus gap.
        let main = self.fold_main(gap);
        // Keep the largest child take-AABB length on the packing cross-axis.
        let cross = self.fold_cross();
        self.bind_target_size(target, main, cross);
    }

    /// Fold child take-AABB lengths on the packing axis, inserting `gap`
    /// between neighbors.
    ///
    /// # Panics
    /// Panics when the owner node has no children,
    /// as then [`Self::track_at`] has no child at travel-order index 0.
    fn fold_main(&mut self, gap: LayoutVar<'id>) -> LayoutVar<'id> {
        let n = self.track_node_count();
        // `track_at(0)` panics when the owner node has no children.
        let first = self.track_at(0);
        // Start with the take-AABB size length on the main axis, for the first
        // child.
        let mut main = helpers::take_size_along(first, self.axis);
        // Add each later child take-AABB length plus gap.
        for i in 1..n {
            let child = self.track_at(i);
            let next = self.cx.alloc_local(self.node, "linear-main-hug");
            let eq = LinearEq::eq_sum(
                next,
                [main, gap, helpers::take_size_along(child, self.axis)],
            );
            self.cx.push_constraint(eq);
            main = next;
        }
        main
    }

    /// Fold child take-AABB lengths on the packing cross-axis by taking the
    /// larger length at each step.
    ///
    /// # Panics
    /// Panics when the owner node has no children,
    /// as then [`Self::track_at`] has no child at travel-order index 0.
    fn fold_cross(&mut self) -> LayoutVar<'id> {
        let n = self.track_node_count();
        // `track_at(0)` panics when the owner node has no children.
        let first = self.track_at(0);
        let mut cross = helpers::take_size_along(first, self.axis.cross());
        // Keep the larger take-AABB length on the packing cross-axis.
        for i in 1..n {
            let child = self.track_at(i);
            let next = self.cx.alloc_local(self.node, "linear-cross-max");
            let eq = Max::new(
                next,
                cross,
                helpers::take_size_along(child, self.axis.cross()),
            );
            self.cx.push_constraint(eq);
            cross = next;
        }
        cross
    }

    /// Number of layout children on the owner node.
    fn track_node_count(&self) -> usize {
        self.hierarchy
            .children_of(self.node)
            .filter(|&child| self.cx.is_layout(child))
            .count()
    }

    /// Layout child at travel-order index `i`.
    ///
    /// # Panics
    /// When `i` is outside the `0..self.track_node_count()` range.
    fn track_at(&self, i: usize) -> NodeId<'id> {
        let n = self.track_node_count();
        let index = match self.direction {
            LinearDirection::Forward => i,
            LinearDirection::Backward => n - 1 - i,
        };
        let mut seen = 0;
        let mut layout_child = None;
        // Index among immediate children that participate in layout.
        for child in self.hierarchy.children_of(self.node) {
            if !self.cx.is_layout(child) {
                continue;
            }
            if seen == index {
                layout_child = Some(child);
                break;
            }
            seen += 1;
        }
        layout_child.expect("index bounded by layout child count")
    }

    /// Constrain `target` length on the packing axis to the `main` variable,
    /// and `target` length on the packing cross-axis to the `cross` variable.
    fn bind_target_size(
        &mut self,
        target: Aabb<LayoutVar<'id>>,
        main: LayoutVar<'id>,
        cross: LayoutVar<'id>,
    ) {
        let target_size = target.size.into_axes();
        self.cx.extend_constraints([
            LinearEq::between(self.axis.of(target_size), main),
            LinearEq::between(self.axis.cross().of(target_size), cross),
        ]);
    }

    /// Constrain the take-AABB of `child` on the packing cross-axis against
    /// the owner give-AABB on that axis.
    fn place_cross_align(&mut self, child: NodeId<'id>) {
        let parent = helpers::give_extent(self.node, self.axis.cross());
        let child = helpers::take_extent(child, self.axis.cross());
        delegate_match!(match self.cross_align {
            CrossAlign::{
                Start: cross_start,
                Center: cross_center,
                End: cross_end,
            } => self.cx.push_constraint($assoc_ts(child, parent)),
            CrossAlign::Stretch => self.cx.extend_constraints(cross_stretch(child, parent)),
        })
    }
}

/// Bind `gap` on `node` as `pack-gap` local variable when `child_count >= 2`.
fn bind_shared_gap<'id>(
    cx: &mut impl LayoutPass<'id>,
    node: NodeId<'id>,
    child_count: usize,
    gap: impl Into<Length<'id>>,
    provenance: SeedProvenance,
) -> Option<LayoutVar<'id>> {
    (child_count >= 2).then(|| {
        let gap_var = cx.alloc_local(node, "pack-gap");
        helpers::bind_length(cx, gap, gap_var, provenance);
        gap_var
    })
}

/// Constrain the child take-AABB start on the packing cross-axis to match the
/// owner give-AABB start on that axis.
fn cross_start<'id>(
    child: Extent<LayoutVar<'id>>,
    parent: Extent<LayoutVar<'id>>,
) -> LinearEq<LayoutVar<'id>, Float> {
    LinearEq::between(child.start, parent.start)
}

/// Constrain the child take-AABB to be centered on the owner give-AABB length
/// on the packing cross-axis.
fn cross_center<'id>(
    child: Extent<LayoutVar<'id>>,
    parent: Extent<LayoutVar<'id>>,
) -> LinearEq<LayoutVar<'id>, Float> {
    LinearEq::zero_with([
        LinearEqTerm::new(child.start),
        LinearEqTerm::scaled(child.length, 0.5),
        -LinearEqTerm::new(parent.start),
        -LinearEqTerm::scaled(parent.length, 0.5),
    ])
}

/// Constrain the child take-AABB far edge on the packing cross-axis to match
/// the owner give-AABB far edge on that axis.
fn cross_end<'id>(
    child: Extent<LayoutVar<'id>>,
    parent: Extent<LayoutVar<'id>>,
) -> LinearEq<LayoutVar<'id>, Float> {
    LinearEq::zero_with([
        LinearEqTerm::new(child.start),
        LinearEqTerm::new(child.length),
        -LinearEqTerm::new(parent.start),
        -LinearEqTerm::new(parent.length),
    ])
}

/// Constrain the child take-AABB start and length on the packing cross-axis to
/// match the owner give-AABB extent on that axis.
fn cross_stretch<'id>(
    child: Extent<LayoutVar<'id>>,
    parent: Extent<LayoutVar<'id>>,
) -> [LinearEq<LayoutVar<'id>, Float>; 2] {
    [
        LinearEq::between(child.start, parent.start),
        LinearEq::between(child.length, parent.length),
    ]
}
