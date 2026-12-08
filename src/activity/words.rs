//! A request and its refusal in words, for the lines of the activity: "ReadProperty", "Analog
//! value 12 present-value", "abort: segmentation not supported".

use bacnet_types::constructed::ReadAccessSpecification;
use bacnet_types::enums::PropertyIdentifier;
use bacnet_types::error::{Error, RemoteError};
use bacnet_types::primitives::ObjectIdentifier;

use crate::present::object_text;
use crate::property_text::property_name;

/// A request as the activity shows it: the service and what it asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub service: &'static str,
    pub what: String,
}

impl Asked {
    pub fn new(service: &'static str, what: impl Into<String>) -> Self {
        Asked {
            service,
            what: what.into(),
        }
    }

    /// One property of one object, an element of it with `index`.
    pub fn property(
        service: &'static str,
        object: ObjectIdentifier,
        property: PropertyIdentifier,
        index: Option<u32>,
    ) -> Self {
        let element = index.map(|index| format!("[{index}]")).unwrap_or_default();
        Asked::new(
            service,
            format!(
                "{} {}{element}",
                object_text(object),
                property_name(property)
            ),
        )
    }

    /// ReadPropertyMultiple: the objects from the first to the last, and how many properties.
    pub fn properties(specs: &[ReadAccessSpecification]) -> Self {
        let properties: usize = specs
            .iter()
            .map(|spec| spec.list_of_property_references.len())
            .sum();
        let what = match specs {
            [] => String::new(),
            [only] => format!(
                "{}, {properties} properties",
                object_text(only.object_identifier)
            ),
            [first, .., last] => format!(
                "{} – {}, {} objects, {properties} properties",
                object_text(first.object_identifier),
                object_text(last.object_identifier),
                specs.len()
            ),
        };
        Asked::new("ReadPropertyMultiple", what)
    }
}

/// A name of the standard ("SEGMENTATION_NOT_SUPPORTED") in words, or its number.
pub fn in_words(name: Option<&str>, number: impl std::fmt::Display) -> String {
    name.map_or_else(
        || number.to_string(),
        |name| name.to_lowercase().replace('_', " "),
    )
}

/// An error class or code as the standard writes it: "unknown-property".
fn hyphenated(name: Option<&str>, number: impl std::fmt::Display) -> String {
    name.map_or_else(
        || number.to_string(),
        |name| name.to_lowercase().replace('_', "-"),
    )
}

/// Why a device refused, or why the request failed otherwise.
pub(super) fn refusal(error: &Error) -> String {
    match error {
        Error::Remote(RemoteError::Error { class, code }) => format!(
            "error: {} / {}",
            hyphenated(class.name(), class.to_raw()),
            hyphenated(code.name(), code.to_raw())
        ),
        Error::Remote(RemoteError::Abort { reason }) => {
            format!("abort: {}", in_words(reason.name(), reason.to_raw()))
        }
        Error::Remote(RemoteError::Reject { reason }) => {
            format!("reject: {}", in_words(reason.name(), reason.to_raw()))
        }
        other => format!("failed: {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bacnet_types::enums::{AbortReason, ErrorClass, ErrorCode, ObjectType, RejectReason};

    #[test]
    fn a_refusal_reads_in_words() {
        let error = Error::Remote(RemoteError::Error {
            class: ErrorClass::PROPERTY,
            code: ErrorCode::UNKNOWN_PROPERTY,
        });
        assert_eq!(refusal(&error), "error: property / unknown-property");
        let abort = Error::Remote(RemoteError::Abort {
            reason: AbortReason::SEGMENTATION_NOT_SUPPORTED,
        });
        assert_eq!(refusal(&abort), "abort: segmentation not supported");
        let reject = Error::Remote(RemoteError::Reject {
            reason: RejectReason::UNRECOGNIZED_SERVICE,
        });
        assert_eq!(refusal(&reject), "reject: unrecognized service");
    }

    #[test]
    fn a_property_names_object_property_and_element() {
        let object = ObjectIdentifier::new(ObjectType::ANALOG_VALUE, 12).unwrap();
        let asked = Asked::property(
            "ReadProperty",
            object,
            PropertyIdentifier::PRIORITY_ARRAY,
            Some(8),
        );
        assert_eq!(asked.what, "Analog value 12 priority-array[8]");
    }
}
