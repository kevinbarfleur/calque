//! The automation tree as it travels on the wire.
//!
//! These types mirror `ui::automation` (`native/crates/ui/src/automation.rs`)
//! field for field and value for value. The `ui` crate pulls in the GPUI
//! framework, which neither the command line nor the protocol needs, so the
//! shape is defined twice: `ui::automation::Tree` must serialise to exactly
//! what [`Tree`] reads, and a change to one is a change to the other. The
//! test `reads_the_shape_the_ui_crate_writes` holds the JSON the `ui` crate's
//! own serialization test asserts.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// What kind of thing a node is. Same variants and names as `ui::automation::Role`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    Button,
    IconButton,
    Row,
    Tab,
    Menu,
    MenuItem,
    TextField,
    Switch,
    SegmentedControl,
    SegmentedOption,
    Select,
    Link,
    Splitter,
    Dialog,
    AlertDialog,
    Region,
    List,
    Card,
    Notice,
    Alert,
    Message,
    Status,
    Heading,
    Text,
}

impl Role {
    pub const ALL: [Role; 24] = [
        Self::Button,
        Self::IconButton,
        Self::Row,
        Self::Tab,
        Self::Menu,
        Self::MenuItem,
        Self::TextField,
        Self::Switch,
        Self::SegmentedControl,
        Self::SegmentedOption,
        Self::Select,
        Self::Link,
        Self::Splitter,
        Self::Dialog,
        Self::AlertDialog,
        Self::Region,
        Self::List,
        Self::Card,
        Self::Notice,
        Self::Alert,
        Self::Message,
        Self::Status,
        Self::Heading,
        Self::Text,
    ];

    /// The name on the wire, such as `icon-button`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Button => "button",
            Self::IconButton => "icon-button",
            Self::Row => "row",
            Self::Tab => "tab",
            Self::Menu => "menu",
            Self::MenuItem => "menu-item",
            Self::TextField => "text-field",
            Self::Switch => "switch",
            Self::SegmentedControl => "segmented-control",
            Self::SegmentedOption => "segmented-option",
            Self::Select => "select",
            Self::Link => "link",
            Self::Splitter => "splitter",
            Self::Dialog => "dialog",
            Self::AlertDialog => "alert-dialog",
            Self::Region => "region",
            Self::List => "list",
            Self::Card => "card",
            Self::Notice => "notice",
            Self::Alert => "alert",
            Self::Message => "message",
            Self::Status => "status",
            Self::Heading => "heading",
            Self::Text => "text",
        }
    }
}

impl fmt::Display for Role {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

impl FromStr for Role {
    type Err = String;

    /// Reads the wire name, also with underscores (`icon_button`).
    fn from_str(source: &str) -> Result<Self, String> {
        let wanted = source.trim().replace('_', "-");
        Self::ALL
            .into_iter()
            .find(|role| role.name() == wanted)
            .ok_or_else(|| {
                let names: Vec<_> = Self::ALL.iter().map(|role| role.name()).collect();
                format!("unknown role `{source}`; roles: {}", names.join(", "))
            })
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// The live state of a node. Only the flags that are set are serialized.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct States {
    #[serde(skip_serializing_if = "is_false")]
    pub hovered: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub pressed: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub focused: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub focus_visible: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub selected: bool,
    /// Shown beside the selected item rather than being it, such as the
    /// chat of the split view's other pane.
    #[serde(skip_serializing_if = "is_false")]
    pub beside: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub checked: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub expanded: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub disabled: bool,
    /// Shown for reading and copying, refusing edits, such as a text field.
    #[serde(skip_serializing_if = "is_false")]
    pub read_only: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub busy: bool,
    /// Holding a value that was refused; the description says why.
    #[serde(skip_serializing_if = "is_false")]
    pub invalid: bool,
    /// Holds the keyboard and the pointer until it is answered, such as a
    /// modal dialog.
    #[serde(skip_serializing_if = "is_false")]
    pub modal: bool,
    /// Holds something the person has not seen yet, such as a chat with a
    /// reply that came while another chat was shown.
    #[serde(skip_serializing_if = "is_false")]
    pub unread: bool,
    /// Painted with no visible area: scrolled out of its region or outside the window.
    #[serde(skip_serializing_if = "is_false")]
    pub clipped: bool,
}

/// One flag of [`States`], to filter and wait on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StateFlag {
    Hovered,
    Pressed,
    Focused,
    FocusVisible,
    Selected,
    Beside,
    Checked,
    Expanded,
    Disabled,
    ReadOnly,
    Busy,
    Invalid,
    Modal,
    Unread,
    Clipped,
}

impl StateFlag {
    pub const ALL: [StateFlag; 15] = [
        Self::Hovered,
        Self::Pressed,
        Self::Focused,
        Self::FocusVisible,
        Self::Selected,
        Self::Beside,
        Self::Checked,
        Self::Expanded,
        Self::Disabled,
        Self::ReadOnly,
        Self::Busy,
        Self::Invalid,
        Self::Modal,
        Self::Unread,
        Self::Clipped,
    ];

