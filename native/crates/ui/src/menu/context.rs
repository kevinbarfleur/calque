//! An area that opens a context menu under the pointer on a right click
//! (ROW-34, CMP-42's press-and-hold trigger on a desktop).
//!
//! The area wraps the owner's content and declares its own `region` node. A
//! right click moves the menu's [`Anchor`] to the pointer and asks the owner
//! to open the menu, which hangs from that point like any other.

use crate::automation::{Automation as _, Node, Role};
use crate::overlay::Anchor;
use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    ParentElement as _, RenderOnce, SharedString, Window, div,
};
use std::rc::Rc;

type Open = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct ContextArea {
    id: SharedString,
    label: SharedString,
    anchor: Anchor,
    content: AnyElement,
    open: Option<Open>,
}

impl ContextArea {
    /// `id` and `label` name the area; `anchor` is the menu's.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        anchor: &Anchor,
        content: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            anchor: anchor.clone(),
            content: content.into_any_element(),
            open: None,
        }
    }

    /// Asked on a right click, once the anchor is under the pointer.
    pub fn on_open(mut self, open: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.open = Some(Rc::new(open));
        self
    }
}

impl RenderOnce for ContextArea {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (anchor, open) = (self.anchor, self.open);
        div()
            .id(ElementId::Name(self.id.clone()))
            .child(self.content)
            .on_mouse_down(
                MouseButton::Right,
                move |event: &MouseDownEvent, window, cx| {
                    anchor.point(event.position);
                    if let Some(open) = &open {
                        open(window, cx);
                    }
                },
            )
            .automation(Node::new(self.id, Role::Region, self.label))
    }
}
