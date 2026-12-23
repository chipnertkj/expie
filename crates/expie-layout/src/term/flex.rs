//! Weighted linear packing layout container [`Term`].

use std::panic::Location;

use expie_elab::{EffectDialect, Hierarchy, Host, Marker, NodeId, PassCx, Place, StableId, Term};
use expie_solver::{LinearEq, LinearEqTerm, Max, Seed, SeedProvenance};

use crate::{
    LayoutPass, LayoutStore, LayoutVar, Rule, Sizing, TermInfo, helpers,
    primitive::{
        Axes, Axis, CrossAlign, Float, IntoLength as _, LinearDirection, horizontal, vertical,
    },
};

/// Weighted linear packing layout container [`Term`].
#[derive(Debug)]
pub struct Flex<'id> {
    /// Identity marker for this occurrence.
    pub marker: Option<Marker<'id>>,
    /// Main packing axis along which tracks are packed.
    pub axis: Axis,
    /// Travel direction along the main axis, [`Self::axis`].
    pub direction: LinearDirection,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
}

/// Build a [`Flex`] with [`forward`] travel along `main`.
///
/// # Flex
/// A layout [`Term`] that packs tracks along its packing axis. A *track* is
/// just a layout node created by each call to [`FlexCx::fit`],
/// [`FlexCx::grow`], or [`FlexCx::grow_by`].
///
/// Flex packs the track's take-AABBs. The term passed to each of the above
/// calls is lowered under its corresponding track and can use its give-AABB.
///
/// The line of code that adds a track is a part of its [`Place`], so tracks
/// keep their identity when others are added or removed. Tracks added by the
/// same line, for example in a loop, are told apart by their order.
///
/// Fit-type tracks take the largest take-AABB length of their children along
/// the packing axis (fit track hugs children on packing axis).
/// Grow tracks divide the remaining length in proportion to their weights.
/// If the fit tracks exceed the available length, they keep their sizes and
/// grow tracks take zero length on the packing axis.
///
/// Both the take- and give-AABB of flex fill its parent's give-AABB. Tracks are
/// packed with zero gap and stretch to the give-AABB length on the cross-axis.
///
/// A flex may be supplied with a [`Marker`] (via [`Flex::mark`]) for
/// identification while constructing a term tree.
///
/// [`forward`]: crate::primitive::forward
#[must_use = "constructor"]
#[track_caller]
pub const fn flex<'id>(main: Axis) -> Flex<'id> {
    Flex {
        marker: None,
        location: Location::caller(),
        axis: main,
        direction: LinearDirection::Forward,
    }
}

impl<'id> Flex<'id> {
    /// Build a [`Flex`] that packs tracks along the horizontal axis.
    ///
    /// See [`flex`] for more details.
    #[must_use = "constructor"]
    #[track_caller]
    pub const fn horizontal() -> Self {
        flex(horizontal())
    }

    /// Build a [`Flex`] that packs tracks along the vertical axis.
    ///
    /// See [`flex`] for more details.
    #[must_use = "constructor"]
    #[track_caller]
    pub const fn vertical() -> Self {
        flex(vertical())
    }

    /// Attach a [`Marker`] for this occurrence.
    #[must_use = "builder"]
    pub const fn mark(mut self, marker: Marker<'id>) -> Self {
        self.marker = Some(marker);
        self
    }

    /// Set the travel direction along the main packing axis.
    #[must_use = "builder"]
    pub const fn direction(mut self, direction: LinearDirection) -> Self {
        self.direction = direction;
        self
    }

    /// Attach a callback that adds [tracks](flex) during lowering.
    ///
    /// # Examples
    ///
    /// ```
    /// # use expie_elab::{NoEffects, trait_prelude::*};
    /// use expie_layout::{LayoutHost, term_prelude::*};
    ///
    /// # LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
    /// #     pass.cx(&mut effects, |mut cx| {
    /// let row = Flex::horizontal().items(|items| {
    ///     items.fit(frame(40, 20));
    ///     items.grow(align());
    ///     items.grow_by(2., align());
    /// });
    /// frame(240, 120).child(row).lower(&mut cx);
    /// #     });
    /// #     pass.finalize(effects).expect("layout");
    /// # });
    /// ```
    #[must_use = "builder"]
    pub fn items<H, D, E>(
        self,
        children: impl FnOnce(&mut FlexCx<'_, 'id, '_, '_, H, D, E>),
    ) -> impl Term<'id, H, D, E>
    where
        H: Host,
        D: EffectDialect,
        for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id>,
        H::Store<'id>: AsMut<LayoutStore<'id>>,
    {
        let flex = self;
        FlexTerm { flex, children }
    }
}

