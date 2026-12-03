use crate::gh::{ChildEnv, output};
use anyhow::{Context, Error, Result, bail, ensure};
use serde::Deserialize;
use std::{
    ffi::CString,
    fmt, fs, io,
    os::unix::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    str::FromStr,
};

pub const REPO: &str = "vikrrantshah/baby-sitter";

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Version(u64, u64, u64);

impl FromStr for Version {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        let parts = s
            .strip_prefix('v')
            .unwrap_or(s)
            .split('.')
            .map(str::parse)
            .collect::<Result<Vec<u64>, _>>();
        match parts.as_deref() {
            Ok(&[major, minor, patch]) => Ok(Self(major, minor, patch)),
            _ => bail!("invalid version: {s}"),
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Release {
    pub version: Version,
    pub tag: String,
    pub asset: String,
    pub sha256: String,
}

#[derive(Clone, Debug)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Installing(Release),
    Failed(String),
}

impl UpdateStatus {
    /// A check or install is in flight, so another must not start.
    pub fn is_busy(&self) -> bool {
        matches!(self, Self::Checking | Self::Installing(_))
    }
}

/// The running app bundle and the version its Info.plist declares.
#[derive(Clone, Debug)]
pub struct Installed {
    pub bundle: PathBuf,
    pub version: Version,
}

/// The running app, or `None` for a development build.
pub fn installed() -> Option<Result<Installed>> {
    let bundle = installed_bundle()?;
    Some(bundle_version(&bundle).map(|version| Installed { bundle, version }))
}

/// The running app's bundle, or `None` for a development build.
pub fn installed_bundle() -> Option<PathBuf> {
    bundle_of(&std::env::current_exe().ok()?.canonicalize().ok()?)
}

fn bundle_of(executable: &Path) -> Option<PathBuf> {
    let macos = executable.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    let is_bundle = macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && bundle.extension()? == "app";
    let in_build_tree = bundle
        .ancestors()
        .any(|ancestor| ancestor.file_name().is_some_and(|name| name == "target"));
    (is_bundle && !in_build_tree).then(|| bundle.to_path_buf())
}

pub fn bundle_version(bundle: &Path) -> Result<Version> {
    let mut command = Command::new("/usr/bin/plutil");
    command
        .args(["-extract", "CFBundleShortVersionString", "raw"])
        .arg(bundle.join("Contents/Info.plist"));
    let stdout = output(command).context("read the app version")?;
    String::from_utf8_lossy(&stdout).trim().parse()
}

#[derive(Deserialize)]
struct LatestRelease {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    digest: Option<String>,
}

pub fn parse_latest(json: &[u8]) -> Result<Release> {
    let latest: LatestRelease = serde_json::from_slice(json).context("parse the latest release")?;
    let version: Version = latest.tag_name.parse()?;
    let name = format!("Baby-Sitter-{version}.dmg");
    let asset = latest
        .assets
        .into_iter()
        .find(|asset| asset.name == name)
        .with_context(|| format!("release {} has no {name}", latest.tag_name))?;
    let sha256 = asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .filter(|hex| hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .with_context(|| format!("{name} has no SHA-256 digest"))?
        .to_owned();
    Ok(Release {
        version,
        tag: latest.tag_name,
        asset: name,
        sha256,
    })
}

pub fn fetch_latest(env: &ChildEnv) -> Result<Release> {
    let mut command = env.command("gh");
    command.args(["api", &format!("repos/{REPO}/releases/latest")]);
    parse_latest(&output(command).context("ask GitHub for the latest release")?)
}

pub fn verify_sha256(file: &Path, expected: &str) -> Result<()> {
    let mut command = Command::new("/usr/bin/shasum");
    command.args(["-a", "256"]).arg(file);
    let stdout = output(command).context("hash the download")?;
    let stdout = String::from_utf8_lossy(&stdout);
    let actual = stdout.split_whitespace().next().unwrap_or_default();
    ensure!(
        actual.eq_ignore_ascii_case(expected),
        "the download's SHA-256 {actual} does not match the release's {expected}"
    );
    Ok(())
}

/// A hidden sibling of `bundle`, such as `.Baby Sitter.app.update`.
fn sibling(bundle: &Path, suffix: &str) -> Result<PathBuf> {
    let name = bundle.file_name().context("the app has no file name")?;
    let mut sibling = std::ffi::OsString::from(".");
    sibling.push(name);
    sibling.push(".");
    sibling.push(suffix);
    Ok(bundle.with_file_name(sibling))
}

fn remove_leftover(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(error).with_context(|| format!("remove {}", path.display()))
        }
        _ => Ok(()),
    }
}

