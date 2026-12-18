//! A device's object list: in one piece where the device can send it, else in parts, as many
//! entries per request as its limits allow (limits.rs). Devices without segmentation cannot send a
//! long list at once. An entry that gets no answer does not end the list: it is asked again at the
//! end (docs/concept-search-stages.md section 9).

use std::time::Duration;

use anyhow::{Context, bail};
use bacnet_types::constructed::{PropertyReference, ReadAccessSpecification};
use bacnet_types::enums::{ObjectType, PropertyIdentifier};
use bacnet_types::error::{Error, RemoteError};
use bacnet_types::primitives::{ObjectIdentifier, PropertyValue};

use crate::connection::{Client, ReadError, decode_value, decode_values, read_value};
use crate::failure;
use crate::limits::Limits;
use crate::observe::{Event, Observer, timed};
use crate::present::value_kind_text;
use crate::waiting::{SILENT_IN_A_ROW, is_timeout};

/// How the list is asked for: small parts on slow links, and with a pause between requests for a
/// bus that cannot take them one after another.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pace {
    /// Where the list has to be read in parts: entry by entry, each answer a few bytes, no
    /// ReadPropertyMultiple. For devices on MS/TP, where a long answer runs into the timeout before
    /// it fails. The whole list is still asked for first where the device can send it, as one
    /// request of a few seconds beats hundreds of requests of a second or more each.
    pub small: bool,
    /// Waited before each request of the list after the first.
    pub pause: Duration,
}

impl Pace {
    /// The pause before a request that follows another.
    async fn wait(&self) {
        if !self.pause.is_zero() {
            tokio::time::sleep(self.pause).await;
        }
    }
}

/// What is known of a list so far: its length once told and the entries from index 1 on. A
/// reading that stops keeps this, and the next one goes on after the last entry asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Partial {
    pub count: Option<u32>,
    /// The entries that came, in the list's order, without those in `missing`.
    pub objects: Vec<ObjectIdentifier>,
    /// Indexes (from 1) of entries asked for without an answer, to be asked again.
    pub missing: Vec<u32>,
    /// It had to be read in parts, which the reading of the points reports.
    pub in_parts: bool,
    /// The last reading asked for the length of the list and got no answer at all.
    pub silent: bool,
}

impl Partial {
    pub fn is_complete(&self) -> bool {
        self.missing.is_empty() && self.count == Some(self.objects.len() as u32)
    }

    /// Entries asked for so far, answered or not: the list goes on after these.
    pub fn asked(&self) -> u32 {
        (self.objects.len() + self.missing.len()) as u32
    }

    /// Every entry was asked for, and only those in `missing` got no answer.
    pub fn has_gaps(&self) -> bool {
        !self.missing.is_empty() && self.count == Some(self.asked())
    }

    /// Entry `index`, which had no answer before, in its place in the list.
    fn fill(&mut self, index: u32, object: ObjectIdentifier) {
        let missing_before = self.missing.iter().filter(|&&gap| gap < index).count();
        self.objects
            .insert(index as usize - 1 - missing_before, object);
        self.missing.retain(|&gap| gap != index);
    }
}

/// The object list, and whether it had to be read in parts. A device that segments is asked for
/// the whole list first; one that does not only when the list fits into one answer.
pub async fn read(
    client: &Client,
    instance: u32,
    limits: Limits,
    observe: Observer<'_>,
) -> anyhow::Result<(Vec<ObjectIdentifier>, bool)> {
    let mut list = Partial::default();
    read_on(
        client,
        instance,
        limits,
        Pace::default(),
        &mut list,
        observe,
    )
    .await?;
    Ok((list.objects, list.in_parts))
}

