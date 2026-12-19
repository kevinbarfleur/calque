//! Loading in a window: the loader and the skeletons stay absent for 200 ms
//! and then fade in, move only where they can be seen, hold still under
//! reduced motion, and a loading region is busy from its first frame,
//! crossfades to its content and offers Try again after 20 s.
//!
//! The comet and the sheen are painted as paths, which the harness cannot
//! read; the loader's track and its glow are quads, so its opacity and the
//! place of its head are read from them, and whether motion runs is read
//! from the frames it asks for.

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Hsla, IntoElement, Render, TestAppContext, VisualTestContext, Window, div, point, px,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use ui::automation::{Automation as _, Node, Role};
use ui::loader::{Pose, Ring};
use ui::motion::{self, Preference};
use ui::testkit::{self, Harness, Options, Paint};
use ui::{ActiveTheme as _, Loader, LoadingRegion, LoadingSurface, PlaceholderLines, Scheme};

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

fn close(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance
}

fn reduce_motion<V: 'static>(ui: &mut Harness<V>, reduce: bool) {
    // Under the test scheduler the system is never read: `Allow` restores
    // motion.
    let preference = if reduce {
        Preference::Reduce
    } else {
        Preference::Allow
    };
    ui.cx().update(|cx| motion::set_preference(preference, cx));
    ui.settle();
}

/// The harness opens its window in the background, where repeating motion
/// rests; these bring it to the front and send it back.
fn activate<V: 'static>(ui: &mut Harness<V>) {
    let window = ui.window();
    ui.cx()
        .update_window(window, |_, window, _| window.activate_window())
        .unwrap();
    ui.settle();
}

fn deactivate<V: 'static>(ui: &mut Harness<V>) {
    let window = ui.window();
    VisualTestContext::from_window(window, ui.cx()).deactivate_window();
    ui.settle();
}

/// Runs the callbacks waiting for the next frame and says how many there were.
fn deliver_frame<V: 'static>(ui: &mut Harness<V>) -> usize {
    let window = ui.window();
    ui.cx()
        .update_window(window, |_, window, cx| window.simulate_next_frame(cx))
        .unwrap()
}

/// How many next frames one fresh frame asks for: none when every motion
/// in the window rests.
fn requests<V: 'static>(ui: &mut Harness<V>) -> usize {
    deliver_frame(ui);
    ui.frame();
    deliver_frame(ui)
}

fn scale<V: 'static>(ui: &mut Harness<V>) -> f32 {
    let window = ui.window();
    ui.cx()
        .update_window(window, |_, window, _| window.scale_factor())
        .unwrap()
}

// The loader.

struct Host {
    loading: bool,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_start()
            .p(px(20.))
            .when(self.loading, |root| root.child(Loader::new("loader")))
    }
}

fn host(cx: &TestAppContext, scheme: Scheme) -> Harness<Host> {
    let mut ui = Harness::mount(cx, Options::new(200., 200.).scheme(scheme), |_, cx| {
        cx.new(|_| Host { loading: true })
    });
    ui.frame();
    ui
}

fn set_loading(ui: &mut Harness<Host>, loading: bool) {
    ui.update(|host, _, cx| {
        host.loading = loading;
        cx.notify();
    });
    ui.frame();
}

/// The loader's track: the one bordered quad.
fn track<V: 'static>(ui: &mut Harness<V>) -> Option<Paint> {
    ui.paint()
        .into_iter()
        .find(|paint| paint.border_widths.iter().any(|width| *width > 0.))
}

fn track_alpha<V: 'static>(ui: &mut Harness<V>) -> f32 {
    track(ui).map_or(0., |track| track.border_color.a)
}

