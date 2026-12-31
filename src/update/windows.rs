use super::*;

const BINARIES: [&str; 3] = ["panelope.exe", "archive.dll", "pdfium.dll"];

fn is_portable(exe: &Path) -> bool {
    exe.file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("panelope.exe"))
        && exe
            .parent()
            .is_some_and(|dir| BINARIES.iter().all(|file| dir.join(file).is_file()))
}

#[cfg(windows)]
fn is_unpackaged() -> bool {
    use windows_sys::Win32::{
        Foundation::APPMODEL_ERROR_NO_PACKAGE, Storage::Packaging::Appx::GetCurrentPackageFullName,
    };

    // MSIX and ZIP share the same files. Only an explicitly unpackaged process can self-update.
    let mut length = 0;
    // SAFETY: A null output buffer is valid for a size query with a zero input length.
    let status = unsafe { GetCurrentPackageFullName(&mut length, std::ptr::null_mut()) };
    status == APPMODEL_ERROR_NO_PACKAGE
}

#[cfg(windows)]
pub fn installation_path() -> Option<PathBuf> {
    if !is_unpackaged() {
        return None;
    }
    let exe = env::current_exe().ok()?;
    (cfg!(target_arch = "x86_64") && is_portable(&exe)).then_some(exe)
}

#[cfg(windows)]
#[derive(Debug)]
pub struct InstalledUpdate {
    directory: tempfile::TempDir,
    timestamp: u64,
}

#[cfg(windows)]
pub(super) fn stage(exe: &Path, release: &UpdateRelease) -> Result<InstalledUpdate> {
    use std::os::windows::fs::MetadataExt;
    let parent = exe.parent().context("Missing installation directory")?;
    let timestamp = exe.metadata()?.last_write_time();
    let directory = tempfile::Builder::new()
        .prefix(".panelope-update-")
        .tempdir_in(parent)
        .context("Panelope directory is not writable")?;
    let mut archive = tempfile::tempfile_in(directory.path())?;
    verified_download(
        &mut get(&client()?, &release.asset.browser_download_url)?,
        &mut archive,
        release.asset.size,
        release.checksum,
    )?;
    let root = release
        .asset
        .name
        .strip_suffix(".zip")
        .context("Expected a ZIP archive")?;
    extract(archive, root, &directory.path().join("new"))?;
    Ok(InstalledUpdate {
        directory,
        timestamp,
    })
}

fn extract(reader: impl Read + std::io::Seek, root: &str, destination: &Path) -> Result<()> {
    let mut archive = zip::ZipArchive::new(reader)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let path = entry.enclosed_name().context("Invalid ZIP path")?;
        let relative = path
            .strip_prefix(root)
            .context("Unexpected ZIP directory")?;
        ensure!(
            relative
                .components()
                .all(|part| matches!(part, std::path::Component::Normal(_)))
                && !entry.is_symlink(),
            "Unexpected ZIP path"
        );
        if entry.is_dir() {
            continue;
        }
        ensure!(
            BINARIES.iter().any(|name| relative == Path::new(name))
                || relative == Path::new("LICENSE")
                || relative.starts_with("licenses"),
            "Unexpected package file: {}",
            relative.display()
        );
        let output = destination.join(relative);
        fs::create_dir_all(output.parent().context("Missing output directory")?)?;
        let mut file = fs::File::create_new(output)?;
        std::io::copy(&mut entry, &mut file)?;
        file.sync_all()?;
    }
    for binary in BINARIES {
        ensure!(
            destination.join(binary).metadata()?.len() > 0,
            "Empty {binary}"
        );
    }
    Ok(())
}

#[cfg(windows)]
pub fn restart(update: &mut InstalledUpdate) -> Result<()> {
    helper(update.directory.path(), std::process::id())?
        .env("PANELOPE_TIMESTAMP", update.timestamp.to_string())
        .spawn()
        .context("Cannot start the Panelope update helper")?;
    update.directory.disable_cleanup(true);
    Ok(())
}

