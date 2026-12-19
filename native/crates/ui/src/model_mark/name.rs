//! A model's name as a person reads it (D-045): the one rule of every
//! surface that names a model, the composer's chip and picker (desktop
//! `chat::model_picker`), the mark at the end of a chat's row, and the
//! chat's info.
//!
//! A model reads as the server's name for it when its caller has one
//! ([`model`]), else as its identifier made readable ([`readable`]): "fable"
//! reads "Fable", "claude-opus-4-5" reads "Claude Opus 4.5", "gpt-5" reads
//! "GPT 5". Providers and agents without a name read the same way.

use super::effort::capitalized;

/// Words an identifier spells in its own way.
const SPELLINGS: [(&str, &str); 14] = [
    ("ai", "AI"),
    ("api", "API"),
    ("deepseek", "DeepSeek"),
    ("github", "GitHub"),
    ("glm", "GLM"),
    ("gpt", "GPT"),
    ("llm", "LLM"),
    ("openai", "OpenAI"),
    ("opencode", "OpenCode"),
    ("openrouter", "OpenRouter"),
    ("oss", "OSS"),
    ("vl", "VL"),
    ("xai", "xAI"),
    ("zai", "Z.ai"),
];

/// An identifier made readable: after an aggregator's `vendor/` prefix, its
/// words capitalized, the known ones spelled their own way, and numbers
/// that a dash splits joined by a point ("claude-opus-4-5" reads "Claude
/// Opus 4.5").
pub fn readable(id: &str) -> String {
    let id = id.rsplit('/').next().unwrap_or(id);
    let mut words: Vec<String> = Vec::new();
    let mut previous_number = false;
    for word in id.split(['-', '_', ' ']).filter(|word| !word.is_empty()) {
        let number = word.chars().all(|c| c.is_ascii_digit());
        if number
            && previous_number
            && let Some(last) = words.last_mut()
        {
            last.push('.');
            last.push_str(word);
            continue;
        }
        previous_number = number;
        let lower = word.to_ascii_lowercase();
        let spelled = SPELLINGS
            .iter()
            .find(|(known, _)| *known == lower)
            .map(|(_, spelled)| spelled.to_string());
        words.push(spelled.unwrap_or_else(|| capitalized(word)));
    }
    if words.is_empty() {
        return id.to_string();
    }
    words.join(" ")
}

/// The name of the model `id`: `listed`, the server's name for it, when the
/// caller has one that is not blank, else the identifier made readable.
pub fn model(id: &str, listed: Option<&str>) -> String {
    listed
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| readable(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_identifier_reads_as_words() {
        assert_eq!(readable("fable"), "Fable");
        assert_eq!(readable("opus"), "Opus");
        assert_eq!(readable("claude-opus-4-5"), "Claude Opus 4.5");
        assert_eq!(readable("gpt-5"), "GPT 5");
        assert_eq!(readable("gpt-6.2-sol"), "GPT 6.2 Sol");
        assert_eq!(readable("openrouter/qwen3-coder"), "Qwen3 Coder");
        assert_eq!(readable("gemini_2_5_pro"), "Gemini 2.5 Pro");
        assert_eq!(
            readable("deepseek-v4.1-flash-free"),
            "DeepSeek V4.1 Flash Free"
        );
        assert_eq!(readable("github-copilot"), "GitHub Copilot");
        assert_eq!(readable("--"), "--");
    }

    #[test]
    fn the_server_s_name_comes_first() {
        assert_eq!(model("opus", Some("Opus 5")), "Opus 5");
        assert_eq!(model("opus", Some("  ")), "Opus");
        assert_eq!(model("big-pickle", None), "Big Pickle");
    }
}