/// Where the head is, in turns from twelve o'clock: the middle of the glow's
/// round quads, seen from the middle of the track.
fn head<V: 'static>(ui: &mut Harness<V>) -> f32 {
    let paints = ui.paint();
    let track = paints
        .iter()
        .find(|paint| paint.border_widths.iter().any(|width| *width > 0.))
        .expect("the loader paints its track");
    let center = track.bounds.center();
    // The renderer cuts a rounded quad into strips that share its bounds.
    let mut discs: Vec<_> = Vec::new();
    for paint in &paints {
        let round = paint.fill.is_some_and(|fill| fill.a > 0.)
            && paint.border_widths.iter().all(|width| *width == 0.)
            && paint.bounds.width < track.bounds.width
            && close(paint.corner_radii[0] * 2., paint.bounds.width, 1.);
        if round && !discs.contains(&paint.bounds) {
            discs.push(paint.bounds);
        }
    }
    assert_eq!(discs.len(), 3, "the glow is three discs: {discs:?}");
    let discs: Vec<_> = discs.iter().map(|bounds| bounds.center()).collect();
    let x = discs.iter().map(|at| at.x.as_f32()).sum::<f32>() / 3.;
    let y = discs.iter().map(|at| at.y.as_f32()).sum::<f32>() / 3.;
    let (dx, dy) = (x - center.x.as_f32(), y - center.y.as_f32());
    (dx.atan2(-dy) / std::f32::consts::TAU).rem_euclid(1.)
}

/// How far apart two places on the ring are, in turns.
fn apart(a: f32, b: f32) -> f32 {
    let distance = (a - b).rem_euclid(1.);
    distance.min(1. - distance)
}

#[gpui_kit::test]
fn a_loader_is_absent_for_200_ms_then_fades_in(cx: &mut TestAppContext) {
    let mut ui = host(cx, Scheme::Dark);
    assert!(!ui.frame().contains("loader"));
    assert!(
        track(&mut ui).is_none(),
        "nothing is painted while it waits"
    );
    ui.advance(ms(199));
    assert!(!ui.frame().contains("loader"));
    assert!(track(&mut ui).is_none());

    ui.advance(ms(1));
    let tree = ui.frame();
    let node = tree.expect("loader");
    assert_eq!(node.role, Role::Status);
    assert_eq!(node.label.as_ref(), "Loading");
    assert!(node.states.busy);
    assert_eq!((node.bounds.width, node.bounds.height), (20., 20.));
    tree.assert_no_conflicts();
    assert_eq!(track_alpha(&mut ui), 0., "the fade starts from nothing");

    ui.advance(ms(60));
    let fading = track_alpha(&mut ui);
    assert!(fading > 0. && fading < 0.12, "{fading}");
    ui.advance(ms(60));
    assert!(close(track_alpha(&mut ui), 0.12, 1e-3));
}

#[gpui_kit::test]
fn the_track_is_a_device_pixel_ring_around_the_box(cx: &mut TestAppContext) {
    let mut ui = host(cx, Scheme::Dark);
    ui.advance(ms(320));
    let scale = scale(&mut ui);
    let ring = Ring::fit(point(20., 20.), 20., scale);
    let track = track(&mut ui).unwrap();
    let outer = ring.radius + ring.thickness / 2.;
    assert!(close(track.bounds.width, 2. * outer, 1e-3));
    assert!(close(track.bounds.height, 2. * outer, 1e-3));
    assert!(close(track.border_widths[0], ring.thickness, 1e-3));
    assert!(close(track.corner_radii[0], outer, 1e-3));
    let center = track.bounds.center();
    assert!(close(center.x.as_f32(), 30., 0.5) && close(center.y.as_f32(), 30., 0.5));
}

#[gpui_kit::test]
fn a_loader_leaves_at_once_when_loading_ends(cx: &mut TestAppContext) {
    let mut ui = host(cx, Scheme::Dark);
    ui.advance(ms(320));
    assert!(ui.frame().contains("loader"));
    set_loading(&mut ui, false);
    assert!(!ui.frame().contains("loader"));
    assert!(track(&mut ui).is_none());
}

#[gpui_kit::test]
fn a_quick_load_never_shows_the_loader(cx: &mut TestAppContext) {
    let mut ui = host(cx, Scheme::Dark);
    ui.advance(ms(150));
    set_loading(&mut ui, false);
    ui.advance(ms(500));
    assert!(!ui.frame().contains("loader"));
    // The next load waits its 200 ms again.
    set_loading(&mut ui, true);
    ui.advance(ms(199));
    assert!(!ui.frame().contains("loader"));
    ui.advance(ms(1));
    assert!(ui.frame().contains("loader"));
}