#[cfg(windows)]
fn helper(stage: &Path, pid: u32) -> Result<Command> {
    use std::os::windows::process::CommandExt;
    let powershell = PathBuf::from(env::var_os("SystemRoot").context("Missing SystemRoot")?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut command = Command::new(powershell);
    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("restart.ps1"),
        ])
        .env("PANELOPE_STAGE", stage)
        .env("PANELOPE_PID", pid.to_string())
        .current_dir(stage.parent().context("Missing installation directory")?)
        .creation_flags(0x08000000); // CREATE_NO_WINDOW
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use zip::{ZipWriter, write::SimpleFileOptions};

    fn package(files: &[&str]) -> Cursor<Vec<u8>> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for file in files {
            writer
                .start_file(format!("release/{file}"), SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"updated").unwrap();
        }
        writer.finish().unwrap()
    }

    #[test]
    fn stages_portable_package_with_licenses() {
        let dir = tempfile::tempdir().unwrap();
        let mut files = BINARIES.to_vec();
        files.push("licenses/pdfium/LICENSE");
        extract(package(&files), "release", dir.path()).unwrap();
        assert!(is_portable(&dir.path().join("panelope.exe")));
        assert_eq!(
            fs::read(dir.path().join("licenses/pdfium/LICENSE")).unwrap(),
            b"updated"
        );
    }

    #[test]
    fn rejects_incomplete_or_unexpected_packages() {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "../outside",
            "licenses/../../outside",
            "unrelated.txt",
            "other.dll",
        ] {
            let mut files = BINARIES.to_vec();
            files.push(name);
            assert!(extract(package(&files), "release", &dir.path().join("new")).is_err());
            assert!(!dir.path().join("outside").exists());
            fs::remove_dir_all(dir.path().join("new")).unwrap();
        }
        assert!(extract(package(&["panelope.exe"]), "release", dir.path()).is_err());
        assert!(!is_portable(&dir.path().join("panelope.exe")));
    }

    #[test]
    fn stages_release_build_when_supplied() -> Result<()> {
        let Some(package) = env::var_os("PANELOPE_TEST_ZIP") else {
            return Ok(());
        };
        #[cfg(windows)]
        assert!(
            is_unpackaged(),
            "The extracted ZIP must allow in-app updates"
        );
        let dir = tempfile::tempdir()?;
        let name = concat!("Panelope-", env!("CARGO_PKG_VERSION"), "-windows-x64");
        extract(fs::File::open(package)?, name, dir.path())?;
        assert!(is_portable(&dir.path().join("panelope.exe")));
        assert!(dir.path().join("LICENSE").is_file());
        assert!(dir.path().join("licenses/pdfium/LICENSE").is_file());
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn helper_replaces_files_and_rolls_back_a_locked_dll() -> Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        let system = PathBuf::from(env::var_os("SystemRoot").unwrap()).join("System32");
        for locked in [false, true] {
            let directory = tempfile::tempdir()?;
            let root = directory.path().join("マンガ [test] '");
            let stage = root.join("stage");
            let new = stage.join("new");
            fs::create_dir_all(&new)?;
            fs::copy(system.join("where.exe"), root.join("panelope.exe"))?;
            fs::copy(system.join("hostname.exe"), new.join("panelope.exe"))?;
            fs::write(root.join("archive.dll"), b"old")?;
            fs::write(root.join("pdfium.dll"), b"old")?;
            fs::write(root.join("personal.txt"), b"unrelated")?;
            fs::write(new.join("archive.dll"), b"new")?;
            fs::write(new.join("pdfium.dll"), b"new")?;
            let lock = if locked {
                Some(
                    fs::OpenOptions::new()
                        .read(true)
                        .share_mode(0)
                        .open(root.join("pdfium.dll"))?,
                )
            } else {
                None
            };
            let result = helper(&stage, u32::MAX / 2)?.output()?;
            drop(lock);
            assert_eq!(result.status.success(), !locked, "{result:?}");
            let expected = if locked { "where.exe" } else { "hostname.exe" };
            assert_eq!(
                fs::read(root.join("panelope.exe"))?,
                fs::read(system.join(expected))?
            );
            for file in ["archive.dll", "pdfium.dll"] {
                assert_eq!(
                    fs::read(root.join(file))?,
                    if locked { b"old" } else { b"new" }
                );
            }
            assert_eq!(fs::read(root.join("personal.txt"))?, b"unrelated");
            if !locked {
                assert!(!stage.exists());
            }
        }
        Ok(())
    }
}
