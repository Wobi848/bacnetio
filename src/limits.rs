//! Request sizes planned from what a device says it can take: its largest answer (max APDU) and
//! whether it sends long answers in segments. A request too large for a device without segmentation
//! is refused at best, and on some devices runs into a timeout, which costs seconds each over a
//! VPN (concept-explorer section 2.2). Requests for points and list entries start at what fits in
//! one answer even where the device segments: a device that says it segments may still let a long
//! answer run into the timeout (field test 15 Dec 2026, docs/concept-search-stages.md section 9).

use bacnet_types::constructed::{PropertyReference, ReadAccessSpecification};
use bacnet_types::enums::{ObjectType, PropertyIdentifier, Segmentation};
use bacnet_types::primitives::{ObjectIdentifier, PropertyValue};

use crate::connection::{Client, decode_value};
use crate::failure;

/// Header of a ReadPropertyMultiple answer and the object around the results, roughly.
const ANSWER_OVERHEAD: usize = 24;
/// One object in a ReadPropertyMultiple answer around its results: identifier and brackets.
const BYTES_PER_OBJECT: usize = 7;
/// One property's result around its value: identifier and the brackets of the value.
const BYTES_PER_RESULT: usize = 4;
/// A text such as a name or a description, as plants have them; longer ones are rare.
const BYTES_PER_TEXT: usize = 40;
/// The texts of a multi-state object's states.
const BYTES_PER_STATE_TEXTS: usize = 160;
/// A number, an enumeration, status flags or the error for a property the object lacks.
const BYTES_PER_SMALL_VALUE: usize = 6;
/// One object list entry in a ReadPropertyMultiple answer: property, index and object identifier.
const BYTES_PER_LIST_ENTRY: usize = 12;
/// One object identifier in the object list read whole.
const BYTES_PER_IDENTIFIER: usize = 5;
/// One trend log record with date, time, value and status.
const BYTES_PER_RECORD: usize = 24;
/// Header of an AtomicReadFile answer around the file's octets, with room to spare.
const FILE_ANSWER_OVERHEAD: usize = 24;
/// Upper bounds, also for devices that segment: small requests keep the first values coming fast.
pub const MOST_POINTS: usize = 16;
const MOST_LIST_ENTRIES: usize = 100;
const MOST_RECORDS: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    /// Largest answer the device sends in one piece, in bytes.
    pub max_apdu: usize,
    /// The device sends longer answers in segments.
    pub segments: bool,
}

impl Limits {
    /// What bacnetio assumes when the device does not say: a full Ethernet APDU, with segmentation.
    /// Requests that are still too large are made smaller as they fail.
    pub const ASSUMED: Limits = Limits {
        max_apdu: 1476,
        segments: true,
    };

    fn fitting(&self, bytes_per_item: usize, most: usize) -> usize {
        if self.segments {
            return most;
        }
        (self.max_apdu.saturating_sub(ANSWER_OVERHEAD) / bytes_per_item).clamp(1, most)
    }

    /// Bytes of results that fit in one answer, without segments.
    fn one_answer(&self) -> usize {
        self.max_apdu.saturating_sub(ANSWER_OVERHEAD)
    }

    /// How many objects, from the first, one ReadPropertyMultiple asks for: as many as their
    /// estimated answers ([`answer_bytes`]) fit in one answer, at least one and at most `most`.
    pub fn objects_per_request(
        &self,
        answers: impl IntoIterator<Item = usize>,
        most: usize,
    ) -> usize {
        let mut room = self.one_answer();
        let fitting = answers
            .into_iter()
            .take(most)
            .take_while(|bytes| {
                let fits = *bytes <= room;
                room = room.saturating_sub(*bytes);
                fits
            })
            .count();
        fitting.max(1)
    }

    /// Object list entries per ReadPropertyMultiple when the list is read in parts.
    pub fn list_entries_per_request(&self) -> u32 {
        (self.one_answer() / BYTES_PER_LIST_ENTRY).clamp(1, MOST_LIST_ENTRIES) as u32
    }

    /// Whether an object list of `count` entries comes in one answer.
    pub fn whole_list_fits(&self, count: u32) -> bool {
        self.segments || ANSWER_OVERHEAD + count as usize * BYTES_PER_IDENTIFIER <= self.max_apdu
    }

    /// Octets of a file per AtomicReadFile: what fits in one answer, so no device has to segment.
    pub fn file_octets_per_request(&self) -> u32 {
        self.max_apdu.saturating_sub(FILE_ANSWER_OVERHEAD).max(1) as u32
    }

    /// Trend log records per ReadRange.
    pub fn records_per_request(&self) -> u16 {
        self.fitting(BYTES_PER_RECORD, MOST_RECORDS) as u16
    }
}

/// The estimated size of one object's results with these properties in a ReadPropertyMultiple
/// answer.
pub fn answer_bytes(properties: &[PropertyIdentifier]) -> usize {
    let value = |property: &PropertyIdentifier| match *property {
        PropertyIdentifier::OBJECT_NAME
        | PropertyIdentifier::DESCRIPTION
        | PropertyIdentifier::INACTIVE_TEXT
        | PropertyIdentifier::ACTIVE_TEXT => BYTES_PER_TEXT,
        PropertyIdentifier::STATE_TEXT => BYTES_PER_STATE_TEXTS,
        _ => BYTES_PER_SMALL_VALUE,
    };
    BYTES_PER_OBJECT
        + properties
            .iter()
            .map(|property| BYTES_PER_RESULT + value(property))
            .sum::<usize>()
}

