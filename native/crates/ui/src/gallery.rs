//! The component gallery: the sections of the design system, one per feature
//! (F-011 to F-026) and the components of later features, assembled into
//! one view, in the active scheme.
//!
//! # Anatomy
//!
//! - A column of sections, as wide as the narrowest sidebar, on the
//!   sidebar's tint: the scheme switch (Dark, Light) at its top, where no
//!   toast lands, then one row per [`Section`], selected for the one shown,
//!   with the feature it comes from as its trailing text.
//! - The page beside it: the section's title and feature, then the section
//!   itself, scrolling as one. The page goes back to its top when another
//!   section shows.
//!
//! A section is made the first time it shows and kept, so it keeps its state
//! (a field's text, a switch, an open menu) while another one shows.
//!
//! # Hosts
//!
//! Toasts and the undo pill are drawn by one stack and one pill host per
//! window. A window that mounts them in its root, as the application's main
//! window does, makes the gallery with [`Gallery::new`] and stands the pill
//! over [`Gallery::composer`]. A window of its own, such as the example,
//! uses [`Gallery::standalone`]: the toast section then draws them itself.
//!
//! # Owner hooks
//!
//! - [`Gallery::navigate_with`]: the owner runs a change of section itself,
//!   such as through its command table, and names that command on the rows.
//!   Without it a row shows its section at once.
//! - [`Gallery::scheme_with`]: how a scheme is applied everywhere. Without it
//!   the design system's theme changes and every window redraws.
//!
//! # Automation
//!
//! `gallery` (region), `gallery.nav` (list) and its rows `gallery.nav.<key>`,
//! `gallery.page` (region, named by the section's title, its key as value),
//! `gallery.title` (heading), `gallery.scheme` (segmented control) with
//! `gallery.scheme.dark` and `gallery.scheme.light`, and `gallery.section`
//! (region, the section with room under it, for captures). Each section is
//! a region `gallery.<key>` and names its own parts `gallery.<key>.<part>`.

pub mod buttons;
pub mod choices;
pub mod composer;
pub mod dialogs;
pub mod disclosure;
pub mod form;
pub mod icons;
pub mod loading;
pub mod motion;
pub mod overlay;
pub mod redrawn;
pub mod rows;
pub mod text_field;
pub mod time;
pub mod toast;
pub mod tokens;
pub mod working_mark;

use crate::automation::{Automation as _, Node, Role};
use crate::list_row::ListRow;
use crate::metrics;
use crate::overlay::Anchor;
use crate::segmented::Segmented;
use crate::theme::{ActiveTheme as _, Scheme, Theme};
use crate::tokens::{space, text};
use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, Entity, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, point, px,
};
use std::collections::HashMap;
use std::rc::Rc;

/// One section of the gallery, in the order of the features that built them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    Tokens,
    Icons,
    Redrawn,
    Motion,
    Overlay,
    Dialogs,
    TextField,
    Toast,
    Loading,
    Buttons,
    Rows,
    Choices,
    Form,
    Disclosure,
    WorkingMark,
    Time,
    Composer,
}

impl Section {
    pub const ALL: [Section; 17] = [
        Self::Tokens,
        Self::Icons,
        Self::Redrawn,
        Self::Motion,
        Self::Overlay,
        Self::Dialogs,
        Self::TextField,
        Self::Toast,
        Self::Loading,
        Self::Buttons,
        Self::Rows,
        Self::Choices,
        Self::Form,
        Self::Disclosure,
        Self::WorkingMark,
        Self::Time,
        Self::Composer,
    ];