/// Reads what `list` still lacks, going on after its last entry. On an error `list` keeps what
/// was read, for going on later.
pub async fn read_on(
    client: &Client,
    instance: u32,
    limits: Limits,
    pace: Pace,
    list: &mut Partial,
    observe: Observer<'_>,
) -> anyhow::Result<()> {
    let device = ObjectIdentifier::new(ObjectType::DEVICE, instance)
        .with_context(|| format!("{instance} is not a valid device ID"))?;
    list.silent = false;
    if list.is_complete() {
        return Ok(());
    }
    if list.count.is_none() {
        let whole_failed = match read_start(client, instance, device, limits, observe).await {
            Ok(whole) => {
                *list = whole;
                return Ok(());
            }
            Err(reason) => reason,
        };
        if whole_failed.is_some() {
            pace.wait().await;
        }
        list.count = Some(
            read_count(
                client,
                instance,
                device,
                whole_failed,
                &mut list.silent,
                observe,
            )
            .await?,
        );
        list.objects.clear();
        list.missing.clear();
    }
    let count = list.count.unwrap_or_default();
    observe(Event::Listed {
        read: list.objects.len(),
        total: Some(count as usize),
    });
    let whole_fits = !limits.segments && list.asked() == 0 && limits.whole_list_fits(count);
    if whole_fits {
        pace.wait().await;
    }
    if whole_fits
        && let Ok(objects) = read_whole(client, instance, device, observe).await
        && objects.len() == count as usize
    {
        *list = whole(objects, false);
        return Ok(());
    }
    list.in_parts = true;
    read_in_parts(client, instance, device, limits, pace, list, observe).await
}

/// A list that came complete.
pub fn whole(objects: Vec<ObjectIdentifier>, in_parts: bool) -> Partial {
    Partial {
        count: Some(objects.len() as u32),
        objects,
        missing: Vec::new(),
        in_parts,
        silent: false,
    }
}

/// The whole list from a device that segments, when it comes complete, also on MS/TP. Else it is
/// read in parts, with why the whole list failed, if it was asked for: refused, aborted
/// (segmentation not supported, buffer overflow) or no answer.
async fn read_start(
    client: &Client,
    instance: u32,
    device: ObjectIdentifier,
    limits: Limits,
    observe: Observer<'_>,
) -> Result<Partial, Option<String>> {
    if !limits.segments {
        return Err(None);
    }
    match read_whole(client, instance, device, observe).await {
        Ok(objects) if complete(client, instance, device, &objects, observe).await => {
            Ok(whole(objects, false))
        }
        Ok(objects) => Err(Some(format!(
            "the whole list came with only {} entries",
            objects.len()
        ))),
        Err(reason) => Err(Some(reason)),
    }
}

/// The number of entries, from object-list[0]; `silent` is set when no answer came.
async fn read_count(
    client: &Client,
    instance: u32,
    device: ObjectIdentifier,
    whole_failed: Option<String>,
    silent: &mut bool,
    observe: Observer<'_>,
) -> anyhow::Result<u32> {
    let count = timed(
        observe,
        client.tries(instance),
        || "ReadProperty object-list[0]".into(),
        read_value(
            client,
            instance,
            device,
            PropertyIdentifier::OBJECT_LIST,
            Some(0),
        ),
    )
    .await;
    match count {
        Ok(PropertyValue::Unsigned(count)) => {
            u32::try_from(count).with_context(|| format!("the device reports {count} objects"))
        }
        Ok(other) => bail!(
            "the device reports the object count as {}, not as a whole number",
            value_kind_text(&other)
        ),
        Err(error) => {
            *silent = matches!(&error, ReadError::Request(error) if is_timeout(error));
            match whole_failed {
                Some(whole) => {
                    bail!("cannot read the object list ({whole}), nor its length ({error})")
                }
                None => bail!("cannot read the length of the object list: {error}"),
            }
        }
    }
}

/// Whether a list read in one piece has as many entries as the device says it holds. A device might
/// cut a long answer short without a word, and objects would be missing unnoticed. One that does not
/// tell its count gets the benefit of the doubt.
async fn complete(
    client: &Client,
    instance: u32,
    device: ObjectIdentifier,
    objects: &[ObjectIdentifier],
    observe: Observer<'_>,
) -> bool {
    let count = timed(
        observe,
        client.tries(instance),
        || "ReadProperty object-list[0], to check the whole list".into(),
        read_value(
            client,
            instance,
            device,
            PropertyIdentifier::OBJECT_LIST,
            Some(0),
        ),
    )
    .await;
    !matches!(count, Ok(PropertyValue::Unsigned(count)) if count != objects.len() as u64)
}

