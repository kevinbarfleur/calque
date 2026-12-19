//! A coverage rule of the control surface: no element takes pointer or
//! keyboard input without declaring an automation node.
//!
//! GPUI keeps what listens for input (its hitboxes, listeners and cursor
//! requests) private, so a frame cannot be searched for an element that
//! takes input but declares nothing. This rule reads the sources instead,
//! those of every crate that draws the window: each builder chain that adds
//! an input listener (`on_click`, `on_mouse_down`, `track_focus`, ...) must
//! declare its node in the same chain (`.automation(...)`, before or after
//! the listener, including through `when` closures), or start from a design
//! system control, which declares its own. The few places that take input
//! for the whole window, or for something that is not a control, are listed
//! in [`EXEMPT`] with the reason; an exemption that matches nothing fails
//! the rule too, so the list stays true.
//!
//! What the toolkit draws inside its own components (scroll bar thumbs, the
//! text inputs' internals, the title bar) is not in these sources; the view
//! tests check that those components carry nodes where the window uses them.
//!
//! The rest of the coverage rules run on the real window: `src/coverage.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use syn::visit::{self, Visit};
use syn::{Attribute, Expr, ExprMethodCall, ImplItemFn, ItemFn, ItemImpl, ItemMod, Stmt};

/// The crates whose sources draw the window.
const CRATES: &[&str] = &["desktop", "ui"];

/// Builder methods that make an element take pointer or keyboard input.
const INPUT: &[&str] = &[
    "on_click",
    "on_mouse_down",
    "on_mouse_up",
    "on_mouse_down_out",
    "on_mouse_up_out",
    "on_mouse_move",
    "on_any_mouse_down",
    "on_drag",
    "on_drag_move",
    "on_drop",
    "on_scroll_wheel",
    "on_scroll",
    "on_hover",
    "on_key_down",
    "on_key_up",
    "on_action",
    "track_focus",
    "track_interaction",
    "cursor_pointer",
    "cursor_col_resize",
    "cursor_row_resize",
    "on_mouse_event",
    "handle_input",
];

/// Methods that pass the element they are called on into a closure and
/// return what the closure built: the chain goes on through them.
const COMBINATORS: &[&str] = &["when", "when_some", "when_none", "when_else", "map"];

/// Design system controls: each declares its own node, from the id and the
/// label its constructor requires. Local aliases are listed with them.
const CONTROLS: &[&str] = &[
    "Button",
    "ActionButton",
    "IconButton",
    "ListRow",
    "Pill",
    // The composer's model chip (F-080).
    "ModelChip",
    // The composer's row chips (F-082): the shared body and the status chip.
    "Chip",
    "StatusChip",
    // The activity chip and its list's running rows, form rows (F-086).
    "ActivityChip",
    "RunningEntry",
    // The child agents chip and its list's rows, form rows (F-089).
    "AgentsChip",
    "AgentEntry",
    // The files chip and its list's rows, form rows (F-109).
    "FilesChip",
    "FileEntry",
    // The plan chip (F-096), on the shared chip body.
    "PlanChip",
    // The Copy of a reply and of a code block (F-102), an icon button.
    "CopyButton",
    // The transcript's jump to the latest message (F-107), an icon button.
    "JumpToLatest",
    "Segmented",
    "Toggle",
    // A question's option, a list row (F-111).
    "ChoiceOption",
    // Rows, tiles and settings rows (F-021, F-023).
    "Tile",
    "DetailRow",
    "ActionRow",
    "NavRow",
    "InfoRow",
    "ChoiceRow",
    "LinkRow",
];

