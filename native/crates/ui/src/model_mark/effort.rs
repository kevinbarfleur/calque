//! The effort a chat's model runs at, as its mark says it: a word, and the
//! steps of its pie (CHP-25, CHP-26).
//!
//! The levels, in order: minimal, low, medium, high, xhigh, max, ultra. A
//! brand's ladder runs from low to its ceiling (max, or xhigh for Google and
//! xAI, as the reference's harness ladders do); a session that reports a
//! level outside it stretches it, so `minimal` adds a step below `low` and
//! `ultra` one above the ceiling. The pie has one slice per step and fills
//! them up to the reported level.
//!
//! The ladder comes from these rules, not from the server's catalogue: a
//! row knows the session's variant, not the model's list of variants. An
//! unreported variant, one that says none (`none`, `0`, `null`,
//! `undefined`), or one that is not an effort level (`fast`, a custom
//! preset) draws no pie: the reference guesses a default effort per model,
//! which this mark does not. A variant that is not a level is still named
//! in the mark's words, as reported.

use super::brand::Brand;

/// The effort levels, lowest first.
pub const LEVELS: [&str; 7] = ["minimal", "low", "medium", "high", "xhigh", "max", "ultra"];

/// Where a brand's ladder starts: `low`.
const FLOOR: usize = 1;

/// The pie of a reported effort: `filled` of `levels` slices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Steps {
    pub filled: usize,
    pub levels: usize,
}

/// A reported variant, trimmed, or `None` when it says none.
fn reported(variant: Option<&str>) -> Option<String> {
    let variant = variant?.trim().to_ascii_lowercase();
    (!matches!(variant.as_str(), "" | "0" | "none" | "null" | "undefined")).then_some(variant)
}

/// The position of a level in [`LEVELS`].
fn level(variant: &str) -> Option<usize> {
    let variant = if variant == "med" { "medium" } else { variant };
    LEVELS.iter().position(|level| *level == variant)
}

/// The highest level of a brand's ladder.
fn ceiling(brand: Option<Brand>) -> usize {
    let top = match brand {
        Some(Brand::Google | Brand::Xai) => "xhigh",
        _ => "max",
    };
    level(top).unwrap_or(LEVELS.len() - 1)
}

/// The pie of `variant` for a model of `brand`; `None` when the variant is
/// not reported or is not an effort level.
pub fn steps(brand: Option<Brand>, variant: Option<&str>) -> Option<Steps> {
    let at = level(&reported(variant)?)?;
    let bottom = FLOOR.min(at);
    let top = ceiling(brand).max(at);
    Some(Steps {
        filled: at - bottom + 1,
        levels: top - bottom + 1,
    })
}

/// The effort in words (CHP-26): "Low", "Medium", "High", "XHigh", "Max",
/// "Ultra", "Minimal", or the variant as reported when it is not a level.
pub fn word(variant: Option<&str>) -> Option<String> {
    let variant = reported(variant)?;
    Some(match level(&variant).map(|at| LEVELS[at]) {
        Some("xhigh") => "XHigh".to_string(),
        Some(level) => capitalized(level),
        // Not a level: its own spelling, its first letter raised so it
        // reads as the other words do.
        None => capitalized(&variant),
    })
}

/// `word` with its first letter upper-cased.
pub fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pie(brand: Option<Brand>, variant: &str) -> Option<(usize, usize)> {
        steps(brand, Some(variant)).map(|steps| (steps.filled, steps.levels))
    }

    #[test]
    fn a_ladder_runs_from_low_to_the_brand_ceiling() {
        // Claude, OpenAI and the rest: low to max, five slices.
        let claude = Some(Brand::Claude);
        assert_eq!(pie(claude, "low"), Some((1, 5)));
        assert_eq!(pie(claude, "medium"), Some((2, 5)));
        assert_eq!(pie(claude, "high"), Some((3, 5)));
        assert_eq!(pie(claude, "xhigh"), Some((4, 5)));
        assert_eq!(pie(claude, "max"), Some((5, 5)));
        assert_eq!(pie(Some(Brand::OpenAi), "high"), Some((3, 5)));
        assert_eq!(pie(None, "high"), Some((3, 5)));
        // Google and xAI stop at xhigh: four slices.
        assert_eq!(pie(Some(Brand::Google), "high"), Some((3, 4)));
        assert_eq!(pie(Some(Brand::Xai), "xhigh"), Some((4, 4)));
    }

    #[test]
    fn a_level_outside_the_ladder_stretches_it() {
        // Above the ceiling: the ladder reaches it.
        assert_eq!(pie(Some(Brand::Google), "max"), Some((5, 5)));
        assert_eq!(pie(Some(Brand::Claude), "ultra"), Some((6, 6)));
        // Below low: one more step at the bottom.
        assert_eq!(pie(Some(Brand::OpenAi), "minimal"), Some((1, 6)));
        assert_eq!(pie(Some(Brand::Xai), "minimal"), Some((1, 5)));
    }

    #[test]
    fn an_unknown_or_missing_effort_draws_no_pie() {
        assert_eq!(steps(Some(Brand::Claude), None), None);
        for none in ["", "  ", "none", "0", "null", "undefined", "NONE"] {
            assert_eq!(pie(Some(Brand::Claude), none), None, "{none:?}");
            assert_eq!(word(Some(none)), None, "{none:?}");
        }
        // Not an effort level: no pie, but the words name it.
        assert_eq!(pie(Some(Brand::Claude), "fast"), None);
        assert_eq!(word(Some("fast")).as_deref(), Some("Fast"));
        assert_eq!(
            word(Some("thinking-deep")).as_deref(),
            Some("Thinking-deep")
        );
    }

    #[test]
    fn levels_read_as_the_reference_names_them() {
        let words: Vec<String> = LEVELS
            .iter()
            .filter_map(|level| word(Some(level)))
            .collect();
        assert_eq!(
            words,
            ["Minimal", "Low", "Medium", "High", "XHigh", "Max", "Ultra"]
        );
        // Case and spacing as the server sends them do not matter.
        assert_eq!(word(Some(" HIGH ")).as_deref(), Some("High"));
        assert_eq!(pie(Some(Brand::Claude), "High"), Some((3, 5)));
        assert_eq!(word(Some("med")).as_deref(), Some("Medium"));
    }
}
