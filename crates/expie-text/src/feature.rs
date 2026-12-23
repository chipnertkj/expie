//! Optional features of fonts.

use parley::{FontFeature, setting::Tag};

/// Setting for an optional feature of a font, identified by its OpenType tag.
///
/// Has no effect on fonts that don't include the feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Feature {
    /// OpenType tag of the feature.
    pub tag: [u8; 4],
    /// Zero to turn the feature off, or one to turn it on.
    ///
    /// Features with several alternatives use higher values to select one.
    pub value: u16,
}

impl Feature {
    /// Spacing adjusted for each pair of letters, on by default.
    pub const KERNING: Self = Self::new(*b"kern", 1);
    /// Common letter combinations as a single glyph, on by default.
    pub const LIGATURES: Self = Self::new(*b"liga", 1);
    /// Shapes that depend on the surrounding characters, on by default.
    pub const CONTEXTUAL_ALTERNATES: Self = Self::new(*b"calt", 1);
    /// Decorative letter combinations as a single glyph.
    pub const DISCRETIONARY_LIGATURES: Self = Self::new(*b"dlig", 1);
    /// Digits of equal width, which keeps changing numbers in place.
    pub const TABULAR_NUMBERS: Self = Self::new(*b"tnum", 1);
    /// Digits as wide as their shape.
    pub const PROPORTIONAL_NUMBERS: Self = Self::new(*b"pnum", 1);
    /// Digits as tall as capital letters.
    pub const LINING_NUMBERS: Self = Self::new(*b"lnum", 1);
    /// Digits of varying height, similar to lowercase letters.
    pub const OLD_STYLE_NUMBERS: Self = Self::new(*b"onum", 1);
    /// Zeros that are easy to tell apart from the letter O.
    pub const SLASHED_ZERO: Self = Self::new(*b"zero", 1);
    /// Numbers separated by a slash as fractions.
    pub const FRACTIONS: Self = Self::new(*b"frac", 1);
    /// Raised letters after numbers, e.g. in 1st.
    pub const ORDINALS: Self = Self::new(*b"ordn", 1);
    /// Small raised characters.
    pub const SUPERSCRIPT: Self = Self::new(*b"sups", 1);
    /// Small lowered characters.
    pub const SUBSCRIPT: Self = Self::new(*b"subs", 1);
    /// Lowercase letters as small capitals.
    pub const SMALL_CAPITALS: Self = Self::new(*b"smcp", 1);
    /// Capital letters as small capitals.
    pub const CAPITALS_TO_SMALL_CAPITALS: Self = Self::new(*b"c2sc", 1);
    /// Punctuation that fits text in capital letters.
    pub const CASE_SENSITIVE_FORMS: Self = Self::new(*b"case", 1);

    /// Create a setting for any feature.
    #[must_use = "constructor"]
    pub const fn new(tag: [u8; 4], value: u16) -> Self {
        Self { tag, value }
    }

    /// Alternative letter shapes, numbered from 1 to 20 by the font.
    ///
    /// # Panics
    /// If `number` is outside of that range.
    #[must_use = "constructor"]
    pub const fn stylistic_set(number: u8) -> Self {
        assert!(1 <= number && number <= 20, "stylistic set out of range");
        Self::numbered(*b"ss", number, 1)
    }

    /// Alternative shape of a single character, numbered from 1 to 99 by the
    /// font.
    ///
    /// Use a `value` of one, or higher if the font has several alternatives.
    ///
    /// # Panics
    /// If `number` is outside of that range.
    #[must_use = "constructor"]
    pub const fn character_variant(number: u8, value: u16) -> Self {
        assert!(
            1 <= number && number <= 99,
            "character variant out of range"
        );
        Self::numbered(*b"cv", number, value)
    }

    /// Create a setting for a tag that ends with a number of two digits.
    #[must_use = "constructor"]
    const fn numbered([first, second]: [u8; 2], number: u8, value: u16) -> Self {
        let [tens, ones] = [b'0' + number / 10, b'0' + number % 10];
        Self::new([first, second, tens, ones], value)
    }

    /// Turn the feature off.
    #[must_use = "builder"]
    pub const fn off(self) -> Self {
        Self::new(self.tag, 0)
    }
}

impl From<Feature> for FontFeature {
    fn from(feature: Feature) -> Self {
        Self::new(Tag::new(&feature.tag), feature.value)
    }
}

/// Add `features` to `target`, replacing settings of the same feature.
pub(crate) fn merge(target: &mut Vec<Feature>, features: Vec<Feature>) {
    for feature in features {
        let existing = target.iter_mut().find(|other| other.tag == feature.tag);
        if let Some(existing) = existing {
            *existing = feature;
        } else {
            target.push(feature);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Feature, merge};

    #[test]
    fn later_features_replace_earlier_ones() {
        let mut features = vec![Feature::LIGATURES, Feature::SLASHED_ZERO];
        merge(
            &mut features,
            vec![Feature::TABULAR_NUMBERS, Feature::LIGATURES.off()],
        );
        assert_eq!(
            features,
            [
                Feature::LIGATURES.off(),
                Feature::SLASHED_ZERO,
                Feature::TABULAR_NUMBERS
            ]
        );
    }

    #[test]
    fn numbered_features_have_two_digits() {
        assert_eq!(Feature::stylistic_set(1).tag, *b"ss01");
        assert_eq!(Feature::stylistic_set(20).tag, *b"ss20");
        let variant = Feature::character_variant(11, 2);
        assert_eq!(variant, Feature::new(*b"cv11", 2));
    }
}
