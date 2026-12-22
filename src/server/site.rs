//! The site remembered on disk: the devices of the last search and the points of each device read,
//! as the interface saw them. After a restart they show at once; a new search brings them live
//! again (concept-explorer step D).

use std::collections::BTreeMap;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use super::ApiError;
use super::json::PointView;
use super::session::{AppState, ScanStatus, Shared};
use crate::waiting::Timing;

const FILE: &str = "site.json";
const SITES: &str = "sites";
/// The state of a finished search, the only one a kept site can hold (`GET /api/scan`).
pub(super) const FINISHED: &str = "done";
/// More devices than a site has; the tree draws a node per device, so a file with a hundred
/// thousand of them would freeze the page on one click.
pub(super) const MOST_DEVICES: usize = 5_000;
/// The longest name a site can be given; the field in the page stops there too.
const LONGEST_TITLE: usize = 80;
/// The longest grouping pattern; the field in the page stops there too.
const LONGEST_PATTERN: usize = 200;

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Site {
    /// What was searched: a subnet, BBMD or adapter. Each name is kept as a site of its own.
    #[serde(default)]
    pub name: String,
    /// The name the technician gave it (*Sample School*); none until renamed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// When it was last saved, milliseconds since 1970.
    #[serde(default)]
    pub saved_ms: u64,
    /// The scan as `GET /api/scan` answered it when done.
    #[serde(default)]
    pub scan: Option<Value>,
    /// The points of each device as `GET /api/devices/{instance}/points/last` answers them.
    #[serde(default)]
    pub points: Map<String, Value>,
    /// The technician's own pattern that groups the points of every device of the site; none
    /// groups them by itself (docs/concept-toolbox.md part 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grouping: Option<String>,
    /// The hubs the site was found through on BACnet/SC, offered again when it is opened
    /// (docs/concept-sc.md); none for a site on IP or MS/TP.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sc_hub: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sc_failover_hub: Option<String>,
    /// The timeout and retries set for a device, by device ID (docs/concept-mstp.md, "Waiting for
    /// answers"); a device without them is not in it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub timings: BTreeMap<u32, Timing>,
}

/// What the technician chose for a site: kept when the same network is searched again.
#[derive(Default)]
pub struct Choices {
    title: Option<String>,
    grouping: Option<String>,
    timings: BTreeMap<u32, Timing>,
}

impl Choices {
    fn of(site: &Site) -> Self {
        Choices {
            title: site.title.clone(),
            grouping: site.grouping.clone(),
            timings: site.timings.clone(),
        }
    }

    pub(super) fn timings(&self) -> &BTreeMap<u32, Timing> {
        &self.timings
    }

    pub fn apply(self, site: &mut Site) {
        site.title = self.title;
        site.grouping = self.grouping;
        site.timings = self.timings;
    }
}

/// The points of every device read, by device: read since the start, else as remembered. For the
/// site's problems and the search across the site.
pub async fn points(State(state): State<Shared>) -> Json<Map<String, Value>> {
    let mut all = crate::locked(&state.site)
        .as_ref()
        .map(|site| site.points.clone())
        .unwrap_or_default();
    for (device, points) in crate::locked(&state.readings).iter() {
        let points: Vec<PointView> = points.iter().map(PointView::new).collect();
        let mut entry = serde_json::json!({ "points": points });
        if let Some(read_ms) = state.read_time(*device) {
            entry["read_ms"] = read_ms.into();
        }
        all.insert(device.to_string(), entry);
    }
    Json(all)
}

pub fn load(dir: &Path) -> io::Result<Option<Site>> {
    match fs::read_to_string(dir.join(FILE)) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub(super) fn save(dir: &Path, site: &Site) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    keep(dir, site)?;
    let json = serde_json::to_string(site).map_err(io::Error::other)?;
    replace(&dir.join(FILE), &json)
}

/// Writes the site into the list of kept sites, without making it the one shown.
fn keep(dir: &Path, site: &Site) -> io::Result<()> {
    if site.name.is_empty() {
        return Ok(());
    }
    fs::create_dir_all(dir.join(SITES))?;
    let json = serde_json::to_string(site).map_err(io::Error::other)?;
    replace(&kept_path(dir, &site.name), &json)
}

fn kept_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(SITES).join(format!("{}.json", file_stem(name)))
}