#[gpui_kit::test]
fn the_comet_turns_only_in_an_active_window(cx: &mut TestAppContext) {
    let mut ui = host(cx, Scheme::Dark);
    ui.advance(ms(320));
    // In the background it rests in its still pose and asks for nothing.
    assert!(apart(head(&mut ui), Pose::REST.head) < 0.02);
    assert_eq!(requests(&mut ui), 0);

    activate(&mut ui);
    ui.frame();
    assert!(requests(&mut ui) > 0, "a running comet asks for frames");
    ui.advance(ms(250));
    let turned = head(&mut ui);
    let expected = Pose::at(ms(250)).head;
    assert!(
        apart(turned, expected) < 0.03,
        "{turned} against {expected}"
    );

    deactivate(&mut ui);
    assert!(apart(head(&mut ui), Pose::REST.head) < 0.02);
    assert_eq!(requests(&mut ui), 0, "an inactive window costs nothing");
}

/// A loader at the top of a list that scrolls.
struct Scrolled;

impl Render for Scrolled {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            div()
                .id("list")
                .w(px(200.))
                .h(px(100.))
                .overflow_y_scroll()
                .child(Loader::new("loader"))
                .child(div().w_full().h(px(2000.)))
                .automation(Node::new("list", Role::List, "List")),
        )
    }
}

#[gpui_kit::test]
fn off_screen_the_comet_rests_and_starts_again_in_view(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::new(300., 300.), |_, cx| cx.new(|_| Scrolled));
    activate(&mut ui);
    ui.advance(ms(320));
    assert!(requests(&mut ui) > 0);

    ui.scroll("list", point(px(0.), px(-500.)));
    // The frame that finds it hidden still asks for one more; the next
    // rests.
    ui.frame();
    assert_eq!(requests(&mut ui), 0, "a hidden loader asks for nothing");
    assert!(ui.find("loader").states.clipped);
    ui.advance(ms(1000));
    assert_eq!(requests(&mut ui), 0);

    ui.scroll("list", point(px(0.), px(500.)));
    // Seen again, it asks for the frame in which it starts over.
    assert!(requests(&mut ui) > 0);
    ui.frame();
    assert!(apart(head(&mut ui), Pose::REST.head) < 0.02);
    ui.advance(ms(250));
    assert!(apart(head(&mut ui), Pose::at(ms(250)).head) < 0.03);
}

#[gpui_kit::test]
fn under_reduced_motion_the_loader_holds_still_and_breathes(cx: &mut TestAppContext) {
    let mut ui = host(cx, Scheme::Dark);
    reduce_motion(&mut ui, true);
    activate(&mut ui);
    ui.advance(ms(320));

    let (mut faintest, mut fullest) = (f32::MAX, f32::MIN);
    for _ in 0..30 {
        ui.advance(ms(100));
        assert!(
            apart(head(&mut ui), Pose::REST.head) < 0.02,
            "the comet never moves"
        );
        let alpha = track_alpha(&mut ui);
        faintest = faintest.min(alpha);
        fullest = fullest.max(alpha);
    }
    // A breath from the full track down to 0.4 of it and back.
    assert!(close(fullest, 0.12, 0.004), "{fullest}");
    assert!(close(faintest, 0.4 * 0.12, 0.004), "{faintest}");

    // In the background even the breath rests.
    deactivate(&mut ui);
    assert_eq!(requests(&mut ui), 0);
    let still = track_alpha(&mut ui);
    ui.advance(ms(700));
    assert_eq!(track_alpha(&mut ui), still);
    assert!(close(still, 0.12, 1e-3));
    reduce_motion(&mut ui, false);
}

