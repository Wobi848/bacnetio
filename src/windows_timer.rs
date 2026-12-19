//! A fine system timer while bacnetio is on an MS/TP trunk (docs/concept-mstp.md, "Answering the
//! token in time").
//!
//! Windows wakes a sleeping thread only at its timer resolution, 15.6 ms by default. Before every
//! frame of its own the MS/TP master waits T_turnaround (0.35 ms at 115200 baud), so with the
//! default its answer to a Poll For Master came after up to 15.6 ms, past what the poller waits,
//! and the token ring broke. A resolution of 1 ms brings the answer in time. Other systems wake
//! at once; there it does nothing.

/// The finest resolution Windows offers, in milliseconds.
#[cfg(windows)]
const PERIOD_MS: u32 = 1;

/// Holds the system timer at 1 ms while it lives; ends it when dropped, also on an error path.
#[must_use = "the timer resolution ends when the guard is dropped"]
pub struct TimerResolution {
    /// Undoes the raise; `None` when nothing was raised.
    end: Option<fn()>,
}

impl TimerResolution {
    /// Raises the system timer resolution for as long as the guard lives; nothing off Windows.
    pub fn fine() -> Self {
        #[cfg(windows)]
        {
            system::ignore_throttling();
            Self::raised(system::begin, system::end)
        }
        #[cfg(not(windows))]
        Self { end: None }
    }

    /// Raises with `begin`; `end` undoes it on drop, only when `begin` succeeded.
    #[cfg_attr(not(any(windows, test)), allow(dead_code))]
    pub(crate) fn raised(begin: fn() -> bool, end: fn()) -> Self {
        Self {
            end: begin().then_some(end),
        }
    }

    /// Whether the resolution was raised.
    pub fn is_raised(&self) -> bool {
        self.end.is_some()
    }
}

impl Drop for TimerResolution {
    fn drop(&mut self) {
        if let Some(end) = self.end.take() {
            end();
        }
    }
}

#[cfg(windows)]
mod system {
    use windows_sys::Win32::Media::{TIMERR_NOERROR, timeBeginPeriod, timeEndPeriod};
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, PROCESS_POWER_THROTTLING_STATE,
        ProcessPowerThrottling, SetProcessInformation,
    };

    use super::PERIOD_MS;

    pub(super) fn begin() -> bool {
        // SAFETY: no pointers; every call is matched by timeEndPeriod in `end`
        let raised = unsafe { timeBeginPeriod(PERIOD_MS) } == TIMERR_NOERROR;
        if !raised {
            crate::messages::notice!(
                "Warning: Windows refused a {PERIOD_MS} ms timer; MS/TP may answer the token late"
            );
        }
        raised
    }

    pub(super) fn end() {
        // SAFETY: ends the period `begin` started
        unsafe { timeEndPeriod(PERIOD_MS) };
    }

    /// Windows 11 ignores the raised resolution of a process whose windows are minimised or
    /// hidden, as bacnetio's console is when it runs in the background; this opts out. The
    /// setting stays for the process, which asks for no throttling of the timer anyway.
    pub(super) fn ignore_throttling() {
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
            // the bit left out of the state: the process does not let Windows throttle it
            StateMask: 0,
        };
        // SAFETY: the pointer and size describe `state`, which outlives the call
        let done = unsafe {
            SetProcessInformation(
                GetCurrentProcess(),
                ProcessPowerThrottling,
                std::ptr::from_ref(&state).cast(),
                size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            )
        };
        // Windows 10 before 2004 does not know the setting, and does not throttle the timer
        if done == 0 {
            crate::messages::notice!(
                "Note: Windows did not take the timer setting for hidden windows: {}",
                std::io::Error::last_os_error()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::TimerResolution;

    static ENDED_AFTER_RAISE: AtomicUsize = AtomicUsize::new(0);
    static ENDED_AFTER_REFUSAL: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn a_raised_resolution_ends_once_when_the_guard_goes() {
        let guard = TimerResolution::raised(
            || true,
            || {
                ENDED_AFTER_RAISE.fetch_add(1, Ordering::SeqCst);
            },
        );
        assert!(guard.is_raised());
        assert_eq!(ENDED_AFTER_RAISE.load(Ordering::SeqCst), 0);
        drop(guard);
        assert_eq!(ENDED_AFTER_RAISE.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_refused_raise_is_not_ended() {
        let guard = TimerResolution::raised(
            || false,
            || {
                ENDED_AFTER_REFUSAL.fetch_add(1, Ordering::SeqCst);
            },
        );
        assert!(!guard.is_raised());
        drop(guard);
        assert_eq!(ENDED_AFTER_REFUSAL.load(Ordering::SeqCst), 0);
    }

    #[cfg(not(windows))]
    #[test]
    fn other_systems_raise_nothing() {
        assert!(!TimerResolution::fine().is_raised());
    }
}
