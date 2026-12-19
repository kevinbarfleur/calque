//! Reading a frame's tree and the app state: the query of `ui.tree` and
//! `ui.find`, the conditions of `ui.wait`, the paths of `state.get`, and
//! where a pointer target lands.
//!
//! The server answers `ui.tree`, `ui.find`, `ui.get` and `ui.wait` from the
//! app's snapshots with these functions, so their meaning is defined and
//! tested once, outside the app. The app uses [`locate`] to aim its pointer
//! events at the same place the tree says an element is.

use crate::api::{Predicate, Query, Target, WaitResult};
use crate::protocol::{Error, ErrorCode};
use crate::wire::{Point, Tree, TreeNode};
use serde_json::Value;
use std::collections::HashSet;

impl Query {
    /// Whether a node meets every criterion except `root`, `max_depth` and `limit`.
    pub fn matches(&self, node: &TreeNode) -> bool {
        self.id.as_ref().is_none_or(|id| node.id == *id)
            && self
                .id_prefix
                .as_ref()
                .is_none_or(|prefix| node.id.starts_with(prefix.as_str()))
            && (self.role.is_empty() || self.role.contains(&node.role))
            && self
                .states
                .iter()
                .all(|(flag, value)| node.states.get(*flag) == *value)
            && self.text.as_ref().is_none_or(|text| {
                node.label.contains(text.as_str())
                    || node
                        .value
                        .as_deref()
                        .is_some_and(|value| value.contains(text))
                    || node
                        .description
                        .as_deref()
                        .is_some_and(|description| description.contains(text))
            })
    }

    /// The nodes in scope: under `root` and within `max_depth` of it.
    fn scope<'a>(&self, tree: &'a Tree) -> Result<&'a [TreeNode], Error> {
        match &self.root {
            Some(root) => {
                let nodes = tree.subtree(root);
                if nodes.is_empty() {
                    return Err(Error::not_found(format!(
                        "no element `{root}` in the frame"
                    )));
                }
                Ok(nodes)
            }
            None => Ok(&tree.nodes),
        }
    }

    fn in_depth(&self, base: usize, node: &TreeNode) -> bool {
        self.max_depth
            .is_none_or(|max_depth| node.depth - base <= max_depth)
    }

    /// `ui.find`: the matching nodes in tree order.
    pub fn find(&self, tree: &Tree) -> Result<Vec<TreeNode>, Error> {
        let scope = self.scope(tree)?;
        let base = if self.root.is_some() {
            scope.first().map_or(0, |node| node.depth)
        } else {
            0
        };
        Ok(scope
            .iter()
            .filter(|node| self.in_depth(base, node) && self.matches(node))
            .take(self.limit.unwrap_or(usize::MAX))
            .cloned()
            .collect())
    }

    /// `ui.tree`: the matching nodes with their ancestors, so the result is
    /// still a tree, and the frame's conflicts.
    pub fn tree(&self, tree: &Tree) -> Result<Tree, Error> {
        let matched = self.find(tree)?;
        if self.is_unfiltered() {
            return Ok(Tree {
                nodes: matched,
                conflicts: tree.conflicts.clone(),
            });
        }
        let scope = self.scope(tree)?;
        let mut keep: HashSet<&str> = matched.iter().map(|node| node.id.as_str()).collect();
        let mut pending: Vec<&str> = matched
            .iter()
            .filter_map(|node| node.parent.as_deref())
            .collect();
        let root = self.root.as_deref();
        while let Some(id) = pending.pop() {
            if !keep.insert(id) || Some(id) == root {
                continue;
            }
            if let Some(parent) = scope
                .iter()
                .find(|node| node.id == id)
                .and_then(|node| node.parent.as_deref())
            {
                pending.push(parent);
            }
        }
        Ok(Tree {
            nodes: scope
                .iter()
                .filter(|node| keep.contains(node.id.as_str()))
                .cloned()
                .collect(),
            conflicts: tree.conflicts.clone(),
        })
    }

    /// No criterion that removes a node in scope, other than depth and limit.
    fn is_unfiltered(&self) -> bool {
        self.id.is_none()
            && self.id_prefix.is_none()
            && self.role.is_empty()
            && self.states.is_empty()
            && self.text.is_none()
    }
}

/// `ui.get`.
pub fn get(tree: &Tree, id: &str) -> Result<TreeNode, Error> {
    tree.get(id)
        .cloned()
        .ok_or_else(|| Error::not_found(format!("no element `{id}` in the frame")))
}

