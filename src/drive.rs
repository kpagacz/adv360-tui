//! Finding the keyboard's v-Drive and safely reading and writing its layouts.

use crate::layout::Layout;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const LABEL: &str = "ADV360";

#[derive(Debug, PartialEq, Eq)]
struct Mount {
    device: PathBuf,
    path: PathBuf,
}

/// A folder of `layout1.txt` ... `layout9.txt`.
pub struct Store {
    dir: PathBuf,
    backups: Option<PathBuf>,
    /// Set when the folder is on the keyboard itself.
    device: Option<PathBuf>,
}

impl Store {
    /// Find the v-Drive, mounting it first if the desktop hasn't.
    pub fn detect() -> Result<Store, String> {
        if find_mount().is_none()
            && let Some(device) = unmounted_device()
        {
            udisks("mount", &device).map_err(|e| {
                format!("Found the keyboard's drive at {} but could not mount it: {e}", device.display())
            })?;
        }
        let mount = find_mount().ok_or(
            "Could not find the keyboard's drive.\n\n\
             Hold the SmartSet key (gear icon) and tap Hotkey 3 to open it. The lights\n\
             on the keyboard flash blue while it is open. Then run adv360-tui again.\n\n\
             You can also edit a folder of layout files: adv360-tui <FOLDER>",
        )?;
        let dir = layouts_dir(&mount.path)
            .ok_or_else(|| format!("No \"layouts\" folder found in {}", mount.path.display()))?;
        Ok(Store { dir, backups: backup_dir(), device: Some(mount.device) })
    }

    /// Use a given folder: a v-Drive, a copy of one, or just layout files.
    pub fn open(path: &Path) -> Result<Store, String> {
        let path = path.canonicalize().map_err(|e| format!("{}: {e}", path.display()))?;
        if !path.is_dir() {
            return Err(format!("{} is not a folder", path.display()));
        }
        let device = find_mount().filter(|m| path.starts_with(&m.path)).map(|m| m.device);
        let dir = layouts_dir(&path).unwrap_or(path);
        Ok(Store { dir, backups: backup_dir(), device })
    }