    /// Its name in ids and arguments, the one its own parts start with:
    /// `gallery.nav.text_field`, `gallery.text_field.<part>`.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Tokens => "tokens",
            Self::Icons => "icons",
            Self::Redrawn => "redrawn",
            Self::Motion => "motion",
            Self::Overlay => "overlay",
            Self::Dialogs => "dialogs",
            Self::TextField => "text_field",
            Self::Toast => "toast",
            Self::Loading => "loading",
            Self::Buttons => "buttons",
            Self::Rows => "rows",
            Self::Choices => "choices",
            Self::Form => "form",
            Self::Disclosure => "disclosure",
            Self::WorkingMark => "working_mark",
            Self::Time => "time",
            Self::Composer => "composer",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Tokens => "Tokens",
            Self::Icons => "Icons and marks",
            Self::Redrawn => "Redrawn glyphs",
            Self::Motion => "Motion",
            Self::Overlay => "Menus and popovers",
            Self::Dialogs => "Dialogs and alerts",
            Self::TextField => "Text fields",
            Self::Toast => "Toasts and undo pill",
            Self::Loading => "Loader and skeletons",
            Self::Buttons => "Buttons and pills",
            Self::Rows => "Rows and tiles",
            Self::Choices => "Choices",
            Self::Form => "Settings form",
            Self::Disclosure => "Disclosure",
            Self::WorkingMark => "Working mark",
            Self::Time => "Time labels",
            Self::Composer => "Composer card",
        }
    }

    /// The feature of the build plan that made it.
    pub const fn feature(self) -> &'static str {
        match self {
            Self::Tokens => "F-011",
            Self::Icons => "F-012",
            Self::Redrawn => "F-013",
            Self::Motion => "F-014",
            Self::Overlay => "F-015",
            Self::Dialogs => "F-016",
            Self::TextField => "F-017",
            Self::Toast => "F-018",
            Self::Loading => "F-019",
            Self::Buttons => "F-020",
            Self::Rows => "F-021",
            Self::Choices => "F-022",
            Self::Form => "F-023",
            Self::Disclosure => "F-024",
            Self::WorkingMark => "F-025",
            Self::Time => "F-026",
            Self::Composer => "F-076",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|section| section.key() == key)
    }
}

type Navigate = Rc<dyn Fn(Section, &mut Window, &mut App)>;
type ApplyScheme = Rc<dyn Fn(Scheme, &mut Window, &mut App)>;

/// The gallery's view. See the module documentation.
pub struct Gallery {
    section: Section,
    /// The live sections already made, kept while the gallery lives.
    views: HashMap<Section, AnyView>,
    /// The toast section, whose stand-in composer the pill stands over.
    toast: Option<Entity<toast::ToastSection>>,
    /// Whether the toast section draws the window's stack and pill host.
    standalone: bool,
    scroll: ScrollHandle,
    navigate: Option<(SharedString, Navigate)>,
    apply_scheme: Option<ApplyScheme>,
}

