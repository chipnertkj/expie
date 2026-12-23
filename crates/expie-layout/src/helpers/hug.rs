//! Hug a target AABB to the take-AABBs of a node's children.

use std::{ops::Add, task::Poll};

use expie_elab::{Hierarchy, NodeId};
use expie_solver::{LinearEq, Seed, SeedProvenance};

use crate::{
    JobCx, LayoutPass, LayoutVar, Rule,
    error::JobError,
    primitive::{AaSize, Aabb, Float},
    store::LayoutJob,
};

/// Deferred hug of `target` to the take-AABBs of `node`'s layout children.
///
/// Enqueue only when there are two or more layout children.
/// Single-child and empty cases are handled by [`hug_children`] at lower time.
#[derive(Debug)]
pub struct HugChildrenJob<'id> {
    /// Node whose children supply take-AABB sources.
    pub node: NodeId<'id>,
    /// AABB variables to seed with the hugged result.
    pub target: Aabb<LayoutVar<'id>>,
}

impl<'id> HugChildrenJob<'id> {
    /// Create a job that hugs `target` to the children of `node`.
    #[must_use = "constructor"]
    pub const fn new(node: NodeId<'id>, target: Aabb<LayoutVar<'id>>) -> Self {
        Self { node, target }
    }
}

impl<'id> LayoutJob<'id> for HugChildrenJob<'id> {
    fn poll(&mut self, cx: &mut JobCx<'id, '_>) -> Result<Poll<()>, JobError> {
        if let Poll::Ready(hugged) = hug_takes(cx, self.node) {
            cx.seed_aabb(self.target, hugged, SeedProvenance::Computed)?;
            Ok(Poll::Ready(()))
        } else {
            Ok(Poll::Pending)
        }
    }
}

/// Attempt to compute an AABB that hugs every layout child's take-AABB.
///
/// Returns [`Poll::Pending`] if any child's take-AABBs aren't known yet.
fn hug_takes<'id>(cx: &mut JobCx<'id, '_>, node: NodeId<'id>) -> Poll<Aabb<Float>> {
    let mut hugged = None;
    // Walk immediate children in allocation order.
    for n in 0..cx.children_len(node) {
        let child = cx.child_at(node, n).expect("bounded by children_len");
        // Skip children that did not register layout participation.
        if !cx.is_layout(child) {
            continue;
        }
        // Query this layout child's take-AABB.
        let Poll::Ready(next) = take_aabb(cx, child) else {
            return Poll::Pending;
        };
        // The first layout child initializes `hugged`. Each later layout child
        // extends it.
        hugged = Some(hugged.map_or(next, |acc| extend_hug(acc, next)));
    }
    // If none of the immediate children participate in layout, return a
    // zero-sized AABB.
    Poll::Ready(hugged.unwrap_or_else(Aabb::zero))
}

/// Query a child's take-AABB.
///
/// If not found, watch for the AABB variables to be known and return
/// [`Poll::Pending`].
fn take_aabb<'id>(cx: &mut JobCx<'id, '_>, child: NodeId<'id>) -> Poll<Aabb<Float>> {
    let take = LayoutVar::aabb_take(child);
    cx.get_aabb(take).map_or_else(
        || {
            cx.watch_aabb(take);
            Poll::Pending
        },
        Poll::Ready,
    )
}

/// Grow `acc` AABB's area so it also covers the `next` AABB.
fn extend_hug(acc: Aabb<Float>, next: Aabb<Float>) -> Aabb<Float> {
    let origin = acc.origin.merge(next.origin, Float::min);
    let far_acc = acc.size.merge(acc.origin.into_axes(), Add::add);
    let far_next = next.size.merge(next.origin.into_axes(), Add::add);
    let far = far_acc.merge(far_next, Float::max);
    let size = far - origin.into_axes();
    Aabb::from_parts(origin, size)
}

/// Size `target` to hug the take-AABBs of `node`'s layout children.
///
/// Behavior depends on layout child count `n`:
/// - `n > 1`: enqueues a [`HugChildrenJob`].
/// - `n = 1`: simply emits equality constraints between AABBs.
/// - `n = 0`: seeds `target` size to zero.
pub fn hug_children<'id>(
    cx: &mut impl LayoutPass<'id>,
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
    target: Aabb<LayoutVar<'id>>,
) {
    let mut first = None;
    let mut layout_count = 0;
    // Count immediate layout children, keeping the first one for the
    // single-child case.
    for child in hierarchy.children_of(node) {
        // Skip immediate children that did not register layout participation.
        if !cx.is_layout(child) {
            continue;
        }
        layout_count += 1;
        if first.is_none() {
            first = Some(child);
        }
        if layout_count > 1 {
            break;
        }
    }
    cx.with_rule(node, Rule::Hug, |cx| match (layout_count, first) {
        (0, _) => {
            let eqs = target.size.merge(AaSize::uniform(0.), Seed::authorative);
            cx.extend_constraints(eqs);
        }
        (1, Some(child)) => {
            let child_size = LayoutVar::size_take(child);
            cx.extend_constraints(target.size.merge(child_size, LinearEq::between));
        }
        _ => cx.push_job(HugChildrenJob::new(node, target)),
    });
}