async fn read_whole(
    client: &Client,
    instance: u32,
    device: ObjectIdentifier,
    observe: Observer<'_>,
) -> Result<Vec<ObjectIdentifier>, String> {
    let answer = timed(
        observe,
        client.tries(instance),
        || "ReadProperty object-list".into(),
        client.read_property_from_device(instance, device, PropertyIdentifier::OBJECT_LIST, None),
    )
    .await
    .map_err(|error| failure::words(&error))?;
    decode(&answer.property_value)
}

/// The entries after those asked for in `list`, as many per request as fit; one by one where the
/// device knows no ReadPropertyMultiple, or from the start when `pace` says so. An entry without an
/// answer is asked again at the end; the list stops only when [`SILENT_IN_A_ROW`] entries in a row
/// get none, and then goes on at the first of them next time.
async fn read_in_parts(
    client: &Client,
    instance: u32,
    device: ObjectIdentifier,
    limits: Limits,
    pace: Pace,
    list: &mut Partial,
    observe: Observer<'_>,
) -> anyhow::Result<()> {
    let count = list.count.unwrap_or_default();
    let listed = |list: &Partial| {
        observe(Event::Listed {
            read: list.objects.len(),
            total: Some(count as usize),
        })
    };
    let mut batch = limits.list_entries_per_request();
    let mut multiple_usable = !pace.small;
    let mut silent = 0;
    let mut next = list.asked() + 1;
    while next <= count {
        pace.wait().await;
        if multiple_usable {
            let last = (next + batch - 1).min(count);
            match read_entries(client, instance, device, next, last, observe).await {
                Ok(Ok(entries)) => {
                    list.objects.extend(entries);
                    next = last + 1;
                    silent = 0;
                    listed(list);
                    continue;
                }
                Ok(Err(reason)) => bail!("cannot read the object list: {reason}"),
                Err(_) if batch > 1 => {
                    batch /= 2;
                    continue;
                }
                Err(_) => multiple_usable = false,
            }
        }
        match read_entry(client, instance, device, next, count, observe).await? {
            Some(object) => {
                list.objects.push(object);
                silent = 0;
            }
            None => {
                list.missing.push(next);
                silent += 1;
            }
        }
        if silent >= SILENT_IN_A_ROW {
            // the device is gone: the next reading goes on at the first entry without an answer
            list.missing.truncate(list.missing.len() - silent);
            bail!(
                "the device stopped answering at entry {} of {count} of the object list",
                next + 1 - silent as u32
            );
        }
        next += 1;
        listed(list);
    }
    read_missing(client, instance, device, pace, list, observe).await?;
    listed(list);
    if !list.missing.is_empty() {
        bail!("{}", gaps_text(list));
    }
    Ok(())
}

/// The entries that had no answer, once more each.
async fn read_missing(
    client: &Client,
    instance: u32,
    device: ObjectIdentifier,
    pace: Pace,
    list: &mut Partial,
    observe: Observer<'_>,
) -> anyhow::Result<()> {
    let count = list.count.unwrap_or_default();
    for index in list.missing.clone() {
        pace.wait().await;
        if let Some(object) = read_entry(client, instance, device, index, count, observe).await? {
            list.fill(index, object);
        }
    }
    Ok(())
}

/// Which entries of the list got no answer, in words.
pub fn gaps_text(list: &Partial) -> String {
    let entries = list
        .missing
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "entries {entries} of {} of the object list got no answer",
        list.count.unwrap_or_default()
    )
}

