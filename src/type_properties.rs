//! Which of the properties a reading asks for each standard object type defines: Present_Value,
//! Units and Status_Flags, from the object type definitions of ASHRAE 135 clause 12. Asking a type
//! for a property it does not have costs a request that fails for certain, on a device without
//! ReadPropertyMultiple one request each (field test 15 Dec 2026: Units of binary and multi-state
//! values, schedules and files, Present_Value of files).
//!
//! The table is transcribed by machine from the clause 12 property tables as the library
//! bacnet-objects 0.15 states them (one object of each type, `catalogue::representatives`), and
//! a test compares it with them. A type not in the table, such as a proprietary one, is asked for
//! everything.

use bacnet_types::enums::{ObjectType as T, PropertyIdentifier as P};

/// The properties a type may be asked for only where it defines them.
const DEFINED_PER_TYPE: [P; 3] = [P::PRESENT_VALUE, P::UNITS, P::STATUS_FLAGS];

/// Each standard type with those of [`DEFINED_PER_TYPE`] it defines.
const TYPES: &[(T, &[P])] = &[
    (
        T::ANALOG_INPUT,
        &[P::PRESENT_VALUE, P::UNITS, P::STATUS_FLAGS],
    ),
    (
        T::ANALOG_OUTPUT,
        &[P::PRESENT_VALUE, P::UNITS, P::STATUS_FLAGS],
    ),
    (
        T::ANALOG_VALUE,
        &[P::PRESENT_VALUE, P::UNITS, P::STATUS_FLAGS],
    ),
    (T::BINARY_INPUT, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::BINARY_OUTPUT, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::BINARY_VALUE, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::CALENDAR, &[P::PRESENT_VALUE]),
    (T::COMMAND, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::DEVICE, &[]),
    (T::EVENT_ENROLLMENT, &[P::STATUS_FLAGS]),
    (T::FILE, &[]),
    (T::GROUP, &[P::PRESENT_VALUE]),
    (T::LOOP, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::MULTI_STATE_INPUT, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::MULTI_STATE_OUTPUT, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::NOTIFICATION_CLASS, &[P::STATUS_FLAGS]),
    (T::PROGRAM, &[P::STATUS_FLAGS]),
    (T::SCHEDULE, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::AVERAGING, &[]),
    (T::MULTI_STATE_VALUE, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::TREND_LOG, &[P::STATUS_FLAGS]),
    (T::LIFE_SAFETY_POINT, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::LIFE_SAFETY_ZONE, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (
        T::ACCUMULATOR,
        &[P::PRESENT_VALUE, P::UNITS, P::STATUS_FLAGS],
    ),
    (
        T::PULSE_CONVERTER,
        &[P::PRESENT_VALUE, P::UNITS, P::STATUS_FLAGS],
    ),
    (T::EVENT_LOG, &[P::STATUS_FLAGS]),
    (T::GLOBAL_GROUP, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::TREND_LOG_MULTIPLE, &[P::STATUS_FLAGS]),
    (T::LOAD_CONTROL, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::STRUCTURED_VIEW, &[]),
    (T::ACCESS_DOOR, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::TIMER, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::ACCESS_CREDENTIAL, &[P::STATUS_FLAGS]),
    (T::ACCESS_POINT, &[P::STATUS_FLAGS]),
    (T::ACCESS_RIGHTS, &[P::STATUS_FLAGS]),
    (T::ACCESS_USER, &[P::STATUS_FLAGS]),
    (T::ACCESS_ZONE, &[P::STATUS_FLAGS]),
    (
        T::CREDENTIAL_DATA_INPUT,
        &[P::PRESENT_VALUE, P::STATUS_FLAGS],
    ),
    (T::BITSTRING_VALUE, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (
        T::CHARACTERSTRING_VALUE,
        &[P::PRESENT_VALUE, P::STATUS_FLAGS],
    ),
    (T::DATEPATTERN_VALUE, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::DATE_VALUE, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (
        T::DATETIMEPATTERN_VALUE,
        &[P::PRESENT_VALUE, P::STATUS_FLAGS],
    ),
    (T::DATETIME_VALUE, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (
        T::INTEGER_VALUE,
        &[P::PRESENT_VALUE, P::UNITS, P::STATUS_FLAGS],
    ),
    (
        T::LARGE_ANALOG_VALUE,
        &[P::PRESENT_VALUE, P::UNITS, P::STATUS_FLAGS],
    ),
    (T::OCTETSTRING_VALUE, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (
        T::POSITIVE_INTEGER_VALUE,
        &[P::PRESENT_VALUE, P::UNITS, P::STATUS_FLAGS],
    ),
    (T::TIMEPATTERN_VALUE, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::TIME_VALUE, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::NOTIFICATION_FORWARDER, &[P::STATUS_FLAGS]),
    (T::ALERT_ENROLLMENT, &[P::PRESENT_VALUE]),
    (T::CHANNEL, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (T::LIGHTING_OUTPUT, &[P::PRESENT_VALUE, P::STATUS_FLAGS]),
    (
        T::BINARY_LIGHTING_OUTPUT,
        &[P::PRESENT_VALUE, P::STATUS_FLAGS],
    ),
    (T::NETWORK_PORT, &[P::STATUS_FLAGS]),
    (T::ELEVATOR_GROUP, &[]),
    (T::ESCALATOR, &[P::STATUS_FLAGS]),
    (T::LIFT, &[P::STATUS_FLAGS]),
    (T::STAGING, &[P::PRESENT_VALUE, P::UNITS, P::STATUS_FLAGS]),
    (T::AUDIT_LOG, &[P::STATUS_FLAGS]),
    (T::AUDIT_REPORTER, &[P::STATUS_FLAGS]),
    (T::COLOR, &[P::PRESENT_VALUE]),
    (T::COLOR_TEMPERATURE, &[P::PRESENT_VALUE]),
];

/// Whether an object of `kind` may have `property`: false only where the standard defines the type
/// without it.
pub fn may_have(kind: T, property: P) -> bool {
    if !DEFINED_PER_TYPE.contains(&property) {
        return true;
    }
    TYPES
        .iter()
        .find(|(defined, _)| *defined == kind)
        .is_none_or(|(_, properties)| properties.contains(&property))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table says what the library's clause 12 tables say, for every type they cover.
    #[test]
    fn the_table_matches_the_object_type_definitions() {
        let representatives = bacnet_objects::catalogue::representatives();
        assert_eq!(representatives.len(), TYPES.len());
        for object in representatives {
            let kind = object.object_identifier().object_type();
            let metadata = object.property_metadata();
            for property in DEFINED_PER_TYPE {
                let defined = metadata
                    .iter()
                    .any(|row| row.property_identifier == property);
                assert_eq!(
                    may_have(kind, property),
                    defined,
                    "type {} property {}",
                    kind.to_raw(),
                    property.to_raw()
                );
            }
        }
    }

    #[test]
    fn the_field_test_failures_are_not_asked() {
        for kind in [T::BINARY_VALUE, T::MULTI_STATE_VALUE, T::SCHEDULE, T::FILE] {
            assert!(!may_have(kind, P::UNITS), "type {}", kind.to_raw());
        }
        assert!(!may_have(T::FILE, P::PRESENT_VALUE));
        assert!(may_have(T::ANALOG_INPUT, P::UNITS));
        assert!(may_have(T::FILE, P::OBJECT_NAME));
    }

    #[test]
    fn a_type_bacnetio_does_not_know_is_asked_for_everything() {
        let proprietary = T::from_raw(600);
        assert!(may_have(proprietary, P::UNITS));
        assert!(may_have(proprietary, P::PRESENT_VALUE));
    }
}
