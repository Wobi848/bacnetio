//! Installed plugins (docs/concept-plugins.md, docs/concept-plugin-package.md): kept as one folder
//! each in the data folder under `plugins/<id>/`, listed, switched on and off, removed, and their
//! files served to a sandboxed frame.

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
use super::session::Shared;
use crate::plugin::{MOST_PLUGIN_BYTES, Manifest};
use crate::plugin_package::{self, MANIFEST_FILE, Package};

const FOLDER: &str = "plugins";
/// How plugins were kept before packages: one page beside the stores.
const OLD_PAGE_SUFFIX: &str = ".bacnetio-plugin.html";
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
fn replace(path: &Path, text: &str) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, text)?;
    fs::rename(temporary, path)
}

fn remove_if_there(path: &Path) -> io::Result<()> {
    let removed = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    match removed {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Unpacked beside the plugin's folder and put in its place in one step, so an update that fails
/// leaves the old plugin working. Folders starting with a dot are no plugin (an id cannot).
fn keep(dir: &Path, package: &Package) -> io::Result<()> {
    let id = &package.manifest.id;
    let unpacking = dir.join(format!(".{id}.new"));
    remove_if_there(&unpacking)?;
    if let Err(error) = unpack(&unpacking, package) {
        // what is half unpacked goes; if that fails too, the next install clears it
        let _ = fs::remove_dir_all(&unpacking);
        return Err(error);
    }
    let target = dir.join(id);
    if !target.exists() {
        return fs::rename(&unpacking, &target);
    }
    let old = dir.join(format!(".{id}.old"));
    remove_if_there(&old)?;
    fs::rename(&target, &old)?;
    if let Err(error) = fs::rename(&unpacking, &target) {
        fs::rename(&old, &target)?;
        return Err(error);
    }
    fs::remove_dir_all(old)
}

fn unpack(folder: &Path, package: &Package) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    for (name, content) in &package.files {
        // the names were checked: relative, inside, forward slashes only
        let path = folder.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, content)?;
    }
    Ok(())
}

/// Plugins kept as one page by earlier versions (`plugins/<id>.bacnetio-plugin.html`) move into
/// their own folder once; their store and on/off state stay, kept by the same id.
pub fn move_old_plugins(data_dir: &Path) -> io::Result<()> {
    let dir = data_dir.join(FOLDER);
    let Ok(files) = fs::read_dir(&dir) else {
        return Ok(());
    };
    for path in files.flatten().map(|file| file.path()) {
        if !path.to_string_lossy().ends_with(OLD_PAGE_SUFFIX) {
            continue;
        }
        // a page that is no plugin was never listed; it stays where it is
        let Ok(package) = plugin_package::read(&fs::read(&path)?) else {
            continue;
        };
        keep(&dir, &package)?;
        fs::remove_file(path)?;
    }
    Ok(())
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
        .map(|manifest| PluginView {
            on: !off.contains(&manifest.id),
            manifest,
        })
        .collect();
    plugins.sort_by(|a, b| a.manifest.name.cmp(&b.manifest.name));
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
    if !query.replace
        && let Ok(old) = installed(&dir, &manifest.id)
    {
        let error = format!("plugin {} {} is installed already", old.name, old.version);
        let body = json!({ "error": error, "plugin": manifest });
        return Ok((StatusCode::CONFLICT, Json(body)).into_response());
    }
    fs::create_dir_all(&dir).map_err(io_error)?;
    keep(&dir, &package).map_err(io_error)?;
    set_off(&dir, &manifest.id, false).map_err(io_error)?;
    Ok(Json(PluginView { manifest, on: true }).into_response())
}

pub async fn switch(
    State(state): State<Shared>,
    UrlPath(id): UrlPath<String>,
    Json(request): Json<Switch>,
) -> Result<Json<PluginView>, ApiError> {
    let dir = folder(&state)?;
    let manifest = installed(&dir, &id)?;
    set_off(&dir, &id, !request.on).map_err(io_error)?;
    Ok(Json(PluginView {
        manifest,
        on: request.on,
    }))
}

/// The plugin's folder and its store go; nothing else of bacnetio's data is touched.
pub async fn remove(
    State(state): State<Shared>,
    UrlPath(id): UrlPath<String>,
) -> Result<Json<Value>, ApiError> {
    let dir = folder(&state)?;
    installed(&dir, &id)?;
    fs::remove_dir_all(dir.join(&id)).map_err(io_error)?;
    remove_if_there(&dir.join(format!("{id}{STORE_SUFFIX}"))).map_err(io_error)?;
    set_off(&dir, &id, false).map_err(io_error)?;
    Ok(Json(Value::Null))
}

/// The plugin's entry page, as before packages; the frame now opens it under `files/`.
pub async fn page(
    State(state): State<Shared>,
    UrlPath(id): UrlPath<String>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let dir = folder(&state)?;
    let manifest = running(&dir, &id)?;
    serve(&dir, &id, &manifest.entry, &headers)
}

/// A file of a plugin's package, only while it is on, only from inside its folder.
pub async fn file(
    State(state): State<Shared>,
    UrlPath((id, path)): UrlPath<(String, String)>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let dir = folder(&state)?;
    running(&dir, &id)?;
    plugin_package::check_path(&path).map_err(ApiError::bad_request)?;
    serve(&dir, &id, &path, &headers)
}

fn serve(dir: &Path, id: &str, path: &str, headers: &HeaderMap) -> Result<Response, ApiError> {
    let missing = || ApiError::not_found(format!("plugin {id} has no file {path}"));
    let content_type = plugin_package::content_type(path).ok_or_else(missing)?;
    let content = fs::read(dir.join(id).join(path)).map_err(|_| missing())?;
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok());
    Ok((
        [
            (header::CONTENT_TYPE, content_type.to_string()),
            (header::CONTENT_SECURITY_POLICY, policy(id, host)),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
            // fonts and module scripts are fetched with CORS from the frame's opaque origin
            (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*".to_string()),
        ],
        content,
    )
        .into_response())
}

/// The page may run its own scripts, styles, pictures and fonts, inline or from its own folder,
/// and nothing else: no requests, no access to bacnetio's page or storage (an opaque origin), no
/// popups, no navigation of bacnetio. The frame's origin is opaque, so `'self'` would match
/// nothing: its folder is named with the address the page was asked at.
fn policy(id: &str, host: Option<&str>) -> String {
    let own = host
        .filter(|host| {
            !host.is_empty()
                && host
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c))
        })
        .map(|host| format!(" http://{host}/api/plugins/{id}/files/"))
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
    installed(&dir, &id)?;
    let text = serde_json::to_string(&data).map_err(ApiError::internal)?;
    replace(&dir.join(format!("{id}{STORE_SUFFIX}")), &text).map_err(io_error)?;
    Ok(Json(Value::Null))
}
