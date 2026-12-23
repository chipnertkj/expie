//! A context for mutating a [`Pass`] under a specific node.

use crate::{
    Effects, Hierarchy, Host, Marker, MarkerRef, NodeId, Pass, Place, StableId,
    effect::EffectDialect,
};

/// A view of [`Pass`], targetting an existing node in the hierarchy.
///
/// [`Self::target_node`] is [`None`] if the current node is a *root node* (i.e.
/// does not have a parent).
/// The only time this is true is if this context is "fresh", i.e. just newly
/// created via [`Pass::cx`].
///
/// The pass context additionally provides `push` / `extend` access to the
/// [`Effects`] associated with the [`scope`] call.
///
/// [`scope`]: crate::HostScope::scope
#[derive(derive_more::Debug)]
pub struct PassCx<'id, 'host, 'pass, H: Host, D: EffectDialect, E> {
    /// A view of the [`Pass`] this context enables mutation of.
    pass: &'pass mut Pass<'id, 'host, H>,
    /// The node under which the next entity will be registered.
    target_node: Option<NodeId<'id>>,
    /// Mutable view over the [`Effects`] associated with the scope.
    effects: &'pass mut Effects<D, E>,
    /// Whether slotting is currently enabled on this context.
    /// See [`PassCx::slotted`] for more information.
    slotting: bool,
    /// The place where the next entity will be registered.
    place: Place,
}

impl<'id, 'host, 'pass, H: Host, D: EffectDialect, E> PassCx<'id, 'host, 'pass, H, D, E> {
    /// Create a new [`PassCx`] for a fresh [`Pass`], with the `target_node`
    /// field set to [`None`].
    ///
    /// The caller must provide a mutable reference to a newly created
    /// [`Effects`] collection.
    ///
    /// Calling [`Self::register`] on a fresh context will register the new node
    /// as a *root node* (one without a parent).
    pub(in crate::pass) const fn new(
        pass: &'pass mut Pass<'id, 'host, H>,
        effects: &'pass mut Effects<D, E>,
    ) -> Self {
        Self {
            pass,
            target_node: None,
            effects,
            slotting: false,
            place: Place::MAIN_ROOT,
        }
    }

    /// Register a new entity under the current `target_node`.
    ///
    /// If the `marker` is [`Some`], the node will be [marked] with the given
    /// [`Marker`]. In either case, this method registers a new [`NodeId`].
    ///
    /// [marked]: crate::Hierarchy::push_node_marked
    ///
    /// If [`Self::target_node`] is [`Some`], the new node will be registered
    /// under it (as a child).
    ///
    /// This method takes a function `f`. It receives a newly constructed
    /// [`PassCx`], which reborrows the original context's pass for the duration
    /// of the function call, with the `target_node` of the new context set
    /// to the newly registered node. That context is never slotted, so slotting
    /// affects only direct registrations on the context it was enabled on.
    /// `f` additionally receives the newly registered node's [`NodeId`] for
    /// convenience. You may discard it if it's of no use – descendants may
    /// still call [`Self::target_node`] to get it.
    ///
    /// Inside [`Self::slotted`], the node is instead registered under a fresh
    /// unmarked *slot* node, which is itself registered under the target node.
    /// The the new context provided to the child targets the new node as usual.
    pub fn register<T, F>(&mut self, marker: Option<Marker<'id>>, f: F) -> T
    where
        F: for<'rb> FnOnce(&mut PassCx<'id, 'host, 'rb, H, D, E>, NodeId<'id>) -> T,
    {
        let hierarchy = &mut self.pass.hierarchy;
        // In a slotted scope, interpose an unmarked slot between the target
        // node and the new node.
        let parent = if self.slotting {
            Some(hierarchy.push_node(self.target_node))
        } else {
            self.target_node
        };
        // Register and optionally mark a new node.
        // The node will be positioned under `parent`.
        let id = if let Some(marker) = marker {
            hierarchy.push_node_marked(parent, marker)
        } else {
            hierarchy.push_node(parent)
        };
        // Create a scope view under the new node via reborrow.
        let mut new_cx = PassCx {
            // This explicit reborrow is intentional to underline the
            // importance of this operation.
            // It shortens the lifetime from `'pass` to `'rb`!
            // (Autoreborrow would do the same here.)
            pass: &mut *self.pass,
            target_node: Some(id),
            effects: &mut *self.effects,
            // Slotting applies to direct registrations on this context only.
            slotting: false,
            place: self.place,
        };
        // Call body with child scope instead of self.
        f(&mut new_cx, id)
    }

    /// Enable slotting on this context for the duration of `f`.
    ///
    /// While enabled, every direct [`Self::register`] on this context first
    /// allocates an unmarked slot node under [`Self::target_node`] and then
    /// registers the requested node under that slot.
    ///
    /// Contexts created by [`Self::register`] are never slotted, so nested
    /// registrations stay under their own parent. [`Self::map_effect`] keeps
    /// the mode, because it retains the same target node.
    /// The previous mode is restored when `f` returns.
    pub fn slotted<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let prev = std::mem::replace(&mut self.slotting, true);
        let out = f(self);
        self.slotting = prev;
        out
    }

    /// Get the place where nodes are registered.
    #[must_use = "getter"]
    pub const fn place(&self) -> Place {
        self.place
    }

    /// Get the identity of nodes registered at [`Self::place`].
    #[must_use = "getter"]
    pub const fn stable_id(&self) -> StableId {
        self.place.id()
    }

    /// Change the place where nodes are registered, and return the previous
    /// one.
    pub const fn replace_place(&mut self, place: Place) -> Place {
        std::mem::replace(&mut self.place, place)
    }

