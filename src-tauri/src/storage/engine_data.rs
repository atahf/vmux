#[cfg(windows)]
use std::path::Path;

#[cfg(windows)]
use crate::storage::local_key::SecretFound;
use crate::storage::sealed::Key;

#[cfg(target_os = "macos")]
const ENGINE_DATA_PASSWORD: &str = "engine-data-password";

#[cfg(target_os = "macos")]
pub const SECRET_NAMES: &[&str] = &[ENGINE_DATA_PASSWORD];

#[cfg(windows)]
pub const SECRET_NAMES: &[&str] = &[];

#[cfg(any(target_os = "macos", test))]
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum DiskImageStep {
    UseTheAttachedImage,
    Attach,
    Create,
    DetachThenCreate,
}

#[cfg(any(target_os = "macos", test))]
fn disk_image_step(
    image_exists: bool,
    password_is_new: bool,
    ours_is_attached: bool,
) -> DiskImageStep {
    match (ours_is_attached, image_exists, password_is_new) {
        (true, _, false) => DiskImageStep::UseTheAttachedImage,
        (true, _, true) => DiskImageStep::DetachThenCreate,
        (false, true, false) => DiskImageStep::Attach,
        (false, _, _) => DiskImageStep::Create,
    }
}

#[cfg(any(target_os = "macos", test))]
fn proof_the_volume_is_ours(password: &Key, data_folder_hash: &str) -> String {
    let mut proof = [0u8; 32];
    hkdf::Hkdf::<sha2::Sha256>::new(Some(b"vmux engine data volume"), password.as_slice())
        .expand(data_folder_hash.as_bytes(), &mut proof)
        .expect("32 bytes is a length HKDF-SHA256 can give");
    proof.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(any(target_os = "macos", test))]
fn password_text(password: &Key) -> zeroize::Zeroizing<Vec<u8>> {
    let mut text = zeroize::Zeroizing::new(Vec::with_capacity(password.len() * 2 + 1));
    for byte in password.iter() {
        text.extend_from_slice(format!("{byte:02x}").as_bytes());
    }
    text.push(0);
    text
}

#[cfg(windows)]
pub struct EngineData;

#[cfg(windows)]
impl EngineData {
    pub fn open(
        folder: &Path,
        _password: impl FnOnce(&str) -> Result<SecretFound, String>,
    ) -> Result<Self, String> {
        encrypting_file_system::encrypt_if_possible(folder);
        Ok(Self)
    }

    pub fn secrets(&self) -> Vec<(&'static str, &Key)> {
        Vec::new()
    }

    pub fn close_after_vmux_exits(&self, _opens_again: bool) {}
}

#[cfg(target_os = "macos")]
pub use disk_image::DiskImage as EngineData;

#[cfg(windows)]
mod encrypting_file_system {
    use std::fs;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::MetadataExt;
    use std::path::{Path, PathBuf};

    use windows::Win32::Storage::FileSystem::{
        EncryptFileW, FILE_ATTRIBUTE_ENCRYPTED, FILE_ATTRIBUTE_REPARSE_POINT,
        GetVolumeInformationW, GetVolumePathNameW,
    };
    use windows::Win32::System::SystemServices::FILE_SUPPORTS_ENCRYPTION;
    use windows::core::PCWSTR;

    const LONGEST_PATH: usize = 32_768;

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    fn has_attribute(path: &Path, attribute: u32) -> bool {
        fs::symlink_metadata(path).is_ok_and(|found| found.file_attributes() & attribute != 0)
    }

    fn volume_supports_encryption(folder: &Path) -> bool {
        let mut root = vec![0u16; LONGEST_PATH];
        if unsafe { GetVolumePathNameW(PCWSTR(wide(folder).as_ptr()), &mut root) }.is_err() {
            return false;
        }
        let mut flags = 0u32;
        let asked = unsafe {
            GetVolumeInformationW(
                PCWSTR(root.as_ptr()),
                None,
                None,
                None,
                Some(&mut flags),
                None,
            )
        };
        asked.is_ok() && flags & FILE_SUPPORTS_ENCRYPTION != 0
    }

    fn encrypt(path: &Path) -> Result<(), String> {
        unsafe { EncryptFileW(PCWSTR(wide(path).as_ptr())) }
            .map_err(|error| format!("{}: {}", path.display(), error.message()))
    }

