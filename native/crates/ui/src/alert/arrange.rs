//! Where an alert's buttons go, and what dismissing it does, from their
//! roles alone (PRM-40).

/// What a button does for its alert.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlertRole {
    /// An action.
    #[default]
    Default,
    /// Answers "no": Escape and a press on the scrim press it.
    Cancel,
    /// An action that deletes or ends something.
    Destructive,
}

/// Where the buttons go: in the footer, or listed in the body when there are
/// more actions than the footer holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Up to two actions: the preferred one is the primary, the other one
    /// sits on the leading edge, and the cancel button is the secondary.
    Footer {
        leading: Option<usize>,
        secondary: Option<usize>,
        primary: Option<usize>,
    },
    /// Three actions or more: a column of full-width buttons in the given
    /// order, the footer holding only the cancel button.
    Listed {
        rows: Vec<usize>,
        secondary: Option<usize>,
    },
}

/// The buttons of an alert, by index into its list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrangement {
    /// The first button whose role is cancel.
    pub cancel: Option<usize>,
    /// The action Enter presses in a prompt: the one marked preferred, else
    /// the first action.
    pub preferred: Option<usize>,
    pub layout: Layout,
}

/// How many actions the footer holds before they are listed (PRM-40).
const FOOTER_ACTIONS: usize = 2;

/// Arranges buttons given as their role and whether they are preferred.
pub fn arrange(buttons: &[(AlertRole, bool)]) -> Arrangement {
    let cancel = buttons
        .iter()
        .position(|(role, _)| *role == AlertRole::Cancel);
    let actions: Vec<usize> = (0..buttons.len())
        .filter(|index| Some(*index) != cancel)
        .collect();
    let preferred = actions
        .iter()
        .copied()
        .find(|index| buttons[*index].1)
        .or_else(|| actions.first().copied());
    let layout = if actions.len() > FOOTER_ACTIONS {
        Layout::Listed {
            rows: actions,
            secondary: cancel,
        }
    } else {
        Layout::Footer {
            leading: actions
                .iter()
                .copied()
                .find(|index| Some(*index) != preferred),
            secondary: cancel,
            primary: preferred,
        }
    };
    Arrangement {
        cancel,
        preferred,
        layout,
    }
}

/// What Escape or a press on the scrim does to an alert.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dismiss {
    /// Press this button, the cancel one.
    Press(usize),
    /// Close it and run its dismiss handler.
    Close,
    /// Nothing closes: the alert must be answered and shakes.
    Refuse,
}

/// The cancel button answers a dismissal; without one, a cancelable alert
/// closes and a non-cancelable one refuses (PRM-40, PRM-38).
pub fn dismissal(arrangement: &Arrangement, cancelable: bool) -> Dismiss {
    match arrangement.cancel {
        Some(index) => Dismiss::Press(index),
        None if cancelable => Dismiss::Close,
        None => Dismiss::Refuse,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use AlertRole::{Cancel, Default as Action, Destructive};

    #[test]
    fn a_cancel_and_an_action_take_the_secondary_and_the_primary() {
        let arrangement = arrange(&[(Cancel, false), (Destructive, false)]);
        assert_eq!(arrangement.cancel, Some(0));
        assert_eq!(arrangement.preferred, Some(1));
        assert_eq!(
            arrangement.layout,
            Layout::Footer {
                leading: None,
                secondary: Some(0),
                primary: Some(1)
            }
        );
    }

    #[test]
    fn the_preferred_action_is_the_primary_and_the_other_leads() {
        // Without a mark, the first action is preferred.
        let plain = arrange(&[(Action, false), (Action, false), (Cancel, false)]);
        assert_eq!(
            plain.layout,
            Layout::Footer {
                leading: Some(1),
                secondary: Some(2),
                primary: Some(0)
            }
        );
        let marked = arrange(&[(Action, false), (Action, true), (Cancel, false)]);
        assert_eq!(marked.preferred, Some(1));
        assert_eq!(
            marked.layout,
            Layout::Footer {
                leading: Some(0),
                secondary: Some(2),
                primary: Some(1)
            }
        );
    }

    #[test]
    fn three_actions_are_listed_in_their_order() {
        // The reference's "Close session?" with open tasks (PRM-31).
        let arrangement = arrange(&[
            (Action, false),
            (Destructive, false),
            (Action, false),
            (Cancel, false),
        ]);
        assert_eq!(
            arrangement.layout,
            Layout::Listed {
                rows: vec![0, 1, 2],
                secondary: Some(3)
            }
        );
        assert_eq!(arrangement.preferred, Some(0));
    }

    #[test]
    fn only_the_first_cancel_is_the_cancel() {
        let arrangement = arrange(&[(Cancel, false), (Cancel, false)]);
        assert_eq!(arrangement.cancel, Some(0));
        assert_eq!(
            arrangement.layout,
            Layout::Footer {
                leading: None,
                secondary: Some(0),
                primary: Some(1)
            }
        );
    }

    #[test]
    fn a_lone_cancel_has_no_preferred_action() {
        let arrangement = arrange(&[(Cancel, false)]);
        assert_eq!(arrangement.preferred, None);
        assert_eq!(
            arrangement.layout,
            Layout::Footer {
                leading: None,
                secondary: Some(0),
                primary: None
            }
        );
    }

    #[test]
    fn dismissing_presses_cancel_closes_or_refuses() {
        let with_cancel = arrange(&[(Cancel, false), (Action, false)]);
        assert_eq!(dismissal(&with_cancel, true), Dismiss::Press(0));
        // A cancel button answers even when the alert is not cancelable.
        assert_eq!(dismissal(&with_cancel, false), Dismiss::Press(0));
        let without = arrange(&[(Destructive, false), (Action, false)]);
        assert_eq!(dismissal(&without, true), Dismiss::Close);
        assert_eq!(dismissal(&without, false), Dismiss::Refuse);
    }
}