/// The kept site of that name, if there is one.
pub(super) fn kept_site(dir: &Path, name: &str) -> Option<Site> {
    let text = fs::read_to_string(kept_path(dir, name)).ok()?;
    serde_json::from_str::<Site>(&text)
        .ok()
        .filter(|site| site.name == name)
}

/// The name a site brought in is kept under: its own, unless another site of that network is kept
/// already, which it then stands beside as "10.0.0.0/24 (2)" instead of replacing it. The same
/// file brought in again replaces itself.
pub(super) fn name_beside(dir: &Path, site: &Site) -> String {
    let same_or_free = |name: &str| {
        let path = kept_path(dir, name);
        !path.exists() || kept_site(dir, name).is_some_and(|kept| kept.saved_ms == site.saved_ms)
    };
    if same_or_free(&site.name) {
        return site.name.clone();
    }
    (2..)
        .map(|number| format!("{} ({number})", site.name))
        .find(|name| same_or_free(name))
        .expect("a free name")
}

/// Written beside and renamed, so a crash never leaves half a file.
fn replace(path: &Path, json: &str) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, json)?;
    fs::rename(temporary, path)
}

/// A file name from a site's name, which may hold slashes and anything else from a file brought in.
pub(super) fn file_stem(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Every site kept in the data folder, the latest first. A file that cannot be read is left out.
fn saved_sites(dir: &Path) -> Vec<Site> {
    let Ok(files) = fs::read_dir(dir.join(SITES)) else {
        return Vec::new();
    };
    let mut sites: Vec<Site> = files
        .flatten()
        .filter_map(|file| fs::read_to_string(file.path()).ok())
        .filter_map(|text| serde_json::from_str(&text).ok())
        .collect();
    sites.sort_by_key(|site: &Site| std::cmp::Reverse(site.saved_ms));
    sites
}

/// A number that changes when a site is kept, changed or forgotten, here or by another window; read
/// from the files' sizes and times, not their contents.
pub(super) fn revision(state: &AppState) -> u64 {
    let mut hasher = DefaultHasher::new();
    if let Some(site) = crate::locked(&state.site).as_ref() {
        (&site.name, site.saved_ms).hash(&mut hasher);
    }
    let files = state
        .data_dir
        .as_deref()
        .and_then(|dir| fs::read_dir(dir.join(SITES)).ok());
    let mut stamps: Vec<_> = files
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|file| {
            let meta = file.metadata().ok()?;
            Some((file.file_name(), meta.len(), meta.modified().ok()))
        })
        .collect();
    stamps.sort();
    stamps.hash(&mut hasher);
    hasher.finish()
}

#[derive(Serialize)]
pub struct SiteView {
    /// The network searched, which the site is kept by.
    name: String,
    title: Option<String>,
    grouping: Option<String>,
    /// Whether it is the site shown now.
    open: bool,
    saved_ms: u64,
    devices: usize,
    /// Devices whose points are kept.
    read: usize,
    /// The hubs of a site found on BACnet/SC.
    sc_hub: Option<String>,
    sc_failover_hub: Option<String>,
    /// The timeout and retries set for its devices, by device ID.
    timings: BTreeMap<u32, Timing>,
}

/// The sites kept, to go back to one without searching.
pub async fn list(State(state): State<Shared>) -> Json<Vec<SiteView>> {
    let shown = crate::locked(&state.site)
        .clone()
        .filter(|site| !site.name.is_empty());
    let mut sites = state
        .data_dir
        .as_deref()
        .map(saved_sites)
        .unwrap_or_default();
    let shown_name = shown.as_ref().map(|site| site.name.clone());
    // the site shown is listed as it is now, also when its file could not be written
    if let Some(shown) = shown {
        sites.retain(|site| site.name != shown.name);
        sites.push(shown);
        sites.sort_by_key(|site| std::cmp::Reverse(site.saved_ms));
    }
    Json(
        sites
            .into_iter()
            .map(|site| SiteView {
                devices: site
                    .scan
                    .as_ref()
                    .and_then(|scan| scan["devices"].as_array())
                    .map_or(0, Vec::len),
                read: site.points.len(),
                open: shown_name.as_ref() == Some(&site.name),
                title: site.title,
                grouping: site.grouping,
                sc_hub: site.sc_hub,
                sc_failover_hub: site.sc_failover_hub,
                timings: site.timings,
                name: site.name,
                saved_ms: site.saved_ms,
            })
            .collect(),
    )
}

