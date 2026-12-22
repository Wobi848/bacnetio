//! One wording for each way a request fails, the same in the interface, the request log, the
//! activity, the AI access and the command line: no answer, refused by the device (Reject or Abort),
//! error from the device (class and code). The library's own text ("BACnet abort: reason=10") is
//! only the raw code in the request log.

use std::time::Duration;

use bacnet_types::enums::AbortReason;
use bacnet_types::error::{Error, RemoteError};

const NO_ANSWER: &str = "no answer";

/// No answer at all, as opposed to an answer that refuses.
pub fn is_timeout(error: &Error) -> bool {
    matches!(
        error,
        Error::Remote(RemoteError::Abort {
            reason: AbortReason::TSM_TIMEOUT
        })
    )
}

/// The error of the client's own timeout, so a request ended by bacnetio's timer reads the same.
pub(crate) fn no_answer() -> Error {
    Error::Remote(RemoteError::Abort {
        reason: AbortReason::TSM_TIMEOUT,
    })
}

/// A name of the standard ("SEGMENTATION_NOT_SUPPORTED") in words, or its number.
pub fn in_words(name: Option<&str>, number: impl std::fmt::Display) -> String {
    name.map_or_else(
        || number.to_string(),
        |name| name.to_lowercase().replace('_', " "),
    )
}

/// An error or a class and code in words; an error that did not come from the device as it reads.
pub fn words(error: &Error) -> String {
    if is_timeout(error) {
        return NO_ANSWER.to_string();
    }
    match error {
        Error::Remote(RemoteError::Error { class, code }) => from_device(*class, *code),
        Error::Structured { class, code, .. } => from_device(*class, *code),
        Error::Remote(RemoteError::Reject { reason }) => {
            refused("reject", in_words(reason.name(), reason.to_raw()))
        }
        Error::Remote(RemoteError::Abort { reason }) => {
            refused("abort", in_words(reason.name(), reason.to_raw()))
        }
        other => other.to_string(),
    }
}

/// As [`words`] for a change to the plant: with no answer it is not known whether the device took
/// it, and the person must not take "no answer" for "nothing happened".
pub fn change_words(error: &Error) -> String {
    if is_timeout(error) {
        return format!("{NO_ANSWER}: it is not known whether the device took the change");
    }
    words(error)
}

/// No answer, with how long bacnetio tried: "no answer (after 2 tries, 4.0 s)".
pub fn no_answer_after(tries: u32, took: Duration) -> String {
    let unit = if tries == 1 { "try" } else { "tries" };
    format!(
        "{NO_ANSWER} (after {tries} {unit}, {:.1} s)",
        took.as_secs_f64()
    )
}

/// An error with all its causes, as `{error:#}` writes it, the BACnet ones in [`words`].
pub fn chain(error: &anyhow::Error) -> String {
    error
        .chain()
        .map(|cause| {
            cause
                .downcast_ref::<Error>()
                .map_or_else(|| cause.to_string(), words)
        })
        .collect::<Vec<_>>()
        .join(": ")
}

fn from_device(
    class: bacnet_types::enums::ErrorClass,
    code: bacnet_types::enums::ErrorCode,
) -> String {
    let named = |name: Option<&str>, number: u16| {
        name.map_or_else(
            || number.to_string(),
            |name| name.to_lowercase().replace('_', "-"),
        )
    };
    format!(
        "error from the device: {} / {}",
        named(class.name(), class.to_raw()),
        named(code.name(), code.to_raw())
    )
}

fn refused(kind: &str, reason: String) -> String {
    format!("refused by the device ({kind}: {reason})")
}

#[cfg(test)]
mod tests {
    use bacnet_types::enums::{AbortReason, ErrorClass, ErrorCode, RejectReason};

    use super::*;

    #[test]
    fn each_kind_of_failure_has_one_wording() {
        let error = Error::Remote(RemoteError::Error {
            class: ErrorClass::PROPERTY,
            code: ErrorCode::UNKNOWN_PROPERTY,
        });
        assert_eq!(
            words(&error),
            "error from the device: property / unknown-property"
        );
        let abort = Error::Remote(RemoteError::Abort {
            reason: AbortReason::SEGMENTATION_NOT_SUPPORTED,
        });
        assert_eq!(
            words(&abort),
            "refused by the device (abort: segmentation not supported)"
        );
        let reject = Error::Remote(RemoteError::Reject {
            reason: RejectReason::UNRECOGNIZED_SERVICE,
        });
        assert_eq!(
            words(&reject),
            "refused by the device (reject: unrecognized service)"
        );
        assert_eq!(words(&no_answer()), "no answer");
        assert_eq!(
            change_words(&no_answer()),
            "no answer: it is not known whether the device took the change"
        );
        assert_eq!(change_words(&abort), words(&abort));
        assert_eq!(
            no_answer_after(1, Duration::from_millis(500)),
            "no answer (after 1 try, 0.5 s)"
        );
        assert_eq!(
            no_answer_after(2, Duration::from_millis(4020)),
            "no answer (after 2 tries, 4.0 s)"
        );
    }

    #[test]
    fn a_chain_of_causes_keeps_its_context() {
        let error = anyhow::Error::from(no_answer()).context("cannot read the active alarms");
        assert_eq!(chain(&error), "cannot read the active alarms: no answer");
    }
}