#[gpui_kit::test]
fn the_loader_is_drawn_in_the_text_colour_of_each_scheme(cx: &mut TestAppContext) {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let mut ui = host(cx, scheme);
        ui.advance(ms(320));
        let text = ui.read(|_, cx| cx.theme().colors.text);
        let track = track(&mut ui).unwrap();
        assert!(testkit::same_color(
            track.border_color,
            Hsla { a: 0.12, ..text },
            0.003
        ));
    }
}

// The skeletons.

struct Lines;

impl Render for Lines {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(320.)).child(
            PlaceholderLines::new("lines", [0.38, 0.84, 0.66])
                .label("Loading the conversation")
                .surface(px(84.)),
        )
    }
}

fn lines(cx: &TestAppContext, scheme: Scheme) -> Harness<Lines> {
    let mut ui = Harness::mount(cx, Options::new(400., 300.).scheme(scheme), |_, cx| {
        cx.new(|_| Lines)
    });
    ui.frame();
    ui
}

/// The bars painted, top to bottom. The renderer cuts a rounded quad into
/// strips that share its bounds: each bar is counted once.
fn bars<V: 'static>(ui: &mut Harness<V>, height: f32) -> Vec<Paint> {
    let mut bars: Vec<Paint> = Vec::new();
    for paint in ui.paint() {
        let bar =
            close(paint.bounds.height, height, 1e-3) && paint.fill.is_some_and(|fill| fill.a > 0.);
        if !bar {
            continue;
        }
        // Only the strips at the ends carry the rounding.
        match bars.iter_mut().find(|seen| seen.bounds == paint.bounds) {
            Some(seen) => {
                for (kept, radius) in seen.corner_radii.iter_mut().zip(paint.corner_radii) {
                    *kept = kept.max(radius);
                }
            }
            None => bars.push(paint),
        }
    }
    bars.sort_by(|a, b| a.bounds.y.total_cmp(&b.bounds.y));
    bars
}

#[gpui_kit::test]
fn placeholder_lines_wait_then_fade_in_with_the_transcript_geometry(cx: &mut TestAppContext) {
    let mut ui = lines(cx, Scheme::Dark);
    assert!(!ui.frame().contains("lines"));
    ui.advance(ms(199));
    assert!(!ui.frame().contains("lines"));
    assert!(
        bars(&mut ui, 12.).is_empty(),
        "nothing is painted while they wait"
    );

    // The fade starts on the first frame drawn after the delay.
    ui.advance(ms(1));
    assert!(ui.frame().contains("lines"));
    ui.advance(ms(60));
    let fading = bars(&mut ui, 12.);
    assert_eq!(fading.len(), 3);
    let alpha = fading[0].fill.unwrap().a;
    assert!(alpha > 0. && alpha < 0.065, "{alpha}");

    ui.advance(ms(60));
    let tree = ui.frame();
    let node = tree.expect("lines");
    assert_eq!(node.role, Role::Region);
    assert_eq!(node.label.as_ref(), "Loading the conversation");
    assert!(node.states.busy);
    // Three bars of 12, 10 apart, then the block 2 further down: 84 high.
    assert_eq!(node.bounds.height, 3. * 12. + 3. * 10. + 2. + 84.);
    assert!(
        !tree.contains("lines.surface"),
        "the block belongs to the lines"
    );

    let colors = ui.read(|_, cx| cx.theme().colors);
    let painted = bars(&mut ui, 12.);
    for (bar, (width, top)) in painted.iter().zip([(0.38, 0.), (0.84, 22.), (0.66, 44.)]) {
        assert!(
            close(bar.bounds.width, 320. * width, 0.5),
            "{:?}",
            bar.bounds
        );
        assert_eq!(bar.bounds.y, top);
        assert!(bar.corner_radii[0] >= 6.);
        assert!(testkit::same_color(
            bar.fill.unwrap(),
            colors.placeholder(),
            0.002
        ));
    }
    // On screen, a bar is the placeholder wash over whatever lies beneath.
    let ground = ui.fill_at(point(px(390.), px(290.)));
    let middle = point(px(320. * 0.38 / 2.), px(6.));
    assert!(testkit::same_color(
        ui.fill_at(middle),
        ui::theme::over(colors.placeholder(), ground.into()),
        0.003
    ));
}