/// Where a pointer aimed at `target` lands, and the element there.
/// An element is aimed at its centre and must be painted with visible area.
pub fn locate<'a>(tree: &'a Tree, target: &Target) -> Result<(Point, Option<&'a TreeNode>), Error> {
    match target {
        Target::Point(point) => Ok((*point, tree.hit(*point))),
        Target::Id(id) => {
            let node = tree
                .get(id)
                .ok_or_else(|| Error::not_found(format!("no element `{id}` in the frame")))?;
            if node.states.clipped || node.bounds.width <= 0. || node.bounds.height <= 0. {
                return Err(Error::new(
                    ErrorCode::NotVisible,
                    format!("element `{id}` is not visible: scroll it into view first"),
                )
                .with_data(serde_json::to_value(node).unwrap_or(Value::Null)));
            }
            Ok((node.bounds.center(), Some(node)))
        }
    }
}

/// Reads a state path: a JSON pointer (`/panes/0`) or a dotted path
/// (`panes.0`). The empty path is the whole value.
pub fn select<'a>(state: &'a Value, path: &str) -> Option<&'a Value> {
    let path = path.trim();
    if path.is_empty() {
        return Some(state);
    }
    if path.starts_with('/') {
        return state.pointer(path);
    }
    path.split('.')
        .try_fold(state, |value, segment| match value {
            Value::Object(map) => map.get(segment),
            Value::Array(items) => segment.parse::<usize>().ok().and_then(|i| items.get(i)),
            _ => None,
        })
}

/// `state.get` at a path, or `not_found`.
pub fn select_state(state: Value, path: Option<&str>) -> Result<Value, Error> {
    match path {
        None => Ok(state),
        Some(path) => select(&state, path)
            .cloned()
            .ok_or_else(|| Error::not_found(format!("no app state at `{path}`"))),
    }
}

/// What a check of a condition saw.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub holds: bool,
    /// The observation, reported on success and on timeout.
    pub observed: WaitResult,
}

impl Predicate {
    /// Whether the condition reads the app state rather than the tree.
    pub fn reads_state(&self) -> bool {
        matches!(self, Self::AppState { .. })
    }

