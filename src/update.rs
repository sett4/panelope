use anyhow::{Context, Result, anyhow, ensure};
use reqwest::blocking::{Client, Response};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

#[cfg(target_os = "linux")]
use std::os::unix::fs::{MetadataExt, PermissionsExt};

#[cfg(any(windows, test))]
mod windows;
#[cfg(windows)]
pub use windows::{InstalledUpdate, installation_path, restart};
#[cfg(target_os = "linux")]
pub type InstalledUpdate = PathBuf;

const REPOSITORY: &str = "https://github.com/sett4/panelope/releases/download/";
const LATEST_RELEASE: &str = "https://api.github.com/repos/sett4/panelope/releases/latest";
const AUTO_CHECK_INTERVAL_SECONDS: u64 = 3 * 24 * 60 * 60;

pub fn automatic_check_due(last_attempt: Option<u64>, now: u64) -> bool {
    last_attempt
        .and_then(|last| now.checked_sub(last))
        .is_none_or(|elapsed| elapsed >= AUTO_CHECK_INTERVAL_SECONDS)
}

#[derive(Clone, Debug)]
pub struct UpdateRelease {
    pub version: Version,
    asset: Asset,
    checksum: [u8; 32],
    image: PathBuf,
    #[cfg(target_os = "linux")]
    identity: (u64, u64),
}

#[derive(Clone, Debug, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[cfg(target_os = "linux")]
fn appimage_header(reader: &mut impl Read) -> Result<()> {
    let mut header = [0; 11];
    reader.read_exact(&mut header)?;
    ensure!(
        &header[..4] == b"\x7fELF" && &header[8..] == b"AI\x02",
        "Not a type 2 AppImage"
    );
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn installation_path() -> Option<PathBuf> {
    let path = fs::canonicalize(env::var_os("APPIMAGE")?).ok()?;
    let meta = path.metadata().ok()?;
    if !meta.is_file() || meta.permissions().mode() & 0o111 == 0 {
        return None;
    }
    appimage_header(&mut fs::File::open(&path).ok()?).ok()?;
    Some(path)
}

fn client() -> Result<Client> {
    Ok(Client::builder()
        .user_agent(concat!("Panelope/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(600))
        .build()?)
}

fn get(client: &Client, url: &str) -> Result<Response> {
    Ok(client.get(url).send()?.error_for_status()?)
}

fn release_asset<'a>(release: &'a Release, name: &str) -> Result<&'a Asset> {
    let asset = release
        .assets
        .iter()
        .find(|asset| asset.name == name)
        .with_context(|| format!("Release is missing {name}"))?;
    ensure!(
        asset.browser_download_url == format!("{REPOSITORY}{}/{name}", release.tag_name),
        "Unexpected download URL"
    );
    Ok(asset)
}

fn newer_asset(release: &Release, current: &Version) -> Result<Option<(Version, Asset)>> {
    ensure!(
        !release.draft && !release.prerelease,
        "Expected a stable release"
    );
    let version = Version::parse(
        release
            .tag_name
            .strip_prefix('v')
            .context("Invalid release tag")?,
    )?;
    if !version.pre.is_empty() || &version <= current {
        return Ok(None);
    }
    #[cfg(target_os = "linux")]
    let name = format!("Panelope-{version}-x86_64.AppImage");
    #[cfg(windows)]
    let name = format!("Panelope-{version}-windows-x64.zip");
    #[cfg(windows)]
    if !release.assets.iter().any(|asset| asset.name == name) {
        return Ok(None);
    }
    let asset = release_asset(release, &name)?.clone();
    ensure!(asset.size > 11, "Invalid update size");
    Ok(Some((version, asset)))
}

fn parse_digest(value: &str) -> Result<[u8; 32]> {
    ensure!(
        value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "Invalid SHA-256 digest"
    );
    let mut digest = [0; 32];
    for (index, byte) in digest.iter_mut().enumerate() {
        let part = value.as_bytes().get(index * 2..index * 2 + 2).unwrap();
        *byte = u8::from_str_radix(std::str::from_utf8(part)?, 16)?;
    }
    Ok(digest)
}

fn checksum_from_file(contents: &str, name: &str) -> Result<[u8; 32]> {
    for line in contents.lines() {
        if let Some((digest, path)) = line.split_once("  ")
            && (path == name || path.strip_prefix("./") == Some(name))
        {
            return parse_digest(digest);
        }
    }
    Err(anyhow!("Release checksum is missing for {name}"))
}

pub fn check() -> Result<Option<UpdateRelease>> {
    let image = installation_path().context("Unsupported installation")?;
    #[cfg(target_os = "linux")]
    let identity = {
        let meta = image.metadata()?;
        (meta.dev(), meta.ino())
    };
    let client = client()?;
    let mut metadata = Vec::new();
    get(&client, LATEST_RELEASE)?
        .take(1024 * 1024 + 1)
        .read_to_end(&mut metadata)?;
    ensure!(
        metadata.len() <= 1024 * 1024,
        "Release metadata is too large"
    );
    let release: Release = serde_json::from_slice(&metadata)?;
    let current = Version::parse(env!("CARGO_PKG_VERSION"))?;
    let Some((version, asset)) = newer_asset(&release, &current)? else {
        return Ok(None);
    };

    let checksum = if let Some(digest) = &asset.digest {
        parse_digest(
            digest
                .strip_prefix("sha256:")
                .context("Unsupported asset digest")?,
        )?
    } else {
        let checksums = release_asset(&release, "SHA256SUMS")?;
        ensure!(checksums.size <= 64 * 1024, "Unexpected checksum file size");
        let mut contents = String::new();
        get(&client, &checksums.browser_download_url)?
            .take(64 * 1024 + 1)
            .read_to_string(&mut contents)?;
        ensure!(contents.len() <= 64 * 1024, "Checksum file is too large");
        checksum_from_file(&contents, &asset.name)?
    };
    Ok(Some(UpdateRelease {
        version,
        asset,
        checksum,
        image,
        #[cfg(target_os = "linux")]
        identity,
    }))
}

fn verified_download(
    reader: &mut impl Read,
    output: &mut impl Write,
    size: u64,
    checksum: [u8; 32],
) -> Result<()> {
    let mut header = [0; 11];
    reader.read_exact(&mut header)?;
    #[cfg(target_os = "linux")]
    appimage_header(&mut header.as_slice())?;
    output.write_all(&header)?;
    let mut hasher = Sha256::new();
    hasher.update(header);
    let mut received = header.len() as u64;
    let mut buffer = [0; 64 * 1024];
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        received += count as u64;
        ensure!(received <= size, "Download exceeds expected size");
        hasher.update(&buffer[..count]);
        output.write_all(&buffer[..count])?;
    }
    ensure!(received == size, "Incomplete update download");
    ensure!(
        hasher.finalize().as_slice() == checksum,
        "Update checksum mismatch"
    );
    Ok(())
}