#[gpui_kit::test]
fn placeholder_bars_take_the_fill_of_each_scheme(cx: &mut TestAppContext) {
    let mut dark = lines(cx, Scheme::Dark);
    dark.advance(ms(320));
    let fill = bars(&mut dark, 12.)[0].fill.unwrap();
    assert!(close(fill.a, 0.065, 1e-3) && fill.l > 0.99);

    let mut light = lines(cx, Scheme::Light);
    light.advance(ms(320));
    let fill = bars(&mut light, 12.)[0].fill.unwrap();
    assert!(close(fill.a, 0.055, 1e-3) && fill.l < 0.01);
}

struct Surface {
    visible: bool,
}

impl Render for Surface {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().p(px(10.)).child(
            LoadingSurface::new("surface")
                .visible(self.visible)
                .w(px(240.))
                .h(px(120.)),
        )
    }
}

#[gpui_kit::test]
fn the_sheen_sweeps_only_when_it_can_be_seen(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::new(400., 300.), |_, cx| {
        cx.new(|_| Surface { visible: true })
    });
    ui.frame();
    assert!(!ui.frame().contains("surface"));
    ui.advance(ms(320));
    let node = ui.find("surface");
    assert_eq!(node.role, Role::Region);
    assert!(node.states.busy);
    assert_eq!((node.bounds.width, node.bounds.height), (240., 120.));

    assert_eq!(requests(&mut ui), 0, "the background window rests");
    activate(&mut ui);
    assert!(
        requests(&mut ui) > 0,
        "the sheen sweeps in an active window"
    );

    reduce_motion(&mut ui, true);
    assert_eq!(requests(&mut ui), 0, "a still sheen under reduced motion");
    reduce_motion(&mut ui, false);
    assert!(requests(&mut ui) > 0);

    ui.update(|surface, _, cx| {
        surface.visible = false;
        cx.notify();
    });
    assert_eq!(
        requests(&mut ui),
        0,
        "it rests where the caller says it is unseen"
    );
}

// The loading region.

struct Region {
    loading: bool,
    lines: bool,
    retries: Rc<Cell<usize>>,
}

impl Render for Region {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let retries = self.retries.clone();
        let content = div().size_full().bg(colors.text).automation(Node::new(
            "content",
            Role::Region,
            "Content",
        ));
        let mut region = LoadingRegion::new("region", "Conversation", self.loading)
            .centered()
            .slow_detail("The agent server may be busy.")
            .on_retry(move |_, _| retries.set(retries.get() + 1))
            .content(content)
            .size_full();
        if self.lines {
            region = region.placeholder(
                PlaceholderLines::new("region.lines", [0.38, 0.84, 0.66])
                    .surface(px(84.))
                    .max_w(px(320.)),
            );
        }
        div().w(px(480.)).h(px(360.)).child(region)
    }
}

fn region(cx: &TestAppContext, lines: bool) -> Harness<Region> {
    let mut ui = Harness::mount(cx, Options::new(600., 500.), move |_, cx| {
        cx.new(|_| Region {
            loading: true,
            lines,
            retries: Rc::new(Cell::new(0)),
        })
    });
    ui.frame();
    ui
}

fn finish(ui: &mut Harness<Region>) {
    ui.update(|region, _, cx| {
        region.loading = false;
        cx.notify();
    });
    ui.frame();
}

/// The content's opacity: its fill is the opaque text colour.
fn content_alpha(ui: &mut Harness<Region>) -> f32 {
    let text = ui.read(|_, cx| cx.theme().colors.text);
    ui.paint()
        .into_iter()
        .filter_map(|paint| paint.fill)
        .find(|fill| fill.a > 0. && testkit::same_color(Hsla { a: 1., ..*fill }, text, 0.002))
        .map_or(0., |fill| fill.a)
}

