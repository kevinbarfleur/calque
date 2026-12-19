//! The measured reveal: a body opening to its own height and closing to
//! nothing, such as a disclosure's content or a group's rows.
//!
//! The height follows the list's fold ([`super::fold`], the reference
//! spring) from 0 to the content's measured height, clipped, and can be sent
//! back mid-way. The content is built only while it shows: a closed body
//! costs one spring sample per frame. Under reduced motion the body adopts
//! its full height or vanishes at once.
//!
//! Only a change of `open` moves: a body that is open the first time it is
//! drawn takes its height at once, as the list's first build and the rows a
//! server adds land at once (MOT-04: the reference animates a toggle, never
//! data). While it rests open the body is laid out as any other element, so
//! what it holds may grow or shrink without motion; its height is measured
//! on every frame it is drawn, so a close starts from the height it shows.
//! A body opening from nothing is drawn at no height on the frame it is
//! sent off, where the spring has not moved yet, and measured then: it sets
//! off on the same frame as the fold's chevron ([`super::fold::turning`]).

use super::fold::{self, Moves};
use crate::interaction::child_id;
use gpui_kit::{
    AnyElement, App, ElementId, IntoElement as _, ParentElement as _, Pixels, Styled as _, Window,
    div,
};

/// What the reveal keeps between frames.
#[derive(Clone, Copy, Default)]
struct Body {
    /// The content's own height on the last frame it was drawn; `None`
    /// while the body is closed and at rest.
    height: Option<Pixels>,
}

fn body(id: &ElementId, window: &mut Window, cx: &mut App) -> gpui_kit::Entity<Body> {
    window.use_keyed_state(child_id(id, "reveal"), cx, |_, _| Body::default())
}

/// Whether [`reveal`] of `id` draws its body this frame: while it is open,
/// and while it closes until it reaches nothing. A caller whose content is
/// costly or needs its own context to build asks this first, builds the
/// content only then, and calls [`reveal`] in the same place either way.
pub fn draws(id: impl Into<ElementId>, open: bool, window: &mut Window, cx: &mut App) -> bool {
    let id = id.into();
    open || body(&id, window, cx).read(cx).height.is_some()
}

/// The body of the reveal named `id`, or `None` while it is closed and at
/// rest. `content` builds what it holds, only when it is drawn. Call it on
/// every frame while rendering, also while it is closed. Every change of
/// `open` moves; a fold of a list takes [`with_moves`].
pub fn reveal(
    id: impl Into<ElementId>,
    open: bool,
    window: &mut Window,
    cx: &mut App,
    content: impl FnOnce(&mut Window, &mut App) -> AnyElement,
) -> Option<AnyElement> {
    with_moves(id, open, Moves::Always, window, cx, content)
}

/// [`reveal`], whose change of `open` moves as `moves` says: a fold of a
/// list that data may open or close too takes [`Moves::OnToggle`], so only
/// the person's fold moves it.
pub fn with_moves(
    id: impl Into<ElementId>,
    open: bool,
    moves: Moves,
    window: &mut Window,
    cx: &mut App,
    content: impl FnOnce(&mut Window, &mut App) -> AnyElement,
) -> Option<AnyElement> {
    let id = id.into();
    let state = body(&id, window, cx);
    let Body { height } = *state.read(cx);
    // Open on its first frame: at once, as the spring starts at its first
    // target. Opening later: the spring has not moved on the frame it is
    // sent off, so the body is drawn at no height and measured then.
    let progress = fold::progress(child_id(&id, "reveal-progress"), open, moves, window, cx);
    if !open && progress <= 0. {
        if height.is_some() {
            state.update(cx, |state, _| state.height = None);
        }
        return None;
    }
    let measure = state.clone();
    let body = div()
        .w_full()
        .flex()
        .flex_col()
        .on_children_prepainted(move |bounds, _, cx| {
            let measured = bounds.first().map(|bounds| bounds.size.height);
            // A list draws many reveals at rest: only a new height is written.
            if measure.read(cx).height != measured {
                measure.update(cx, |state, _| state.height = measured);
            }
        })
        .child(div().flex_none().w_full().child(content(window, cx)));
    // At rest open, laid out as any element; moving, clipped to the share of
    // its measured height the spring has reached.
    let body = if progress >= 1. {
        body
    } else {
        body.h(height.unwrap_or_default() * progress)
            .overflow_hidden()
    };
    Some(body.into_any_element())
}