pub fn install(release: &UpdateRelease) -> Result<InstalledUpdate> {
    let image = installation_path().context("Cannot find the running installation")?;
    ensure!(
        image == release.image,
        "Installation path changed, check for updates again"
    );
    #[cfg(windows)]
    return windows::stage(&image, release);
    #[cfg(target_os = "linux")]
    {
        replace_image(
            &image,
            release.identity,
            release.asset.size,
            release.checksum,
            || get(&client()?, &release.asset.browser_download_url),
        )?;
        Ok(image)
    }
}

#[cfg(target_os = "linux")]
fn replace_image<R: Read>(
    image: &Path,
    identity: (u64, u64),
    size: u64,
    checksum: [u8; 32],
    download: impl FnOnce() -> Result<R>,
) -> Result<()> {
    let file = fs::File::open(image)?;
    file.try_lock().context("Another update is in progress")?;
    let ensure_same_image = || -> Result<()> {
        let meta = image.metadata()?;
        ensure!(
            (meta.dev(), meta.ino()) == identity,
            "AppImage has changed, restart before updating"
        );
        Ok(())
    };
    ensure_same_image()?;
    let directory = image.parent().context("AppImage has no parent directory")?;
    let mut staged =
        tempfile::NamedTempFile::new_in(directory).context("AppImage directory is not writable")?;
    verified_download(&mut download()?, &mut staged, size, checksum)?;
    let permissions = file.metadata()?.permissions();
    staged.as_file().set_permissions(permissions)?;
    staged.as_file().sync_all()?;
    ensure_same_image()?;
    staged.persist(image).context("Cannot replace AppImage")?;
    if let Err(error) = fs::File::open(directory).and_then(|directory| directory.sync_all()) {
        eprintln!("Cannot sync AppImage directory: {error}");
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn restart(path: &mut InstalledUpdate) -> Result<()> {
    let mut command = Command::new(path);
    if let Some(working_directory) = env::var_os("OWD") {
        command.current_dir(working_directory);
    }
    if let Some(appdir) = env::var_os("APPDIR") {
        for key in [
            "PATH",
            "LD_LIBRARY_PATH",
            "XDG_DATA_DIRS",
            "QT_PLUGIN_PATH",
            "GIO_EXTRA_MODULES",
        ] {
            if let Some(paths) = env::var_os(key) {
                let paths = env::split_paths(&paths).filter(|path| !path.starts_with(&appdir));
                command.env(key, env::join_paths(paths)?);
            }
        }
    }
    for key in ["APPIMAGE", "APPDIR", "OWD", "ARGV0"] {
        command.env_remove(key);
    }
    command.spawn().context("Cannot restart Panelope")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_checks_are_due_every_three_days() {
        let last = 1_000_000;
        let three_days = 3 * 24 * 60 * 60;
        assert!(automatic_check_due(None, last));
        assert!(!automatic_check_due(Some(last), last));
        assert!(!automatic_check_due(Some(last), last + three_days - 1));
        assert!(automatic_check_due(Some(last), last + three_days));
        assert!(automatic_check_due(Some(last), last + three_days + 1));
        assert!(automatic_check_due(Some(last), last - 1));
    }

    #[test]
    fn selects_only_a_newer_stable_platform_asset() {
        #[cfg(target_os = "linux")]
        let name = "Panelope-0.2.0-x86_64.AppImage";
        #[cfg(windows)]
        let name = "Panelope-0.2.0-windows-x64.zip";
        let mut release = Release {
            tag_name: "v0.2.0".to_owned(),
            draft: false,
            prerelease: false,
            assets: vec![Asset {
                name: name.to_owned(),
                browser_download_url: format!("{REPOSITORY}v0.2.0/{name}"),
                size: 1024,
                digest: None,
            }],
        };
        let current = Version::parse("0.1.0").unwrap();
        let (version, _) = newer_asset(&release, &current).unwrap().unwrap();
        assert_eq!(version, Version::new(0, 2, 0));
        assert!(newer_asset(&release, &version).unwrap().is_none());
        assert!(
            newer_asset(&release, &Version::new(0, 3, 0))
                .unwrap()
                .is_none()
        );
        release.assets[0].name = "Panelope-0.2.0-aarch64.AppImage".to_owned();
        #[cfg(target_os = "linux")]
        assert!(newer_asset(&release, &current).is_err());
        #[cfg(windows)]
        assert!(newer_asset(&release, &current).unwrap().is_none());
        release.prerelease = true;
        assert!(newer_asset(&release, &current).is_err());
    }

    #[test]
    fn verifies_complete_appimage_before_installing() {
        let bytes = b"\x7fELF\0\0\0\0AI\x02test payload";
        let checksum: [u8; 32] = Sha256::digest(bytes).into();
        let mut output = Vec::new();
        verified_download(
            &mut bytes.as_slice(),
            &mut output,
            bytes.len() as u64,
            checksum,
        )
        .unwrap();
        assert_eq!(output, bytes);
        assert!(
            verified_download(
                &mut bytes.as_slice(),
                &mut Vec::new(),
                bytes.len() as u64,
                [0; 32]
            )
            .is_err()
        );
        assert!(
            verified_download(
                &mut bytes.as_slice(),
                &mut Vec::new(),
                bytes.len() as u64 + 1,
                checksum
            )
            .is_err()
        );
        assert!(
            verified_download(
                &mut bytes.as_slice(),
                &mut Vec::new(),
                bytes.len() as u64 - 1,
                checksum
            )
            .is_err()
        );
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn replacement_preserves_old_image_until_download_is_verified() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("Panelope-0.1.0-x86_64.AppImage");
        let old = b"\x7fELF\0\0\0\0AI\x02old";
        let new = b"\x7fELF\0\0\0\0AI\x02new";
        fs::write(&path, old).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        let meta = path.metadata().unwrap();
        let identity = (meta.dev(), meta.ino());

        assert!(
            replace_image(&path, identity, new.len() as u64, [0; 32], || Ok(
                new.as_slice()
            ))
            .is_err()
        );
        assert_eq!(fs::read(&path).unwrap(), old);
        let checksum = Sha256::digest(new).into();
        replace_image(&path, identity, new.len() as u64, checksum, || {
            Ok(new.as_slice())
        })
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), new);
        assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o755);
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
        assert!(
            replace_image(
                &path,
                identity,
                old.len() as u64,
                Sha256::digest(old).into(),
                || Ok(old.as_slice())
            )
            .is_err()
        );
        assert_eq!(fs::read(&path).unwrap(), new);
    }

    #[test]
    fn selects_checksum_by_exact_filename() {
        let digest = "00".repeat(32);
        let name = "Panelope-0.2.0-x86_64.AppImage";
        assert_eq!(
            checksum_from_file(&format!("{digest}  ./{name}\n"), name).unwrap(),
            [0; 32]
        );
        assert!(checksum_from_file(&format!("{digest}  ./{name}.zsync\n"), name).is_err());
    }
}