    /// Register nodes at `place` for the duration of `f`.
    pub fn with_place<T>(&mut self, place: Place, f: impl FnOnce(&mut Self) -> T) -> T {
        let previous = self.replace_place(place);
        let out = f(self);
        self.place = previous;
        out
    }

    /// Register nodes at `place` for the duration of `f`.
    ///
    /// Uses of the same `place` in a single pass are told apart by their order.
    pub(crate) fn with_unique_place<T>(
        &mut self,
        place: Place,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let uses = self.pass.keys.entry(place.id()).or_default();
        let place = match std::mem::replace(uses, *uses + 1) {
            0 => place,
            repeat => place.child(repeat),
        };
        self.with_place(place, f)
    }

    /// Map the current effect type `E` to a new effect type `Inner` according
    /// to the [`EffectDialect`] `D` – this state holds only inside `body`.
    ///
    /// A new [`Effects`] collection is created for the effect type `Inner` for
    /// the duration of the function call. The `body` function is called
    /// with a new [`PassCx`], which reborrows [`Self`]'s pass and borrows the
    /// newly instantiated effects collection.
    ///
    /// Effects pushed to the inner scope are later mapped to the outer
    /// effect type `E` via the `map` function, according to the rules specified
    /// by the used [`EffectDialect`] `D`.
    pub fn map_effect<Inner, R, Body, Map>(&mut self, map: Map, body: Body) -> R
    where
        Body: for<'rb> FnOnce(&mut PassCx<'id, 'host, 'rb, H, D, Inner>) -> R,
        Inner: 'static,
        E: 'static,
        Map: Clone + Fn(Inner) -> E + 'static,
    {
        let mut inner = Effects::<D, Inner>::new();
        let result = {
            let mut inner_cx = PassCx {
                // This explicit reborrow is intentional to underline the
                // importance of this operation.
                // It shortens the lifetime from `'pass` to `'rb`!
                // (Autoreborrow would do the same here.)
                pass: &mut *self.pass,
                target_node: self.target_node,
                effects: &mut inner,
                slotting: self.slotting,
                place: self.place,
            };
            body(&mut inner_cx)
        };
        self.effects.extend(inner.map_effect(map));
        result
    }

    /// Push an effect [`Binding`] to the [`Effects`] collection associated with
    /// the scope.
    ///
    /// [`Binding`]: EffectDialect::Binding
    pub fn push_effect(&mut self, effect: D::Binding<E>) {
        self.effects.push(effect);
    }

    /// Extend the [`Effects`] collection associated with the scope with the
    /// provided [`Binding`] iterator.
    ///
    /// [`Binding`]: EffectDialect::Binding
    pub fn extend_effects(&mut self, effects: impl IntoIterator<Item = D::Binding<E>>) {
        self.effects.extend(effects);
    }

    /// Get the current `target_node` of the [`PassCx`].
    ///
    /// If [`None`], the next entity registered via [`Self::register`] will be
    /// considered a *root node* in the parent-child hierarchy.
    #[must_use = "getter"]
    pub const fn target_node(&self) -> Option<NodeId<'id>> {
        self.target_node
    }

    /// Create a new [`Marker`] for this pass.
    ///
    /// Returns a `Marker` + [`MarkerRef`] tuple pair.
    /// Marking a node is only useful if you plan on referencing it later, so
    /// returning both saves you from having to [`Marker::downgrade`] manually.
    #[must_use = "marker must be consumed by target entity"]
    pub fn marker(&mut self) -> (Marker<'id>, MarkerRef<'id>) {
        self.pass.marker()
    }

    /// Retrieve the [`NodeId`] of a node referenced by a [`MarkerRef`].
    ///
    /// [`None`] if the original [`Marker`] was never registered.
    #[must_use = "getter"]
    pub fn marked_node(&self, marker_ref: MarkerRef<'id>) -> Option<NodeId<'id>> {
        self.pass.hierarchy.marked_node(marker_ref)
    }

    /// Iterate the currently registered children of a node, in their allocation
    /// order.
    pub fn children_of(&self, node: NodeId<'id>) -> impl Iterator<Item = NodeId<'id>> + '_ {
        self.pass.hierarchy.children_of(node)
    }

    /// Get the number of children under `node`.
    #[must_use = "length check"]
    pub fn children_len(&self, node: NodeId<'id>) -> usize {
        self.pass.hierarchy.children_len(node)
    }

    /// Get the `n`th child of `node` in allocation order, if present.
    #[must_use = "getter"]
    pub fn child_at(&self, node: NodeId<'id>, n: usize) -> Option<NodeId<'id>> {
        self.pass.hierarchy.child_at(node, n)
    }

    /// Get a direct reference to the [`Host::Store`] of the [`Pass`].
    #[must_use = "getter"]
    pub const fn store(&self) -> &H::Store<'id> {
        &self.pass.store
    }

    /// Get a mutable direct reference to the [`Host::Store`] of the [`Pass`].
    #[must_use = "getter"]
    pub const fn store_mut(&mut self) -> &mut H::Store<'id> {
        &mut self.pass.store
    }

    /// Split the borrow of the [`PassCx`] into a tuple of, in order:
    /// - *Mutable* reference of [`Host::Store`],
    /// - *Shared* reference of [`Hierarchy`],
    /// - *Mutable* reference of [`Effects`].
    ///
    /// This is useful for operations that might not play nicely with borrow
    /// aliasing caused by a borrow of [`PassCx`].
    pub const fn split_borrow(
        &mut self,
    ) -> (&mut H::Store<'id>, &Hierarchy<'id>, &mut Effects<D, E>) {
        (&mut self.pass.store, &self.pass.hierarchy, self.effects)
    }
}