/// Places that take input without a node of their own, and why. The key is
/// the file, the function and the input method.
const EXEMPT: &[(&str, &str, &str, &str)] = &[
    (
        "ui/src/interaction.rs",
        "TrackInteraction for E::track_interaction_and",
        "*",
        "the pointer tracking every control applies to itself; the control declares the node",
    ),
    (
        "desktop/src/shell.rs",
        "Render for Shell::render",
        "track_focus",
        "the window root keeps the keyboard when nothing else has it; `window.focus` gives it back",
    ),
    (
        "desktop/src/shell.rs",
        "Render for Shell::render",
        "on_action",
        "every chord of the command table arrives at the root; each command has its own controls",
    ),
    (
        "desktop/src/shell.rs",
        "Render for Shell::render",
        "on_mouse_move",
        "a resize handle, once grabbed, follows the pointer anywhere in the window; the handle declares `sidebar.edge`",
    ),
    (
        "desktop/src/shell.rs",
        "Render for Shell::render",
        "on_mouse_up",
        "the release that ends a resize, anywhere in the window",
    ),
    (
        "desktop/src/shell/title_bar.rs",
        "Drags for E::drags",
        "on_mouse_down",
        "empty title-bar space: the system takes the press and moves the window; the listener only keeps it from starting a text selection",
    ),
    (
        "desktop/src/shell/tree.rs",
        "Shell::zone_row",
        "on_mouse_down",
        "the slot of a zone's chevron keeps the press from opening the zone's row; the chevron is an icon button that declares its node",
    ),
    (
        "desktop/src/shell/details.rs",
        "Shell::action_button",
        "on_mouse_down",
        "the slot of a row's button keeps the press from selecting the feed's row under it; the button declares its node",
    ),
    (
        "ui/src/group_header.rs",
        "RenderOnce for GroupHeader::render",
        "track_interaction",
        "the pointer over the whole header only shows its action; the header's button and the action declare their nodes",
    ),
];

/// One place where an element takes input.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Site {
    file: String,
    function: String,
    method: String,
    /// The chain declares a node or starts from a control.
    declared: bool,
}

fn native() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn is_test_only(attributes: &[Attribute]) -> bool {
    attributes.iter().any(|attribute| {
        attribute.path().is_ident("cfg") && {
            let tokens = attribute
                .meta
                .require_list()
                .map(|list| list.tokens.to_string());
            tokens.is_ok_and(|tokens| tokens.contains("test"))
        }
    })
}

/// The files of a crate's `src`, without the modules only tests compile.
fn sources(krate: &str) -> Vec<(String, syn::File)> {
    let root = native().join("crates").join(krate).join("src");
    let mut files = Vec::new();
    let mut pending = vec![root.clone()];
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                let parsed = syn::parse_file(&text)
                    .unwrap_or_else(|error| panic!("{} does not parse: {error}", path.display()));
                let relative = path
                    .strip_prefix(native().join("crates"))
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                files.push((relative, parsed));
            }
        }
    }
    // A module declared under `cfg(test)` (or a test-support feature) is a
    // file of its own, or a directory: none of it draws the window.
    let mut excluded = BTreeSet::new();
    for (path, file) in &files {
        let directory = match path.rsplit_once('/') {
            Some((directory, "main.rs" | "lib.rs" | "mod.rs")) => directory.to_string(),
            _ => path.trim_end_matches(".rs").to_string(),
        };
        for item in &file.items {
            if let syn::Item::Mod(module) = item
                && module.content.is_none()
                && is_test_only(&module.attrs)
            {
                excluded.insert(format!("{directory}/{}", module.ident));
            }
        }
    }
    files
        .into_iter()
        .filter(|(path, _)| {
            !excluded.iter().any(|module| {
                path == &format!("{module}.rs") || path.starts_with(&format!("{module}/"))
            })
        })
        .collect()
}

struct Finder<'ast> {
    file: String,
    functions: Vec<String>,
    impls: Vec<String>,
    expressions: Vec<&'ast Expr>,
    sites: Vec<Site>,
}

fn same(a: &Expr, b: &Expr) -> bool {
    std::ptr::eq(a, b)
}

/// The expression a block evaluates to, if it ends with one.
fn tail(block: &syn::Block) -> Option<&Expr> {
    match block.stmts.last() {
        Some(Stmt::Expr(expression, None)) => Some(expression),
        _ => None,
    }
}

/// Whether the element `child` builds is the element `parent` goes on
/// building or returns.
fn continues(parent: &Expr, child: &Expr) -> bool {
    match parent {
        Expr::MethodCall(call) => {
            same(&call.receiver, child)
                || (COMBINATORS.contains(&call.method.to_string().as_str())
                    && call.args.iter().any(|argument| same(argument, child)))
        }
        Expr::Closure(closure) => same(&closure.body, child),
        Expr::Block(block) => tail(&block.block).is_some_and(|last| same(last, child)),
        Expr::Paren(paren) => same(&paren.expr, child),
        Expr::Group(group) => same(&group.expr, child),
        Expr::If(branch) => {
            tail(&branch.then_branch).is_some_and(|last| same(last, child))
                || branch
                    .else_branch
                    .as_ref()
                    .is_some_and(|(_, otherwise)| same(otherwise, child))
        }
        Expr::Match(choice) => choice.arms.iter().any(|arm| same(&arm.body, child)),
        _ => false,
    }
}

