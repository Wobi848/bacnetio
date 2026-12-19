//! A plugin as a package (docs/concept-plugin-package.md): a ZIP with `manifest.json` and the files
//! the page uses, or a single page, read and checked in memory before anything lands on disk.

use std::collections::HashSet;
use std::io::{Cursor, Read};

use crate::plugin::{self, DEFAULT_ENTRY, DEVICE_NAMES, MOST_PLUGIN_BYTES, Manifest};

/// The description of a package, at its top.
pub const MANIFEST_FILE: &str = "manifest.json";
/// Unpacked, a package may be larger than packed, but not without end (a ZIP bomb).
pub const MOST_UNPACKED_BYTES: u64 = 32 * 1024 * 1024;
pub const MOST_FILES: usize = 500;
/// An icon is a small silhouette; more is a picture that does not belong there.
pub const MOST_ICON_BYTES: usize = 32 * 1024;

/// The file types a page can use, with the type they are served as; nothing else is taken.
const FILE_TYPES: &[(&str, &str)] = &[
    ("html", "text/html; charset=utf-8"),
    ("js", "text/javascript; charset=utf-8"),
    ("css", "text/css; charset=utf-8"),
    ("json", "application/json"),
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
    ("woff2", "font/woff2"),
    ("txt", "text/plain; charset=utf-8"),
    ("md", "text/markdown; charset=utf-8"),
    ("csv", "text/csv; charset=utf-8"),
];

/// A checked plugin: its description and every file with its path inside the plugin's folder.
#[derive(Debug)]
pub struct Package {
    pub manifest: Manifest,
    pub files: Vec<(String, Vec<u8>)>,
}

/// What was sent: a package (a ZIP, told by its first bytes) or a single page.
pub fn read(bytes: &[u8]) -> Result<Package, String> {
    if bytes.len() > MOST_PLUGIN_BYTES {
        return Err(too_large_packed());
    }
    if bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06") {
        return unpack(bytes);
    }
    let page = std::str::from_utf8(bytes)
        .map_err(|_| "not a bacnetio plugin: neither a page nor a package".to_string())?;
    single_page(page)
}

/// A single page is kept as the entry of its folder, with its description as the manifest.
fn single_page(page: &str) -> Result<Package, String> {
    let manifest = plugin::manifest(page)?;
    let described = serde_json::to_vec_pretty(&manifest).map_err(|error| error.to_string())?;
    Ok(Package {
        manifest,
        files: vec![
            (MANIFEST_FILE.to_string(), described),
            (DEFAULT_ENTRY.to_string(), page.as_bytes().to_vec()),
        ],
    })
}

fn unpack(bytes: &[u8]) -> Result<Package, String> {
    let unreadable = |error: zip::result::ZipError| format!("the package cannot be read: {error}");
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(unreadable)?;
    let mut files = Vec::new();
    let mut names = Names::default();
    let mut unpacked = 0;
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).map_err(unreadable)?;
        let name = file.name().map_err(unreadable)?.into_owned();
        if file.is_symlink() {
            return Err(outside(&name));
        }
        if file.is_dir() {
            let folder = name.trim_end_matches('/');
            check_path(folder)?;
            names.folder(folder)?;
            continue;
        }
        check_path(&name)?;
        content_type(&name).ok_or_else(|| format!("a file of this type is not allowed: {name}"))?;
        names.file(&name)?;
        if files.len() == MOST_FILES {
            return Err(format!(
                "the package is too large: more than {MOST_FILES} files"
            ));
        }
        // the size in the header is the packer's word; what counts is what comes out
        let mut content = Vec::new();
        let left = MOST_UNPACKED_BYTES - unpacked;
        (&mut file)
            .take(left + 1)
            .read_to_end(&mut content)
            .map_err(|error| format!("the package cannot be read: {name}: {error}"))?;
        if content.len() as u64 > left {
            return Err(format!(
                "the package is too large: more than {} unpacked",
                megabytes(MOST_UNPACKED_BYTES)
            ));
        }
        unpacked += content.len() as u64;
        files.push((name, content));
    }
    let manifest = files
        .iter()
        .find(|(name, _)| name == MANIFEST_FILE)
        .ok_or("not a bacnetio plugin: manifest.json is missing")?;
    let text = std::str::from_utf8(&manifest.1)
        .map_err(|_| "the plugin's description cannot be read: not UTF-8".to_string())?;
    let manifest = plugin::described(text)?;
    if !files.iter().any(|(name, _)| *name == manifest.entry) {
        return Err(format!(
            "the plugin's entry {} is missing in the package",
            manifest.entry
        ));
    }
    if !manifest.entry.ends_with(".html") {
        return Err(format!(
            "the plugin's entry {} must be an .html page",
            manifest.entry
        ));
    }
    check_icon(&manifest, &files)?;
    Ok(Package { manifest, files })
}