    #[cfg(test)]
    pub fn for_test(dir: &Path, backups: &Path) -> Store {
        Store { dir: dir.into(), backups: Some(backups.into()), device: None }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn is_keyboard(&self) -> bool {
        self.device.is_some()
    }

    /// The path of a profile's file, whatever case the drive reports it in.
    fn file(&self, profile: usize) -> PathBuf {
        let name = format!("layout{profile}.txt");
        child_ignoring_case(&self.dir, &name).unwrap_or_else(|| self.dir.join(name))
    }

    /// A profile's text, or `None` if the file doesn't exist yet.
    pub fn read(&self, profile: usize) -> Result<Option<String>, String> {
        let path = self.file(profile);
        match fs::read(&path) {
            Ok(bytes) => String::from_utf8(bytes)
                .map(Some)
                .map_err(|_| format!("{} is not plain text, so it may be corrupt", path.display())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// Write a profile. `expected` is what we last read; if the file has
    /// changed since, it is left alone. The old contents are backed up first.
    pub fn write(&self, profile: usize, expected: Option<&str>, layout: &Layout) -> Result<(), String> {
        let path = self.file(profile);
        let current = self.read(profile)?;
        if current.as_deref() != expected {
            return Err(format!("layout{profile}.txt was changed by something else. Restart to load it."));
        }
        if let (Some(old), Some(backups)) = (&current, &self.backups) {
            backup(backups, profile, old).map_err(|e| format!("not saved, backup failed: {e}"))?;
        }
        let text = layout.text();
        // Written in place rather than via a temporary file and rename, to avoid
        // leaving stray files on the keyboard. The backup covers a failed write.
        let result = File::create(&path).and_then(|mut f| {
            f.write_all(text.as_bytes())?;
            f.sync_all()
        });
        result.map_err(|e| format!("{}: {e}", path.display()))?;
        if self.read(profile)?.as_deref() != Some(text.as_str()) {
            return Err(format!("layout{profile}.txt did not read back correctly"));
        }
        Ok(())
    }

    /// Unmount the keyboard so that its drive can be closed.
    pub fn eject(&self) -> Result<(), String> {
        let device = self.device.as_ref().ok_or("This folder is not on the keyboard")?;
        udisks("unmount", device)
    }
}

fn udisks(action: &str, device: &Path) -> Result<(), String> {
    let out = Command::new("udisksctl")
        .args([action, "--no-user-interaction", "-b"])
        .arg(device)
        .output()
        .map_err(|e| format!("could not run udisksctl: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn find_mount() -> Option<Mount> {
    parse_mounts(&fs::read_to_string("/proc/mounts").ok()?)
}

fn parse_mounts(table: &str) -> Option<Mount> {
    table.lines().find_map(|line| {
        let mut fields = line.split(' ');
        let device = PathBuf::from(unescape(fields.next()?));
        let path = PathBuf::from(unescape(fields.next()?));
        let name = path.file_name()?.to_str()?;
        name.eq_ignore_ascii_case(LABEL).then_some(Mount { device, path })
    })
}

/// /proc/mounts writes spaces and friends as octal escapes.
fn unescape(field: &str) -> String {
    field.replace("\\040", " ").replace("\\011", "\t").replace("\\134", "\\")
}

fn unmounted_device() -> Option<PathBuf> {
    child_ignoring_case(Path::new("/dev/disk/by-label"), LABEL)?.canonicalize().ok()
}

fn child_ignoring_case(dir: &Path, name: &str) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .find(|e| e.file_name().to_str().is_some_and(|n| n.eq_ignore_ascii_case(name)))
        .map(|e| e.path())
}

fn layouts_dir(root: &Path) -> Option<PathBuf> {
    ["layouts", "layout"]
        .into_iter()
        .filter_map(|n| child_ignoring_case(root, n))
        .find(|p| p.is_dir())
}

fn backup_dir() -> Option<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?;
    Some(data.join("adv360-tui/backups"))
}

fn backup(dir: &Path, profile: usize, text: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let millis = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    fs::write(dir.join(format!("layout{profile}-{millis}.txt")), text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_keyboard_in_the_mount_table() {
        let table = "/dev/sda1 / ext4 rw 0 0\n/dev/sdb /run/media/some\\040one/ADV360 vfat rw 0 0\n";
        let m = parse_mounts(table).unwrap();
        assert_eq!(m.device, Path::new("/dev/sdb"));
        assert_eq!(m.path, Path::new("/run/media/some one/ADV360"));
        assert!(parse_mounts("/dev/sda1 / ext4 rw 0 0\n").is_none());
    }

    #[test]
    fn writes_back_up_and_refuse_to_clobber() {
        let tmp = tempfile::tempdir().unwrap();
        let (dir, backups) = (tmp.path().join("d"), tmp.path().join("b"));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("LAYOUT1.TXT"), "<base>\n").unwrap();
        let store = Store::for_test(&dir, &backups);

        let old = store.read(1).unwrap();
        assert_eq!(old.as_deref(), Some("<base>\n"));
        store.write(1, old.as_deref(), &Layout::parse("<base>\n[a]>[b]\n")).unwrap();
        assert_eq!(fs::read_to_string(dir.join("LAYOUT1.TXT")).unwrap(), "<base>\n[a]>[b]\n");
        let saved = fs::read_dir(&backups).unwrap().next().unwrap().unwrap();
        assert_eq!(fs::read_to_string(saved.path()).unwrap(), "<base>\n");

        assert!(store.write(1, Some("<base>\n"), &Layout::default()).is_err());
        assert_eq!(fs::read_to_string(dir.join("LAYOUT1.TXT")).unwrap(), "<base>\n[a]>[b]\n");
    }

    #[test]
    fn opens_a_drive_root_or_a_bare_folder() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(Store::open(tmp.path()).unwrap().dir(), tmp.path().canonicalize().unwrap());
        fs::create_dir(tmp.path().join("Layouts")).unwrap();
        assert!(Store::open(tmp.path()).unwrap().dir().ends_with("Layouts"));
        assert!(Store::open(&tmp.path().join("nope")).is_err());
    }
}
