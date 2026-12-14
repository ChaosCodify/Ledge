// Local version history: one copy of the file after each save, on this computer.
//
// Nothing leaves the machine. Copies live in the app data folder, grouped per
// workbook, and the newest 20 stay. Functions take the root folder so the tests
// can use a temp folder instead of the real one.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, serde::Serialize, PartialEq)]
pub struct VersionInfo {
    /// File name of the copy, used as its id.
    pub id: String,
    /// When the copy was made, milliseconds since the epoch.
    pub time_ms: i64,
    pub bytes: u64,
}

/// Short, stable hash of the full path, so two "Budget.xlsx" files never mix.
fn path_tag(file_path: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in file_path.to_lowercase().bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    format!("{:08x}", (hash >> 32) ^ hash)
}

fn base_name(file_path: &str) -> String {
    Path::new(file_path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "workbook".to_string())
}

/// Folder that holds the copies for one workbook. Made on first use.
pub fn versions_dir(root: &Path, file_path: &str) -> PathBuf {
    let mut name: String = base_name(file_path)
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == '.' { c } else { '_' })
        .collect();
    if name.is_empty() {
        name.push_str("workbook");
    }
    name.push('-');
    name.push_str(&path_tag(file_path));
    root.join(name)
}

/// Copy the file now. Keeps the newest `keep` copies of this workbook.
pub fn snapshot(root: &Path, file_path: &str, keep: usize) -> Result<VersionInfo, String> {
    let source = Path::new(file_path);
    if !source.is_file() {
        return Err(format!("No file to copy: {}", file_path));
    }
    let dir = versions_dir(root, file_path);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create the versions folder: {}", e))?;

    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S-%3f").to_string();
    let id = format!("{}.xlsx", stamp);
    let target = dir.join(&id);
    std::fs::copy(source, &target).map_err(|e| format!("Could not keep the version: {}", e))?;

    prune(&dir, keep);
    Ok(info_for(&target))
}

/// Newest first. Ignores anything that is not a version file.
pub fn list(root: &Path, file_path: &str) -> Vec<VersionInfo> {
    let dir = versions_dir(root, file_path);
    let mut found: Vec<VersionInfo> = std::fs::read_dir(&dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.extension().map(|e| e == "xlsx").unwrap_or(false))
                .map(|path| info_for(&path))
                .collect()
        })
        .unwrap_or_default();
    found.sort_by(|a, b| b.time_ms.cmp(&a.time_ms).then(b.id.cmp(&a.id)));
    found
}

/// Put a version back over the workbook file. The caller backs up the current file.
pub fn restore(root: &Path, file_path: &str, id: &str) -> Result<(), String> {
    let source = version_path(root, file_path, id)?;
    if !source.is_file() {
        return Err("That version is gone.".to_string());
    }
    std::fs::copy(&source, file_path).map_err(|e| format!("Could not restore the version: {}", e))?;
    Ok(())
}

/// Write a version to another path, for "Save a copy".
pub fn copy_out(root: &Path, file_path: &str, id: &str, target: &str) -> Result<(), String> {
    let source = version_path(root, file_path, id)?;
    if !source.is_file() {
        return Err("That version is gone.".to_string());
    }
    std::fs::copy(&source, target).map_err(|e| format!("Could not write the copy: {}", e))?;
    Ok(())
}

fn version_path(root: &Path, file_path: &str, id: &str) -> Result<PathBuf, String> {
    // Only a plain file name is allowed, so a crafted id cannot climb folders.
    if id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err("Bad version id.".to_string());
    }
    Ok(versions_dir(root, file_path).join(id))
}

fn info_for(path: &Path) -> VersionInfo {
    let meta = std::fs::metadata(path).ok();
    let time_ms = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    VersionInfo {
        id: path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        time_ms,
        bytes: meta.map(|m| m.len()).unwrap_or(0),
    }
}

fn prune(dir: &Path, keep: usize) {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.extension().map(|e| e == "xlsx").unwrap_or(false))
                .collect()
        })
        .unwrap_or_default();
    if files.len() <= keep {
        return;
    }
    files.sort();
    let drop_count = files.len() - keep;
    for old in files.into_iter().take(drop_count) {
        let _ = std::fs::remove_file(old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ledger-versions-test-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("root");
        dir
    }

    fn fake_workbook(root: &Path, name: &str) -> PathBuf {
        let path = root.join(name);
        std::fs::write(&path, b"first").expect("write");
        path
    }

    #[test]
    fn snapshot_list_and_restore() {
        let root = temp_root("snap");
        let book = fake_workbook(&root, "Budget.xlsx");
        let book_str = book.to_string_lossy().to_string();

        let first = snapshot(&root, &book_str, 20).expect("snapshot");
        std::fs::write(&book, b"changed").expect("edit");
        std::thread::sleep(std::time::Duration::from_millis(5));
        snapshot(&root, &book_str, 20).expect("second snapshot");

        let versions = list(&root, &book_str);
        assert_eq!(versions.len(), 2, "two versions kept");
        assert!(versions[0].time_ms >= versions[1].time_ms, "newest first");
        assert!(versions.iter().any(|v| v.id == first.id), "first id listed");

        restore(&root, &book_str, &first.id).expect("restore");
        assert_eq!(std::fs::read(&book).expect("read"), b"first", "old bytes back");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn only_the_newest_are_kept() {
        let root = temp_root("prune");
        let book = fake_workbook(&root, "Book.xlsx");
        let book_str = book.to_string_lossy().to_string();
        for _ in 0..5 {
            snapshot(&root, &book_str, 3).expect("snapshot");
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        assert_eq!(list(&root, &book_str).len(), 3, "keep only 3");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn two_files_with_the_same_name_stay_apart() {
        let root = temp_root("split");
        let a = fake_workbook(&root, "Same.xlsx");
        let b_dir = root.join("other");
        std::fs::create_dir_all(&b_dir).expect("dir");
        let b = b_dir.join("Same.xlsx");
        std::fs::write(&b, b"b").expect("write b");

        snapshot(&root, &a.to_string_lossy(), 5).expect("a");
        snapshot(&root, &b.to_string_lossy(), 5).expect("b");
        assert_eq!(list(&root, &a.to_string_lossy()).len(), 1, "a has one");
        assert_eq!(list(&root, &b.to_string_lossy()).len(), 1, "b has one");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_bad_id_is_refused() {
        let root = temp_root("bad");
        let book = fake_workbook(&root, "Bad.xlsx");
        let book_str = book.to_string_lossy().to_string();
        assert!(restore(&root, &book_str, "../escape.xlsx").is_err());
    }
}