/// The icon the manifest names: a small `.svg` file inside the package.
fn check_icon(manifest: &Manifest, files: &[(String, Vec<u8>)]) -> Result<(), String> {
    let Some(icon) = &manifest.icon else {
        return Ok(());
    };
    check_path(icon)?;
    if !icon.to_ascii_lowercase().ends_with(".svg") {
        return Err(format!("the plugin's icon {icon} must be an .svg file"));
    }
    let (_, content) = files
        .iter()
        .find(|(name, _)| name == icon)
        .ok_or_else(|| format!("the plugin's icon {icon} is missing in the package"))?;
    if content.len() > MOST_ICON_BYTES {
        return Err(format!(
            "the plugin's icon {icon} is larger than {} KB",
            MOST_ICON_BYTES / 1024
        ));
    }
    Ok(())
}

/// The names of a package so far, as Windows sees them: big and small letters are the same, and a
/// name is either a file or a folder. Two such names would be one, and unpacking would fail.
#[derive(Default)]
struct Names {
    files: HashSet<String>,
    folders: HashSet<String>,
}

impl Names {
    fn file(&mut self, path: &str) -> Result<(), String> {
        let name = path.to_lowercase();
        self.parents(&name, path)?;
        if self.folders.contains(&name) || !self.files.insert(name) {
            return Err(twice(path));
        }
        Ok(())
    }

    fn folder(&mut self, path: &str) -> Result<(), String> {
        let name = path.to_lowercase();
        self.parents(&name, path)?;
        if self.files.contains(&name) {
            return Err(twice(path));
        }
        self.folders.insert(name);
        Ok(())
    }

    /// The folders a name lies in, none of them a file.
    fn parents(&mut self, name: &str, path: &str) -> Result<(), String> {
        for (end, _) in name.match_indices('/') {
            let parent = &name[..end];
            if self.files.contains(parent) {
                return Err(twice(path));
            }
            self.folders.insert(parent.to_string());
        }
        Ok(())
    }
}

fn twice(path: &str) -> String {
    format!("the package holds a name twice: {path}")
}

/// A path that stays inside the plugin's folder on every system: relative, forward slashes only,
/// no `..`, no drive letter or other colon, nothing empty, no device name of Windows.
pub fn check_path(path: &str) -> Result<(), String> {
    let inside = !path.is_empty()
        && !path.contains(['\\', ':', '\0'])
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..");
    if !inside {
        return Err(outside(path));
    }
    let device = path.split('/').any(|part| {
        let stem = part.split('.').next().unwrap_or(part).to_ascii_lowercase();
        DEVICE_NAMES.contains(&stem.as_str())
    });
    if device {
        return Err(format!(
            "the package holds a name Windows keeps for devices: {path}"
        ));
    }
    Ok(())
}

/// How a file of the package is served, or `None` for a type a package may not hold.
pub fn content_type(path: &str) -> Option<&'static str> {
    let file = path.rsplit('/').next()?;
    let (_, extension) = file.rsplit_once('.')?;
    let extension = extension.to_ascii_lowercase();
    FILE_TYPES
        .iter()
        .find(|(known, _)| *known == extension)
        .map(|(_, served)| *served)
}

fn outside(path: &str) -> String {
    format!("the package holds a path outside itself: {path}")
}

/// Also said by the server when the body it reads is longer.
pub fn too_large_packed() -> String {
    format!(
        "the package is too large: more than {} packed",
        megabytes(MOST_PLUGIN_BYTES as u64)
    )
}

fn megabytes(bytes: u64) -> String {
    format!("{} MB", bytes / (1024 * 1024))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_stay_inside_the_folder() {
        for good in ["index.html", "texts/de.json", "a.b/c.js"] {
            assert!(check_path(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "../x.js",
            "a/../../x.js",
            "/etc/x.js",
            "C:/x.js",
            "c:x.js",
            "a\\..\\x.js",
            "a//b.js",
            "./a.js",
        ] {
            assert!(
                check_path(bad).unwrap_err().contains("outside itself"),
                "{bad}"
            );
        }
    }

    #[test]
    fn device_names_of_windows_are_refused() {
        for bad in ["nul.js", "CON.txt", "a/com1.css", "lpt9/x.js", "aux"] {
            assert!(check_path(bad).unwrap_err().contains("devices"), "{bad}");
        }
        for good in ["console.js", "com10.js", "null.json", "auxiliary/x.js"] {
            assert!(check_path(good).is_ok(), "{good}");
        }
    }

    #[test]
    fn only_types_a_page_uses_are_served() {
        assert_eq!(
            content_type("page.JS"),
            Some("text/javascript; charset=utf-8")
        );
        assert_eq!(content_type("icons/logo.svg"), Some("image/svg+xml"));
        assert_eq!(content_type("run.exe"), None);
        assert_eq!(content_type("LICENSE"), None);
        assert_eq!(content_type("dir.js/LICENSE"), None);
    }

    #[test]
    fn neither_page_nor_package_is_refused() {
        assert!(read(&[0xff, 0xfe, 0]).unwrap_err().contains("neither"));
        assert!(
            read(b"<html>a page</html>")
                .unwrap_err()
                .contains("description is missing")
        );
    }
}