    /// Checks the condition against a frame, or against the app state for
    /// `app_state`. `elapsed_ms` is copied into the observation.
    pub fn check(&self, tree: Option<&Tree>, state: Option<&Value>, elapsed_ms: u64) -> Check {
        let mut observed = WaitResult {
            elapsed_ms,
            node: None,
            value: None,
            count: None,
        };
        let empty = Tree::default();
        let tree = tree.unwrap_or(&empty);
        let node = |id: &str| tree.get(id).cloned();
        let holds = match self {
            Self::Exists { id } => {
                observed.node = node(id);
                observed.node.is_some()
            }
            Self::Absent { id } => {
                observed.node = node(id);
                observed.node.is_none()
            }
            Self::State { id, flag, value } => {
                observed.node = node(id);
                observed
                    .node
                    .as_ref()
                    .is_some_and(|node| node.states.get(*flag) == *value)
            }
            Self::Text { id, contains } => {
                observed.node = node(id);
                observed.node.as_ref().is_some_and(|node| {
                    node.label.contains(contains.as_str())
                        || node
                            .description
                            .as_deref()
                            .is_some_and(|description| description.contains(contains.as_str()))
                })
            }
            Self::Value { id, contains } => {
                observed.node = node(id);
                observed.node.as_ref().is_some_and(|node| {
                    node.value
                        .as_deref()
                        .is_some_and(|value| value.contains(contains.as_str()))
                })
            }
            Self::Matches { query, count } => {
                let found = query.find(tree).map(|nodes| nodes.len()).unwrap_or(0);
                observed.count = Some(found);
                found >= *count
            }
            Self::AppState { path, equals } => {
                observed.value = state.and_then(|state| select(state, path)).cloned();
                observed.value.as_ref() == Some(equals)
            }
        };
        Check { holds, observed }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Predicate;
    use crate::wire::{Node, Rect, Role, StateFlag, TreeNode};
    use serde_json::json;

    fn node(id: &str, role: Role, label: &str, parent: Option<&str>, depth: usize) -> TreeNode {
        TreeNode {
            node: Node::new(id, role, label),
            bounds: Rect {
                x: 0.,
                y: depth as f32 * 10.,
                width: 100.,
                height: 10.,
            },
            parent: parent.map(str::to_string),
            depth,
        }
    }

    fn sample() -> Tree {
        let mut row_a = node(
            "sidebar.row.a",
            Role::Row,
            "Fix the build",
            Some("sidebar.list"),
            2,
        );
        row_a.node.states.selected = true;
        row_a.node.value = Some("5m".into());
        let mut row_b = node(
            "sidebar.row.b",
            Role::Row,
            "Write docs",
            Some("sidebar.list"),
            2,
        );
        row_b.node.description = Some("Working".into());
        let mut hidden = node(
            "sidebar.row.c",
            Role::Row,
            "Old chat",
            Some("sidebar.list"),
            2,
        );
        hidden.node.states.clipped = true;
        Tree {
            nodes: vec![
                node("sidebar", Role::Region, "Chats", None, 0),
                node(
                    "sidebar.search",
                    Role::IconButton,
                    "Search",
                    Some("sidebar"),
                    1,
                ),
                node("sidebar.list", Role::List, "Chats", Some("sidebar"), 1),
                row_a,
                row_b,
                hidden,
                node("pane.1", Role::Region, "Pane", None, 0),
                node(
                    "pane.1.composer.input",
                    Role::TextField,
                    "Message",
                    Some("pane.1"),
                    1,
                ),
            ],
            conflicts: Vec::new(),
        }
    }

    fn ids(nodes: &[TreeNode]) -> Vec<&str> {
        nodes.iter().map(|node| node.id.as_str()).collect()
    }

    #[test]
    fn find_combines_every_criterion() {
        let tree = sample();
        let rows = Query {
            role: vec![Role::Row],
            ..Query::default()
        };
        assert_eq!(
            ids(&rows.find(&tree).unwrap()),
            ["sidebar.row.a", "sidebar.row.b", "sidebar.row.c"]
        );
        let visible_rows = Query {
            states: [(StateFlag::Clipped, false)].into(),
            ..rows.clone()
        };
        assert_eq!(
            ids(&visible_rows.find(&tree).unwrap()),
            ["sidebar.row.a", "sidebar.row.b"]
        );
        let selected = Query {
            states: [(StateFlag::Selected, true)].into(),
            ..Query::default()
        };
        assert_eq!(ids(&selected.find(&tree).unwrap()), ["sidebar.row.a"]);
        for text in ["Fix", "5m", "Working"] {
            let query = Query {
                text: Some(text.into()),
                role: vec![Role::Row],
                ..Query::default()
            };
            assert_eq!(query.find(&tree).unwrap().len(), 1, "{text}");
        }
        let case = Query {
            text: Some("fix".into()),
            ..Query::default()
        };
        assert!(
            case.find(&tree).unwrap().is_empty(),
            "text is case-sensitive"
        );
        let prefix = Query {
            id_prefix: Some("sidebar.row.".into()),
            limit: Some(2),
            ..Query::default()
        };
        assert_eq!(
            ids(&prefix.find(&tree).unwrap()),
            ["sidebar.row.a", "sidebar.row.b"]
        );
        let exact = Query {
            id: Some("pane.1".into()),
            ..Query::default()
        };
        assert_eq!(ids(&exact.find(&tree).unwrap()), ["pane.1"]);
    }

    #[test]
    fn a_root_and_a_depth_bound_the_scope() {
        let tree = sample();
        let under = Query {
            root: Some("sidebar".into()),
            max_depth: Some(1),
            ..Query::default()
        };
        assert_eq!(
            ids(&under.find(&tree).unwrap()),
            ["sidebar", "sidebar.search", "sidebar.list"]
        );
        let missing = Query {
            root: Some("nowhere".into()),
            ..Query::default()
        };
        assert_eq!(missing.find(&tree).unwrap_err().code, ErrorCode::NotFound);
        let whole = Query::default().tree(&tree).unwrap();
        assert_eq!(whole.nodes.len(), tree.nodes.len());
    }

    #[test]
    fn a_filtered_tree_keeps_the_ancestors_of_its_matches() {
        let tree = sample();
        let query = Query {
            text: Some("Write".into()),
            ..Query::default()
        };
        assert_eq!(
            ids(&query.tree(&tree).unwrap().nodes),
            ["sidebar", "sidebar.list", "sidebar.row.b"]
        );
        let rooted = Query {
            root: Some("sidebar.list".into()),
            text: Some("Write".into()),
            ..Query::default()
        };
        assert_eq!(
            ids(&rooted.tree(&tree).unwrap().nodes),
            ["sidebar.list", "sidebar.row.b"]
        );
    }

    #[test]
    fn targets_land_on_visible_elements_only() {
        let tree = sample();
        let (point, node) = locate(&tree, &Target::Id("sidebar.search".into())).unwrap();
        assert_eq!(point, Point::new(50., 15.));
        assert_eq!(node.unwrap().id, "sidebar.search");
        let error = locate(&tree, &Target::Id("sidebar.row.c".into())).unwrap_err();
        assert_eq!(error.code, ErrorCode::NotVisible);
        assert_eq!(
            locate(&tree, &Target::Id("missing".into()))
                .unwrap_err()
                .code,
            ErrorCode::NotFound
        );
        // Both top-level regions span y 0 to 10; the later one is drawn on top.
        let (point, node) = locate(&tree, &Target::Point(Point::new(5., 5.))).unwrap();
        assert_eq!(point, Point::new(5., 5.));
        assert_eq!(node.unwrap().id, "pane.1");
        let (_, node) = locate(&tree, &Target::Point(Point::new(5., 500.))).unwrap();
        assert!(node.is_none());
        assert_eq!(get(&tree, "missing").unwrap_err().code, ErrorCode::NotFound);
    }

    #[test]
    fn state_paths_read_dotted_and_pointer_forms() {
        let state = json!({"panes": [{"chat": {"session": "s1", "draft": "hi"}}], "a.b": 1});
        assert_eq!(select(&state, "panes.0.chat.session"), Some(&json!("s1")));
        assert_eq!(select(&state, "/panes/0/chat/draft"), Some(&json!("hi")));
        assert_eq!(select(&state, "/a.b"), Some(&json!(1)));
        assert_eq!(select(&state, ""), Some(&state));
        assert_eq!(select(&state, "panes.1"), None);
        assert_eq!(select(&state, "panes.x"), None);
        assert_eq!(
            select_state(state.clone(), Some("nope")).unwrap_err().code,
            ErrorCode::NotFound
        );
        assert_eq!(select_state(state.clone(), None).unwrap(), state);
    }

    #[test]
    fn every_predicate_checks_what_it_names() {
        let tree = sample();
        let state = json!({"connection": {"status": "connected"}});
        let check = |predicate: Predicate| predicate.check(Some(&tree), Some(&state), 7);
        let id = |id: &str| id.to_string();

        assert!(check(Predicate::Exists { id: id("pane.1") }).holds);
        assert!(!check(Predicate::Exists { id: id("gone") }).holds);
        assert!(check(Predicate::Absent { id: id("gone") }).holds);
        assert!(!check(Predicate::Absent { id: id("pane.1") }).holds);
        let selected = check(Predicate::State {
            id: id("sidebar.row.a"),
            flag: StateFlag::Selected,
            value: true,
        });
        assert!(selected.holds);
        assert_eq!(selected.observed.node.unwrap().id, "sidebar.row.a");
        assert_eq!(selected.observed.elapsed_ms, 7);
        assert!(
            check(Predicate::State {
                id: id("sidebar.row.b"),
                flag: StateFlag::Selected,
                value: false,
            })
            .holds
        );
        assert!(
            !check(Predicate::State {
                id: id("gone"),
                flag: StateFlag::Selected,
                value: false,
            })
            .holds,
            "a missing node has no state"
        );
        assert!(
            check(Predicate::Text {
                id: id("sidebar.row.b"),
                contains: "Working".into(),
            })
            .holds
        );
        assert!(
            !check(Predicate::Text {
                id: id("sidebar.row.a"),
                contains: "5m".into(),
            })
            .holds,
            "the value is not the text"
        );
        assert!(
            check(Predicate::Value {
                id: id("sidebar.row.a"),
                contains: "5".into(),
            })
            .holds
        );
        let matches = check(Predicate::Matches {
            query: Query {
                role: vec![Role::Row],
                ..Query::default()
            },
            count: 3,
        });
        assert!(matches.holds);
        assert_eq!(matches.observed.count, Some(3));
        let connected = check(Predicate::AppState {
            path: "connection.status".into(),
            equals: json!("connected"),
        });
        assert!(connected.holds);
        assert_eq!(connected.observed.value, Some(json!("connected")));
        assert!(
            !check(Predicate::AppState {
                path: "connection.status".into(),
                equals: json!("offline"),
            })
            .holds
        );
    }
}