/// A flex with an additional callback that lowers its children.
struct FlexTerm<'id, F> {
    /// Axis, direction, and identity of the container.
    flex: Flex<'id>,
    /// Adds children to the container during lowering.
    children: F,
}

impl<'id, H, D, E> Term<'id, H, D, E> for Flex<'id>
where
    H: Host,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id>,
    H::Store<'id>: AsMut<LayoutStore<'id>>,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        D: EffectDialect,
    {
        self.items(|_| {}).lower(cx);
    }
}

impl<'id, H, D, E, F> Term<'id, H, D, E> for FlexTerm<'id, F>
where
    H: Host,
    D: EffectDialect,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id>,
    H::Store<'id>: AsMut<LayoutStore<'id>>,
    F: FnOnce(&mut FlexCx<'_, 'id, '_, '_, H, D, E>),
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        D: EffectDialect,
    {
        let axis = self.flex.axis;
        let info = TermInfo::new("flex", self.flex.location, Axes::uniform(Sizing::Fill));
        cx.register(self.flex.marker, |cx, node| {
            cx.register_layout(node, info);
            let (store, hierarchy, ..) = cx.split_borrow();
            helpers::fill_parent_give(store.as_mut(), hierarchy, node);
            helpers::bind_give_to_take(cx, node);
            // Create a lowering context wrapper for the children.
            let mut items = FlexCx {
                cx,
                axis,
                balance: FlexBalance::default(),
                calls: Vec::new(),
            };
            // Apply the children callback to the flex context.
            (self.children)(&mut items);
            items.constrain(node);
            // Pack the tracks in the container.
            let (store, hierarchy, ..) = cx.split_borrow();
            let _ = helpers::LinearPack::begin(
                store.as_mut(),
                hierarchy,
                node,
                0.px(),
                SeedProvenance::Authorative,
            )
            .axis(axis)
            .direction(self.flex.direction)
            .cross_align(CrossAlign::Stretch)
            .pack();
        });
    }
}

/// Lowering context for the tracks of a [`Flex`].
#[derive(derive_more::Debug)]
pub struct FlexCx<'cx, 'id, 'host, 'pass, H: Host, D: EffectDialect, E> {
    /// Pass context scoped to the container.
    #[debug("PassCx")]
    cx: &'cx mut PassCx<'id, 'host, 'pass, H, D, E>,
    /// Axis along which tracks divide space.
    axis: Axis,
    /// Main-axis sizes and weights collected as tracks are lowered.
    balance: FlexBalance<'id>,
    /// Number of tracks added by each line of code, using the identity of the
    /// line within the container.
    calls: Vec<(StableId, usize)>,
}

impl<'id, H, D, E> FlexCx<'_, 'id, '_, '_, H, D, E>
where
    H: Host,
    D: EffectDialect,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id>,
    H::Store<'id>: AsMut<LayoutStore<'id>>,
{
    /// Forward to [`FlexBalance::constrain`] with current pass context.
    fn constrain(self, node: NodeId<'id>) {
        let Self {
            cx, axis, balance, ..
        } = self;
        cx.with_rule(node, Rule::Balance, |cx| balance.constrain(cx, node, axis));
    }

    /// Add a track sized to the largest child take-AABB length along the
    /// packing axis.
    ///
    /// Pin the origins of the layout children to the track's give-AABB
    /// origin. Use [`Self::grow`] for a child sized from its parent's
    /// give-AABB.
    #[track_caller]
    pub fn fit(&mut self, child: impl Term<'id, H, D, E>) {
        self.add_track(child, None);
    }

    /// Add a growing track with weight `1`.
    #[track_caller]
    pub fn grow(&mut self, child: impl Term<'id, H, D, E>) {
        self.grow_by(1., child);
    }

    /// Add a track that takes a weighted share of the remaining length along
    /// the packing axis.
    ///
    /// A nonpositive or nonfinite weight uses [`Self::fit`] sizing.
    /// Tracks without layout children take zero length on the packing axis.
    #[track_caller]
    pub fn grow_by(&mut self, weight: Float, child: impl Term<'id, H, D, E>) {
        let weight = (weight.is_finite() && weight > 0.).then_some(weight);
        self.add_track(child, weight);
    }

    /// Get the place of the next track added by the code at `location`.
    ///
    /// Tracks added by the same code are told apart by their order.
    fn next_place(&mut self, location: &Location<'_>) -> Place {
        let place = self.cx.place().keyed(location);
        // PERF: Searching backwards finds the line right away when a loop adds
        // many tracks.
        let mut calls = self.calls.iter_mut().rev();
        let index = if let Some((_, count)) = calls.find(|(line, _)| *line == place.id()) {
            std::mem::replace(count, *count + 1)
        } else {
            self.calls.push((place.id(), 1));
            0
        };
        place.item(index, 0)
    }

    /// Register the track before lowering its child term so the child can
    /// bind to the track's give-AABB.
    #[track_caller]
    fn add_track(&mut self, child: impl Term<'id, H, D, E>, weight: Option<Float>) {
        let axis = self.axis;
        let mut sizing = Axes::uniform(Sizing::Own);
        let name = if weight.is_some() {
            "grow track"
        } else {
            // Fit tracks hug their children, but only on the packing axis.
            *axis.mut_of(&mut sizing) = Sizing::Hug;
            "fit track"
        };
        let info = TermInfo::new(name, Location::caller(), sizing);
        let place = self.next_place(Location::caller());
        let previous = self.cx.replace_place(place);
        self.cx.register(None, |cx, track| {
            cx.register_layout(track, info);
            child.lower(cx);
            let (store, hierarchy, ..) = cx.split_borrow();
            let store = store.as_mut();
            helpers::bind_give_to_take(store, track);
            helpers::pin_children_to_give(store, hierarchy, track);
            match weight {
                Some(weight) => store.with_rule(track, Rule::Size, |store| {
                    self.balance
                        .grow_track(store, hierarchy, track, axis, weight);
                }),
                None => store.with_rule(track, Rule::Hug, |store| {
                    self.balance.fit_track(store, hierarchy, track, axis);
                }),
            }
        });
        self.cx.replace_place(previous);
    }
}