/// Entries `first` to `last` in one ReadPropertyMultiple. The outer error is the request
/// failing; the inner one an answer that holds no object.
async fn read_entries(
    client: &Client,
    instance: u32,
    device: ObjectIdentifier,
    first: u32,
    last: u32,
    observe: Observer<'_>,
) -> Result<Result<Vec<ObjectIdentifier>, String>, bacnet_types::error::Error> {
    let spec = ReadAccessSpecification {
        object_identifier: device,
        list_of_property_references: (first..=last)
            .map(|index| PropertyReference {
                property_identifier: PropertyIdentifier::OBJECT_LIST,
                property_array_index: Some(index),
            })
            .collect(),
    };
    let ack = timed(
        observe,
        client.tries(instance),
        || format!("ReadPropertyMultiple, object list {first} to {last}"),
        client.read_property_multiple_from_device(instance, vec![spec]),
    )
    .await?;
    let elements = ack
        .list_of_read_access_results
        .into_iter()
        .flat_map(|result| result.list_of_results);
    let mut objects = Vec::new();
    for element in elements {
        let index = element.property_array_index.unwrap_or_default();
        let value = match (element.property_value, element.error) {
            (Some(bytes), _) => decode_value(&bytes),
            (None, Some((class, code))) => {
                Err(failure::words(&Error::Remote(RemoteError::Error {
                    class,
                    code,
                })))
            }
            (None, None) => Err("empty answer".into()),
        };
        match value {
            Ok(PropertyValue::ObjectIdentifier(object)) => objects.push(object),
            Ok(other) => {
                return Ok(Err(format!(
                    "entry {index} is {}, not an object",
                    value_kind_text(&other)
                )));
            }
            Err(reason) => return Ok(Err(format!("entry {index}: {reason}"))),
        }
    }
    let expected = (last - first + 1) as usize;
    if objects.len() != expected {
        return Ok(Err(format!(
            "asked for {expected} entries, got {}",
            objects.len()
        )));
    }
    Ok(Ok(objects))
}

/// One entry; `None` when no answer came, as opposed to an answer that refuses.
async fn read_entry(
    client: &Client,
    instance: u32,
    device: ObjectIdentifier,
    index: u32,
    count: u32,
    observe: Observer<'_>,
) -> anyhow::Result<Option<ObjectIdentifier>> {
    let entry = timed(
        observe,
        client.tries(instance),
        || format!("ReadProperty object-list[{index}]"),
        read_value(
            client,
            instance,
            device,
            PropertyIdentifier::OBJECT_LIST,
            Some(index),
        ),
    )
    .await;
    match entry {
        Ok(PropertyValue::ObjectIdentifier(object)) => Ok(Some(object)),
        Err(ReadError::Request(error)) if is_timeout(&error) => Ok(None),
        Ok(other) => bail!(
            "entry {index} of the object list is {}, not an object",
            value_kind_text(&other)
        ),
        Err(error) => bail!("cannot read entry {index} of {count} of the object list: {error}"),
    }
}

fn decode(bytes: &[u8]) -> Result<Vec<ObjectIdentifier>, String> {
    decode_values(bytes)?
        .into_iter()
        .map(|value| match value {
            PropertyValue::ObjectIdentifier(object) => Ok(object),
            other => Err(format!(
                "the object list holds {}, not objects",
                value_kind_text(&other)
            )),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_list_decoding() {
        let bytes = [0xC4, 0x00, 0x00, 0x00, 0x01, 0xC4, 0x00, 0x40, 0x00, 0x02];
        let objects = decode(&bytes).unwrap();
        assert_eq!(objects.len(), 2);
        assert_eq!(objects[0].object_type(), ObjectType::ANALOG_INPUT);
        assert_eq!(objects[1].object_type(), ObjectType::ANALOG_OUTPUT);
        assert_eq!(objects[1].instance_number(), 2);
        assert!(decode(&[0x91, 0x00]).is_err());
    }

    /// What the device sent in words, not Rust's own notation: the message lands in the device
    /// list and in the tree.
    #[test]
    fn an_entry_that_is_no_object_says_what_came_instead() {
        assert_eq!(
            decode(&[0x21, 0x03]).unwrap_err(),
            "the object list holds the whole number 3, not objects"
        );
    }
}