fn writable(dir: &Path) -> bool {
    let Ok(path) = CString::new(dir.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `path` is a valid NUL-terminated string for the duration of the call.
    unsafe { libc::access(path.as_ptr(), libc::W_OK) == 0 }
}

/// Removes the temporary download directory on every exit path.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Result<Self> {
        let mut command = Command::new("/usr/bin/mktemp");
        command.args(["-d", "-t", "baby-sitter-update"]);
        let stdout = output(command).context("create a download folder")?;
        Ok(Self(PathBuf::from(String::from_utf8_lossy(&stdout).trim())))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Detaches the release disk image on every exit path.
struct Mount(PathBuf);

impl Mount {
    fn attach(dmg: &Path, mountpoint: PathBuf) -> Result<Self> {
        let mut command = Command::new("/usr/bin/hdiutil");
        command
            .args(["attach", "-readonly", "-nobrowse", "-mountpoint"])
            .arg(&mountpoint)
            .arg(dmg);
        output(command).context("open the disk image")?;
        Ok(Self(mountpoint))
    }
}

impl Drop for Mount {
    fn drop(&mut self) {
        let _ = Command::new("/usr/bin/hdiutil")
            .args(["detach", "-force"])
            .arg(&self.0)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// Downloads, verifies and unpacks `release` next to `bundle`. Returns the staged bundle.
pub fn stage(env: &ChildEnv, release: &Release, bundle: &Path) -> Result<PathBuf> {
    let parent = bundle.parent().context("the app has no parent folder")?;
    if !writable(parent) {
        bail!(
            "Baby Sitter can't replace itself in {}. Move it to Applications or reinstall it.",
            parent.display()
        );
    }
    let staged = sibling(bundle, "update")?;
    let temp = TempDir::new()?;
    let mut command = env.command("gh");
    command
        .args(["release", "download", &release.tag, "-R", REPO, "-p"])
        .arg(&release.asset)
        .arg("-D")
        .arg(&temp.0);
    output(command).context("download the update")?;
    verify_sha256(&temp.0.join(&release.asset), &release.sha256)?;
    let mount = Mount::attach(&temp.0.join(&release.asset), temp.0.join("mount"))?;
    remove_leftover(&staged)?;
    let mut command = Command::new("/usr/bin/ditto");
    command.arg(mount.0.join("Baby Sitter.app")).arg(&staged);
    output(command).context("copy the update")?;
    drop(mount);
    let verified = (|| {
        let mut command = Command::new("/usr/bin/codesign");
        command
            .args(["--verify", "--deep", "--strict"])
            .arg(&staged);
        output(command).context("verify the update's signature")?;
        let version = bundle_version(&staged)?;
        ensure!(
            version == release.version,
            "the update reports version {version} instead of {}",
            release.version
        );
        Ok(())
    })();
    match verified {
        Ok(()) => Ok(staged),
        Err(error) => {
            let _ = fs::remove_dir_all(&staged);
            Err(error)
        }
    }
}

/// Moves `staged` into `bundle`'s place. Returns where the old bundle went.
pub fn swap(bundle: &Path, staged: &Path) -> Result<PathBuf> {
    let old = sibling(bundle, "old")?;
    remove_leftover(&old)?;
    fs::rename(bundle, &old).context("move the current app aside")?;
    if let Err(error) = fs::rename(staged, bundle) {
        let _ = fs::rename(&old, bundle);
        return Err(error).context("move the update into place");
    }
    Ok(old)
}

/// Opens `bundle` once this process exits, then deletes `old`.
pub fn relaunch_after_exit(bundle: &Path, old: &Path) -> Result<()> {
    Command::new("/bin/sh")
        .arg("-c")
        .arg(r#"while kill -0 "$0" 2>/dev/null; do sleep 0.2; done; rm -rf "$1"; open "$2""#)
        .arg(std::process::id().to_string())
        .arg(old)
        .arg(bundle)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .context("schedule the restart")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::unique_test_dir;

    #[test]
    fn versions_parse_with_or_without_v_and_order_numerically() {
        let plain: Version = "0.2.0".parse().unwrap();
        assert_eq!(plain, "v0.2.0".parse().unwrap());
        assert_eq!(plain.to_string(), "0.2.0");
        assert!("0.10.0".parse::<Version>().unwrap() > "0.9.9".parse().unwrap());
        assert!("0.2".parse::<Version>().is_err());
    }

    #[test]
    fn latest_release_fixture_parses() {
        let release =
            parse_latest(include_bytes!("../tests/fixtures/latest-release.json")).unwrap();
        assert_eq!(
            release,
            Release {
                version: "0.1.0".parse().unwrap(),
                tag: "v0.1.0".into(),
                asset: "Baby-Sitter-0.1.0.dmg".into(),
                sha256: "2893e09dfcfb5bbb9d9d7b932a4d6ff39191fbd085479b3c5d3c61d042fcc325".into(),
            }
        );
    }

    #[test]
    fn release_without_its_dmg_or_a_sha256_digest_is_rejected() {
        let digest = "sha256:2893e09dfcfb5bbb9d9d7b932a4d6ff39191fbd085479b3c5d3c61d042fcc325";
        let missing = format!(
            r#"{{"tag_name":"v0.2.0","assets":[{{"name":"Baby-Sitter-0.1.0.dmg","digest":"{digest}"}}]}}"#
        );
        assert!(parse_latest(missing.as_bytes()).is_err());
        let sha512 = r#"{"tag_name":"v0.2.0","assets":[{"name":"Baby-Sitter-0.2.0.dmg","digest":"sha512:abcd"}]}"#;
        assert!(parse_latest(sha512.as_bytes()).is_err());
        let matching = format!(
            r#"{{"tag_name":"v0.2.0","assets":[{{"name":"Baby-Sitter-0.2.0.dmg","digest":"{digest}"}}]}}"#
        );
        assert!(parse_latest(matching.as_bytes()).is_ok());
    }

    #[test]
    fn checksum_rejects_a_different_digest() {
        let dir = unique_test_dir("baby-sitter-checksum");
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("download.dmg");
        fs::write(&file, "hello\n").unwrap();
        let hello = "5891b5b522d5df086d0ff0b110fbd9d21bb4fc7163af34d08286a2e846f6be03";
        assert!(verify_sha256(&file, hello).is_ok());
        assert!(verify_sha256(&file, &hello.replace('5', "6")).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_an_app_bundle_outside_a_build_tree_can_update() {
        assert_eq!(
            bundle_of(Path::new(
                "/Applications/Baby Sitter.app/Contents/MacOS/baby-sitter-app"
            )),
            Some(PathBuf::from("/Applications/Baby Sitter.app"))
        );
        assert_eq!(
            bundle_of(Path::new(
                "/src/baby-sitter/target/release/Baby Sitter.app/Contents/MacOS/baby-sitter-app"
            )),
            None
        );
        assert_eq!(bundle_of(Path::new("/usr/local/bin/baby-sitter-app")), None);
    }

    fn bundle(path: &Path, marker: &str) {
        fs::create_dir_all(path).unwrap();
        fs::write(path.join("marker"), marker).unwrap();
    }

    fn marker(path: &Path) -> String {
        fs::read_to_string(path.join("marker")).unwrap()
    }

    #[test]
    fn swap_puts_the_staged_bundle_in_place_and_keeps_the_old_one() {
        let dir = unique_test_dir("baby-sitter-swap");
        let app = dir.join("Baby Sitter.app");
        let staged = dir.join(".Baby Sitter.app.update");
        bundle(&app, "old");
        bundle(&staged, "new");
        bundle(&dir.join(".Baby Sitter.app.old"), "leftover");
        let old = swap(&app, &staged).unwrap();
        assert_eq!(marker(&app), "new");
        assert_eq!(marker(&old), "old");
        assert!(!staged.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn swap_without_a_staged_bundle_leaves_the_app_in_place() {
        let dir = unique_test_dir("baby-sitter-swap");
        let app = dir.join("Baby Sitter.app");
        bundle(&app, "old");
        assert!(swap(&app, &dir.join(".Baby Sitter.app.update")).is_err());
        assert_eq!(marker(&app), "old");
        fs::remove_dir_all(dir).unwrap();
    }
}