    fn everything_inside(folder: &Path, found: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if has_attribute(&path, FILE_ATTRIBUTE_REPARSE_POINT.0) {
                continue;
            }
            if path.is_dir() {
                everything_inside(&path, found);
            }
            found.push(path);
        }
    }

    pub fn encrypt_if_possible(folder: &Path) {
        if let Err(error) = fs::create_dir_all(folder) {
            eprintln!("[engine data] {}: {error}", folder.display());
            return;
        }
        if has_attribute(folder, FILE_ATTRIBUTE_ENCRYPTED.0) || !volume_supports_encryption(folder)
        {
            return;
        }
        let mut inside = Vec::new();
        everything_inside(folder, &mut inside);
        for path in inside {
            if !has_attribute(&path, FILE_ATTRIBUTE_ENCRYPTED.0)
                && let Err(error) = encrypt(&path)
            {
                eprintln!("[engine data] could not encrypt {error}");
            }
        }
        if let Err(error) = encrypt(folder) {
            eprintln!("[engine data] Windows file encryption is not available here: {error}");
        }
    }
}

#[cfg(target_os = "macos")]
mod disk_image {
    use std::ffi::OsStr;
    use std::fs::{self, File, OpenOptions};
    use std::io::Write;
    use std::os::unix::fs::MetadataExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    use objc2_foundation::{NSBundle, NSProcessInfo};

    use super::{
        DiskImageStep, ENGINE_DATA_PASSWORD, disk_image_step, password_text,
        proof_the_volume_is_ours,
    };
    use crate::storage::local_key::{SecretFound, folder_hash};
    use crate::storage::sealed::Key;

    const HDIUTIL: &str = "/usr/bin/hdiutil";
    const IMAGE_NAME: &str = "engine-data.sparsebundle";
    const VOLUME_NAME: &str = "vmux browser data";
    const LARGEST_SIZE: &str = "64g";
    const VOLUME_ROOT_MODE: &str = "0700";
    const IN_USE_FILE: &str = ".vmux-in-use";
    const PROOF_FILE: &str = ".vmux-volume-proof";
    const NEVER_INDEX_FILE: &str = ".metadata_never_index";
    const AFTER_VMUX_EXITS: &str = r#"while kill -0 "$1" 2>/dev/null; do sleep 0.2; done
rm -rf "$3"
tries=0
while [ "$tries" -lt 60 ]; do
  /usr/bin/hdiutil detach "$2" -quiet && break
  tries=$((tries + 1))
  sleep 0.5
done
if [ -n "$4" ]; then /usr/bin/open "$4"; fi"#;

    pub struct DiskImage {
        password: Key,
        mountpoint: PathBuf,
        caches: PathBuf,
        app_bundle: Option<PathBuf>,
        _held_open_so_it_stays_attached: File,
    }

    fn app_bundle_vmux_runs_from() -> Option<PathBuf> {
        let binary = std::env::current_exe().ok()?;
        let bundle = binary.parent()?.parent()?.parent()?;
        (bundle.extension() == Some(OsStr::new("app"))).then(|| bundle.to_path_buf())
    }

    fn name_webkit_files_under() -> String {
        let bundle_identifier = NSBundle::mainBundle().bundleIdentifier();
        match bundle_identifier {
            Some(identifier) => identifier.to_string(),
            None => NSProcessInfo::processInfo().processName().to_string(),
        }
    }

    fn home() -> Result<PathBuf, String> {
        std::env::var_os("HOME")
            .filter(|home| !home.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| "vmux could not find your home folder".to_string())
    }

    fn is_attached(mountpoint: &Path) -> bool {
        let (Ok(mounted), Some(Ok(above))) = (
            fs::metadata(mountpoint),
            mountpoint.parent().map(fs::metadata),
        ) else {
            return false;
        };
        mounted.dev() != above.dev()
    }

    fn holds_the_proof(mountpoint: &Path, proof: &str) -> bool {
        fs::read_to_string(mountpoint.join(PROOF_FILE)).is_ok_and(|written| written == proof)
    }