/// The device's limits from its device object, in one request; `None` when it does not tell.
pub async fn read_limits(client: &Client, instance: u32) -> Option<Limits> {
    ask_limits(client, instance).await.ok()
}

/// As `read_limits`, with the reason when the device does not tell: for the request log, where
/// "no answer" and "answered without the limits" call for different things.
pub async fn ask_limits(client: &Client, instance: u32) -> Result<Limits, String> {
    let device =
        ObjectIdentifier::new(ObjectType::DEVICE, instance).map_err(|error| error.to_string())?;
    let spec = ReadAccessSpecification {
        object_identifier: device,
        list_of_property_references: [
            PropertyIdentifier::MAX_APDU_LENGTH_ACCEPTED,
            PropertyIdentifier::SEGMENTATION_SUPPORTED,
        ]
        .into_iter()
        .map(|property_identifier| PropertyReference {
            property_identifier,
            property_array_index: None,
        })
        .collect(),
    };
    let ack = client
        .read_property_multiple_from_device(instance, vec![spec])
        .await
        .map_err(|error| failure::words(&error))?;
    let mut max_apdu = None;
    let mut segmentation = None;
    for element in ack
        .list_of_read_access_results
        .into_iter()
        .flat_map(|result| result.list_of_results)
    {
        let value = element
            .property_value
            .and_then(|bytes| decode_value(&bytes).ok());
        match (element.property_identifier, value) {
            (
                PropertyIdentifier::MAX_APDU_LENGTH_ACCEPTED,
                Some(PropertyValue::Unsigned(bytes)),
            ) => {
                max_apdu = usize::try_from(bytes).ok();
            }
            (PropertyIdentifier::SEGMENTATION_SUPPORTED, Some(PropertyValue::Enumerated(raw))) => {
                segmentation = u8::try_from(raw).ok().map(Segmentation::from_raw);
            }
            _ => {}
        }
    }
    let (Some(max_apdu), Some(segmentation)) = (max_apdu, segmentation) else {
        return Err("the answer lacks max-apdu-length-accepted or segmentation-supported".into());
    };
    Ok(Limits {
        max_apdu,
        segments: matches!(segmentation, Segmentation::BOTH | Segmentation::TRANSMIT),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Name, value, units, status flags, description and notification class of an analog input.
    fn analog_answer() -> usize {
        answer_bytes(&[
            PropertyIdentifier::OBJECT_NAME,
            PropertyIdentifier::PRESENT_VALUE,
            PropertyIdentifier::UNITS,
            PropertyIdentifier::STATUS_FLAGS,
            PropertyIdentifier::DESCRIPTION,
            PropertyIdentifier::NOTIFICATION_CLASS,
        ])
    }

    #[test]
    fn a_device_without_segmentation_gets_requests_that_fit() {
        let small = Limits {
            max_apdu: 480,
            segments: false,
        };
        assert_eq!(
            small.objects_per_request([analog_answer(); 14], MOST_POINTS),
            3
        );
        assert_eq!(small.list_entries_per_request(), 38);
        assert_eq!(small.records_per_request(), 19);
        assert!(small.whole_list_fits(80));
        assert!(!small.whole_list_fits(170));
        let large = Limits {
            max_apdu: 1476,
            segments: false,
        };
        assert_eq!(
            large.objects_per_request([analog_answer(); 14], MOST_POINTS),
            10
        );
        assert!(!large.whole_list_fits(455));
    }

    /// Field test 15 Dec 2026: 480 bytes with segmentation, and 14 or 8 objects in one request
    /// got no answer while 4 did.
    #[test]
    fn a_segmenting_device_starts_with_what_fits_in_one_answer() {
        let segmenting = Limits {
            max_apdu: 480,
            segments: true,
        };
        assert_eq!(
            segmenting.objects_per_request([analog_answer(); 14], MOST_POINTS),
            3
        );
        assert_eq!(segmenting.list_entries_per_request(), 38);
        assert!(segmenting.whole_list_fits(10_000));
        assert_eq!(
            Limits::ASSUMED.list_entries_per_request(),
            MOST_LIST_ENTRIES as u32
        );
        assert_eq!(Limits::ASSUMED.records_per_request(), MOST_RECORDS as u16);
    }

    #[test]
    fn requests_stay_within_their_bounds() {
        let tiny = Limits {
            max_apdu: 50,
            segments: false,
        };
        assert_eq!(
            tiny.objects_per_request([analog_answer(); 3], MOST_POINTS),
            1
        );
        assert_eq!(
            Limits::ASSUMED.objects_per_request([20; 40], MOST_POINTS),
            MOST_POINTS
        );
        assert_eq!(Limits::ASSUMED.objects_per_request([20; 40], 4), 4);
        assert_eq!(Limits::ASSUMED.objects_per_request([20; 2], MOST_POINTS), 2);
    }
}
