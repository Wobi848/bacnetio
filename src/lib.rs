//! bacnetio: BACnet browser. See docs/concept.md.

pub mod activity;
#[cfg(windows)]
mod adapter_descriptions;
pub mod address;
pub mod alarms;
#[cfg(target_os = "android")]
mod android_hub_dial;
#[cfg(target_os = "android")]
mod android_network;
pub mod bbmd;
pub mod capture;
pub mod commands;
pub mod connection;
pub mod device_filter;
pub mod diagnosis;
#[cfg(windows)]
pub mod dialog;
pub mod ede;
pub mod event_log;
pub mod export;
pub mod failure;
pub mod file_object;
pub mod hub_networks;
pub mod interfaces;
pub mod limits;
pub mod log_buffer;
pub mod mcp_bridge;
pub mod messages;
#[cfg(not(target_os = "android"))]
pub mod mstp;
pub mod object;
pub mod object_list;
pub mod observe;
pub mod pcap;
pub mod plugin;
pub mod plugin_package;
pub mod points;
pub mod precedence;
pub mod present;
pub mod property_text;
pub mod record;
pub mod recording_backup;
pub mod reference;
pub mod replace_file;
mod request_size;
#[cfg(feature = "sc")]
pub mod sc_certificates;
#[cfg(feature = "sc")]
pub mod sc_connection;
#[cfg(feature = "sc")]
pub mod sc_files;
#[cfg(feature = "sc")]
pub mod sc_identity;
#[cfg(feature = "sc")]
pub mod sc_store;
pub mod scan;
pub mod schedule;
pub mod server;
pub mod single_read;
pub mod storage;
pub mod structure;
pub mod table;
pub mod tray_text;
pub mod trend;
pub mod type_properties;
pub mod typed;
pub mod unix_time;
pub mod update;
pub mod waiting;
pub mod watch;
pub mod windows_timer;
pub mod workbook;
pub mod write;

/// The guard of a lock, also after a task holding it panicked: the state behind it is simple
/// (lists and maps replaced whole), so going on beats every later request panicking in turn.
pub fn locked<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