    /// The field name in [`States`], such as `focus_visible`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Hovered => "hovered",
            Self::Pressed => "pressed",
            Self::Focused => "focused",
            Self::FocusVisible => "focus_visible",
            Self::Selected => "selected",
            Self::Beside => "beside",
            Self::Checked => "checked",
            Self::Expanded => "expanded",
            Self::Disabled => "disabled",
            Self::ReadOnly => "read_only",
            Self::Busy => "busy",
            Self::Invalid => "invalid",
            Self::Modal => "modal",
            Self::Unread => "unread",
            Self::Clipped => "clipped",
        }
    }
}

impl fmt::Display for StateFlag {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

impl FromStr for StateFlag {
    type Err = String;

    /// Reads the field name, also with a hyphen (`focus-visible`).
    fn from_str(source: &str) -> Result<Self, String> {
        let wanted = source.trim().replace('-', "_");
        Self::ALL
            .into_iter()
            .find(|flag| flag.name() == wanted)
            .ok_or_else(|| {
                let names: Vec<_> = Self::ALL.iter().map(|flag| flag.name()).collect();
                format!("unknown state `{source}`; states: {}", names.join(", "))
            })
    }
}

impl States {
    pub fn get(&self, flag: StateFlag) -> bool {
        match flag {
            StateFlag::Hovered => self.hovered,
            StateFlag::Pressed => self.pressed,
            StateFlag::Focused => self.focused,
            StateFlag::FocusVisible => self.focus_visible,
            StateFlag::Selected => self.selected,
            StateFlag::Beside => self.beside,
            StateFlag::Checked => self.checked,
            StateFlag::Expanded => self.expanded,
            StateFlag::Disabled => self.disabled,
            StateFlag::ReadOnly => self.read_only,
            StateFlag::Busy => self.busy,
            StateFlag::Invalid => self.invalid,
            StateFlag::Modal => self.modal,
            StateFlag::Unread => self.unread,
            StateFlag::Clipped => self.clipped,
        }
    }

    pub fn set(&mut self, flag: StateFlag, value: bool) {
        let field = match flag {
            StateFlag::Hovered => &mut self.hovered,
            StateFlag::Pressed => &mut self.pressed,
            StateFlag::Focused => &mut self.focused,
            StateFlag::FocusVisible => &mut self.focus_visible,
            StateFlag::Selected => &mut self.selected,
            StateFlag::Beside => &mut self.beside,
            StateFlag::Checked => &mut self.checked,
            StateFlag::Expanded => &mut self.expanded,
            StateFlag::Disabled => &mut self.disabled,
            StateFlag::ReadOnly => &mut self.read_only,
            StateFlag::Busy => &mut self.busy,
            StateFlag::Invalid => &mut self.invalid,
            StateFlag::Modal => &mut self.modal,
            StateFlag::Unread => &mut self.unread,
            StateFlag::Clipped => &mut self.clipped,
        };
        *field = value;
    }