impl Gallery {
    /// The gallery for a window whose root draws the toasts and the pill.
    pub fn new(cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self::with_hosts(false))
    }

    /// The gallery for a window of its own: its toast section draws the
    /// toasts and the pill.
    pub fn standalone(cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self::with_hosts(true))
    }

    fn with_hosts(standalone: bool) -> Self {
        Self {
            section: Section::Tokens,
            views: HashMap::new(),
            toast: None,
            standalone,
            scroll: ScrollHandle::new(),
            navigate: None,
            apply_scheme: None,
        }
    }

    /// Hands the change of section to the owner, which names `command` on
    /// the rows and calls [`Gallery::select`] when it runs.
    pub fn navigate_with(
        &mut self,
        command: impl Into<SharedString>,
        handler: impl Fn(Section, &mut Window, &mut App) + 'static,
    ) {
        self.navigate = Some((command.into(), Rc::new(handler)));
    }

    /// How the scheme switch applies a scheme to the whole application.
    pub fn scheme_with(&mut self, handler: impl Fn(Scheme, &mut Window, &mut App) + 'static) {
        self.apply_scheme = Some(Rc::new(handler));
    }

    pub fn section(&self) -> Section {
        self.section
    }

    /// Shows `section`, from its top.
    pub fn select(&mut self, section: Section, cx: &mut Context<Self>) {
        if self.section != section {
            self.section = section;
            self.scroll.set_offset(point(px(0.), px(0.)));
            cx.notify();
        }
    }

    /// The stand-in composer of the toast section while it shows, for the
    /// window's pill host to stand the pill over.
    pub fn composer(&self, cx: &App) -> Option<Anchor> {
        self.toast
            .as_ref()
            .filter(|_| self.section == Section::Toast)
            .map(|toast| toast.read(cx).composer().clone())
    }

    /// The live view of `section`, made the first time it shows.
    fn view(&mut self, section: Section, window: &mut Window, cx: &mut Context<Self>) -> AnyView {
        if let Some(view) = self.views.get(&section) {
            return view.clone();
        }
        let view: AnyView = match section {
            Section::Motion => motion::MotionSection::new(cx).into(),
            Section::Overlay => overlay::OverlaySection::new(cx).into(),
            Section::Dialogs => dialogs::DialogsSection::new(window, cx).into(),
            Section::TextField => text_field::TextFieldSection::new(window, cx).into(),
            Section::Toast => {
                let toast = if self.standalone {
                    toast::ToastSection::new(cx)
                } else {
                    toast::ToastSection::hosted(cx)
                };
                self.toast = Some(toast.clone());
                toast.into()
            }
            Section::Loading => loading::LoadingSection::new(cx).into(),
            Section::Buttons => buttons::ButtonsSection::new(cx).into(),
            Section::Rows => rows::RowsSection::new(cx).into(),
            Section::Choices => choices::ChoicesSection::new(cx).into(),
            Section::Form => form::FormSectionGallery::new(cx).into(),
            Section::Disclosure => disclosure::DisclosureSection::new(cx).into(),
            Section::WorkingMark => working_mark::WorkingMarkSection::new(cx).into(),
            Section::Time => time::TimeSection::new(cx).into(),
            Section::Composer => composer::ComposerSection::new(window, cx).into(),
            // Drawn from the theme on every frame: nothing to keep.
            Section::Tokens | Section::Icons | Section::Redrawn => {
                unreachable!("{section:?} is drawn, not kept")
            }
        };
        self.views.insert(section, view.clone());
        view
    }

    fn content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let drawn = match self.section {
            Section::Tokens => tokens::section(cx),
            Section::Icons => icons::section(cx),
            Section::Redrawn => redrawn::section(cx),
            section => return self.view(section, window, cx).into_any_element(),
        };
        // The live sections name their own region; the drawn ones get theirs
        // here, so every section can be found and captured as `gallery.<key>`.
        let section = self.section;
        div()
            .child(drawn)
            .automation(Node::new(
                format!("gallery.{}", section.key()),
                Role::Region,
                section.title(),
            ))
            .into_any_element()
    }

    /// The scheme switch, at the top of the sections' column: the window's
    /// toasts stand at its top right, so the switch stays reachable under
    /// them.
    fn scheme_switch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let scheme = cx.theme().scheme;
        let apply = self.apply_scheme.clone();
        let schemes = [Scheme::Dark, Scheme::Light];
        Segmented::new(
            "gallery.scheme",
            "Appearance",
            [("dark", "Dark"), ("light", "Light")],
        )
        .stretch(true)
        .selected(if scheme == Scheme::Dark { 0 } else { 1 })
        .on_change(move |index, window, cx| {
            let scheme = schemes[index.min(1)];
            match &apply {
                Some(apply) => apply(scheme, window, cx),
                None => {
                    Theme::set(scheme, cx);
                    cx.refresh_windows();
                }
            }
        })
    }

    fn nav(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let this = cx.entity().downgrade();
        let rows = Section::ALL.map(|section| {
            let this = this.clone();
            let navigate = self.navigate.clone();
            let row = ListRow::new(format!("gallery.nav.{}", section.key()), section.title())
                .trailing(section.feature())
                .selected(section == self.section)
                .on_click(move |_, window, cx| match &navigate {
                    Some((_, navigate)) => navigate(section, window, cx),
                    None => {
                        this.update(cx, |gallery, cx| gallery.select(section, cx))
                            .ok();
                    }
                });
            match &self.navigate {
                Some((command, _)) => row.command(command.clone()),
                None => row,
            }
        });
        div()
            .id("gallery.nav")
            .w(metrics::GALLERY_NAV)
            .h_full()
            .flex_none()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(space::ROW_GAP)
            .p(space::MD)
            .bg(colors.sidebar_tint)
            .child(
                div()
                    .px(space::XS)
                    .pb(space::MD)
                    .child(self.scheme_switch(cx)),
            )
            .child(
                div()
                    .px(space::MD)
                    .pt(space::XS)
                    .pb(space::SM)
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(colors.text_tertiary)
                    .child("Sections"),
            )
            .children(rows)
            .automation(Node::new("gallery.nav", Role::List, "Sections"))
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        div().flex().items_center().gap(space::LG).child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_baseline()
                .gap(space::MD)
                .child(
                    div()
                        .truncate()
                        .text_size(text::HEADLINE.0)
                        .line_height(text::HEADLINE.1)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .child(self.section.title())
                        .automation(Node::new(
                            "gallery.title",
                            Role::Heading,
                            self.section.title(),
                        )),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(text::SMALL.0)
                        .text_color(colors.text_tertiary)
                        .child(self.section.feature()),
                ),
        )
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let content = self.content(window, cx);
        let section = self.section;
        div()
            .size_full()
            .flex()
            .text_color(colors.text)
            .text_size(text::BODY.0)
            .line_height(text::BODY.1)
            .child(self.nav(cx))
            .child(
                div()
                    .id("gallery.page")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .bg(colors.surface)
                    .border_l_1()
                    .border_color(colors.hairline())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(space::XXL)
                            .p(space::XXL)
                            .child(self.header(cx))
                            // The section with room under it for the shadow
                            // of what ends it, so a capture of this frame
                            // shows the section whole.
                            .child(
                                div().pb(space::XXL).child(content).automation(
                                    Node::new("gallery.section", Role::Region, section.title())
                                        .value(section.key()),
                                ),
                            ),
                    )
                    .automation(
                        Node::new("gallery.page", Role::Region, section.title())
                            .value(section.key()),
                    ),
            )
            .automation(
                Node::new("gallery", Role::Region, "Component gallery").value(section.key()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{self, Harness, Options};
    use gpui_kit::TestAppContext;
    use std::collections::HashSet;

    #[test]
    fn every_section_has_its_own_key_title_and_feature() {
        let keys: HashSet<_> = Section::ALL.iter().map(|section| section.key()).collect();
        let titles: HashSet<_> = Section::ALL.iter().map(|section| section.title()).collect();
        let features: HashSet<_> = Section::ALL
            .iter()
            .map(|section| section.feature())
            .collect();
        assert_eq!(keys.len(), Section::ALL.len());
        assert_eq!(titles.len(), Section::ALL.len());
        assert_eq!(features.len(), Section::ALL.len());
        for section in Section::ALL {
            assert_eq!(Section::from_key(section.key()), Some(section));
            // A key is one part of a dotted id.
            assert!(
                section
                    .key()
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '_'),
                "{section:?}"
            );
        }
        assert_eq!(Section::from_key("nothing"), None);
        // In the order of the features that built them: the design
        // system's, F-011 to F-026, then the components of later features.
        let numbers: Vec<u32> = Section::ALL
            .iter()
            .map(|section| section.feature()[2..].parse().unwrap())
            .collect();
        assert_eq!(numbers[..16], (11..=26).collect::<Vec<_>>());
        assert!(
            numbers.windows(2).all(|pair| pair[0] < pair[1]),
            "{numbers:?}"
        );
    }

    fn mount(cx: &TestAppContext, scheme: Scheme) -> Harness<Gallery> {
        testkit::init(cx, scheme);
        let options = Options::new(1320., 900.).scheme(scheme);
        let mut ui = Harness::mount(cx, options, |_, cx| Gallery::standalone(cx));
        ui.frame();
        ui
    }

    #[gpui_kit::test]
    fn every_section_shows_in_both_schemes_with_named_unique_nodes(cx: &mut TestAppContext) {
        for scheme in [Scheme::Dark, Scheme::Light] {
            let mut ui = mount(cx, scheme);
            for section in Section::ALL {
                ui.click(format!("gallery.nav.{}", section.key()).as_str());
                ui.advance(std::time::Duration::from_millis(400));
                let tree = ui.frame();
                tree.assert_no_conflicts();
                let unlabeled: Vec<&str> = tree.unlabeled().map(|node| &*node.id).collect();
                assert!(unlabeled.is_empty(), "{section:?}: {unlabeled:?}");
                let page = tree.expect("gallery.page");
                assert_eq!(page.label, section.title(), "{scheme:?}");
                assert_eq!(page.value.as_deref(), Some(section.key()));
                assert_eq!(tree.expect("gallery.title").label, section.title());
                for other in Section::ALL {
                    let row = tree.expect(&format!("gallery.nav.{}", other.key()));
                    assert_eq!(row.states.selected, other == section, "{other:?}");
                }
                // The section is drawn as its region, on the page.
                let region = tree.expect(&format!("gallery.{}", section.key()));
                assert_eq!(region.role, Role::Region, "{section:?}");
                assert!(
                    tree.subtree("gallery.page")
                        .iter()
                        .any(|node| node.id == region.id),
                    "{scheme:?}: {section:?} is not on the page"
                );
            }
        }
    }

    #[gpui_kit::test]
    fn the_scheme_switch_changes_the_theme_and_a_section_keeps_its_state(cx: &mut TestAppContext) {
        let mut ui = mount(cx, Scheme::Dark);
        assert!(ui.find("gallery.scheme.dark").states.selected);
        ui.click("gallery.scheme.light");
        assert_eq!(ui.read(|_, cx| cx.theme().scheme), Scheme::Light);
        assert!(ui.find("gallery.scheme.light").states.selected);

        // A live section keeps what was done in it while another shows.
        ui.click("gallery.nav.buttons");
        ui.click("gallery.buttons.jump.toggle");
        ui.advance(std::time::Duration::from_millis(300));
        assert!(!ui.frame().contains("gallery.buttons.jump"));
        ui.click("gallery.nav.time");
        assert!(!ui.frame().contains("gallery.buttons"));
        ui.click("gallery.nav.buttons");
        assert!(!ui.frame().contains("gallery.buttons.jump"));
        ui.click("gallery.scheme.dark");
        assert_eq!(ui.read(|_, cx| cx.theme().scheme), Scheme::Dark);
    }

    #[gpui_kit::test]
    fn an_owner_runs_the_navigation_and_names_its_command(cx: &mut TestAppContext) {
        testkit::init(cx, Scheme::Dark);
        let asked = Rc::new(std::cell::RefCell::new(Vec::new()));
        let mut ui = Harness::mount(cx, Options::new(1320., 900.), {
            let asked = asked.clone();
            move |_, cx| {
                let gallery = Gallery::new(cx);
                gallery.update(cx, |gallery, _| {
                    gallery.navigate_with("gallery.section", move |section, _, _| {
                        asked.borrow_mut().push(section)
                    })
                });
                gallery
            }
        });
        let tree = ui.frame();
        assert_eq!(
            tree.expect("gallery.nav.toast").command.as_deref(),
            Some("gallery.section")
        );
        ui.click("gallery.nav.toast");
        assert_eq!(*asked.borrow(), [Section::Toast]);
        // The owner decides: nothing changed until it selects.
        assert_eq!(ui.read(|gallery, _| gallery.section()), Section::Tokens);
        ui.update(|gallery, _, cx| gallery.select(Section::Toast, cx));
        let tree = ui.frame();
        assert!(tree.expect("gallery.nav.toast").states.selected);
        // Hosted by the window: the section draws no stack of its own, and
        // the pill stands over its stand-in composer.
        assert!(tree.contains("gallery.toast.composer"));
        assert!(ui.read(|gallery, cx| gallery.composer(cx)).is_some());
        ui.update(|gallery, _, cx| gallery.select(Section::Time, cx));
        assert!(ui.read(|gallery, cx| gallery.composer(cx)).is_none());
    }
}
