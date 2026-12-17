//! A finished search: its devices become the ones worked on, and the site remembers it under the
//! network or trunk searched.

use serde_json::{Map, Value};

use super::narrowing::Earlier;
use super::scanning::{ScanView, scan_view};
use super::session::{AppState, ScanStatus};
use crate::diagnosis::Note;
use crate::scan::ScanReport;

/// The view of a finished search; its devices become the ones worked on, and the site remembers
/// them.
pub(super) async fn finish(
    state: &AppState,
    scope: String,
    report: ScanReport,
    notes: Vec<Note>,
    earlier: Option<Earlier>,
) -> ScanView {
    let found: Vec<String> = report
        .devices
        .iter()
        .map(|device| device.instance.to_string())
        .collect();
    let view = ScanView::new(&report, notes);
    let (devices, view, mut points) = match earlier {
        Some(earlier) => {
            let points = earlier.points.clone();
            let (devices, view) = earlier.add(report.devices, view);
            (devices, view, points)
        }
        None => (report.devices, view, Map::new()),
    };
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