/// Shows a site as remembered, instead of what was on the screen.
pub(super) fn show(state: &AppState, site: Site) {
    *crate::locked(&state.site) = Some(site);
    clear_devices(state);
    super::remembered::restore(state);
}

/// Takes the devices of the site shown before off the screen, with everything read from them.
fn clear_devices(state: &AppState) {
    state.set_scan(ScanStatus::Idle);
    state.forget_readings();
    super::reading::forget(state);
    super::list_runs::forget(state);
    super::object_lists::forget(state);
    crate::locked(&state.devices).clear();
}

#[derive(Deserialize)]
pub struct OpenRequest {
    name: String,
}

pub async fn open(
    State(state): State<Shared>,
    Json(request): Json<OpenRequest>,
) -> Result<StatusCode, ApiError> {
    let site = state
        .data_dir
        .as_deref()
        .map(saved_sites)
        .unwrap_or_default()
        .into_iter()
        .find(|site| site.name == request.name)
        .ok_or_else(|| ApiError::bad_request(format!("no site named {}", request.name)))?;
    show(&state, site);
    state.share_timings().await;
    Ok(StatusCode::NO_CONTENT)
}

/// Forgets a kept site, and when it is the one shown its devices too. Only sites the list knows
/// can go, whatever the request says.
pub async fn delete(
    State(state): State<Shared>,
    Json(request): Json<OpenRequest>,
) -> Result<StatusCode, ApiError> {
    let dir = state
        .data_dir
        .as_deref()
        .ok_or_else(|| ApiError::conflict("bacnetio has no data folder to save to"))?;
    let shown = crate::locked(&state.site)
        .as_ref()
        .is_some_and(|site| !site.name.is_empty() && site.name == request.name);
    if !shown
        && !saved_sites(dir)
            .iter()
            .any(|site| site.name == request.name)
    {
        return Err(ApiError::bad_request(format!(
            "no site named {}",
            request.name
        )));
    }
    remove(&kept_path(dir, &request.name))?;
    if shown {
        remove(&dir.join(FILE))?;
        *crate::locked(&state.site) = None;
        // a running search replaces the devices itself, and remembers what it finds
        if !matches!(*crate::locked(&state.scan), ScanStatus::Running(_)) {
            clear_devices(&state);
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Removes a file of a site; one that was never written is gone already.
fn remove(path: &Path) -> Result<(), ApiError> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(ApiError::internal(error.to_string()))
        }
        _ => Ok(()),
    }
}

#[derive(Deserialize)]
pub struct RenameRequest {
    name: String,
    title: String,
}

/// Gives a kept site a name of the technician's; an empty one goes back to the network.
pub async fn rename(
    State(state): State<Shared>,
    Json(request): Json<RenameRequest>,
) -> Result<StatusCode, ApiError> {
    let title: String = request.title.trim().chars().take(LONGEST_TITLE).collect();
    let title = (!title.is_empty()).then_some(title);
    change_site(&state, &request.name, |site| site.title = title.clone())
}

#[derive(Deserialize)]
pub struct GroupingRequest {
    name: String,
    /// The pattern, a JavaScript regular expression the page applies; empty or none groups by
    /// itself again.
    pattern: Option<String>,
}

/// Gives a kept site its own pattern to group points by. The page checks the pattern, since it is
/// the page that applies it; here only its length.
pub async fn grouping(
    State(state): State<Shared>,
    Json(request): Json<GroupingRequest>,
) -> Result<StatusCode, ApiError> {
    // spaces count in a pattern: only one of nothing else is none
    let pattern = request.pattern.unwrap_or_default();
    if pattern.chars().count() > LONGEST_PATTERN {
        return Err(ApiError::bad_request(format!(
            "a grouping pattern has at most {LONGEST_PATTERN} characters"
        )));
    }
    let pattern = (!pattern.trim().is_empty()).then_some(pattern);
    change_site(&state, &request.name, |site| {
        site.grouping = pattern.clone();
    })
}