/// The methods called along a chain, from `top` down to where it starts,
/// through the closures of its combinators.
fn spine(top: &Expr, methods: &mut BTreeSet<String>) {
    let mut current = top;
    loop {
        match current {
            Expr::MethodCall(call) => {
                methods.insert(call.method.to_string());
                // Inside a combinator's closure the element goes on.
                for argument in &call.args {
                    if let Expr::Closure(closure) = argument {
                        spine(&closure.body, methods);
                    }
                }
                current = &call.receiver;
            }
            Expr::Closure(closure) => current = &closure.body,
            Expr::Paren(paren) => current = &paren.expr,
            Expr::Group(group) => current = &group.expr,
            Expr::Block(block) => match tail(&block.block) {
                Some(last) => current = last,
                None => return,
            },
            _ => return,
        }
    }
}

/// Whether the chain `expression` ends in starts from a design system
/// control's constructor, such as `Button::new(..)`.
fn from_control(expression: &Expr) -> bool {
    let mut current = expression;
    loop {
        match current {
            Expr::MethodCall(call) => current = &call.receiver,
            Expr::Paren(paren) => current = &paren.expr,
            Expr::Group(group) => current = &group.expr,
            Expr::Call(call) => {
                let Expr::Path(path) = &*call.func else {
                    return false;
                };
                let segments: Vec<String> = path
                    .path
                    .segments
                    .iter()
                    .map(|segment| segment.ident.to_string())
                    .collect();
                return segments.len() >= 2
                    && segments.last().is_some_and(|last| last == "new")
                    && CONTROLS.contains(&segments[segments.len() - 2].as_str());
            }
            _ => return false,
        }
    }
}

impl<'ast> Finder<'ast> {
    fn function(&self) -> String {
        self.functions.last().cloned().unwrap_or_default()
    }

    fn site(&mut self, call: &'ast ExprMethodCall) {
        let method = call.method.to_string();
        if !INPUT.contains(&method.as_str()) {
            return;
        }
        // Climb to the outermost expression that still builds this element.
        let mut index = self.expressions.len() - 1;
        while index > 0 && continues(self.expressions[index - 1], self.expressions[index]) {
            index -= 1;
        }
        let mut methods = BTreeSet::new();
        spine(self.expressions[index], &mut methods);
        self.sites.push(Site {
            file: self.file.clone(),
            function: self.function(),
            method,
            declared: from_control(&call.receiver) || methods.contains("automation"),
        });
    }
}

impl<'ast> Visit<'ast> for Finder<'ast> {
    fn visit_item_mod(&mut self, module: &'ast ItemMod) {
        if !is_test_only(&module.attrs) {
            visit::visit_item_mod(self, module);
        }
    }

    fn visit_item_impl(&mut self, block: &'ast ItemImpl) {
        if is_test_only(&block.attrs) {
            return;
        }
        let ty = match &*block.self_ty {
            syn::Type::Path(path) => path
                .path
                .segments
                .last()
                .map(|segment| segment.ident.to_string())
                .unwrap_or_default(),
            _ => String::new(),
        };
        let name = match &block.trait_ {
            Some((_, path, _)) => format!(
                "{} for {ty}",
                path.segments
                    .last()
                    .map(|segment| segment.ident.to_string())
                    .unwrap_or_default()
            ),
            None => ty,
        };
        self.impls.push(name);
        visit::visit_item_impl(self, block);
        self.impls.pop();
    }

    fn visit_impl_item_fn(&mut self, function: &'ast ImplItemFn) {
        if is_test_only(&function.attrs) {
            return;
        }
        // Named after the block, such as `Render for Shell::render`.
        let owner = self.impls.last().cloned().unwrap_or_default();
        self.functions
            .push(format!("{owner}::{}", function.sig.ident));
        visit::visit_impl_item_fn(self, function);
        self.functions.pop();
    }

    fn visit_item_fn(&mut self, function: &'ast ItemFn) {
        if is_test_only(&function.attrs) {
            return;
        }
        self.functions.push(function.sig.ident.to_string());
        visit::visit_item_fn(self, function);
        self.functions.pop();
    }

    fn visit_expr(&mut self, expression: &'ast Expr) {
        self.expressions.push(expression);
        if let Expr::MethodCall(call) = expression {
            self.site(call);
        }
        visit::visit_expr(self, expression);
        self.expressions.pop();
    }
}