    fn hdiutil(arguments: &[&OsStr], password: Option<&Key>) -> Result<(), String> {
        let mut child = Command::new(HDIUTIL)
            .args(arguments)
            .stdin(if password.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("hdiutil could not start: {error}"))?;
        if let (Some(password), Some(mut stdin)) = (password, child.stdin.take()) {
            stdin
                .write_all(&password_text(password))
                .map_err(|error| format!("hdiutil did not take the password: {error}"))?;
        }
        let finished = child
            .wait_with_output()
            .map_err(|error| format!("hdiutil did not finish: {error}"))?;
        if finished.status.success() {
            Ok(())
        } else {
            Err(format!(
                "hdiutil {} failed: {}",
                arguments
                    .first()
                    .map_or("", |verb| verb.to_str().unwrap_or("")),
                String::from_utf8_lossy(&finished.stderr).trim()
            ))
        }
    }

    fn detach(mountpoint: &Path) -> Result<(), String> {
        let plainly = hdiutil(&["detach".as_ref(), mountpoint.as_os_str()], None);
        if plainly.is_ok() {
            return plainly;
        }
        hdiutil(
            &["detach".as_ref(), mountpoint.as_os_str(), "-force".as_ref()],
            None,
        )
    }

    fn create(image: &Path, password: &Key) -> Result<(), String> {
        if let Some(folder) = image.parent() {
            fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        if image.exists() {
            fs::remove_dir_all(image).map_err(|error| error.to_string())?;
        }
        let owner =
            fs::metadata(image.parent().unwrap_or(image)).map_err(|error| error.to_string())?;
        let uid = owner.uid().to_string();
        let gid = owner.gid().to_string();
        hdiutil(
            &[
                "create".as_ref(),
                "-uid".as_ref(),
                uid.as_ref(),
                "-gid".as_ref(),
                gid.as_ref(),
                "-mode".as_ref(),
                VOLUME_ROOT_MODE.as_ref(),
                "-type".as_ref(),
                "SPARSEBUNDLE".as_ref(),
                "-fs".as_ref(),
                "APFS".as_ref(),
                "-size".as_ref(),
                LARGEST_SIZE.as_ref(),
                "-encryption".as_ref(),
                "AES-256".as_ref(),
                "-stdinpass".as_ref(),
                "-volname".as_ref(),
                VOLUME_NAME.as_ref(),
                "-quiet".as_ref(),
                image.as_os_str(),
            ],
            Some(password),
        )
    }

    fn attach(image: &Path, mountpoint: &Path, password: &Key) -> Result<(), String> {
        if mountpoint.exists() {
            fs::remove_dir_all(mountpoint).map_err(|error| {
                format!(
                    "vmux could not remove browser data left unencrypted at {}: {error}",
                    mountpoint.display()
                )
            })?;
        }
        fs::create_dir_all(mountpoint).map_err(|error| error.to_string())?;
        hdiutil(
            &[
                "attach".as_ref(),
                "-stdinpass".as_ref(),
                "-nobrowse".as_ref(),
                "-noautoopen".as_ref(),
                "-noverify".as_ref(),
                "-owners".as_ref(),
                "on".as_ref(),
                "-mountpoint".as_ref(),
                mountpoint.as_os_str(),
                image.as_os_str(),
            ],
            Some(password),
        )
    }

    fn hold_open(mountpoint: &Path, proof: &str) -> Result<File, String> {
        let held = OpenOptions::new()
            .create(true)
            .append(true)
            .open(mountpoint.join(IN_USE_FILE))
            .map_err(|error| error.to_string())?;
        let held_on_the_image = held
            .metadata()
            .ok()
            .zip(fs::metadata(mountpoint).ok())
            .is_some_and(|(file, volume)| file.dev() == volume.dev());
        if !is_attached(mountpoint) || !held_on_the_image {
            return Err("the encrypted disk image for browser data is not attached".into());
        }
        fs::write(mountpoint.join(PROOF_FILE), proof).map_err(|error| error.to_string())?;
        File::create(mountpoint.join(NEVER_INDEX_FILE)).map_err(|error| error.to_string())?;
        Ok(held)
    }

    impl DiskImage {
        pub fn open(
            folder: &Path,
            password: impl FnOnce(&str) -> Result<SecretFound, String>,
        ) -> Result<Self, String> {
            let SecretFound {
                key: password,
                is_new,
            } = password(ENGINE_DATA_PASSWORD)?;
            let home = home()?;
            let name = name_webkit_files_under();
            let mountpoint = home.join("Library").join("WebKit").join(&name);
            let caches = home.join("Library").join("Caches").join(&name);
            let image = folder.join(IMAGE_NAME);
            let proof = proof_the_volume_is_ours(&password, &folder_hash(folder));
            let mut attached = is_attached(&mountpoint);
            if attached && !holds_the_proof(&mountpoint, &proof) {
                detach(&mountpoint)?;
                attached = false;
            }
            match disk_image_step(image.exists(), is_new, attached) {
                DiskImageStep::UseTheAttachedImage => {}
                DiskImageStep::Attach => attach(&image, &mountpoint, &password)?,
                DiskImageStep::Create => {
                    create(&image, &password)?;
                    attach(&image, &mountpoint, &password)?;
                }
                DiskImageStep::DetachThenCreate => {
                    detach(&mountpoint)?;
                    create(&image, &password)?;
                    attach(&image, &mountpoint, &password)?;
                }
            }
            let held = hold_open(&mountpoint, &proof)?;
            if caches.exists()
                && let Err(error) = fs::remove_dir_all(&caches)
            {
                eprintln!("[engine data] {}: {error}", caches.display());
            }
            Ok(Self {
                password,
                mountpoint,
                caches,
                app_bundle: app_bundle_vmux_runs_from(),
                _held_open_so_it_stays_attached: held,
            })
        }

        pub fn secrets(&self) -> Vec<(&'static str, &Key)> {
            vec![(ENGINE_DATA_PASSWORD, &self.password)]
        }

        pub fn close_after_vmux_exits(&self, opens_again: bool) {
            let app_bundle_to_open = self
                .app_bundle
                .as_deref()
                .filter(|_| opens_again)
                .map_or(OsStr::new(""), Path::as_os_str);
            let started = Command::new("/bin/sh")
                .arg("-c")
                .arg(AFTER_VMUX_EXITS)
                .arg("vmux-after-exit")
                .arg(std::process::id().to_string())
                .arg(&self.mountpoint)
                .arg(&self.caches)
                .arg(app_bundle_to_open)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            if let Err(error) = started {
                eprintln!("[engine data] the disk image stays attached: {error}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use zeroize::Zeroizing;

    use super::*;

    #[test]
    fn a_kept_password_opens_the_image_it_made() {
        assert_eq!(disk_image_step(true, false, false), DiskImageStep::Attach);
    }

    #[test]
    fn a_crash_leaves_the_image_attached_and_the_next_run_uses_it() {
        assert_eq!(
            disk_image_step(true, false, true),
            DiskImageStep::UseTheAttachedImage
        );
    }

    #[test]
    fn the_first_run_makes_the_image() {
        assert_eq!(disk_image_step(false, true, false), DiskImageStep::Create);
        assert_eq!(disk_image_step(false, false, false), DiskImageStep::Create);
    }

    #[test]
    fn a_lost_password_starts_fresh_with_a_new_image() {
        assert_eq!(disk_image_step(true, true, false), DiskImageStep::Create);
        assert_eq!(
            disk_image_step(true, true, true),
            DiskImageStep::DetachThenCreate
        );
    }

    #[test]
    fn only_the_images_password_proves_a_volume_is_ours() {
        let password = Zeroizing::new([7u8; crate::storage::sealed::KEY_LENGTH]);
        let other_password = Zeroizing::new([8u8; crate::storage::sealed::KEY_LENGTH]);
        let proof = proof_the_volume_is_ours(&password, "folder");
        assert_eq!(proof, proof_the_volume_is_ours(&password, "folder"));
        assert_ne!(proof, proof_the_volume_is_ours(&other_password, "folder"));
        assert_ne!(proof, proof_the_volume_is_ours(&password, "another folder"));
        assert_ne!(proof, "folder");
        assert_eq!(proof.len(), 64);
    }

    #[test]
    fn the_password_goes_to_hdiutil_as_hex_ending_in_a_null() {
        let mut password = Zeroizing::new([0u8; crate::storage::sealed::KEY_LENGTH]);
        password[0] = 0xab;
        password[31] = 0x01;
        let text = password_text(&password);
        assert_eq!(text.len(), 65);
        assert!(text.starts_with(b"ab00"));
        assert!(text.ends_with(b"01\0"));
        assert!(text[..64].iter().all(u8::is_ascii_hexdigit));
    }
}