/// Changes a kept site, the one shown or one in the data folder.
fn change_site(
    state: &AppState,
    name: &str,
    change: impl Fn(&mut Site),
) -> Result<StatusCode, ApiError> {
    let shown = crate::locked(&state.site)
        .as_ref()
        .is_some_and(|site| site.name == name);
    if shown {
        state.remember(change);
        return Ok(StatusCode::NO_CONTENT);
    }
    let dir = state
        .data_dir
        .as_deref()
        .ok_or_else(|| ApiError::conflict("bacnetio has no data folder to save to"))?;
    let mut site = kept_site(dir, name)
        .ok_or_else(|| ApiError::bad_request(format!("no site named {name}")))?;
    change(&mut site);
    keep(dir, &site).map_err(|error| ApiError::internal(error.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

impl AppState {
    /// What was chosen for the site kept for that network, so a new search keeps it.
    pub(super) fn kept_choices(&self, name: &str) -> Choices {
        if let Some(site) = crate::locked(&self.site).as_ref()
            && site.name == name
        {
            return Choices::of(site);
        }
        self.data_dir
            .as_deref()
            .and_then(|dir| kept_site(dir, name))
            .map(|site| Choices::of(&site))
            .unwrap_or_default()
    }

    /// Changes the remembered site and writes it to the data folder, if there is one.
    pub(super) fn remember(&self, change: impl FnOnce(&mut Site)) {
        let mut site = crate::locked(&self.site);
        let site = site.get_or_insert_with(Site::default);
        change(site);
        site.saved_ms = crate::unix_time::millis(SystemTime::now());
        if let Some(dir) = &self.data_dir
            && let Err(reason) = save(dir, site)
        {
            // the site memory is a convenience; working on goes on without it
            crate::messages::notice!(
                "Warning: cannot save the site to {}: {reason}",
                dir.display()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_site_is_saved_and_loaded_again() {
        let dir = std::env::temp_dir().join(format!("bacnetio-site-{}", std::process::id()));
        assert!(load(&dir).unwrap().is_none());
        let mut site = Site {
            saved_ms: 7,
            scan: Some(serde_json::json!({ "state": "done", "devices": [] })),
            ..Site::default()
        };
        site.points.insert(
            "21".into(),
            serde_json::json!({ "points": [], "notes": [] }),
        );
        save(&dir, &site).unwrap();
        let loaded = load(&dir).unwrap().unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(loaded.saved_ms, 7);
        assert_eq!(loaded.scan, site.scan);
        assert_eq!(loaded.points, site.points);
    }

    #[test]
    fn a_site_brought_in_stands_beside_the_own_site_of_its_network() {
        let dir = std::env::temp_dir().join(format!("bacnetio-beside-{}", std::process::id()));
        let own = Site {
            name: "10.0.0.0/24".into(),
            saved_ms: 1,
            ..Site::default()
        };
        save(&dir, &own).unwrap();
        let brought = Site {
            saved_ms: 2,
            ..own.clone()
        };
        assert_eq!(name_beside(&dir, &brought), "10.0.0.0/24 (2)");
        save(
            &dir,
            &Site {
                name: name_beside(&dir, &brought),
                ..brought.clone()
            },
        )
        .unwrap();
        // the same file again replaces itself, another one stands beside both
        assert_eq!(name_beside(&dir, &own), "10.0.0.0/24");
        assert_eq!(
            name_beside(
                &dir,
                &Site {
                    saved_ms: 3,
                    ..own.clone()
                }
            ),
            "10.0.0.0/24 (3)"
        );
        assert_eq!(kept_site(&dir, "10.0.0.0/24").unwrap().saved_ms, 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn each_name_is_kept_as_a_site_of_its_own_and_its_file_name_is_safe() {
        let dir = std::env::temp_dir().join(format!("bacnetio-sites-{}", std::process::id()));
        for (name, saved_ms) in [("10.0.0.0/24", 1), ("../../evil", 2), ("10.0.0.0/24", 3)] {
            let site = Site {
                name: name.into(),
                saved_ms,
                ..Site::default()
            };
            save(&dir, &site).unwrap();
        }
        let sites = saved_sites(&dir);
        let files: Vec<_> = fs::read_dir(dir.join(SITES))
            .unwrap()
            .flatten()
            .map(|file| file.file_name())
            .collect();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            sites.iter().map(|site| site.saved_ms).collect::<Vec<_>>(),
            [3, 2]
        );
        assert_eq!(files.len(), 2);
        assert!(
            files
                .iter()
                .all(|file| !file.to_string_lossy().contains('/'))
        );
        assert_eq!(file_stem("../../evil"), "______evil");
    }

    #[test]
    fn a_name_given_to_a_kept_site_stays_with_it() {
        let dir = std::env::temp_dir().join(format!("bacnetio-title-{}", std::process::id()));
        let mut site = Site {
            name: "10.0.0.0/24".into(),
            ..Site::default()
        };
        save(&dir, &site).unwrap();
        site.title = Some("Sample School".into());
        keep(&dir, &site).unwrap();
        let kept = kept_site(&dir, "10.0.0.0/24");
        let other = kept_site(&dir, "10.0.0.0_24");
        let shown = load(&dir).unwrap().unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(kept.unwrap().title.as_deref(), Some("Sample School"));
        assert!(
            other.is_none(),
            "a name that only shares the file is another site"
        );
        assert_eq!(
            shown.title, None,
            "keeping a site leaves the one shown as it is"
        );
    }

    /// The site shown is listed whatever its file says, and forgetting it takes its devices with
    /// it: the list, the devices and the site card never tell different stories.
    #[tokio::test]
    async fn the_site_shown_and_the_list_of_sites_agree() {
        let dir = std::env::temp_dir().join(format!("bacnetio-shown-{}", std::process::id()));
        let mut state = AppState::default();
        state.data_dir = Some(dir.clone());
        let state = Arc::new(state);
        let name = "COM3 · 38400";
        state.remember(|site| {
            site.name = name.into();
            site.scan = Some(serde_json::json!({ "state": "done", "devices": [
                { "instance": 5, "address": "mstp:5", "found_by": "who_is" },
            ] }));
        });
        super::super::remembered::restore(&state);
        // as when the file could not be written
        fs::remove_file(kept_path(&dir, name)).unwrap();
        let Json(sites) = list(State(Arc::clone(&state))).await;
        assert!(sites.len() == 1 && sites[0].open && sites[0].devices == 1);

        let request = OpenRequest { name: name.into() };
        let deleted = delete(State(Arc::clone(&state)), Json(request)).await;
        let Json(sites) = list(State(Arc::clone(&state))).await;
        let reloaded = load(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert!(deleted.is_ok());
        assert!(sites.is_empty());
        assert!(crate::locked(&state.devices).is_empty());
        assert!(reloaded.is_none(), "it does not come back after a restart");
    }

    /// The grouping pattern belongs to the site: set on the one shown or a kept one, kept when the
    /// same network is searched again, empty for the automatic grouping, and refused when too long.
    #[tokio::test]
    async fn a_grouping_pattern_stays_with_its_site() {
        let dir = std::env::temp_dir().join(format!("bacnetio-grouping-{}", std::process::id()));
        let mut state = AppState::default();
        state.data_dir = Some(dir.clone());
        let state = Arc::new(state);
        state.remember(|site| site.name = "10.0.0.0/24".into());
        let set = |name: &str, pattern: Option<&str>| {
            grouping(
                State(Arc::clone(&state)),
                Json(GroupingRequest {
                    name: name.into(),
                    pattern: pattern.map(Into::into),
                }),
            )
        };
        assert!(set("10.0.0.0/24", Some(r"^(\w+) ")).await.is_ok());
        assert_eq!(
            state.kept_choices("10.0.0.0/24").grouping.as_deref(),
            Some(r"^(\w+) "),
            "with its space, on the site shown"
        );
        assert_eq!(
            kept_site(&dir, "10.0.0.0/24").unwrap().grouping.as_deref(),
            Some(r"^(\w+) "),
            "and in its file"
        );
        let too_long = "a".repeat(LONGEST_PATTERN + 1);
        assert!(set("10.0.0.0/24", Some(&too_long)).await.is_err());
        assert!(
            set("192.168.1.0/24", Some("x")).await.is_err(),
            "no such site"
        );
        assert!(set("10.0.0.0/24", Some("  ")).await.is_ok());
        let cleared = state.kept_choices("10.0.0.0/24").grouping;
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(cleared, None, "empty groups by itself again");
    }
}
