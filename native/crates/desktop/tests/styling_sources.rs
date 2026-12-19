//! A rule of the design system: no view carries its own styling literal.
//!
//! Colours, sizes, shadows and fractions come from the design system's token
//! sources (`ui::theme`, `ui::tokens`, `ui::metrics`, and `ui::motion` for
//! timing), so a screen cannot drift from the system. This rule reads the
//! sources of the desktop views and of the design system's controls and
//! fails on:
//!
//! - a pixel literal, `px(<number>)`, other than zero;
//! - a fraction literal, `relative(<number>)`, other than zero and one;
//! - a colour made of numbers: `rgb(..)`, `rgba(..)`, `hsla(..)` or an `Hsla { .. }`;
//! - a shadow written out: a `BoxShadow { .. }`;
//! - an opacity literal, `.opacity(<number>)`.
//!
//! Zero is not a style: `px(0.)` compares or resets. The token sources are not
//! read. The few literals that are not styling are listed in [`EXEMPT`] with
//! the reason; an exemption that matches nothing fails the rule, so the list
//! stays true.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use syn::punctuated::Punctuated;
use syn::visit::{self, Visit};
use syn::{
    Attribute, Expr, ExprCall, ExprMethodCall, ExprStruct, ImplItemConst, ImplItemFn, ItemConst,
    ItemFn, ItemImpl, ItemMod, ItemStatic, Lit, Macro, Token, UnOp,
};

/// The crates whose views must draw from the tokens.
const CRATES: &[&str] = &["desktop", "ui"];

/// The token sources: the only places a styling literal may be written.
const TOKEN_SOURCES: &[&str] = &[
    "ui/src/theme.rs",
    "ui/src/tokens.rs",
    "ui/src/metrics.rs",
    "ui/src/fonts.rs",
    "ui/src/motion.rs",
    "ui/src/motion/",
    "desktop/src/metrics.rs",
];

/// Literals that are not styling, and why. The key is the file, the item
/// (function or constant) and the literal as the rule names it.
/// Hideout exempts its palette's rise (`desktop/src/palette/view.rs`), a
/// motion distance; the shell has no palette, so nothing is exempt yet.
const EXEMPT: &[(&str, &str, &str, &str)] = &[];

/// One styling literal in a view.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Site {
    file: String,
    item: String,
    literal: String,
}

