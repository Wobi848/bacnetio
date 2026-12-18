//! What is running now that quitting would end or leave behind (docs/concept-app-window.md section
//! 9.6): the question the tray asks before it quits.

use super::session::{AppState, ScanStatus};

/// What runs, by kind. A held value is not running, but stays in the device when bacnetio ends, so
/// it is named too.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Busy {
    pub search: bool,
    pub reading: bool,
    pub object_lists: bool,
    pub recording: bool,
    pub capture: bool,
    /// Values written by bacnetio and not released.
    pub held: usize,
}

impl Busy {
    pub fn is_idle(&self) -> bool {
        *self == Busy::default()
    }
}

pub fn busy(state: &AppState) -> Busy {
    Busy {
        search: matches!(*crate::locked(&state.scan), ScanStatus::Running(_)),
        reading: crate::locked(&state.reads)
            .values()
            .any(super::reading::ReadJob::is_running),
        object_lists: super::list_runs::runs(state)
            || crate::locked(&state.list_scans)
                .values()
                .any(super::object_lists::ListScan::is_running),
        recording: crate::locked(&state.sampler).is_some(),
        capture: state.capture.state().running,
        held: crate::locked(&state.journal).held().len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_state_runs_nothing() {
        assert!(busy(&AppState::default()).is_idle());
    }

    #[test]
    fn a_running_search_is_named() {
        let state = AppState::default();
        state.set_scan(ScanStatus::Running(crate::scan::Progress::start()));
        let busy = busy(&state);
        assert!(busy.search && !busy.is_idle());
        assert!(!busy.reading && !busy.recording && !busy.capture && busy.held == 0);
    }
}
