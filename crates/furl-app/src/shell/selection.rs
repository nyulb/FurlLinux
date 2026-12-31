//! What is selected in Explorer. For a command of the older menu it starts Furl once for every file, and says to nobody how many will come. But it answers whoever asks.
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[cfg(windows)]
pub use of_explorer::{selection_in, window_in_front};

/// All that is selected in one window.
#[derive(Clone, PartialEq, Debug)]
pub struct Selection(pub Vec<PathBuf>);

/// What somebody who gathers files can know about others.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Others {
    /// Those are all.
    None,
    /// Some of them have not come yet.
    ToCome,
    /// These files are from somewhere else, for example from the tree beside the list.
    Unknown,
}
impl Selection {
    pub fn others(&self, gathered: &[PathBuf]) -> Others {
        let all: HashSet<&Path> = self.0.iter().map(|p| &**p).collect();
        let come: HashSet<&Path> = gathered.iter().map(|p| &**p).collect();
        match () {
            () if !come.is_subset(&all) => Others::Unknown,
            () if come.len() == all.len() => Others::None,
            () => Others::ToCome,
        }
    }
}

#[cfg(windows)]
mod of_explorer {
    use std::path::PathBuf;

    use windows::Win32::Foundation::{ERROR_NOT_FOUND, HWND};
    use windows::Win32::System::Com::*;
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Shell::*;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetClassNameW, GetForegroundWindow};
    use windows::core::{Interface, Result, w};

    use super::Selection;

    /// The window that somebody is working with. As long as Furl has not opened one of its own that is the one with the menu.
    pub fn window_in_front() -> isize {
        unsafe { GetForegroundWindow() }.0 as isize
    }
    /// None if it does not belong to Explorer. For a thread of its own: Explorer may be busy, and nobody knows for how long.
    pub fn selection_in(window: isize) -> Option<Selection> {
        // As long as the thread lives. Windows does not tell threads of the other kind which tab something belongs to.
        _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        ask(HWND(window as _)).ok().flatten()
    }

    fn ask(window: HWND) -> Result<Option<Selection>> {
        unsafe {
            let mut name = [0; 32];
            let length = GetClassNameW(window, &mut name) as usize;
            let is_desktop = [w!("Progman"), w!("WorkerW")].iter().any(|n| n.as_wide() == &name[..length]);
            let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
            if is_desktop {
                let (mut handle, nothing) = (0, VARIANT::default());
                let desktop = all.FindWindowSW(&nothing, &nothing, SWC_DESKTOP, &mut handle, SWFO_NEEDDISPATCH)?;
                return selected(&browser_of(&desktop)?).map(Some);
            }
            // Every tab is one of them, and the one that can be seen comes first among the windows in there. Without tabs there is no such window.
            let tab = FindWindowExW(Some(window), None, w!("ShellTabWindowClass"), None).ok();
            let is_it = |one: &IDispatch| -> Result<Option<IShellBrowser>> {
                if one.cast::<IWebBrowser2>()?.HWND()?.0 != window.0 as isize {
                    return Ok(None);
                }
                let browser = browser_of(one)?;
                let is_seen = tab.is_none() || tab == Some(browser.GetWindow()?);
                Ok(is_seen.then_some(browser))
            };
            // Other programs have windows of theirs in there, dozens now and then, and these do not answer everything. The newest ones are at the end.
            for i in (0..all.Count()?).rev() {
                if let Ok(Some(browser)) = all.Item(&VARIANT::from(i)).and_then(|one| is_it(&one)) {
                    return selected(&browser).map(Some);
                }
            }
            Ok(None)
        }
    }
    fn browser_of(one: &IDispatch) -> Result<IShellBrowser> {
        unsafe { one.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser) }
    }
    fn selected(browser: &IShellBrowser) -> Result<Selection> {
        unsafe {
            let all = match browser.QueryActiveShellView()?.cast::<IFolderView2>()?.GetSelection(false) {
                Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => return Ok(Selection(Vec::new())),
                all => all?,
            };
            let path = |i| {
                let name = all.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
                let path = PathBuf::from(name.to_hstring().to_os_string());
                CoTaskMemFree(Some(name.0.cast()));
                Ok(path)
            };
            (0..all.GetCount()?).map(path).collect::<Result<_>>().map(Selection)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_is_missing() {
        let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
        let all = Selection(paths(&["C:\\x\\a", "C:\\x\\b", "C:\\x\\c"]));
        assert_eq!(all.others(&paths(&["C:\\x\\c", "C:\\x\\a", "C:\\x\\b"])), Others::None);
        assert_eq!(all.others(&paths(&["C:\\x\\b"])), Others::ToCome);
        assert_eq!(all.others(&paths(&["C:\\x\\b", "C:\\x\\b", "C:\\x\\b"])), Others::ToCome, "one of them twice");
        assert_eq!(all.others(&paths(&["C:\\x"])), Others::Unknown);
        assert_eq!(all.others(&paths(&["C:\\x\\a", "C:\\x\\b", "C:\\x\\d"])), Others::Unknown);
        assert_eq!(Selection(Vec::new()).others(&paths(&["C:\\x"])), Others::Unknown);
    }
    /// Only asks the windows of Explorer that are open, and only tells how much is selected there:
    /// cargo test -p furl-app -- --ignored --nocapture explorer_answers
    #[cfg(windows)]
    #[test]
    #[ignore = "needs a window of Explorer"]
    fn explorer_answers() {
        use std::time::Instant;

        use windows::Win32::UI::WindowsAndMessaging::FindWindowExW;
        use windows::core::w;
        let open = |after| unsafe { FindWindowExW(None, after, w!("CabinetWClass"), None) }.ok();
        let mut answers = 0;
        for window in std::iter::successors(open(None), |&w| open(Some(w))) {
            let (start, handle) = (Instant::now(), window.0 as isize);
            // a thread for each question, as in the app
            crate::shell::keep_com();
            let found = std::thread::spawn(move || selection_in(handle)).join().unwrap();
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            println!("{:?} files are selected, {ms:.1} ms", found.as_ref().map(|s| s.0.len()));
            answers += u32::from(found.is_some());
            if let Some(found) = found.filter(|s| !s.0.is_empty()) {
                assert_eq!(found.others(&found.0), Others::None);
            }
        }
        assert_ne!(answers, 0, "no window has answered");
        assert_eq!(selection_in(0), None);
    }
}
