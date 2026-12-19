//! Who makes the model a chat runs: the brand its mark wears, the brand's
//! colour and the letters that stand for it (ICO-40, ICO-41, ICO-42).
//!
//! Vendor logos are third-party trademarks, so until a licence review clears
//! them a brand is drawn as its initial in its colour (inventory README,
//! default 49). The colours are the reference's bare brand colours
//! ([`Brand::color`]); a brand whose bare colour is black or white wears the
//! text colour. A provider no brand claims gets the reference's fallback
//! palette ([`FALLBACK`]), picked by a hash of its name, so it keeps one
//! colour from run to run.
//!
//! # Resolution
//!
//! The brand follows the true back end, not the server's provider: a session
//! that reaches a vendor's model through an aggregator (`opencode`,
//! `openrouter`, `github-copilot`) wears that vendor's brand. The model id
//! is read first, then the provider id, each split into words; a word names
//! a brand when it is one of the brand's keys, alone or followed by a
//! version (`llama3`, `qwen2`). Brands are tried in the reference's order
//! (Google first, then Claude, OpenAI, DeepSeek, Meta, Mistral, xAI,
//! Alibaba, Cohere, Amazon, Microsoft, Nvidia, Perplexity), then the two
//! that match by name only (OpenCode, Ollama).

use crate::theme::{Colors, mix};
use crate::tokens::model_mark::brand;
use gpui_kit::{Hsla, Rgba};

/// A model's maker, as its mark shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Brand {
    Google,
    Claude,
    OpenAi,
    DeepSeek,
    Meta,
    Mistral,
    Xai,
    Qwen,
    Cohere,
    Amazon,
    Microsoft,
    Nvidia,
    Perplexity,
    OpenCode,
    Ollama,
}

impl Brand {
    /// Every brand, in the order a name is matched against them.
    pub const ALL: [Brand; 15] = [
        Self::Google,
        Self::Claude,
        Self::OpenAi,
        Self::DeepSeek,
        Self::Meta,
        Self::Mistral,
        Self::Xai,
        Self::Qwen,
        Self::Cohere,
        Self::Amazon,
        Self::Microsoft,
        Self::Nvidia,
        Self::Perplexity,
        Self::OpenCode,
        Self::Ollama,
    ];

    /// The name the mark's words give it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::Claude => "Claude",
            Self::OpenAi => "OpenAI",
            Self::DeepSeek => "DeepSeek",
            Self::Meta => "Meta",
            Self::Mistral => "Mistral",
            Self::Xai => "xAI",
            Self::Qwen => "Qwen",
            Self::Cohere => "Cohere",
            Self::Amazon => "Amazon",
            Self::Microsoft => "Microsoft",
            Self::Nvidia => "Nvidia",
            Self::Perplexity => "Perplexity",
            Self::OpenCode => "OpenCode",
            Self::Ollama => "Ollama",
        }
    }

    /// The words of a provider or model id that name it (ICO-40, ICO-42).
    pub const fn keys(self) -> &'static [&'static str] {
        match self {
            Self::Google => &["google", "gemini", "gemma", "vertex", "agy", "antigravity"],
            Self::Claude => &["claude", "anthropic"],
            Self::OpenAi => &["openai", "gpt", "chatgpt", "codex"],
            Self::DeepSeek => &["deepseek"],
            Self::Meta => &["meta", "llama", "muse"],
            Self::Mistral => &[
                "mistral",
                "codestral",
                "devstral",
                "magistral",
                "ministral",
                "pixtral",
            ],
            Self::Xai => &["xai", "grok"],
            Self::Qwen => &["qwen", "alibaba", "dashscope"],
            Self::Cohere => &["cohere"],
            Self::Amazon => &["bedrock", "amazon", "aws"],
            Self::Microsoft => &["azure", "microsoft"],
            Self::Nvidia => &["nvidia", "nemotron"],
            Self::Perplexity => &["perplexity", "sonar"],
            Self::OpenCode => &["opencode"],
            Self::Ollama => &["ollama"],
        }
    }

    /// The bare brand colour (ICO-42), or `None` for a brand whose own
    /// colour is black or white: its mark wears the text colour.
    pub const fn color(self) -> Option<u32> {
        match self {
            Self::Google => Some(brand::GOOGLE),
            Self::Claude => Some(brand::CLAUDE),
            Self::DeepSeek => Some(brand::DEEPSEEK),
            Self::Meta => Some(brand::META),
            Self::Mistral => Some(brand::MISTRAL),
            Self::Qwen => Some(brand::QWEN),
            Self::Cohere => Some(brand::COHERE),
            Self::Amazon => Some(brand::AMAZON),
            Self::Microsoft => Some(brand::MICROSOFT),
            Self::Nvidia => Some(brand::NVIDIA),
            Self::Perplexity => Some(brand::PERPLEXITY),
            Self::OpenAi | Self::Xai | Self::OpenCode | Self::Ollama => None,
        }
    }

    /// The letter its badge shows: its name's first.
    pub fn initial(self) -> char {
        initial_of(self.name())
    }

    /// Whether a word names the brand: one of its keys, alone or with a
    /// version after it. A model's name that repeats it (`claude` in
    /// `claude-sonnet-4-5`) does not name the model by it.
    pub(super) fn claims(self, word: &str) -> bool {
        self.keys().iter().any(|key| {
            word.strip_prefix(key).is_some_and(|rest| {
                rest.is_empty() || rest.starts_with(|c: char| c.is_ascii_digit())
            })
        })
    }
}

