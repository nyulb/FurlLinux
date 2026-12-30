//! The right-click menu of Windows 11, the one without "Show more options", takes entries only from programs that are packages. So there is a tiny
//! package beside Furl, `Furl.msix`. It says nothing but which library is asked for that menu: `FurlMenu.dll`, from `crates/furl-menu`. Furl
//! itself is no package, and nothing else changes for it.
//!
//! Nobody has signed it, and no certificate is added to anybody's PC: Windows 11 takes such a package if an administrator adds it for everybody. So
//! only the installer and the settings of an installed copy come here. Microsoft has made that for trying things out and may change it. Whatever
//! goes wrong in here, the entry behind "Show more options" is there as ever.
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use windows::ApplicationModel::Package;
use windows::Foundation::Uri;
use windows::Management::Deployment::*;
use windows::Win32::UI::Shell::UrlCreateFromPathW;
use windows::core::{HSTRING, PWSTR, Result};

use super::processes::{end_with_library, same_place};

/// Both as in `installer/package/AppxManifest.xml`. The test of the installer has a name of its own.
pub const NAME: &str = "Furl.Menu";
/// This is not the version of Furl. As long as the package says the same, an update of Furl leaves it alone: Explorer may have the entry in use, and older ones show
/// it only after the next sign-in when the package is a new one.
const VERSION: (u16, u16) = (1, 0);
const FILE: &str = "Furl.msix";
/// Which library it names.
const LIBRARY: &str = "FurlMenu.dll";

/// Adds the package that lies beside the program, for everybody who uses the PC. False if there is none, as on Windows 10 and in a copy that nobody has
/// installed, or if Windows does not take it.
pub fn add(name: &str, exe: &Path) -> bool {
    let file = exe.with_file_name(FILE);
    file.is_file() && in_time(Duration::from_secs(45), name, move |manager, name| add_from(manager, name, &file))
}
/// Takes it away again. Windows goes on with that when nobody waits any longer.
pub fn remove(name: &str, exe: &Path, patience: Duration) -> bool {
    if !exe.with_file_name(FILE).is_file() {
        return true;
    }
    // Explorer has the library run in a process of its own and may keep that for minutes. Windows would ask it to close first, and wait for 40 seconds.
    end_with_library("dllhost.exe", &exe.with_file_name(LIBRARY));
    in_time(patience, name, remove_all)
}
/// Windows does it in a service of its own, which may have other packages to do first.
fn in_time(
    patience: Duration, name: &str, work: impl FnOnce(&PackageManager, &HSTRING) -> Result<()> + Send + 'static,
) -> bool {
    let (name, done) = (HSTRING::from(name), mpsc::channel());
    std::thread::spawn(move || {
        let result = PackageManager::new().and_then(|manager| work(&manager, &name));
        _ = done.0.send(result.is_ok());
    });
    done.1.recv_timeout(patience).unwrap_or(false)
}

fn add_from(manager: &PackageManager, name: &HSTRING, file: &Path) -> Result<()> {
    let folder = file.parent().unwrap_or(file);
    let is_right = |p: Package| -> Result<bool> {
        let version = p.Id()?.Version()?;
        let there = p.EffectiveExternalPath()?.to_string_lossy();
        Ok((version.Major, version.Minor) == VERSION && same_place(Path::new(&there), folder))
    };
    let for_everybody = manager.FindProvisionedPackages()?.into_iter().filter(|p| is_ours(p, name));
    if for_everybody.into_iter().any(|p| is_right(p).unwrap_or(false)) {
        return Ok(());
    }
    _ = remove_all(manager, name); // an older one, or one that leads to another place
    let options = StagePackageOptions::new()?;
    options.SetAllowUnsigned(true)?;
    options.SetExternalLocationUri(&address(folder)?)?;
    outcome(manager.StagePackageByUriAsync(&address(file)?, &options)?.join())?;
    // Whoever is signed in gets it at once, and all others when they sign in the next time.
    for package in manager.FindPackages()?.into_iter().filter(|p| is_ours(p, name)) {
        outcome(manager.ProvisionPackageForAllUsersAsync(&package.Id()?.FamilyName()?)?.join())?;
    }
    Ok(())
}
/// All versions of it, for everybody.
fn remove_all(manager: &PackageManager, name: &HSTRING) -> Result<()> {
    for package in manager.FindPackages()?.into_iter().filter(|p| is_ours(p, name)) {
        let id = package.Id()?;
        // or it would come again for everybody who signs in
        _ = manager.DeprovisionPackageForAllUsersAsync(&id.FamilyName()?)?.join();
        outcome(manager.RemovePackageWithOptionsAsync(&id.FullName()?, RemovalOptions::RemoveForAllUsers)?.join())?;
    }
    Ok(())
}
fn is_ours(package: &Package, name: &HSTRING) -> bool {
    package.Id().and_then(|id| id.Name()).is_ok_and(|n| n == *name)
}
fn outcome(done: Result<DeploymentResult>) -> Result<()> {
    done?.ExtendedErrorCode()?.ok()
}
/// "file:///C:/Program%20Files/Furl/"
fn address(path: &Path) -> Result<Uri> {
    let (mut text, mut length) = (vec![0u16; 2084], 2084);
    unsafe { UrlCreateFromPathW(&HSTRING::from(path), PWSTR(text.as_mut_ptr()), &mut length, 0)? };
    Uri::CreateUri(&HSTRING::from_wide(&text[..length as usize]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is looked for has to be what is packed.
    #[test]
    fn as_in_the_manifest() {
        let manifest = include_str!("../../../../installer/package/AppxManifest.xml");
        let version = format!("Version=\"{}.{}.0.0\"", VERSION.0, VERSION.1);
        for right in [format!("<Identity Name=\"{NAME}\" Publisher=\""), version, format!("Path=\"{LIBRARY}\"")] {
            assert!(manifest.contains(&right), "{right}");
        }
    }
    #[test]
    fn addresses() {
        crate::shell::keep_com();
        let text = |path| address(Path::new(path)).unwrap().AbsoluteUri().unwrap().to_string_lossy();
        assert_eq!(text("C:\\Program Files\\Furl"), "file:///C:/Program%20Files/Furl");
        // of a # some versions of Windows say "%23", others "#", for the same address
        assert_eq!(text("D:\\100 % A&B\\Furl.msix"), "file:///D:/100%20%25%20A&B/Furl.msix");
    }
}
