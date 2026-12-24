//! State that is kept while the code of an app is replaced.

use serde::{Serialize, de::DeserializeOwned};
use serde_value::{DeserializerError, Value, ValueDeserializer};

use crate::error::{ReloadError, StateError};

/// State of an app, stored without using the types of the app.
#[derive(Debug, Clone)]
pub(crate) struct SavedState(/** Fields and values. */ Value);

impl SavedState {
    /// Save `state`.
    ///
    /// # Errors
    /// If the [`Serialize`] implementation of a part of `state` fails.
    pub(crate) fn save<S: Serialize>(state: &S) -> Result<Self, ReloadError> {
        let saved = serde_value::to_value(state);
        saved.map(Self).map_err(|error| {
            ReloadError::Save(StateError {
                path: None,
                reason: error.to_string(),
                help: "restart the app to use the new code",
            })
        })
    }

    /// Create the state from the saved one.
    ///
    /// # Errors
    /// If `S` has changed so that it can't be created from the saved state.
    pub(crate) fn restore<S: DeserializeOwned>(&self) -> Result<S, ReloadError> {
        let Self(value) = self;
        let deserializer = ValueDeserializer::<DeserializerError>::new(value.clone());
        serde_path_to_error::deserialize(deserializer).map_err(|error| {
            // The path of the whole state has no segments.
            let path = error.path().iter().next();
            let path = path.map(|_| error.path().to_string());
            let error = error.into_inner();
            let help = help(&error);
            // Use the messages of `serde`.
            let reason = error.into_error::<serde::de::value::Error>().to_string();
            ReloadError::Restore(StateError { path, reason, help })
        })
    }
}

/// Get how to fix an error.
const fn help(error: &DeserializerError) -> &'static str {
    match error {
        DeserializerError::MissingField(_) => "add `#[serde(default)]` to the new field",
        DeserializerError::UnknownVariant(..) => "add the variant back, or restart the app",
        DeserializerError::InvalidType(..)
        | DeserializerError::InvalidValue(..)
        | DeserializerError::InvalidLength(..) => {
            "undo the change of the type. To start with a new value instead, rename the field and \
             add `#[serde(default)]` to it"
        }
        _ => "undo the change, or restart the app",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize, de::DeserializeOwned};

    use super::SavedState;

    /// Setting with a variant of each kind.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    enum Tool {
        /// Without a value.
        Select,
        /// With a value.
        Zoom(f32),
        /// With several values.
        Move(i8, i8),
        /// With fields.
        Draw {
            /// Width of the line.
            width: Option<u64>,
        },
    }

    /// State before the reload.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    struct Document {
        /// Name of the document.
        name: String,
        /// Contents of the document.
        layers: Vec<Layer>,
        /// Tools that were used recently.
        tools: Vec<Tool>,
        /// Notes at positions of the document.
        notes: BTreeMap<(i32, i32), char>,
    }

    /// Part of a [`Document`].
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    struct Layer {
        /// How visible the layer is.
        opacity: f32,
    }

    /// Create the state used by all tests.
    fn document() -> Document {
        Document {
            name: "drawing".into(),
            layers: vec![Layer { opacity: 1. }, Layer { opacity: 0.1 }],
            tools: vec![
                Tool::Select,
                Tool::Zoom(f32::INFINITY),
                Tool::Move(-1, 1),
                Tool::Draw { width: None },
                Tool::Draw {
                    width: Some(u64::MAX),
                },
            ],
            notes: BTreeMap::from([((1, -2), 'ł')]),
        }
    }

    /// Restore the [`document`] as a different type, and get the error.
    fn error<S: DeserializeOwned>() -> String {
        let saved = SavedState::save(&document()).expect("save");
        let Err(error) = saved.restore::<S>() else {
            panic!("state was restored");
        };
        error.to_string()
    }

    #[test]
    fn state_is_the_same_after_restoring() {
        let saved = SavedState::save(&document()).expect("save");
        assert_eq!(saved.restore::<Document>().expect("restore"), document());
    }

    #[test]
    fn fields_can_be_added_and_removed() {
        /// State after the reload.
        #[derive(Deserialize)]
        struct Changed {
            /// Field that was saved.
            name: String,
            /// Field that was not saved.
            #[serde(default)]
            author: String,
        }
        let saved = SavedState::save(&document()).expect("save");
        let Changed { name, author } = saved.restore().expect("restore");
        assert_eq!((name.as_str(), author.as_str()), ("drawing", ""));
    }

    #[test]
    fn missing_fields_are_explained() {
        /// State after the reload.
        #[derive(Deserialize)]
        #[expect(dead_code, reason = "can't be restored")]
        struct Changed {
            /// Contents of the document.
            layers: Vec<ChangedLayer>,
        }
        /// Part of a [`Changed`] state.
        #[derive(Deserialize)]
        #[expect(dead_code, reason = "can't be restored")]
        struct ChangedLayer {
            /// Field that was not saved.
            locked: bool,
        }
        assert_eq!(
            error::<Changed>(),
            "saved state can't be restored\n  \
               `layers[0]`: missing field `locked`\n  \
               help: add `#[serde(default)]` to the new field"
        );
        assert_eq!(
            error::<ChangedLayer>(),
            "saved state can't be restored\n  \
               missing field `locked`\n  \
               help: add `#[serde(default)]` to the new field"
        );
    }

    #[test]
    fn changed_types_are_explained() {
        /// State after the reload.
        #[derive(Deserialize)]
        #[expect(dead_code, reason = "can't be restored")]
        struct Changed {
            /// Field with a different type.
            name: Vec<u8>,
        }
        assert_eq!(
            error::<Changed>(),
            "saved state can't be restored\n  \
               `name`: invalid type: string \"drawing\", expected a sequence\n  \
               help: undo the change of the type. To start with a new value instead, rename the \
               field and add `#[serde(default)]` to it"
        );
    }

    #[test]
    fn removed_variants_are_explained() {
        /// State after the reload.
        #[derive(Deserialize)]
        #[expect(dead_code, reason = "can't be restored")]
        struct Changed {
            /// Field with fewer variants.
            tools: Vec<ChangedTool>,
        }
        /// Tool without most of its variants.
        #[derive(Deserialize)]
        enum ChangedTool {
            /// Variant that was saved.
            Select,
        }
        assert_eq!(
            error::<Changed>(),
            "saved state can't be restored\n  \
               `tools[1]`: unknown variant `Zoom`, expected `Select`\n  \
               help: add the variant back, or restart the app"
        );
    }

    #[test]
    fn values_that_cannot_be_saved_are_explained() {
        /// State with a variant that can't be saved.
        #[derive(Serialize)]
        struct Unsaved {
            /// Field with the variant.
            tool: UnsavedTool,
        }
        /// Tool that can't be saved.
        #[derive(Serialize)]
        enum UnsavedTool {
            /// The variant.
            #[serde(skip)]
            Hidden,
        }
        let state = Unsaved {
            tool: UnsavedTool::Hidden,
        };
        let error = SavedState::save(&state).expect_err("skipped variant");
        assert_eq!(
            error.to_string(),
            "state can't be saved\n  \
               the enum variant UnsavedTool::Hidden cannot be serialized\n  \
               help: restart the app to use the new code"
        );
    }
}
