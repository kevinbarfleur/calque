//! A rule of the keyboard: every text field of the window sits in the
//! `TextEntry` key context (`commands::TEXT_CONTEXT`), so that the chords it
//! edits with stay its own. Without it, Ctrl+Z in a search field undid the
//! scene (18 December 2026): the scene's Undo is bound outside text fields
//! only (`Scope::OutsideText`), which needs the fields marked.
//!
//! The rule reads the sources: a file that builds a `TextField` must name
//! `TEXT_CONTEXT`. Test views (`tests.rs`) are not the window's.

use std::path::{Path, PathBuf};

fn sources(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(directory).expect("the sources are readable") {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs")
            && path.file_name().is_some_and(|name| name != "tests.rs")
        {
            found.push(path);
        }
    }
}

#[test]
fn every_text_field_keeps_its_editing_chords() {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let mut fields = 0;
    for file in files {
        let text = std::fs::read_to_string(&file).expect("a source file");
        if text.contains("TextField::") {
            fields += 1;
            assert!(
                text.contains("TEXT_CONTEXT"),
                "{} builds a text field outside the `TextEntry` key context",
                file.display()
            );
        }
    }
    assert!(fields > 0, "the rule found no text field: it reads nothing");
}