/// The `native` folder to read. `STYLING_SOURCES_ROOT` points the rule at
/// another copy, such as the sources of an earlier commit.
fn native() -> PathBuf {
    std::env::var_os("STYLING_SOURCES_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
}

/// Whether an item compiles only for tests, the test harness or the gallery.
fn is_excluded(attributes: &[Attribute]) -> bool {
    attributes.iter().any(|attribute| {
        attribute.path().is_ident("cfg") && {
            let tokens = attribute
                .meta
                .require_list()
                .map(|list| list.tokens.to_string());
            tokens.is_ok_and(|tokens| tokens.contains("test") || tokens.contains("gallery"))
        }
    })
}

/// The files of a crate's `src`, without the token sources and the modules
/// only tests or the gallery compile.
fn sources(krate: &str) -> Vec<(String, syn::File)> {
    let root = native().join("crates").join(krate).join("src");
    let mut files = Vec::new();
    let mut pending = vec![root];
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
    // A module declared under `cfg(test)`, a test-support or a gallery
    // feature is a file of its own, or a directory.
    let mut excluded = BTreeSet::new();
    for (path, file) in &files {
        let directory = match path.rsplit_once('/') {
            Some((directory, "main.rs" | "lib.rs" | "mod.rs")) => directory.to_string(),
            _ => path.trim_end_matches(".rs").to_string(),
        };
        for item in &file.items {
            if let syn::Item::Mod(module) = item
                && module.content.is_none()
                && is_excluded(&module.attrs)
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
        .filter(|(path, _)| {
            !TOKEN_SOURCES
                .iter()
                .any(|source| path == source || (source.ends_with('/') && path.starts_with(source)))
        })
        .collect()
}

/// The number a literal expression holds, such as `6.` or `-2.`.
fn number(expression: &Expr) -> Option<f64> {
    match expression {
        Expr::Lit(literal) => match &literal.lit {
            Lit::Float(value) => value.base10_parse().ok(),
            Lit::Int(value) => value.base10_parse().ok(),
            _ => None,
        },
        Expr::Unary(unary) if matches!(unary.op, UnOp::Neg(_)) => {
            number(&unary.expr).map(|value| -value)
        }
        Expr::Paren(paren) => number(&paren.expr),
        Expr::Group(group) => number(&group.expr),
        _ => None,
    }
}

fn last_segment(path: &syn::Path) -> String {
    path.segments
        .last()
        .map(|segment| segment.ident.to_string())
        .unwrap_or_default()
}

struct Finder {
    file: String,
    items: Vec<String>,
    impls: Vec<String>,
    sites: Vec<Site>,
}

impl Finder {
    fn new(file: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            items: Vec::new(),
            impls: Vec::new(),
            sites: Vec::new(),
        }
    }

    fn site(&mut self, literal: String) {
        self.sites.push(Site {
            file: self.file.clone(),
            item: self.items.last().cloned().unwrap_or_default(),
            literal,
        });
    }

    fn within<T>(&mut self, name: String, visit: impl FnOnce(&mut Self) -> T) -> T {
        self.items.push(name);
        let result = visit(self);
        self.items.pop();
        result
    }

    fn owned(&self, name: &syn::Ident) -> String {
        match self.impls.last() {
            Some(owner) => format!("{owner}::{name}"),
            None => name.to_string(),
        }
    }
}

impl<'ast> Visit<'ast> for Finder {
    fn visit_item_mod(&mut self, module: &'ast ItemMod) {
        if !is_excluded(&module.attrs) {
            visit::visit_item_mod(self, module);
        }
    }

    fn visit_item_impl(&mut self, block: &'ast ItemImpl) {
        if is_excluded(&block.attrs) {
            return;
        }
        let ty = match &*block.self_ty {
            syn::Type::Path(path) => last_segment(&path.path),
            _ => String::new(),
        };
        let name = match &block.trait_ {
            Some((_, path, _)) => format!("{} for {ty}", last_segment(path)),
            None => ty,
        };
        self.impls.push(name);
        visit::visit_item_impl(self, block);
        self.impls.pop();
    }

    fn visit_impl_item_fn(&mut self, function: &'ast ImplItemFn) {
        if !is_excluded(&function.attrs) {
            let name = self.owned(&function.sig.ident);
            self.within(name, |this| visit::visit_impl_item_fn(this, function));
        }
    }

    fn visit_impl_item_const(&mut self, constant: &'ast ImplItemConst) {
        let name = self.owned(&constant.ident);
        self.within(name, |this| visit::visit_impl_item_const(this, constant));
    }

    fn visit_item_fn(&mut self, function: &'ast ItemFn) {
        if !is_excluded(&function.attrs) {
            let name = function.sig.ident.to_string();
            self.within(name, |this| visit::visit_item_fn(this, function));
        }
    }

    fn visit_item_const(&mut self, constant: &'ast ItemConst) {
        let name = constant.ident.to_string();
        self.within(name, |this| visit::visit_item_const(this, constant));
    }

    fn visit_item_static(&mut self, item: &'ast ItemStatic) {
        let name = item.ident.to_string();
        self.within(name, |this| visit::visit_item_static(this, item));
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if let Expr::Path(path) = &*call.func {
            let function = last_segment(&path.path);
            let argument = call.args.first().and_then(number);
            match (function.as_str(), argument) {
                ("px", Some(value)) if value != 0. => self.site(format!("px({value})")),
                ("relative", Some(value)) if value != 0. && value != 1. => {
                    self.site(format!("relative({value})"))
                }
                ("rgb" | "rgba" | "hsla", _) => self.site(format!("{function}(..)")),
                _ => {}
            }
        }
        visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        if call.method == "opacity"
            && let Some(value) = call.args.first().and_then(number)
        {
            self.site(format!("opacity({value})"));
        }
        visit::visit_expr_method_call(self, call);
    }

    fn visit_expr_struct(&mut self, literal: &'ast ExprStruct) {
        let name = last_segment(&literal.path);
        // A colour derived from a token, such as one faded by a computed
        // opacity, is not a literal; one with a number in it is.
        let numeric = literal
            .fields
            .iter()
            .any(|field| number(&field.expr).is_some());
        if name == "BoxShadow" || (name == "Hsla" && numeric) {
            self.site(format!("{name} {{ .. }}"));
        }
        visit::visit_expr_struct(self, literal);
    }

    /// Macro bodies, such as `vec![BoxShadow { .. }]`, are read as a list of
    /// expressions when they are one.
    fn visit_macro(&mut self, mac: &'ast Macro) {
        if let Ok(expressions) =
            mac.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated)
        {
            for expression in &expressions {
                self.visit_expr(expression);
            }
        }
    }
}

fn sites() -> Vec<Site> {
    let mut sites = Vec::new();
    for krate in CRATES {
        for (file, parsed) in sources(krate) {
            let mut finder = Finder::new(file);
            finder.visit_file(&parsed);
            sites.extend(finder.sites);
        }
    }
    sites
}

fn exemption(site: &Site) -> Option<usize> {
    EXEMPT.iter().position(|(file, item, literal, _)| {
        *file == site.file && *item == site.item && *literal == site.literal
    })
}

#[test]
fn views_draw_from_the_tokens() {
    // The rule reads the views it is about, and not the token sources.
    let read: BTreeSet<String> = CRATES
        .iter()
        .flat_map(|krate| sources(krate))
        .map(|(file, _)| file)
        .collect();
    for file in [
        "desktop/src/shell.rs",
        "desktop/src/shell/board.rs",
        "ui/src/button.rs",
        "ui/src/tooltip.rs",
    ] {
        assert!(read.contains(file), "the rule no longer reads {file}");
    }
    for file in [
        "ui/src/theme.rs",
        "ui/src/tokens.rs",
        "ui/src/metrics.rs",
        "desktop/src/metrics.rs",
    ] {
        assert!(!read.contains(file), "{file} is a token source");
    }

    let mut used = BTreeSet::new();
    let mut literals: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for site in sites() {
        match exemption(&site) {
            Some(index) => {
                used.insert(index);
            }
            None => literals
                .entry(format!("{} in `{}`", site.file, site.item))
                .or_default()
                .push(site.literal),
        }
    }
    assert!(
        literals.is_empty(),
        "views carry styling literals; take them from `ui::theme`, `ui::tokens` or \
         `ui::metrics`, or add the missing token there: {literals:#?}"
    );
    let stale: Vec<_> = EXEMPT
        .iter()
        .enumerate()
        .filter(|(index, _)| !used.contains(index))
        .map(|(_, (file, item, literal, _))| format!("{file} `{item}` {literal}"))
        .collect();
    assert!(
        stale.is_empty(),
        "exemptions that match no literal any more: {stale:#?}"
    );
}

/// The rule itself: what it reports, and what it leaves alone.
#[test]
fn the_rule_tells_a_literal_from_a_token() {
    let check = |source: &str| -> Vec<(String, String)> {
        let parsed = syn::parse_file(source).unwrap();
        let mut finder = Finder::new("probe.rs");
        finder.visit_file(&parsed);
        finder
            .sites
            .into_iter()
            .map(|site| (site.item, site.literal))
            .collect()
    };
    let one = |item: &str, literal: &str| vec![(item.to_string(), literal.to_string())];

    assert_eq!(check("fn f() { div().size(px(6.)) }"), one("f", "px(6)"));
    assert_eq!(check("fn f() { div().top(-px(44.)) }"), one("f", "px(44)"));
    assert_eq!(check("fn f() { div().ml(px(-2.)) }"), one("f", "px(-2)"));
    assert_eq!(check("const W: Pixels = px(34.);"), one("W", "px(34)"));
    assert_eq!(
        check("impl Shell { fn view(&self) { div().max_w(relative(0.9)) } }"),
        one("Shell::view", "relative(0.9)")
    );
    assert_eq!(
        check(
            "fn f() { div().shadow(vec![BoxShadow { color, offset, blur_radius, spread_radius, inset: false }]) }"
        ),
        one("f", "BoxShadow { .. }")
    );
    assert_eq!(
        check("fn f() { div().bg(rgb(0xffffff)) }"),
        one("f", "rgb(..)")
    );
    assert_eq!(
        check("fn f() { div().bg(Hsla { h: 0., s: 0., l: 1., a: 0.5 }) }"),
        one("f", "Hsla { .. }")
    );
    assert!(check("fn f() { div().border_color(Hsla { a: color.a * fade, ..color }) }").is_empty());
    assert_eq!(
        check("fn f() { div().opacity(0.4) }"),
        one("f", "opacity(0.4)")
    );
    // Tokens, variables and zero are not literals of style.
    assert!(check("fn f() { div().size(dot::MEDIUM).w(relative(ratio)) }").is_empty());
    assert!(check("fn f() { div().opacity(visibility).w(relative(1.)) }").is_empty());
    assert!(check("fn f() { if width > px(0.) { div().top(px(0.)) } }").is_empty());
    assert!(check("fn f() { div().w(px(width)) }").is_empty());
    // Tests and the gallery draw nothing in the application.
    assert!(check("#[cfg(test)] mod tests { fn f() { px(6.) } }").is_empty());
    assert!(check("#[cfg(feature = \"gallery\")] mod gallery { fn f() { px(6.) } }").is_empty());
}
