//! The plugins folder on disk (docs/concept-plugin-package.md): a package put in place in one step,
//! what an interrupted install left set right, and plugins of earlier versions moved into it.

use std::fs;
use std::io;
use std::path::Path;

use crate::plugin_package::{self, Package};

/// In the data folder; one folder per plugin, named by its id.
pub const FOLDER: &str = "plugins";
/// How plugins were kept before packages: one page beside the stores.
const OLD_PAGE_SUFFIX: &str = ".bacnetio-plugin.html";
/// Beside the plugin's folder while a package is unpacked (`.<id>.new`), and the folder it
/// replaces until the new one is in place (`.<id>.old`). An id cannot start with a dot.
const UNPACKING_SUFFIX: &str = ".new";
const REPLACED_SUFFIX: &str = ".old";

pub fn remove_if_there(path: &Path) -> io::Result<()> {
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
/// leaves the old plugin working.
pub fn keep(dir: &Path, package: &Package) -> io::Result<()> {
    let id = &package.manifest.id;
    let unpacking = dir.join(format!(".{id}{UNPACKING_SUFFIX}"));
    remove_if_there(&unpacking)?;
    let kept = unpack(&unpacking, package).and_then(|()| put_in_place(dir, id, &unpacking));
    if kept.is_err()
        && let Err(error) = remove_if_there(&unpacking)
    {
        // the next install or start clears it
        crate::messages::notice!(
            "Note: the unpacked plugin {id} could not be cleared away: {error}"
        );
    }
    kept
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

/// The unpacked folder becomes the plugin's; one it replaces is put back if that fails.
fn put_in_place(dir: &Path, id: &str, unpacking: &Path) -> io::Result<()> {
    let target = dir.join(id);
    if !target.exists() {
        return fs::rename(unpacking, &target);
    }
    let old = dir.join(format!(".{id}{REPLACED_SUFFIX}"));
    remove_if_there(&old)?;
    fs::rename(&target, &old)?;
    if let Err(error) = fs::rename(unpacking, &target) {
        fs::rename(&old, &target)?;
        return Err(error);
    }
    // the new plugin is in place; an old file still open (Windows) only delays the cleaning up
    if let Err(error) = fs::remove_dir_all(&old) {
        crate::messages::notice!(
            "Note: the replaced plugin {id} could not be cleared away yet: {error}"
        );
    }
    Ok(())
}

/// The plugin's folder goes, and first a replaced one still beside it, which a start would
/// otherwise take for an interrupted install and bring back.
pub fn remove(dir: &Path, id: &str) -> io::Result<()> {
    remove_if_there(&dir.join(format!(".{id}{REPLACED_SUFFIX}")))?;
    fs::remove_dir_all(dir.join(id))
}

/// What an install stopped half way (a crash, a power cut) left behind is set right at the start:
/// a plugin whose folder was moved aside gets it back, and what was being unpacked goes.
pub fn finish_interrupted(data_dir: &Path) -> Vec<String> {
    let dir = data_dir.join(FOLDER);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut problems = Vec::new();
    for name in entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
    {
        let Some(hidden) = name.strip_prefix('.') else {
            continue;
        };
        let path = dir.join(&name);
        let done = if hidden.ends_with(UNPACKING_SUFFIX) {
            remove_if_there(&path)
        } else if let Some(id) = hidden.strip_suffix(REPLACED_SUFFIX) {
            if dir.join(id).exists() {
                remove_if_there(&path)
            } else {
                fs::rename(&path, dir.join(id))
            }
        } else {
            Ok(())
        };
        if let Err(error) = done {
            problems.push(format!("{name}: {error}"));
        }
    }
    problems
}

/// Plugins kept as one page by earlier versions (`plugins/<id>.bacnetio-plugin.html`) move into
/// their own folder once; their store and on/off state stay, kept by the same id. One that cannot
/// move does not stop the others: what went wrong is returned, one line each.
pub fn move_old_plugins(data_dir: &Path) -> Vec<String> {
    let dir = data_dir.join(FOLDER);
    let Ok(files) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    files
        .flatten()
        .map(|file| file.path())
        .filter(|path| path.to_string_lossy().ends_with(OLD_PAGE_SUFFIX))
        .filter_map(|path| {
            move_old_plugin(&dir, &path)
                .err()
                .map(|error| format!("{}: {error}", path.display()))
        })
        .collect()
}

fn move_old_plugin(dir: &Path, path: &Path) -> io::Result<()> {
    // a page that is no plugin was never listed; it stays where it is
    let Ok(package) = plugin_package::read(&fs::read(path)?) else {
        return Ok(());
    };
    // a plugin already in its folder is newer than the page left beside it
    if !dir.join(&package.manifest.id).exists() {
        keep(dir, &package)?;
    }
    fs::remove_file(path)
}
