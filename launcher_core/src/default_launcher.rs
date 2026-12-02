use crate::setup_checklist::{SPOTLIGHT_CHORD, SetupAction, SetupObservation};

pub const DEFAULT_LAUNCHER_TITLE: &str = "Make Runecast your default launcher";
pub const DEFAULT_LAUNCHER_KEYWORDS: &str = "Raycast Spotlight Cmd Space Command Space Hotkey";
pub const DETAIL_SEPARATOR: &str = " \u{00B7} ";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LoginItemRemoval {
    Removed,
    Absent,
    Denied,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DefaultLauncherReport {
    pub raycast_quit: Option<bool>,
    pub raycast_login_item: Option<LoginItemRemoval>,
    pub hotkey_registered: bool,
    pub start_at_login: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DefaultLauncherObservation {
    pub raycast_installed: bool,
    pub spotlight_holds_command_space: bool,
    pub report: Option<DefaultLauncherReport>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefaultLauncherStep {
    pub satisfied: bool,
    pub detail: String,
    pub status: &'static str,
    pub action: SetupAction,
    pub action_title: &'static str,
}

impl LoginItemRemoval {
    #[must_use]
    pub fn name(self) -> &'static str {
        let name = match self {
            LoginItemRemoval::Removed => "removed",
            LoginItemRemoval::Absent => "absent",
            LoginItemRemoval::Denied => "denied",
            LoginItemRemoval::Failed => "failed",
        };
        assert!(!name.is_empty(), "an outcome has a name");
        assert!(name.is_ascii(), "an outcome name is ASCII");
        name
    }

    #[must_use]
    pub fn needs_manual_removal(self) -> bool {
        let manual = matches!(self, LoginItemRemoval::Denied | LoginItemRemoval::Failed);
        if manual {
            assert!(self != LoginItemRemoval::Removed, "a removed item is gone");
            assert!(self != LoginItemRemoval::Absent, "an absent item is gone");
        }
        manual
    }
}

#[must_use]
pub fn is_default_launcher(observation: &SetupObservation) -> bool {
    let default = observation.hotkey.chord == SPOTLIGHT_CHORD
        && observation.hotkey.registered
        && observation.start_at_login_requested;
    if default {
        assert!(
            observation.hotkey.registered,
            "a default launcher holds the chord"
        );
        assert!(
            observation.start_at_login_requested,
            "a default launcher starts at login"
        );
    }
    default
}

#[must_use]
pub fn default_launcher_command_listed(observation: Option<&SetupObservation>) -> bool {
    let listed = !observation.is_some_and(is_default_launcher);
    assert!(
        listed || observation.is_some(),
        "an unknown state lists the command"
    );
    assert!(
        listed || observation.is_some_and(|known| known.hotkey.chord == SPOTLIGHT_CHORD),
        "a hidden command means that the launcher holds the Spotlight chord"
    );
    listed
}

#[must_use]
pub fn report_detail(report: &DefaultLauncherReport) -> String {
    let mut parts: Vec<&str> = Vec::new();
    match report.raycast_quit {
        Some(true) => parts.push("Raycast quit"),
        Some(false) => parts.push("Raycast still runs"),
        None => {}
    }
    match report.raycast_login_item {
        Some(LoginItemRemoval::Removed) => parts.push("Raycast login item removed"),
        Some(LoginItemRemoval::Absent) => parts.push("no Raycast login item"),
        Some(LoginItemRemoval::Denied | LoginItemRemoval::Failed) => {
            parts.push("remove Raycast in System Settings > General > Login Items");
        }
        None => {}
    }
    parts.push(if report.hotkey_registered {
        "\u{2318}Space registered"
    } else {
        "\u{2318}Space is not available; the previous hotkey stays"
    });
    parts.push(if report.start_at_login {
        "starts at login"
    } else {
        "start at login is off"
    });
    let detail = parts.join(DETAIL_SEPARATOR);
    assert!(parts.len() >= 2, "a report names the hotkey and the login");
    assert!(!detail.contains('\n'), "a detail is one line");
    detail
}

#[must_use]
pub fn default_launcher_step(observation: &SetupObservation) -> DefaultLauncherStep {
    let state = &observation.default_launcher;
    let report = state.report.as_ref().map(report_detail);
    let restore_title = if state.raycast_installed {
        "Restore Raycast"
    } else {
        "Restore \u{2325}Space Hotkey"
    };
    let step = if is_default_launcher(observation) {
        DefaultLauncherStep {
            satisfied: true,
            detail: report
                .unwrap_or_else(|| "\u{2318}Space opens Runecast; it starts at login".to_owned()),
            status: "Default",
            action: SetupAction::RestoreRaycast,
            action_title: restore_title,
        }
    } else if state.spotlight_holds_command_space {
        DefaultLauncherStep {
            satisfied: false,
            detail: "Spotlight holds \u{2318}Space: turn off Show Spotlight search in Keyboard \
                     Shortcuts, then run this step again"
                .to_owned(),
            status: "Spotlight Holds \u{2318}Space",
            action: SetupAction::OpenKeyboardShortcutsSettings,
            action_title: "Open Keyboard Shortcuts",
        }
    } else if let Some(report) = report {
        DefaultLauncherStep {
            satisfied: false,
            detail: report,
            status: "Not Default",
            action: SetupAction::MakeDefaultLauncher,
            action_title: "Try Again",
        }
    } else {
        DefaultLauncherStep {
            satisfied: !state.raycast_installed,
            detail: if state.raycast_installed {
                "\u{2318}Space opens Runecast instead of Raycast; Runecast starts at login"
            } else {
                "\u{2318}Space opens Runecast instead of Spotlight; Runecast starts at login"
            }
            .to_owned(),
            status: if state.raycast_installed {
                "Raycast Is Default"
            } else {
                "Optional"
            },
            action: SetupAction::MakeDefaultLauncher,
            action_title: "Make Runecast Default",
        }
    };
    assert!(!step.detail.is_empty(), "a step explains itself");
    if step.satisfied {
        assert!(
            step.action != SetupAction::OpenKeyboardShortcutsSettings,
            "a met step offers no conflict fix"
        );
    }
    step
}
