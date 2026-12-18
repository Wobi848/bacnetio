//! One ReadProperty sent by hand, to tell a device that does not answer from one that refuses, or
//! from one that only does not take ReadPropertyMultiple
//! (docs/field/2026-11-26-mstp-net36-devices-18-19.md).

use crate::activity;
use std::time::{Duration, Instant};

use bacnet_types::enums::PropertyIdentifier;
use bacnet_types::error::Error;
use bacnet_types::primitives::{ObjectIdentifier, PropertyValue};

use crate::connection::{self, Client, decode_values, is_timeout};
use crate::failure;
use crate::observe::{Observer, timed};
use crate::{present, property_text};

/// Property numbers have 22 bits.
const HIGHEST_PROPERTY: u32 = 0x3F_FFFF;

/// "object-name" or "77" to a property.
pub fn parse_property(text: &str) -> Result<PropertyIdentifier, String> {
    let text = text.trim();
    match text.parse::<u32>() {
        Ok(number) if number <= HIGHEST_PROPERTY => Some(PropertyIdentifier::from_raw(number)),
        Ok(_) => None,
        Err(_) => text.parse().ok(),
    }
    .ok_or_else(|| {
        format!("{text} is no property: give its name, such as object-name, or its number")
    })
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// The value in words.
    Value(String),
    /// The device answered with an Error, Reject or Abort, in words.
    Refused(String),
    /// No answer within the wait, retries included; how often and how long, in words.
    Silent(String),
    /// The request could not be sent, or the answer not be read.
    Failed(String),
}

/// Sends one ReadProperty, reports it to the request log and says how long it took; with the
/// values the device answered, none where it did not.
pub async fn read(
    client: &Client,
    device: u32,
    object: ObjectIdentifier,
    property: PropertyIdentifier,
    array_index: Option<u32>,
    observe: Observer<'_>,
) -> (Outcome, Vec<PropertyValue>, Duration) {
    let what = || {
        let index = array_index.map_or_else(String::new, |index| format!("[{index}]"));
        let asker = match activity::source() {
            activity::Source::Ai => "by the AI",
            activity::Source::Hand => "by hand",
            activity::Source::Program => "by bacnetio",
        };
        format!(
            "ReadProperty {}{index} of {}, {asker}",
            property_text::property_name(property),
            present::object_text(object)
        )
    };
    let started = Instant::now();
    let tries = client.tries(device);
    let answer = timed(
        observe,
        tries,
        what,
        client.read_property_from_device(device, object, property, array_index),
    )
    .await;
    let took = started.elapsed();
    let mut read = Vec::new();
    let outcome = match answer {
        Ok(ack) => match decode_values(&ack.property_value) {
            Ok(values) => {
                let text = property_text::property_text(
                    object.object_type(),
                    property,
                    &values,
                    None,
                    &ack.property_value,
                    connection::link(client),
                );
                read = values;
                Outcome::Value(text)
            }
            Err(reason) => Outcome::Failed(format!("unreadable answer: {reason}")),
        },
        Err(error) if is_timeout(&error) => Outcome::Silent(failure::no_answer_after(tries, took)),
        Err(error @ (Error::Remote(_) | Error::Structured { .. })) => {
            Outcome::Refused(failure::words(&error))
        }
        Err(error) => Outcome::Failed(error.to_string()),
    };
    (outcome, read, took)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_property_is_given_by_name_or_number() {
        assert_eq!(
            parse_property(" Object-Name "),
            Ok(PropertyIdentifier::OBJECT_NAME)
        );
        assert_eq!(parse_property("77"), Ok(PropertyIdentifier::OBJECT_NAME));
        assert_eq!(parse_property("512"), Ok(PropertyIdentifier::from_raw(512)));
        assert!(parse_property("").is_err());
        assert!(parse_property("4194304").is_err());
        assert!(parse_property("-1").is_err());
    }
}