/// The colours a provider no brand claims is given (ICO-41), by a hash of
/// its name.
pub const FALLBACK: [u32; 16] = brand::FALLBACK;

/// How far a mark's ink must stand from the ground it sits on: the 3:1 a
/// graphical mark needs (WCAG 1.4.11).
pub const LEGIBLE: f32 = 3.;

/// The step by which a brand colour moves toward the text colour until it
/// reaches [`LEGIBLE`].
const LEGIBLE_STEP: f32 = 0.05;

/// The words of an id: its runs of letters and digits, lower-cased.
pub(super) fn words(id: &str) -> impl Iterator<Item = String> + '_ {
    id.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
}

/// The brand a name claims, if any.
pub fn brand_in(name: &str) -> Option<Brand> {
    let words: Vec<String> = words(name).collect();
    Brand::ALL
        .into_iter()
        .find(|brand| words.iter().any(|word| brand.claims(word)))
}

/// The brand a session's mark wears: the model's maker when its id names
/// one, else the provider's.
pub fn resolve(provider: &str, model: &str) -> Option<Brand> {
    brand_in(model).or_else(|| brand_in(provider))
}

/// The upper-case first letter or digit of `name`; `B` when it has none,
/// as the reference's badge falls back.
pub fn initial_of(name: &str) -> char {
    name.chars()
        .find(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .unwrap_or('B')
}

/// The letter of a provider no brand claims (ICO-41, cut to one letter as
/// the reference's row mark draws it): the part after its last colon,
/// without a leading `runner-`, `agent-` or `harness-`.
pub fn provider_initial(provider: &str) -> char {
    let last = provider.rsplit(':').next().unwrap_or(provider);
    let bare = ["runner-", "agent-", "harness-"]
        .into_iter()
        .find_map(|prefix| last.strip_prefix(prefix))
        .unwrap_or(last);
    initial_of(bare)
}

/// The fallback colour of a provider no brand claims: the reference's hash,
/// times 31 plus each character, unsigned 32 bit, of the lower-cased name.
pub fn fallback_color(provider: &str) -> u32 {
    let hash = provider
        .to_lowercase()
        .chars()
        .fold(0u32, |hash, c| hash.wrapping_mul(31).wrapping_add(c as u32));
    FALLBACK[hash as usize % FALLBACK.len()]
}

/// A colour's relative luminance (WCAG).
fn luminance(color: Hsla) -> f32 {
    let Rgba { r, g, b, .. } = Rgba::from(color);
    let channel = |value: f32| {
        if value <= 0.039_28 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

/// The contrast ratio of two opaque colours (WCAG).
pub fn contrast(first: Hsla, second: Hsla) -> f32 {
    let (a, b) = (luminance(first), luminance(second));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The ink of a mark: `color` (a brand's, or the fallback's) moved toward
/// the text colour just far enough to stand [`LEGIBLE`] from the ground; the
/// text colour when there is no colour. Following the scheme's colours, it
/// crossfades with them.
pub fn ink(color: Option<u32>, colors: &Colors) -> Hsla {
    let Some(color) = color else {
        return colors.text;
    };
    let color = crate::tokens::model_mark::color(color);
    let mut amount = 0.;
    loop {
        let ink = mix(color, colors.text, amount);
        if amount >= 1. || contrast(ink, colors.surface) >= LEGIBLE {
            return ink;
        }
        amount = (amount + LEGIBLE_STEP).min(1.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::rgb;

    #[test]
    fn the_true_back_end_names_the_brand() {
        // The provider names it when the model's id does not.
        assert_eq!(resolve("claude-agent", "opus"), Some(Brand::Claude));
        assert_eq!(
            resolve("anthropic", "claude-sonnet-4-5"),
            Some(Brand::Claude)
        );
        assert_eq!(resolve("openai", "gpt-6.2-sol"), Some(Brand::OpenAi));
        assert_eq!(resolve("openai", "o3"), Some(Brand::OpenAi));
        assert_eq!(resolve("google", "gemini-2.5-pro"), Some(Brand::Google));
        assert_eq!(resolve("xai", "grok-code-fast-1"), Some(Brand::Xai));
        // An aggregator wears the brand of the model it serves.
        assert_eq!(
            resolve("opencode", "deepseek-v4.1-flash-free"),
            Some(Brand::DeepSeek)
        );
        assert_eq!(
            resolve("openrouter", "anthropic/claude-opus-4"),
            Some(Brand::Claude)
        );
        assert_eq!(
            resolve("github-copilot", "claude-sonnet-4"),
            Some(Brand::Claude)
        );
        assert_eq!(
            resolve("opencode", "muse-ember-1.1-free"),
            Some(Brand::Meta)
        );
        assert_eq!(resolve("groq", "llama3.3-70b"), Some(Brand::Meta));
        assert_eq!(resolve("dashscope", "qwen3-coder"), Some(Brand::Qwen));
        // The server's own models wear its brand.
        assert_eq!(resolve("opencode", "big-pickle"), Some(Brand::OpenCode));
        assert_eq!(resolve("ollama", "phi4"), Some(Brand::Ollama));
    }

    #[test]
    fn a_word_names_a_brand_whole_not_inside_another_word() {
        // `meta` inside `metadata`, `pi` inside `pickle`: no brand.
        assert_eq!(brand_in("metadata-model"), None);
        assert_eq!(brand_in("big-pickle"), None);
        assert_eq!(brand_in("lawsuit"), None);
        // A version after the key still names it.
        assert_eq!(brand_in("gpt4o"), Some(Brand::OpenAi));
        // Google is tried first: a Gemini model served on Vertex is Google's.
        assert_eq!(brand_in("google-vertex-anthropic"), Some(Brand::Google));
    }

    #[test]
    fn an_unknown_provider_keeps_its_own_letter_and_colour() {
        assert_eq!(resolve("acme-labs", "spark-2"), None);
        assert_eq!(provider_initial("acme-labs"), 'A');
        assert_eq!(provider_initial("runner-zed"), 'Z');
        assert_eq!(provider_initial("team:harness-kimi"), 'K');
        assert_eq!(provider_initial(""), 'B');
        // The reference's hash: 31 times plus each character code.
        let expected = "acme".chars().fold(0u32, |h, c| h * 31 + c as u32) as usize % 16;
        assert_eq!(fallback_color("ACME"), FALLBACK[expected]);
        assert_eq!(fallback_color("acme"), fallback_color("Acme"));
    }

    #[test]
    fn each_brand_has_its_letter_and_its_bare_colour() {
        assert_eq!(Brand::Claude.initial(), 'C');
        assert_eq!(Brand::OpenAi.initial(), 'O');
        assert_eq!(Brand::Xai.initial(), 'X');
        assert_eq!(Brand::Claude.color(), Some(0xd97757));
        assert_eq!(Brand::Google.color(), Some(0x4285f4));
        // Black or white brands wear the text colour.
        for brand in [Brand::OpenAi, Brand::Xai, Brand::OpenCode, Brand::Ollama] {
            assert_eq!(brand.color(), None, "{brand:?}");
        }
        for brand in Brand::ALL {
            assert!(!brand.keys().is_empty());
            assert_eq!(brand_in(brand.keys()[0]), Some(brand), "{brand:?}");
        }
    }

    #[test]
    fn every_ink_stands_out_from_the_ground_in_both_schemes() {
        for colors in [Colors::dark(), Colors::light()] {
            assert_eq!(ink(None, &colors), colors.text);
            let colours = Brand::ALL
                .into_iter()
                .filter_map(Brand::color)
                .chain(FALLBACK);
            for colour in colours {
                let ink = ink(Some(colour), &colors);
                assert!(
                    contrast(ink, colors.surface) >= LEGIBLE,
                    "{colour:06x} on {:?}",
                    colors.surface
                );
            }
        }
        // A colour that already stands out is left as the brand has it.
        let dark = Colors::dark();
        let claude = Hsla::from(rgb(0xd97757));
        assert!(crate::testkit::same_color(
            ink(Some(0xd97757), &dark),
            claude,
            0.001
        ));
    }
}
