//! Furl among the programs of the desktop, and in the menus of KDE's file manager. What Explorer has in the registry are a few files in the
//! folder of the user here; nothing is written unless somebody wants it, and taking it back removes exactly what is ours.
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::explorer::{CREATE, EXTRACT, ExplorerWish, TEST};
use super::wayland::APP_ID;
use crate::gfx::app_icon::{draw_app_icon, draw_document_icon};
use crate::gfx::canvas::Canvas;
use crate::gfx::device::{Gfx, render_offscreen};
use crate::gfx::image::save_png;
use crate::gfx::text::TextEngine;
use crate::gfx::theme::{Color, DARK};

const OWN_TYPE: &str = "application/x-furl";
/// Of .furl files. Not named after the type: KDE takes `application-x-generic` of the user's icon theme for whatever begins with
/// `application-`, before it looks into hicolor, where ours is.
const OWN_ICON: &str = "furl-archive";
/// Of the other archives that can be opened.
const OTHER_TYPES: &str = "application/zip;application/x-7z-compressed;application/vnd.rar;application/x-rar;application/x-tar;\
    application/x-compressed-tar;application/x-bzip-compressed-tar;application/x-bzip2-compressed-tar;\
    application/x-xz-compressed-tar;application/x-zstd-compressed-tar;application/x-lz4-compressed-tar;\
    application/x-lzma-compressed-tar;application/x-lzip-compressed-tar;application/gzip;application/x-bzip;\
    application/x-bzip2;application/x-xz;application/zstd;application/x-lz4;application/x-lzma;application/x-lzip;\
    application/x-cd-image;application/vnd.efi.iso;application/vnd.ms-cab-compressed;application/x-lha;application/x-rpm;\
    application/vnd.debian.binary-package;application/x-cpio;";

/// ~/.local/share
fn base() -> Option<PathBuf> {
    Some(crate::base::linux::local_folder()?.parent()?.to_path_buf())
}
fn launcher() -> String {
    format!("applications/{APP_ID}.desktop")
}
/// In a line that begins with Exec. Quotes, and what means something in them; a percent sign has to be there twice.
fn quoted(exe: &Path) -> String {
    let mut out = String::from("\"");
    for c in exe.to_string_lossy().chars() {
        match c {
            '"' | '`' | '$' => out.extend(['\\', '\\', c]),
            '\\' => out.push_str("\\\\\\\\"),
            '%' => out.push_str("%%"),
            c => out.push(c),
        }
    }
    out + "\""
}

/// All that there should be, with paths below `base()`. Those without a text have to go.
fn files(wish: ExplorerWish, installed: bool, exe: &Path) -> Vec<(String, Option<String>)> {
    let exec = quoted(exe);
    let types = |own: bool| {
        let others = if wish.others { OTHER_TYPES } else { "" };
        if own { format!("{OWN_TYPE};{others}") } else { String::new() }
    };
    let any = installed || wish.open || wish.menu;
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Furl\nGenericName=Archive manager\nGenericName[hu]=Tömörítő\n\
         Comment=Makes and opens archives\nComment[hu]=Archívumok készítése és megnyitása\nExec={exec} %f\nIcon={APP_ID}\n\
         Categories=Utility;Archiving;Compression;\nKeywords=zip;7z;rar;tar;archive;compress;tömörítés;\nMimeType={}\n\
         StartupWMClass={APP_ID}\nStartupNotify=true\nInitialPreference=1\nX-Furl-Wish={}\nX-Furl-Installed={installed}\n",
        types(wish.open),
        wish.text(),
    );
    let kind = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <mime-info xmlns=\"http://www.freedesktop.org/standards/shared-mime-info\">\n  <mime-type type=\"{OWN_TYPE}\">\n    \
         <comment>Furl archive</comment>\n    <comment xml:lang=\"hu\">Furl archívum</comment>\n    \
         <icon name=\"{OWN_ICON}\"/>\n    <glob pattern=\"*.furl\"/>\n  </mime-type>\n</mime-info>\n"
    );
    // The same entry has other commands on an archive than on everything else.
    let menu = |kinds: &str, except: &str, commands: &[super::explorer::Command]| {
        let names: String = commands.iter().map(|c| format!("{};", c.0)).collect();
        let mut out = format!(
            "[Desktop Entry]\nType=Service\nMimeType={kinds}\nExcludeMimeTypes={except}\nActions={names}\n\
             X-KDE-Submenu=Furl\nIcon={APP_ID}\nX-KDE-Priority=TopLevel\n"
        );
        for (name, text, argument, many) in commands {
            let files = if *many { "%F" } else { "%f" };
            out += &format!("\n[Desktop Action {name}]\nName={text}\nIcon={APP_ID}\nExec={exec} {argument} {files}\n");
        }
        out
    };
    let archives = types(true);
    vec![
        (launcher(), any.then_some(entry)),
        (format!("mime/packages/{APP_ID}.xml"), any.then_some(kind)),
        (
            format!("kio/servicemenus/{APP_ID}-archives.desktop"),
            wish.menu.then(|| menu(&archives, "", &[&EXTRACT[..], &TEST, &CREATE].concat())),
        ),
        (format!("kio/servicemenus/{APP_ID}.desktop"), wish.menu.then(|| menu("all/all;", &archives, &CREATE))),
    ]
}