/// Distributes the space left after fitting the content-sized tracks.
#[derive(Debug, Default)]
struct FlexBalance<'id> {
    /// Reused as the balance equation's term buffer.
    /// - Fit entries have a coefficient of `-1`.
    /// - Grow entries hold their positive weight.
    eq_terms: Vec<LinearEqTerm<LayoutVar<'id>, Float>>,
    /// Weight sum, widened from [`Float`] to keep finite weights from
    /// overflowing.
    total_weight: f64,
}

impl<'id> FlexBalance<'id> {
    /// Constrain a fit track to its largest child and record its size.
    fn fit_track(
        &mut self,
        cx: &mut impl LayoutPass<'id>,
        hierarchy: &Hierarchy<'id>,
        track: NodeId<'id>,
        axis: Axis,
    ) {
        let size = helpers::take_size_along(track, axis);
        let Some(content_size) = helpers::max_child_take_size(cx, hierarchy, track, axis) else {
            cx.push_constraint(Seed::zero(size));
            return;
        };
        cx.push_constraint(LinearEq::between(size, content_size));
        // Fit sizes are subtracted before distributing the remaining length.
        self.eq_terms.push(-LinearEqTerm::new(size));
    }

    /// Record the weight of a grow track with layout content.
    fn grow_track(
        &mut self,
        cx: &mut impl LayoutPass<'id>,
        hierarchy: &Hierarchy<'id>,
        track: NodeId<'id>,
        axis: Axis,
        weight: Float,
    ) {
        let size = helpers::take_size_along(track, axis);
        let any_layout = hierarchy
            .children_of(track)
            .any(|child| cx.is_layout(child));
        if any_layout {
            self.eq_terms.push(LinearEqTerm::scaled(size, weight));
            self.total_weight += f64::from(weight);
        } else {
            cx.push_constraint(Seed::zero(size));
        }
    }

    /// Constrain each growing size to its share of the remaining length,
    /// clamped to zero when the fit tracks overflow.
    fn constrain(self, cx: &mut impl LayoutPass<'id>, node: NodeId<'id>, axis: Axis) {
        // Destructure since we consume.
        let Self {
            mut eq_terms,
            total_weight,
        } = self;
        // No information was provided so we'll just have to ignore.
        if total_weight == 0. {
            return;
        }
        // Fit tracks can overflow the container. Distribute only nonnegative
        // space to the grow tracks.
        let remaining = cx.alloc_local(node, "flex-remaining");
        let leftover = cx.alloc_local(node, "flex-leftover");
        let zero = cx.alloc_local(node, "flex-zero");
        cx.push_constraint(Seed::zero(zero));
        cx.push_constraint(Max::new(leftover, remaining, zero));
        eq_terms.retain(|term| {
            if term.coeff < 0. {
                return true;
            }
            #[expect(
                clippy::cast_possible_truncation,
                reason = "downcale to layout precision"
            )]
            let share = (f64::from(term.coeff) / total_weight) as Float;
            let eq = LinearEq::eq_scaled(term.target, leftover, share);
            cx.push_constraint(eq);
            false
        });
        // The fit sizes and the signed remainder sum to the container size.
        eq_terms.extend([
            -LinearEqTerm::new(remaining),
            LinearEqTerm::new(helpers::give_size_along(node, axis)),
        ]);
        cx.push_constraint(LinearEq::zero_with(eq_terms));
    }
}