fn sites() -> Vec<Site> {
    let mut sites = Vec::new();
    for krate in CRATES {
        for (file, parsed) in sources(krate) {
            let mut finder = Finder {
                file,
                functions: Vec::new(),
                impls: Vec::new(),
                expressions: Vec::new(),
                sites: Vec::new(),
            };
            finder.visit_file(&parsed);
            sites.extend(finder.sites);
        }
    }
    sites
}

fn exemption(site: &Site) -> Option<usize> {
    EXEMPT.iter().position(|(file, function, method, _)| {
        *file == site.file
            && *function == site.function
            && (*method == "*" || *method == site.method)
    })
}

#[test]
fn every_element_that_takes_input_declares_a_node() {
    let sites = sites();
    // The rule sees the inputs it is about, or it reads nothing.
    for (file, method) in [
        ("ui/src/button.rs", "on_click"),
        ("desktop/src/shell/grip.rs", "cursor_col_resize"),
    ] {
        assert!(
            sites
                .iter()
                .any(|site| site.file == file && site.method == method),
            "the rule found no `{method}` in {file}: it no longer reads the sources"
        );
    }

    let mut used = BTreeSet::new();
    let mut missing: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for site in &sites {
        if site.declared {
            continue;
        }
        match exemption(site) {
            Some(index) => {
                used.insert(index);
            }
            None => missing
                .entry(format!("{} in `{}`", site.file, site.function))
                .or_default()
                .push(site.method.clone()),
        }
    }
    assert!(
        missing.is_empty(),
        "elements take input without an automation node; declare one in the same chain \
         (`.automation(Node::new(id, role, label))`) or use a design system control: {missing:#?}"
    );
    let stale: Vec<_> = EXEMPT
        .iter()
        .enumerate()
        .filter(|(index, _)| !used.contains(index))
        .map(|(_, (file, function, method, _))| format!("{file} `{function}` {method}"))
        .collect();
    assert!(
        stale.is_empty(),
        "exemptions that match no element any more: {stale:#?}"
    );
}

/// The rule itself: a chain is declared through `automation` anywhere along
/// it, or a control's constructor, and not otherwise.
#[test]
fn the_rule_tells_a_declared_chain_from_a_bare_one() {
    let check = |source: &str| -> Vec<(String, bool)> {
        let parsed = syn::parse_file(source).unwrap();
        let mut finder = Finder {
            file: "probe.rs".into(),
            functions: Vec::new(),
            impls: Vec::new(),
            expressions: Vec::new(),
            sites: Vec::new(),
        };
        finder.visit_file(&parsed);
        finder
            .sites
            .into_iter()
            .map(|site| (site.method, site.declared))
            .collect()
    };
    assert_eq!(
        check("fn f() { div().on_click(x).child(y).automation(node) }"),
        [("on_click".to_string(), true)]
    );
    assert_eq!(
        check("fn f() { div().automation(node).cursor_pointer() }"),
        [("cursor_pointer".to_string(), true)]
    );
    assert_eq!(
        check("fn f() { div().when(on, |row| row.on_click(x)).automation(node) }"),
        [("on_click".to_string(), true)]
    );
    assert_eq!(
        check("fn f() { Button::new(id, label).on_click(x) }"),
        [("on_click".to_string(), true)]
    );
    assert_eq!(
        check("fn f() { let make = |id| { ListRow::new(id, l).runs(c).on_click(x) }; }"),
        [("on_click".to_string(), true)]
    );
    // A child is an element of its own: the parent's node does not count.
    assert_eq!(
        check("fn f() { div().child(div().on_click(x)).automation(node) }"),
        [("on_click".to_string(), false)]
    );
    assert_eq!(
        check("fn f() { let row = div().on_mouse_down(b, x); row }"),
        [("on_mouse_down".to_string(), false)]
    );
    // Test modules draw nothing in the window.
    assert!(check("#[cfg(test)] mod tests { fn f() { div().on_click(x) } }").is_empty());
}
