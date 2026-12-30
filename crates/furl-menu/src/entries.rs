//! What the registry has for files and folders: the app writes it there for the other menu (`furl-app/src/shell/explorer.rs`).
use std::collections::BTreeSet;

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemServices::{SFGAO_FILESYSTEM, SFGAO_FOLDER, SFGAO_STREAM};
use windows::Win32::UI::Shell::{IShellItem, IShellItemArray, SIGDN_FILESYSPATH};
use windows::core::{HSTRING, PWSTR, Result};

/// Below the key of a kind of files.
const ENTRY: &str = "\\shell\\Furl";
/// Archives are extracted each by itself, in a window of its own. With more of them than this Windows shows the entry of all files in the other
/// menu, which has only what makes one archive of them. So does this one.
const ONE_BY_ONE: u32 = 100;
/// Characters for one program. It could be 32,767 with its own path.
const LONGEST: usize = 30_000;

/// What is shown, for all that is selected.
#[derive(Clone, PartialEq, Debug)]
pub struct Entry {
    pub text: HSTRING,
    pub icon: HSTRING,
    pub commands: Vec<Command>,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Command {
    /// Its key. They are sorted by that.
    key: String,
    pub text: HSTRING,
    pub icon: HSTRING,
    pub program: String,
    /// What comes before the files.
    argument: String,
    /// It takes any number of files: they belong into one archive.
    together: bool,
}

impl Entry {
    pub fn has(&self, command: &Command) -> bool {
        self.commands.iter().any(|c| c.key == command.key)
    }
}

/// Nothing if Furl has no entry for one of them, or none at all.
pub fn entry_for(items: &IShellItemArray) -> Option<Entry> {
    let count = unsafe { items.GetCount() }.ok()?;
    let few = count <= ONE_BY_ONE;
    // Of so many the first one is enough: files and folders have the same commands then.
    let looked_at = if few { count } else { 1 };
    let kinds: Option<BTreeSet<String>> =
        (0..looked_at).map(|i| kind_of(&unsafe { items.GetItemAt(i) }.ok()?, few)).collect();
    let mut all = kinds?.into_iter().map(|kind| entry_of(&kind));
    let mut entry = all.next()??;
    // of different kinds only what goes for all of them
    for other in all {
        let other = other?;
        entry.commands.retain(|command| other.has(command));
    }
    (!entry.commands.is_empty()).then_some(entry)
}
/// "Directory", ".zip", or "*" for any file.
fn kind_of(item: &IShellItem, exactly: bool) -> Option<String> {
    let asked = SFGAO_FILESYSTEM | SFGAO_FOLDER | SFGAO_STREAM;
    let is = unsafe { item.GetAttributes(asked) }.ok()?;
    let path = path_of(item).ok()?.to_string_lossy();
    if !is.contains(SFGAO_FILESYSTEM) || path.ends_with('\\') {
        return None; // a drive, for example
    }
    // ZIP files are both for Windows
    if is.contains(SFGAO_FOLDER) && !is.contains(SFGAO_STREAM) {
        return Some("Directory".into());
    }
    let name = path.rsplit('\\').next().unwrap_or_default();
    Some(name.rfind('.').filter(|_| exactly).map_or("*".into(), |dot| name[dot..].to_lowercase()))
}
/// Files of a kind that has an entry of its own have that, and not the one of all files.
fn entry_of(kind: &str) -> Option<Entry> {
    let own = kind.starts_with('.').then(|| read(&format!("SystemFileAssociations\\{kind}{ENTRY}"))).flatten();
    own.or_else(|| read(&format!("{}{ENTRY}", if kind.starts_with('.') { "*" } else { kind })))
}
fn read(key: &str) -> Option<Entry> {
    let of = |name: String| {
        let key = format!("{key}\\shell\\{name}");
        let command = text(&format!("{key}\\command"), "")?;
        // "C:\...\FurlApp.exe" --create-here "%1"
        let (program, rest) = command.strip_prefix('"')?.split_once('"')?;
        Some(Command {
            text: text(&key, "MUIVerb")?.into(),
            icon: icon(&key),
            program: program.into(),
            argument: rest.strip_suffix("\"%1\"")?.trim().into(),
            together: text(&key, "MultiSelectModel").is_some_and(|model| model == "Player"),
            key: name,
        })
    };
    let commands = names_below(&format!("{key}\\shell")).into_iter().filter_map(of).collect();
    Some(Entry { text: text(key, "MUIVerb")?.into(), icon: icon(key), commands })
}
/// Here it is written without the quotation marks.
fn icon(key: &str) -> HSTRING {
    text(key, "Icon").unwrap_or_default().replace('"', "").into()
}

pub fn path_of(item: &IShellItem) -> Result<HSTRING> {
    unsafe {
        let name: PWSTR = item.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = name.to_hstring();
        CoTaskMemFree(Some(name.0.cast()));
        Ok(path)
    }
}

impl Command {
    /// What is handed to the program, once for each time that it is to be started. Files that belong into one archive come together, as many as one
    /// command line holds: the app that is there first gathers the others.
    pub fn lines(&self, paths: &[HSTRING]) -> Vec<Vec<u16>> {
        let mut lines: Vec<Vec<u16>> = Vec::new();
        for path in paths {
            let fits = lines.last().is_some_and(|line| self.together && line.len() + path.len() + 3 <= LONGEST);
            if !fits {
                lines.push(self.argument.encode_utf16().collect());
            }
            let line = lines.last_mut().unwrap();
            line.extend(" \"".encode_utf16());
            line.extend_from_slice(path);
            // one before the quotation mark would make it a part of the name
            line.extend(if path.ends_with(&[u16::from(b'\\')]) { "\\\"" } else { "\"" }.encode_utf16());
        }
        lines
    }
}

// ---- the registry

/// Tests have a place of their own for it.
fn below(key: &str) -> (HKEY, HSTRING) {
    let (root, place) = super::classes();
    (root, format!("{place}{key}").into())
}
fn text(key: &str, name: &str) -> Option<String> {
    let ((root, key), name) = (below(key), HSTRING::from(name));
    let mut data = [0u16; 1024];
    let mut size = size_of_val(&data) as u32;
    let to = Some(data.as_mut_ptr().cast());
    let read = unsafe { RegGetValueW(root, &key, &name, RRF_RT_REG_SZ, None, to, Some(&mut size)) };
    let end = data.iter().position(|&c| c == 0)?;
    (read == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&data[..end]))
}
fn names_below(key: &str) -> Vec<String> {
    let (root, key) = below(key);
    let (mut names, mut open) = (Vec::new(), HKEY::default());
    unsafe {
        if RegOpenKeyExW(root, &key, None, KEY_READ, &mut open) != ERROR_SUCCESS {
            return names;
        }
        loop {
            let (mut name, mut length) = ([0u16; 256], 256);
            let to = Some(PWSTR(name.as_mut_ptr()));
            let at = names.len() as u32;
            if RegEnumKeyExW(open, at, to, &mut length, None, None, None, None) != ERROR_SUCCESS {
                break;
            }
            names.push(String::from_utf16_lossy(&name[..length as usize]));
        }
        _ = RegCloseKey(open);
    }
    names
}
