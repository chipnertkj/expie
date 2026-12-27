//! Hug a target AABB to the take-AABBs of a node's children.

use std::task::Poll;

use expie_elab::{Hierarchy, NodeId, primitive::ArityOrTarget};
use expie_solver::{LinearEq, Seed, SeedProvenance};

use crate::{
    LayoutPass, LayoutVar,
    error::JobError,
    helpers,
    job::{self, JobCx, LayoutJob},
    primitive::{AaSize, Aabb, Float},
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
    /// Create a job that hugs `target` to the layout children of `node`.
    #[must_use = "constructor"]
    pub const fn new(node: NodeId<'id>, target: Aabb<LayoutVar<'id>>) -> Self {
        Self { node, target }
    }
}

impl<'id> LayoutJob<'id> for HugChildrenJob<'id> {
    fn poll(&mut self, cx: &mut JobCx<'id, '_>) -> Result<Poll<()>, JobError> {
        let poll = attempt_hug_takes(cx, self.node)
            .map(|hugged| cx.extend_seeds(self.target.zip(hugged), SeedProvenance::Computed));
        job::transpose_poll_result(poll)
    }
}

/// Attempt to compute an AABB that hugs every layout child's take-AABB.
///
/// Returns [`Poll::Pending`] if the take-AABB of any layout child is not known
/// yet.
fn attempt_hug_takes<'id>(cx: &JobCx<'id, '_>, node: NodeId<'id>) -> Poll<Aabb<Float>> {
    let mut hugged = None;
    // Walk immediate children in allocation order.
    for n in 0..cx.children_len(node) {
        let child = cx.child_at(node, n).expect("bounded by children_len");
        // Skip children that did not register layout participation.
        if !cx.is_layout(child) {
            continue;
        }
        // Query this layout child's take-AABB.
        let Poll::Ready(next) = cx.query_aabb(LayoutVar::aabb_take(child)) else {
            return Poll::Pending;
        };
        // The first layout child initializes `hugged`. Each later layout child
        // extends it.
        hugged = Some(hugged.map_or(next, |acc| helpers::extend_aabb(acc, next)));
    }
    // If none of the immediate children participate in layout, return a
    // zero-sized AABB.
    Poll::Ready(hugged.unwrap_or_else(Aabb::zero))
}

/// Size `target` to hug the take-AABBs of `node`'s layout children.
///
/// Behavior depends on layout child arity `n`:
/// - `n = 0`: seeds `target` size to zero.
/// - `n = 1`: constrains equality between child take-AABB and target sizes.
/// - `n > 1`: enqueues a [`HugChildrenJob`].
pub fn hug_children<'id>(
    cx: &mut impl LayoutPass<'id>,
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
    target: Aabb<LayoutVar<'id>>,
) {
    match helpers::layout_child_targets(cx, hierarchy, node) {
        ArityOrTarget::Zero => {
            let eqs = target.size.merge(AaSize::uniform(0.), Seed::authorative);
            cx.extend_constraints(eqs);
        }
        ArityOrTarget::One(child) => {
            let child_take_size = LayoutVar::size_take(child);
            let eqs = target.size.merge(child_take_size, LinearEq::between);
            cx.extend_constraints(eqs);
        }
        ArityOrTarget::Many => cx.push_job(HugChildrenJob::new(node, target)),
    }
}
