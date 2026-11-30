//! Port of the scheduling rules of Seal's `DownloaderV2` and the state model of `Task`:
//! a task goes Idle -> FetchingInfo -> ReadyWithInfo -> Running -> Completed, can be canceled or fail at
//! each step and be restarted, and at most `MAX_CONCURRENCY` tasks work at the same time.

use serde::{Deserialize, Serialize};

pub const MAX_CONCURRENCY: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    FetchInfo,
    Download,
}

/// `Task.DownloadState`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum DState {
    Idle,
    FetchingInfo,
    ReadyWithInfo,
    Running { progress: f32, text: String },
    Canceled { action: Action, progress: Option<f32> },
    Error { action: Action, message: String },
    Completed { path: Option<String> },
}

impl DState {
    /// The `ordinal` Seal sorts by: running first, finished last.
    pub fn order(&self) -> u8 {
        match self {
            DState::Running { .. } => 0,
            DState::ReadyWithInfo => 1,
            DState::FetchingInfo => 2,
            DState::Idle => 3,
            DState::Canceled { .. } => 4,
            DState::Error { .. } => 5,
            DState::Completed { .. } => 6,
        }
    }

    pub fn is_working(&self) -> bool {
        matches!(self, DState::Running { .. } | DState::FetchingInfo)
    }
}

/// What `doYourWork` starts for a task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Idle: read the link's info (or run a custom command right away).
    Prepare,
    /// ReadyWithInfo: download.
    Download,
}

/// `doYourWork`: with room left, the first task (by state order) that is Idle or ReadyWithInfo.
pub fn next_to_work(states: &[(i32, &DState)]) -> Option<(i32, Step)> {
    if states.iter().filter(|(_, s)| s.is_working()).count() >= MAX_CONCURRENCY {
        return None;
    }
    let mut sorted: Vec<&(i32, &DState)> = states.iter().collect();
    sorted.sort_by_key(|(_, s)| s.order()); // stable, like Kotlin's sortedBy
    sorted.into_iter().find_map(|(id, s)| match s {
        DState::Idle => Some((*id, Step::Prepare)),
        DState::ReadyWithInfo => Some((*id, Step::Download)),
        _ => None,
    })
}

/// `cancelImpl`: Running and FetchingInfo stop their process; Idle and ReadyWithInfo are just parked.
/// None means there is nothing to cancel.
pub fn cancel_to(state: &DState) -> Option<DState> {
    match state {
        DState::Running { progress, .. } => Some(DState::Canceled { action: Action::Download, progress: Some(*progress) }),
        DState::FetchingInfo => Some(DState::Canceled { action: Action::FetchInfo, progress: None }),
        DState::Idle => Some(DState::Canceled { action: Action::FetchInfo, progress: None }),
        DState::ReadyWithInfo => Some(DState::Canceled { action: Action::Download, progress: None }),
        _ => None,
    }
}

/// `restartImpl`: a canceled or failed task goes back one step.
pub fn restart_to(state: &DState) -> Option<DState> {
    let action = match state {
        DState::Canceled { action, .. } | DState::Error { action, .. } => *action,
        _ => return None,
    };
    Some(match action {
        Action::Download => DState::ReadyWithInfo,
        Action::FetchInfo => DState::Idle,
    })
}

/// `enqueueFromBackup`: nothing is running after a restart, so unfinished tasks come back as canceled.
pub fn from_backup(state: &DState) -> DState {
    match state {
        DState::FetchingInfo | DState::Idle => DState::Canceled { action: Action::FetchInfo, progress: None },
        DState::Running { progress, .. } => DState::Canceled { action: Action::Download, progress: Some(*progress) },
        DState::ReadyWithInfo => DState::Canceled { action: Action::Download, progress: None },
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(p: f32) -> DState {
        DState::Running { progress: p, text: String::new() }
    }

    #[test]
    fn at_most_three_work_at_once() {
        let (a, b, c, d) = (run(0.1), run(0.2), DState::FetchingInfo, DState::Idle);
        assert_eq!(next_to_work(&[(1, &a), (2, &b), (3, &c), (4, &d)]), None);
        let done = DState::Completed { path: None };
        assert_eq!(next_to_work(&[(1, &a), (2, &b), (3, &done), (4, &d)]), Some((4, Step::Prepare)));
    }

    #[test]
    fn ready_tasks_go_before_idle_ones() {
        let (idle, ready) = (DState::Idle, DState::ReadyWithInfo);
        assert_eq!(next_to_work(&[(1, &idle), (2, &ready)]), Some((2, Step::Download)));
    }

    #[test]
    fn earlier_task_wins_among_equals() {
        let (a, b) = (DState::Idle, DState::Idle);
        assert_eq!(next_to_work(&[(7, &a), (9, &b)]), Some((7, Step::Prepare)));
    }

    #[test]
    fn canceled_and_failed_are_not_picked_up() {
        let c = DState::Canceled { action: Action::Download, progress: None };
        let e = DState::Error { action: Action::FetchInfo, message: "x".into() };
        assert_eq!(next_to_work(&[(1, &c), (2, &e)]), None);
    }

    #[test]
    fn cancel_and_restart_round_trip() {
        let r = run(0.4);
        let c = cancel_to(&r).unwrap();
        assert_eq!(c, DState::Canceled { action: Action::Download, progress: Some(0.4) });
        assert_eq!(restart_to(&c), Some(DState::ReadyWithInfo));
        let f = cancel_to(&DState::FetchingInfo).unwrap();
        assert_eq!(restart_to(&f), Some(DState::Idle));
        assert_eq!(cancel_to(&DState::Completed { path: None }), None);
        assert_eq!(restart_to(&DState::Idle), None);
    }

    #[test]
    fn backup_turns_unfinished_work_into_canceled() {
        assert_eq!(from_backup(&DState::Idle), DState::Canceled { action: Action::FetchInfo, progress: None });
        assert_eq!(from_backup(&run(0.7)), DState::Canceled { action: Action::Download, progress: Some(0.7) });
        let done = DState::Completed { path: Some("a".into()) };
        assert_eq!(from_backup(&done), done);
    }
}
