//! A finished search: its devices become the ones worked on, and the site remembers it under the
//! network or trunk searched.

use std::collections::{BTreeSet, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::narrowing::Earlier;
use super::scanning::{ScanView, scan_view};
use super::session::{AppState, ScanStatus};
use crate::diagnosis::Note;
use crate::scan::{Reach, ScanReport, Search};

/// What the last search asked and found (docs/concept-device-list.md 3.1): IDs beside the devices,
/// because a device read again is replaced by a fresh view and would lose marks on itself.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(super) struct LastSearch {
    /// It only added to the site; a search of everything replaced it.
    narrowed: bool,
    networks: Vec<u16>,
    address: Option<String>,
    id_from: Option<u32>,
    id_to: Option<u32>,
    /// The devices that answered this search.
    found: BTreeSet<u32>,
    /// Those of them that were not in the site just before it; none for the first search of a site.
    new: BTreeSet<u32>,
}

impl LastSearch {
    fn of(search: &Search, found: BTreeSet<u32>, before: &HashSet<u32>) -> Self {
        LastSearch {
            narrowed: search.adds_to_site(),
            networks: match &search.reach {
                Reach::Networks(networks) => networks.clone(),
                _ => Vec::new(),
            },
            address: match &search.reach {
                Reach::Address(address) => Some(address.shown()),
                _ => None,
            },
            id_from: search.instances.map(|(from, _)| from),
            id_to: search.instances.map(|(_, to)| to),
            new: if before.is_empty() {
                BTreeSet::new()
            } else {
                found
                    .iter()
                    .copied()
                    .filter(|id| !before.contains(id))
                    .collect()
            },
            found,
        }
    }

    /// A device found by its address counts as found by the last search, so that it does not
    /// vanish from *Only the result of the last search*.
    pub(super) fn add_located(&mut self, instance: u32) {
        self.found.insert(instance);
    }
}

/// The view of a finished search; its devices become the ones worked on, and the site remembers
/// them.
pub(super) async fn finish(
    state: &AppState,
    scope: String,
    report: ScanReport,
    notes: Vec<Note>,
    earlier: Earlier,
    search: &Search,
) -> ScanView {
    let found: Vec<String> = report
        .devices
        .iter()
        .map(|device| device.instance.to_string())
        .collect();
    let view = ScanView::new(&report, notes);
    let last_search = LastSearch::of(
        search,
        report
            .devices
            .iter()
            .map(|device| device.instance)
            .collect(),
        &earlier.known_instances(),
    );
    let (devices, mut view, mut points) = if search.adds_to_site() {
        let points = earlier.points.clone();
        let (devices, view) = earlier.add(report.devices, view);
        (devices, view, points)
    } else {
        (report.devices, view, Map::new())
    };
    view.last_search = Some(last_search);
    // the points read before belong to the devices as they were; those found again are new
    points.retain(|instance, _| !found.contains(instance));
    *crate::locked(&state.devices) = devices;
    state.list_on_open_connection().await;
    remember_search(state, scope, &view, points).await;
    view
}

/// Keeps the finished search as the site of `scope`, with the points still true of it.
async fn remember_search(
    state: &AppState,
    scope: String,
    view: &ScanView,
    points: Map<String, Value>,
) {
    let done = ScanStatus::Done(view.clone());
    let scan = serde_json::to_value(scan_view(&done)).expect("scan state is JSON");
    let choices = state.kept_choices(&scope);
    // a site found through an SC hub is opened again by that hub
    #[cfg(feature = "sc")]
    let hubs = state.sc_network().await.map(|(hubs, _)| hubs);
    #[cfg(not(feature = "sc"))]
    let hubs: Option<(String, Option<String>)> = None;
    // another site starts without the points read on the last one, as opening one does
    let other_site = crate::locked(&state.site)
        .as_ref()
        .is_some_and(|site| site.name != scope);
    if other_site {
        state.forget_readings();
    }
    state.remember(|site| {
        choices.apply(site);
        site.name = scope;
        site.scan = Some(scan);
        site.points = points;
        #[cfg(feature = "sc")]
        {
            site.sc_hub = hubs.as_ref().map(|hubs| hubs.primary.clone());
            site.sc_failover_hub = hubs.and_then(|hubs| hubs.failover);
        }
        #[cfg(not(feature = "sc"))]
        {
            site.sc_hub = hubs.as_ref().map(|hubs| hubs.0.clone());
            site.sc_failover_hub = hubs.and_then(|hubs| hubs.1);
        }
    });
}