    /// The flags that are set, in declaration order.
    pub fn set_flags(&self) -> impl Iterator<Item = StateFlag> + '_ {
        StateFlag::ALL.into_iter().filter(|flag| self.get(*flag))
    }
}

/// What an element says about itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// A dotted path derived from data, such as `sidebar.row.<session>`.
    pub id: String,
    pub role: Role,
    /// The accessible name: the visible text, or the tooltip of an icon.
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub states: States,
    /// The command the element runs, from the command table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

impl Node {
    pub fn new(id: impl Into<String>, role: Role, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            role,
            label: label.into(),
            value: None,
            description: None,
            states: States::default(),
            command: None,
        }
    }
}

/// A point in window coordinates, in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

impl fmt::Display for Point {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{},{}", self.x, self.y)
    }
}

impl FromStr for Point {
    type Err = String;

    /// Reads `x,y`, such as `120,48` or `10.5,20`.
    fn from_str(source: &str) -> Result<Self, String> {
        let invalid = || format!("`{source}` is not a point; write x,y such as 120,48");
        let (x, y) = source.split_once(',').ok_or_else(invalid)?;
        let x: f32 = x.trim().parse().map_err(|_| invalid())?;
        let y: f32 = y.trim().parse().map_err(|_| invalid())?;
        if !x.is_finite() || !y.is_finite() {
            return Err(invalid());
        }
        Ok(Self { x, y })
    }
}

/// A rectangle in window coordinates, in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    /// The middle of the rectangle, where a pointer aims at the element.
    pub fn center(&self) -> Point {
        Point::new(self.x + self.width / 2., self.y + self.height / 2.)
    }

    pub fn contains(&self, point: Point) -> bool {
        point.x >= self.x
            && point.y >= self.y
            && point.x < self.x + self.width
            && point.y < self.y + self.height
    }
}

/// A node placed in the tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TreeNode {
    #[serde(flatten)]
    pub node: Node,
    pub bounds: Rect,
    /// The id of the nearest ancestor that has a node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub depth: usize,
}

impl std::ops::Deref for TreeNode {
    type Target = Node;

    fn deref(&self) -> &Node {
        &self.node
    }
}

/// A rule of the tree that a frame broke.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Conflict {
    /// Several nodes carry the same id.
    DuplicateId { id: String, count: usize },
    /// Several elements were drawn with one element identity.
    SharedElement { ids: Vec<String> },
}

/// Every node of a window, parents before children, siblings top to bottom
/// and then left to right.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tree {
    pub nodes: Vec<TreeNode>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<Conflict>,
}

impl Tree {
    /// The node with this id. With a duplicate, the first one in tree order.
    pub fn get(&self, id: &str) -> Option<&TreeNode> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// The node with this id followed by all its descendants.
    pub fn subtree(&self, id: &str) -> &[TreeNode] {
        let Some(start) = self.nodes.iter().position(|node| node.id == id) else {
            return &[];
        };
        let depth = self.nodes[start].depth;
        let end = self.nodes[start + 1..]
            .iter()
            .position(|node| node.depth <= depth)
            .map_or(self.nodes.len(), |offset| start + 1 + offset);
        &self.nodes[start..end]
    }

