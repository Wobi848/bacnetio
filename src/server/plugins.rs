//! Installed plugins (docs/concept-plugins.md, docs/concept-plugin-package.md): kept as one folder
//! each in the data folder under `plugins/<id>/` (plugin_folder.rs), listed, switched on and off,
//! removed, and their files served to a sandboxed frame.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use axum::Json;
use axum::body::{Body, to_bytes};
use axum::extract::{Path as UrlPath, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::ApiError;
use super::plugin_folder::{self, FOLDER, remove_if_there};
use super::session::Shared;
use crate::plugin::{MOST_PLUGIN_BYTES, Manifest};
use crate::plugin_package::{self, MANIFEST_FILE};

const STORE_SUFFIX: &str = ".store.json";
/// The ids switched off; a plugin not named here is on.
const OFF_FILE: &str = "off.json";
/// A plugin's own store holds results, not plants: a megabyte is plenty.
pub const MOST_STORE_BYTES: usize = 1024 * 1024;

#[derive(Serialize)]
pub struct PluginView {
    #[serde(flatten)]
    manifest: Manifest,
    on: bool,
    /// Where its files are served, with the token: only bacnetio's own page learns it.
    files: String,
}

impl PluginView {
    fn new(state: &Shared, manifest: Manifest, on: bool) -> Self {
        let files = state.plugin_files.path_of(&manifest.id);
        PluginView {
            manifest,
            on,
            files,
        }
    }
}

/// A secret in the address of every plugin file, made new at each start. Files are served to the
/// plugin's frame, whose origin is opaque, so a page elsewhere could frame this address too and
/// read them; it cannot guess the token. bacnetio's own page gets it with the list of plugins.
pub struct FilesToken(String);

impl Default for FilesToken {
    fn default() -> Self {
        let mut bytes = [0u8; 16];
        // without the system's randomness no address can be kept secret: no safe way to go on
        getrandom::fill(&mut bytes).expect("the system gives no random numbers");
        FilesToken(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

impl FilesToken {
    /// Compared in full whatever differs first, so the time taken tells nothing about it.
    pub fn is(&self, other: &str) -> bool {
        self.0.len() == other.len()
            && self
                .0
                .bytes()
                .zip(other.bytes())
                .fold(0, |differ, (a, b)| differ | (a ^ b))
                == 0
    }

    /// The folder a plugin's files are served from; its frame and policy name it.
    pub fn path_of(&self, id: &str) -> String {
        format!("/api/plugins/{id}/files/{}/", self.0)
    }
}

#[derive(Deserialize)]
pub struct InstallQuery {
    /// Replace a plugin with the same id; asked of the user first.
    #[serde(default)]
    replace: bool,
}

#[derive(Deserialize)]
pub struct Switch {
    on: bool,
}

fn folder(state: &Shared) -> Result<PathBuf, ApiError> {
    state
        .data_dir
        .as_ref()
        .map(|dir| dir.join(FOLDER))
        .ok_or_else(|| ApiError::conflict("plugins need a data folder"))
}

/// The plugin of that id, if one is installed. The id is checked first: it becomes a folder name.
fn installed(dir: &Path, id: &str) -> Result<Manifest, ApiError> {
    let missing = || ApiError::not_found(format!("no plugin {id} is installed"));
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(missing());
    }
    let text = fs::read_to_string(dir.join(id).join(MANIFEST_FILE)).map_err(|_| missing())?;
    crate::plugin::described(&text).map_err(ApiError::internal)
}

/// Installed and switched on: only then are its files served.
fn running(dir: &Path, id: &str) -> Result<Manifest, ApiError> {
    let manifest = installed(dir, id)?;
    if switched_off(dir).iter().any(|off| off == id) {
        return Err(ApiError::conflict(format!("plugin {id} is switched off")));
    }
    Ok(manifest)
}

fn switched_off(dir: &Path) -> Vec<String> {
    fs::read_to_string(dir.join(OFF_FILE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn set_off(dir: &Path, id: &str, off: bool) -> io::Result<()> {
    let mut ids = switched_off(dir);
    ids.retain(|other| other != id);
    if off {
        ids.push(id.to_string());
    }
    replace(&dir.join(OFF_FILE), &serde_json::to_string(&ids)?)
}

/// Written beside and renamed, so a crash never leaves half a file.
pub(super) fn replace(path: &Path, text: &str) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, text)?;
    fs::rename(temporary, path)
}

fn io_error(error: io::Error) -> ApiError {
    ApiError::internal(format!("cannot keep the plugin: {error}"))
}

pub async fn list(State(state): State<Shared>) -> Result<Json<Vec<PluginView>>, ApiError> {
    let dir = folder(&state)?;
    let off = switched_off(&dir);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Ok(Json(Vec::new()));
    };
    let mut plugins: Vec<PluginView> = entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter_map(|id| installed(&dir, &id).ok())
        .map(|manifest| {
            let on = !off.contains(&manifest.id);
            PluginView::new(&state, manifest, on)
        })
        .collect();
    // by name, and two of the same name by id: the folder's order differs between systems
    plugins.sort_by(|a, b| {
        (&a.manifest.name, &a.manifest.id).cmp(&(&b.manifest.name, &b.manifest.id))
    });
    Ok(Json(plugins))
}

/// A package or a single page. Checked whole before anything is written; a plugin of the same id
/// is only replaced when asked, and the refusal names both, so the user can be asked.
pub async fn install(
    State(state): State<Shared>,
    Query(query): Query<InstallQuery>,
    body: Body,
) -> Result<Response, ApiError> {
    let bytes = to_bytes(body, MOST_PLUGIN_BYTES + 1)
        .await
        .map_err(|_| ApiError::bad_request(plugin_package::too_large_packed()))?;
    let package = plugin_package::read(&bytes).map_err(ApiError::bad_request)?;
    let dir = folder(&state)?;
    let manifest = package.manifest.clone();
    let _writing = crate::locked(&state.plugin_writes);
    if !query.replace
        && let Ok(old) = installed(&dir, &manifest.id)
    {
        let error = format!("plugin {} {} is installed already", old.name, old.version);
        let body = json!({ "error": error, "plugin": manifest });
        return Ok((StatusCode::CONFLICT, Json(body)).into_response());
    }
    fs::create_dir_all(&dir).map_err(io_error)?;
    plugin_folder::keep(&dir, &package).map_err(io_error)?;
    set_off(&dir, &manifest.id, false).map_err(io_error)?;
    Ok(Json(PluginView::new(&state, manifest, true)).into_response())
}

pub async fn switch(
    State(state): State<Shared>,
    UrlPath(id): UrlPath<String>,
    Json(request): Json<Switch>,
) -> Result<Json<PluginView>, ApiError> {
    let dir = folder(&state)?;
    let _writing = crate::locked(&state.plugin_writes);
    let manifest = installed(&dir, &id)?;
    set_off(&dir, &id, !request.on).map_err(io_error)?;
    Ok(Json(PluginView::new(&state, manifest, request.on)))
}

/// The plugin's folder and its store go; nothing else of bacnetio's data is touched.
pub async fn remove(
    State(state): State<Shared>,
    UrlPath(id): UrlPath<String>,
) -> Result<Json<Value>, ApiError> {
    let dir = folder(&state)?;
    let _writing = crate::locked(&state.plugin_writes);
    installed(&dir, &id)?;
    plugin_folder::remove(&dir, &id).map_err(io_error)?;
    remove_if_there(&dir.join(format!("{id}{STORE_SUFFIX}"))).map_err(io_error)?;
    set_off(&dir, &id, false).map_err(io_error)?;
    Ok(Json(Value::Null))
}

/// The plugin's entry page, as before packages; the frame now opens it under `files/`. Only
/// bacnetio's own page may read it (guard.rs), so it is not offered to other origins.
pub async fn page(
    State(state): State<Shared>,
    UrlPath(id): UrlPath<String>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let dir = folder(&state)?;
    let manifest = running(&dir, &id)?;
    let policy = policy(&state, &id, own_host(&headers));
    Ok(serve(&dir, &id, &manifest.entry, policy)?.into_response())
}

/// A file of a plugin's package, only with the token, only while the plugin is on (its icon
/// always), only from
/// inside its folder. Without the token nothing is said, not even whether the plugin is there.
pub async fn file(
    State(state): State<Shared>,
    UrlPath((id, token, path)): UrlPath<(String, String, String)>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if !state.plugin_files.is(&token) {
        return Err(ApiError::not_found("no such plugin file"));
    }
    let dir = folder(&state)?;
    // the icon is also shown in the settings of a plugin that is switched off
    let is_icon =
        installed(&dir, &id).is_ok_and(|manifest| manifest.icon.as_deref() == Some(&path));
    if !is_icon {
        running(&dir, &id)?;
    }
    let policy = policy(&state, &id, own_host(&headers));
    let served = serve(&dir, &id, &path, policy)?;
    // fonts and module scripts are fetched with CORS from the frame's opaque origin
    Ok(([(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")], served).into_response())
}

fn serve(
    dir: &Path,
    id: &str,
    path: &str,
    policy: String,
) -> Result<impl IntoResponse + use<>, ApiError> {
    // also the entry a manifest on disk names: whatever changed it, nothing outside the folder
    plugin_package::check_path(path).map_err(ApiError::bad_request)?;
    let missing = || ApiError::not_found(format!("plugin {id} has no file {path}"));
    let content_type = plugin_package::content_type(path).ok_or_else(missing)?;
    let content = fs::read(dir.join(id).join(path)).map_err(|_| missing())?;
    Ok((
        [
            (header::CONTENT_TYPE, content_type.to_string()),
            (header::CONTENT_SECURITY_POLICY, policy),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
        ],
        content,
    ))
}

/// The address the page was asked at, if it is one a policy can name.
fn own_host(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .filter(|host| {
            !host.is_empty()
                && host
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c))
        })
}

/// The page may run its own scripts, styles, pictures and fonts, inline or from its own folder,
/// and nothing else: no requests, no access to bacnetio's page or storage (an opaque origin), no
/// popups, no navigation of bacnetio. The frame's origin is opaque, so `'self'` would match
/// nothing: its folder is named with the address the page was asked at.
fn policy(state: &Shared, id: &str, host: Option<&str>) -> String {
    let own = host
        .map(|host| format!(" http://{host}{}", state.plugin_files.path_of(id)))
        .unwrap_or_default();
    format!(
        "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline'{own}; \
         style-src 'unsafe-inline'{own}; img-src data:{own}; font-src data:{own}; \
         connect-src 'none'"
    )
}

pub async fn store(
    State(state): State<Shared>,
    UrlPath(id): UrlPath<String>,
) -> Result<Json<Value>, ApiError> {
    let dir = folder(&state)?;
    installed(&dir, &id)?;
    let kept = fs::read_to_string(dir.join(format!("{id}{STORE_SUFFIX}")))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null);
    Ok(Json(kept))
}

pub async fn save_store(
    State(state): State<Shared>,
    UrlPath(id): UrlPath<String>,
    Json(data): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let dir = folder(&state)?;
    let _writing = crate::locked(&state.plugin_writes);
    installed(&dir, &id)?;
    let text = serde_json::to_string(&data).map_err(ApiError::internal)?;
    replace(&dir.join(format!("{id}{STORE_SUFFIX}")), &text).map_err(io_error)?;
    Ok(Json(Value::Null))
}