/// What is switched on, and whether it was installed. None if there is nothing, or only something of another copy.
fn read(base: &Path, exe: &Path) -> Option<(ExplorerWish, bool)> {
    let text = fs::read_to_string(base.join(launcher())).ok()?;
    let value = |name: &str| text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('='));
    let ours = value("Exec")? == format!("{} %f", quoted(exe));
    let mut wish = ExplorerWish::from_text(value("X-Furl-Wish")?);
    // somebody may have deleted that
    wish.menu &= base.join(format!("kio/servicemenus/{APP_ID}.desktop")).exists();
    ours.then_some((wish, value("X-Furl-Installed") == Some("true")))
}
fn write(base: &Path, wish: ExplorerWish, installed: bool, exe: &Path) -> std::io::Result<()> {
    for (name, text) in files(wish, installed, exe) {
        let path = base.join(name);
        let Some(text) = text else {
            match fs::remove_file(path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => continue,
            }
        };
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(&path, text)?;
        // KDE only takes entries for menus from files that may be executed
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}
const SIZES: [u32; 8] = [16, 22, 24, 32, 48, 64, 128, 256];
fn icons(size: u32) -> [String; 2] {
    let folder = format!("icons/hicolor/{size}x{size}");
    [format!("{folder}/apps/{APP_ID}.png"), format!("{folder}/mimetypes/{OWN_ICON}.png")]
}
fn write_icons(base: &Path) -> std::io::Result<()> {
    let (gfx, text) = (Gfx::new(false)?, TextEngine::new()?);
    for size in SIZES {
        for (name, draw) in icons(size).iter().zip([draw_app_icon as fn(&Canvas, f32), draw_document_icon]) {
            let image = render_offscreen(&gfx, size, size, 96.0, || {
                if let Ok(c) = Canvas::new(&gfx, &text, &DARK, 1.0, 0.0) {
                    c.clear(Color::default());
                    draw(&c, size as f32);
                }
            })?;
            let path = base.join(name);
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
            save_png(&image, &path)?;
        }
    }
    Ok(())
}
fn remove_icons(base: &Path) {
    SIZES.iter().flat_map(|&size| icons(size)).for_each(|name| _ = fs::remove_file(base.join(name)));
}
/// Tells everybody to look again. What is not there is not needed either.
fn notify(base: &Path) {
    let run = |program: &str, arguments: &[&Path]| {
        let mut program = Command::new(program);
        program.args(arguments).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        _ = program.status();
    };
    run("update-mime-database", &[&base.join("mime")]);
    run("update-desktop-database", &[&base.join("applications")]);
    run("kbuildsycoca6", &[]);
}

/// What is switched on for this copy.
pub fn state() -> ExplorerWish {
    let found = base().and_then(|base| read(&base, &super::platform::own_path()));
    found.map_or_else(ExplorerWish::default, |f| f.0)
}
fn change(wish: ExplorerWish, installed: bool, exe: &Path) -> bool {
    let Some(base) = base() else { return false };
    let any = installed || wish.open || wish.menu;
    let done = write(&base, wish, installed, exe).and_then(|()| if any { write_icons(&base) } else { Ok(()) });
    if !any {
        remove_icons(&base);
    }
    notify(&base);
    done.is_ok()
}
/// False when it did not work.
pub fn apply(wish: ExplorerWish, exe: &Path) -> bool {
    let installed = base().and_then(|base| read(&base, exe)).is_some_and(|f| f.1);
    change(wish, installed, exe)
}
/// An entry among the programs that stays there, whatever is switched on. `wish`: None leaves that as it is.
pub fn install(wish: Option<ExplorerWish>, exe: &Path) -> bool {
    change(wish.unwrap_or_else(state), true, exe)
}
pub fn uninstall(exe: &Path) -> bool {
    let there = base().is_some_and(|base| read(&base, exe).is_some());
    !there || change(ExplorerWish::default(), false, exe)
}
/// This version may write more than the one before.
pub fn renew(exe: &Path) {
    let Some(base) = base() else { return };
    let Some((wish, installed)) = read(&base, exe) else { return };
    let same = |(name, text): (String, Option<String>)| fs::read_to_string(base.join(name)).ok() == text;
    if !files(wish, installed, exe).into_iter().all(same) {
        change(wish, installed, exe);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comes_and_goes() {
        let base = std::env::temp_dir().join(format!("furl desktop {}", std::process::id()));
        let exe = Path::new("/home/me/100% \"mine\"/FurlApp");
        let all = ExplorerWish { open: true, menu: true, others: true };
        assert_eq!(read(&base, exe), None);
        write(&base, all, false, exe).unwrap();
        assert_eq!(read(&base, exe), Some((all, false)));
        assert_eq!(read(&base, Path::new("/usr/bin/FurlApp")), None);
        let text = fs::read_to_string(base.join(launcher())).unwrap();
        assert!(
            text.contains("application/zip;") && text.contains("Exec=\"/home/me/100%% \\\\\"mine\\\\\"/FurlApp\" %f\n")
        );
        let only_menu = ExplorerWish { menu: true, ..ExplorerWish::default() };
        write(&base, only_menu, true, exe).unwrap();
        assert_eq!(read(&base, exe), Some((only_menu, true)));
        assert!(fs::read_to_string(base.join(launcher())).unwrap().contains("MimeType=\n"));
        write(&base, ExplorerWish::default(), false, exe).unwrap();
        assert_eq!(read(&base, exe), None);
        for folder in ["applications", "mime/packages", "kio/servicemenus"] {
            assert_eq!(base.join(folder).read_dir().unwrap().count(), 0, "{folder}");
        }
        fs::remove_dir_all(base).unwrap();
    }
}