    /// The deepest visible node under a window point; among equals, the
    /// last in tree order, which a later sibling paints over an earlier one.
    pub fn hit(&self, point: Point) -> Option<&TreeNode> {
        self.nodes
            .iter()
            .filter(|node| !node.states.clipped && node.bounds.contains(point))
            .fold(None, |best: Option<&TreeNode>, node| match best {
                Some(best) if best.depth > node.depth => Some(best),
                _ => Some(node),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The JSON `ui::automation`'s test `serializes_set_flags_only_and_reads_back` asserts.
    fn ui_crate_json() -> serde_json::Value {
        json!({
            "nodes": [
                {
                    "id": "sidebar", "role": "region", "label": "Chats", "states": {},
                    "bounds": {"x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0},
                    "depth": 0
                },
                {
                    "id": "sidebar.row.s1", "role": "row", "label": "Fix the build",
                    "value": "5m", "description": "Working",
                    "states": {"selected": true, "busy": true},
                    "command": "chat.open",
                    "bounds": {"x": 0.0, "y": 20.0, "width": 10.0, "height": 10.0},
                    "parent": "sidebar", "depth": 1
                }
            ]
        })
    }

    #[test]
    fn reads_the_shape_the_ui_crate_writes() {
        let tree: Tree = serde_json::from_value(ui_crate_json()).unwrap();
        let row = tree.get("sidebar.row.s1").unwrap();
        assert_eq!(row.role, Role::Row);
        assert_eq!(row.value.as_deref(), Some("5m"));
        assert!(row.states.selected && row.states.busy && !row.states.hovered);
        assert_eq!(row.parent.as_deref(), Some("sidebar"));
        assert_eq!(serde_json::to_value(&tree).unwrap(), ui_crate_json());
    }

    #[test]
    fn conflicts_keep_the_ui_crate_tags() {
        let conflicts = vec![
            Conflict::DuplicateId {
                id: "same".into(),
                count: 2,
            },
            Conflict::SharedElement {
                ids: vec!["a".into(), "b".into()],
            },
        ];
        assert_eq!(
            serde_json::to_value(&conflicts).unwrap(),
            json!([
                {"kind": "duplicate-id", "id": "same", "count": 2},
                {"kind": "shared-element", "ids": ["a", "b"]}
            ])
        );
    }

    #[test]
    fn every_role_and_flag_reads_its_own_name() {
        for role in Role::ALL {
            assert_eq!(serde_json::to_value(role).unwrap(), role.name());
            assert_eq!(role.name().parse::<Role>(), Ok(role));
        }
        assert_eq!("icon_button".parse::<Role>(), Ok(Role::IconButton));
        assert!("widget".parse::<Role>().is_err());
        for flag in StateFlag::ALL {
            assert_eq!(serde_json::to_value(flag).unwrap(), flag.name());
            assert_eq!(flag.name().parse::<StateFlag>(), Ok(flag));
            let mut states = States::default();
            states.set(flag, true);
            assert_eq!(states.set_flags().collect::<Vec<_>>(), [flag]);
            assert_eq!(
                serde_json::to_value(states).unwrap(),
                json!({ flag.name(): true })
            );
        }
        assert_eq!(
            "focus-visible".parse::<StateFlag>(),
            Ok(StateFlag::FocusVisible)
        );
    }

    #[test]
    fn points_parse_from_the_command_line_form() {
        assert_eq!("120,48".parse::<Point>(), Ok(Point::new(120., 48.)));
        assert_eq!(" 1.5 , 2 ".parse::<Point>(), Ok(Point::new(1.5, 2.)));
        assert!("120".parse::<Point>().is_err());
        assert!("a,b".parse::<Point>().is_err());
        assert!("inf,1".parse::<Point>().is_err());
    }

    #[test]
    fn a_hit_is_the_deepest_visible_node_under_the_point() {
        let mut tree: Tree = serde_json::from_value(ui_crate_json()).unwrap();
        tree.nodes[1].bounds = Rect {
            x: 0.,
            y: 0.,
            width: 5.,
            height: 5.,
        };
        assert_eq!(
            tree.hit(Point::new(2., 2.)).map(|node| node.id.as_str()),
            Some("sidebar.row.s1")
        );
        assert_eq!(
            tree.hit(Point::new(8., 8.)).map(|node| node.id.as_str()),
            Some("sidebar")
        );
        tree.nodes[1].node.states.clipped = true;
        assert_eq!(
            tree.hit(Point::new(2., 2.)).map(|node| node.id.as_str()),
            Some("sidebar")
        );
        assert!(tree.hit(Point::new(50., 50.)).is_none());
        assert_eq!(tree.subtree("sidebar").len(), 2);
    }
}