#[gpui_kit::test]
fn a_region_is_busy_at_once_and_a_quick_load_shows_its_content_at_once(cx: &mut TestAppContext) {
    let mut ui = region(cx, false);
    let tree = ui.frame();
    let node = tree.expect("region");
    assert_eq!(node.role, Role::Region);
    assert_eq!(node.label.as_ref(), "Conversation");
    assert!(node.states.busy, "busy before anything shows");
    assert!(!tree.contains("region.loader"));
    assert!(!tree.contains("content"));

    ui.advance(ms(100));
    finish(&mut ui);
    let tree = ui.frame();
    assert!(!tree.expect("region").states.busy);
    assert!(tree.contains("content"));
    assert!(!tree.contains("region.loader"));
    assert_eq!(content_alpha(&mut ui), 1., "nothing to crossfade from");
    tree.assert_no_conflicts();
}

#[gpui_kit::test]
fn a_region_shows_its_loader_centred_after_the_delay(cx: &mut TestAppContext) {
    let mut ui = region(cx, false);
    ui.advance(ms(199));
    assert!(!ui.frame().contains("region.loader"));
    ui.advance(ms(1));
    let loader = ui.find("region.loader");
    assert!(close(loader.bounds.center().x.as_f32(), 240., 0.5));
    assert!(close(loader.bounds.center().y.as_f32(), 180., 0.5));
}

#[gpui_kit::test]
fn a_region_crossfades_from_its_skeleton_to_its_content(cx: &mut TestAppContext) {
    let mut ui = region(cx, true);
    ui.advance(ms(320));
    assert!(ui.frame().contains("region.lines"));
    assert_eq!(content_alpha(&mut ui), 0.);

    finish(&mut ui);
    let tree = ui.frame();
    assert!(
        !tree.expect("region").states.busy,
        "done as soon as it loads"
    );
    assert!(tree.contains("region.lines") && tree.contains("content"));

    ui.advance(ms(80));
    let skeleton = bars(&mut ui, 12.)[0].fill.unwrap().a / 0.065;
    let content = content_alpha(&mut ui);
    assert!(skeleton > 0. && skeleton < 1., "{skeleton}");
    assert!(content > 0. && content < 1., "{content}");
    assert!(
        close(skeleton + content, 1., 0.01),
        "one clock: {skeleton} + {content}"
    );

    ui.advance(ms(80));
    assert!(!ui.frame().contains("region.lines"));
    assert_eq!(content_alpha(&mut ui), 1.);
}

#[gpui_kit::test]
fn the_crossfade_keeps_its_timing_under_reduced_motion(cx: &mut TestAppContext) {
    let mut ui = region(cx, true);
    reduce_motion(&mut ui, true);
    ui.advance(ms(320));
    finish(&mut ui);
    ui.advance(ms(80));
    let content = content_alpha(&mut ui);
    assert!(content > 0. && content < 1., "{content}");
    ui.advance(ms(80));
    assert_eq!(content_alpha(&mut ui), 1.);
    reduce_motion(&mut ui, false);
}

#[gpui_kit::test]
fn a_slow_load_offers_try_again_and_then_waits_again(cx: &mut TestAppContext) {
    let mut ui = region(cx, true);
    ui.advance(ms(19_999));
    assert!(!ui.frame().contains("region.slow"));
    ui.advance(ms(1));
    let tree = ui.frame();
    let notice = tree.expect("region.slow");
    assert_eq!(notice.role, Role::Notice);
    assert_eq!(
        notice.label.as_ref(),
        "This is taking longer than usual. The agent server may be busy."
    );
    let retry = tree.expect("region.retry");
    assert_eq!(retry.role, Role::Button);
    assert_eq!(retry.label.as_ref(), "Try again");
    assert!(tree.expect("region").states.busy);

    ui.advance(ms(120));
    ui.click("region.retry");
    assert_eq!(ui.read(|region, _| region.retries.get()), 1);
    ui.advance(ms(120));
    assert!(!ui.frame().contains("region.slow"), "Try again hides it");
    ui.advance(ms(19_760));
    assert!(!ui.frame().contains("region.slow"));
    ui.advance(ms(120));
    assert!(ui.frame().contains("region.slow"), "and waits 20 s again");

    finish(&mut ui);
    assert!(!ui.frame().contains("region.slow"));
}
