//! Replacing the code of a running app.
#![expect(unsafe_code, reason = "calls functions of the new code")]

use std::{
    mem, process, ptr,
    sync::mpsc::{self, Receiver},
};

use dioxus_devtools::{
    DevserverMsg,
    subsecond::{self, JumpTable},
};
use expie_mouse::input::MouseInput;
use expie_ui::{Kit, Ui, error::BuildError};
use expie_window::winit::event_loop::EventLoopProxy;
use serde::{Serialize, de::DeserializeOwned};

use crate::{
    AppWindow,
    content::{self, Content},
    error::ReloadError,
    saved::SavedState,
};

/// Function that creates the [`Content`] of a window from the saved state, or
/// from an error to show.
///
/// All other types that depend on the app are only used by the [`Content`].
type CreateFn = fn(
    Result<Option<&SavedState>, ReloadError>,
    EventLoopProxy<()>,
) -> Result<Box<dyn Content>, ReloadError>;

/// Create the [`Content`] described by a function of type `F`.
///
/// Each version of the code contains its own version of this function, with its
/// own version of the types.
fn create<F, U, S, K>(
    saved: Result<Option<&SavedState>, ReloadError>,
    proxy: EventLoopProxy<()>,
) -> Result<Box<dyn Content>, ReloadError>
where
    F: Fn() -> AppWindow<U, S>,
    U: Ui<K> + 'static,
    S: Serialize + DeserializeOwned + 'static,
    K: Kit<Input: From<MouseInput>> + Default,
{
    const {
        assert!(
            size_of::<F>() == 0,
            "the function passed to `run` can't capture variables while the `hot-reload` feature \
             is enabled"
        );
    }
    // SAFETY: `F` has no size, so a reference to it can have any address. This
    // function is only used by `HotReload::connect`, which got a value of type
    // `F` that is never dropped.
    let app = unsafe { ptr::NonNull::<F>::dangling().as_ref() };
    content::reopen(app(), saved, proxy)
}

/// Replaces the code of a running app.
pub(crate) struct HotReload {
    /// Version of [`create`] that the app was started with. Used to find newer
    /// versions.
    first: CreateFn,
    /// Version of [`create`] in the current code.
    current: CreateFn,
    /// State that was saved last.
    saved: Option<SavedState>,
    /// Receives new code.
    patches: Receiver<JumpTable>,
    /// Wakes the event loop.
    proxy: EventLoopProxy<()>,
}

impl HotReload {
    /// Receive new code of `app` from `dx`, if the app was started by `dx`.
    pub(crate) fn connect<F, U, S, K>(app: F, proxy: EventLoopProxy<()>) -> Self
    where
        F: Fn() -> AppWindow<U, S>,
        U: Ui<K> + 'static,
        S: Serialize + DeserializeOwned + 'static,
        K: Kit<Input: From<MouseInput>> + Default,
    {
        // Used by `create` until the app exits.
        mem::forget(app);
        // The result is stored without synchronization, so this has to be
        // called before the thread that receives the code is started.
        subsecond::aslr_reference();
        let (sender, patches) = mpsc::channel();
        let waker = proxy.clone();
        dioxus_devtools::connect(move |message| {
            if let DevserverMsg::HotReload(message) = message
                && message.for_pid == Some(process::id())
                && let Some(patch) = message.jump_table
            {
                // This can only fail if the window is already closed.
                let _ = sender.send(patch);
                let _ = waker.send_event(());
            }
        });
        let first: CreateFn = create::<F, U, S, K>;
        Self {
            first,
            current: first,
            saved: None,
            patches,
            proxy,
        }
    }

    /// Replace `content` using all new code received since the last call of
    /// this method. Returns `true` if there was any.
    ///
    /// # Errors
    /// If the app returns the error instead of showing it. `content` is then
    /// [`None`].
    pub(crate) fn update(
        &mut self,
        content: &mut Option<Box<dyn Content>>,
    ) -> Result<bool, ReloadError> {
        let mut updated = false;
        while let Ok(patch) = self.patches.try_recv() {
            let Some(mut previous) = content.take() else {
                break;
            };
            previous.make_changes();
            let kept = self.save(&*previous);
            // Drop all values that have types of the previous code.
            drop(previous);
            let applied = self.apply(patch);
            let saved = kept.and(applied).map(|()| self.saved.as_ref());
            *content = Some((self.current)(saved, self.proxy.clone())?);
            updated = true;
        }
        Ok(updated)
    }

    /// Replace `content` after its view could not be drawn.
    ///
    /// # Errors
    /// If the app returns the error instead of showing it. `content` is then
    /// [`None`].
    pub(crate) fn show_error(
        &mut self,
        content: &mut Option<Box<dyn Content>>,
        error: BuildError,
    ) -> Result<(), ReloadError> {
        let result = content
            .take()
            .map_or(Ok(()), |content| self.save(&*content));
        let error = result.err().unwrap_or(ReloadError::Build(error));
        *content = Some((self.current)(Err(error), self.proxy.clone())?);
        Ok(())
    }

    /// Save the state of `content`, or keep the state that was saved last if
    /// `content` has none.
    fn save(&mut self, content: &dyn Content) -> Result<(), ReloadError> {
        if let Some(saved) = content.save() {
            self.saved = Some(saved?);
        }
        Ok(())
    }

    /// Load new code, and use its version of [`create`] from now on.
    fn apply(&mut self, patch: JumpTable) -> Result<(), ReloadError> {
        // SAFETY: the patch was made by `dx` for this process. The new code
        // does not use any values that have types of the previous code, because
        // `update` drops the content. This excludes statics, so the docs of
        // `AppWindow::on_reload` ask to restart the app after changing them.
        unsafe { subsecond::apply_patch(patch) }
            .map_err(|error| ReloadError::Load(error.to_string()))?;
        // SAFETY: the table is not kept until the next patch.
        let table = unsafe { subsecond::get_jump_table() };
        let first = self.first as *const () as u64;
        let current = table
            .and_then(|table| table.map.get(&first))
            .and_then(|&address| usize::try_from(address).ok());
        let Some(current) = current else {
            let reason = "the function passed to `run` was renamed, or its return type was changed";
            return Err(ReloadError::Load(reason.into()));
        };
        let current = ptr::with_exposed_provenance::<()>(current);
        // SAFETY: the address belongs to the new version of `create`. Its type
        // only uses types of this crate, which are not replaced.
        self.current = unsafe { mem::transmute::<*const (), CreateFn>(current) };
        Ok(())
    }
}
