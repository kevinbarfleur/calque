//! The product's identity, read from the repository's `branding/app.json`,
//! which owns the display name: the code keeps neutral identifiers, and a
//! test fails on the display name written anywhere in this crate (D-013).
//!
//! The product has no mark of its own yet: the sidebar header shows the
//! display name alone (`sidebar_header`), where Hideout draws its mark
//! before the name.

use std::sync::OnceLock;

/// The branding file, built into the executable.
const APP_JSON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../branding/app.json"
));

/// The product's name as people read it, such as the main window's title.
pub fn display_name() -> String {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(|| {
        serde_json::from_str::<serde_json::Value>(APP_JSON)
            .ok()
            .and_then(|app| app["displayName"].as_str().map(str::to_string))
            .unwrap_or_else(|| "Workspace".to_string())
    })
    .clone()
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    #[test]
    fn the_name_comes_from_the_branding_file() {
        let app: serde_json::Value = serde_json::from_str(super::APP_JSON).unwrap();
        assert_eq!(super::display_name(), app["displayName"].as_str().unwrap());
    }

    /// The crate to read: this one, or the copy `PRODUCT_NAME_SOURCES_ROOT`
    /// names, such as this crate's sources at an earlier commit.
    fn crate_root() -> PathBuf {
        std::env::var_os("PRODUCT_NAME_SOURCES_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
    }

    /// Every line of the crate's Rust and TOML files that writes `name`, as
    /// `path:line: text`. The match is exact, so the `LEVELSMITH_*` variables
    /// and lower-case identifiers are not the name.
    fn writings_of(name: &str, root: &Path) -> Vec<String> {
        let mut found = Vec::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(directory) = pending.pop() {
            for entry in std::fs::read_dir(&directory).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    if path.file_name().is_some_and(|name| name != "target") {
                        pending.push(path);
                    }
                    continue;
                }
                if !path
                    .extension()
                    .is_some_and(|extension| extension == "rs" || extension == "toml")
                {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                for (index, line) in text.lines().enumerate() {
                    if line.contains(name) {
                        let relative = path.strip_prefix(root).unwrap().display();
                        found.push(format!("{relative}:{}: {}", index + 1, line.trim()));
                    }
                }
            }
        }
        found.sort();
        found
    }

    #[test]
    fn the_crate_never_writes_the_product_name() {
        let name = super::display_name();
        let root = crate_root();
        assert!(
            root.join("src").join("main.rs").exists(),
            "the rule reads no crate at {}",
            root.display()
        );
        let found = writings_of(&name, &root);
        assert!(
            found.is_empty(),
            "the product's display name is written in the crate; read it from \
             `branding::display_name()` instead: {found:#?}"
        );
    }

    /// The rule itself, on the line D-013 was about: a window titled with
    /// the name written out.
    #[test]
    fn the_rule_finds_a_title_written_out() {
        let name = super::display_name();
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("src");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(
            source.join("main.rs"),
            format!(
                "const VARIABLE: &str = \"{upper}_BACKGROUND\";\n\
                 const PROGRAM: &str = \"{lower}-test.exe\";\n\
                 fn open(window: &mut Window) {{\n    window.set_window_title(\"{name}\");\n}}\n",
                upper = name.to_uppercase(),
                lower = name.to_lowercase(),
            ),
        )
        .unwrap();
        let found = writings_of(&name, directory.path());
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].contains("main.rs:4: window.set_window_title("));
    }
}
