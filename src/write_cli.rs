//! `bacnetio write` and `bacnetio release`: one value, from the command line. Each change lands in
//! the same write log as the UI's, so the UI shows what the command line holds.

use std::cell::Cell;
use std::path::Path;
use std::time::SystemTime;

use anyhow::Context;
use bacnet_types::primitives::ObjectIdentifier;
use bacnetio::address::Address;
use bacnetio::object::{self, PRIORITIES};
use bacnetio::present;
use bacnetio::property_text;
use bacnetio::storage::{self, JOURNAL_FILE};
use bacnetio::write::{self, Action, Entry};

use crate::closing::Interrupted;
use crate::console::say;
use crate::{DeviceArgs, with_device};
use bacnetio::failure;

pub async fn write_value(
    target: &DeviceArgs,
    object: ObjectIdentifier,
    text: &str,
    priority: Option<u8>,
    data_dir: Option<&Path>,
) -> anyhow::Result<()> {
    let value =
        bacnetio::typed::parse_value(object.object_type(), text).map_err(anyhow::Error::msg)?;
    change(target, object, priority, Action::Write(value), data_dir).await
}

pub async fn release(
    target: &DeviceArgs,
    object: ObjectIdentifier,
    priority: u8,
    data_dir: Option<&Path>,
) -> anyhow::Result<()> {
    change(target, object, Some(priority), Action::Release, data_dir).await
}

async fn change(
    target: &DeviceArgs,
    object: ObjectIdentifier,
    priority: Option<u8>,
    action: Action,
    data_dir: Option<&Path>,
) -> anyhow::Result<()> {
    if let Some(priority) = priority
        && !(1..=PRIORITIES).contains(&priority)
    {
        anyhow::bail!("priority {priority} is not between 1 and {PRIORITIES}");
    }
    // set while the command is on its way to the device, to tell an interrupt then
    let sending: Cell<Option<(u32, Option<u8>)>> = Cell::new(None);
    let work = with_device(target, async |connection, device| {
        let client = &connection.client;
        let address = client
            .get_device(device)
            .await
            .filter(|found| found.source_network.is_none())
            .and_then(|found| {
                Address::from_mac(crate::connection::link(client), &found.mac_address)
            });
        sending.set(Some((device, priority)));
        let result = write::perform(client, device, object, priority, &action).await;
        sending.set(None);
        let entry = Entry {
            time: SystemTime::now(),
            device,
            address,
            object,
            priority,
            action: action.clone(),
            error: result.as_ref().err().map(failure::words),
            proposed_by_ai: false,
        };
        save_entry(data_dir, &entry)?;
        result.map_err(|error| anyhow::anyhow!(failure::words(&error)))?;
        report(client, device, object, priority, &action).await;
        Ok(())
    })
    .await;
    match (work, sending.get()) {
        (Err(error), Some((device, priority))) if error.is::<Interrupted>() => Err(
            interrupted_on_the_way(device, object, priority, action, data_dir),
        ),
        (outcome, _) => outcome,
    }
}

/// An interrupt while the command was on its way to the device: the journal says it is not known
/// whether the device took it, and so does the error returned: the command is not done. A journal
/// that cannot be written is told beside it.
fn interrupted_on_the_way(
    device: u32,
    object: ObjectIdentifier,
    priority: Option<u8>,
    action: Action,
    data_dir: Option<&Path>,
) -> anyhow::Error {
    let unknown = format!(
        "Interrupted while the command was on its way to device {device}: it is not known whether the device took it. Nothing was retried or released; read the value to see."
    );
    let entry = Entry {
        time: SystemTime::now(),
        device,
        address: None,
        object,
        priority,
        action,
        error: Some(unknown.clone()),
        proposed_by_ai: false,
    };
    match save_entry(data_dir, &entry) {
        Ok(()) => Interrupted(unknown).into(),
        Err(not_saved) => Interrupted(format!("{unknown} Also, {not_saved:#}.")).into(),
    }
}

fn save_entry(data_dir: Option<&Path>, entry: &Entry) -> anyhow::Result<()> {
    let Some(dir) = data_dir else {
        return Ok(());
    };
    let path = dir.join(JOURNAL_FILE);
    storage::append(&path, entry)
        .with_context(|| format!("cannot save the write log to {}", path.display()))
}

/// Says what the command did and the value the device holds now.
async fn report(
    client: &bacnetio::waiting::Client,
    device: u32,
    object: ObjectIdentifier,
    priority: Option<u8>,
    action: &Action,
) {
    let what = match action {
        Action::Write(value) => format!(
            "Wrote {}",
            present::value_with_unit(object.object_type(), value, None)
        ),
        Action::Release => "Released".to_string(),
        Action::WriteProperty { property, .. } => {
            format!("Wrote {}", property_text::property_name(*property))
        }
        Action::Command { text, .. } | Action::Noted(text) => text.clone(),
        Action::SetClock { date, time } => {
            format!("Set the clock to {}", present::date_time_text(date, time))
        }
    };
    let at = priority
        .map(|p| format!(" at priority {p}"))
        .unwrap_or_default();
    say!(
        "{what}{at} on {} of device {device}.",
        present::object_text(object)
    );
    let detail = object::read_object(client, device, object).await;
    say!("Present value now: {}", present::value_text(&detail.point));
}

#[cfg(test)]
mod tests {
    use bacnet_types::enums::ObjectType;

    use super::*;

    #[test]
    fn an_interrupted_write_says_it_is_not_known_whether_the_device_took_it() {
        let folder =
            std::env::temp_dir().join(format!("bacnetio-write-cli-{}", std::process::id()));
        let object = ObjectIdentifier::new(ObjectType::ANALOG_OUTPUT, 3).unwrap();
        let error = interrupted_on_the_way(7, object, Some(8), Action::Release, Some(&folder));

        assert!(error.is::<Interrupted>());
        assert!(
            error
                .to_string()
                .contains("not known whether the device took it")
        );
        let (entries, _) = storage::load(&folder.join(JOURNAL_FILE)).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].device, 7);
        assert!(
            entries[0]
                .error
                .as_ref()
                .is_some_and(|text| text.contains("not known whether the device took it"))
        );
    }

    #[test]
    fn a_log_that_cannot_be_written_does_not_hide_that_the_outcome_is_not_known() {
        let file = std::env::temp_dir().join(format!("bacnetio-no-folder-{}", std::process::id()));
        std::fs::write(&file, "a file where the folder should be").unwrap();
        let object = ObjectIdentifier::new(ObjectType::ANALOG_OUTPUT, 3).unwrap();
        let error = interrupted_on_the_way(7, object, Some(8), Action::Release, Some(&file));
        std::fs::remove_file(&file).unwrap();

        assert!(error.is::<Interrupted>());
        let text = error.to_string();
        assert!(
            text.contains("not known whether the device took it"),
            "{text}"
        );
        assert!(text.contains("cannot save the write log"), "{text}");
    }
}
