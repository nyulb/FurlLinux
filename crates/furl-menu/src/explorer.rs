//! What Explorer does for the library, through the window that shows the menu.
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Com::{CLSCTX_LOCAL_SERVER, CoCreateInstance, IDispatch, IServiceProvider};
use windows::Win32::System::Threading::{CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL};
use windows::core::{BSTR, HSTRING, IUnknown, Interface, PWSTR, Result};

/// All that is selected there.
pub fn selection(site: Option<&IUnknown>) -> Option<IShellItemArray> {
    unsafe {
        // SID_SFolderView is the same number
        let view: IFolderView2 = site?.cast::<IServiceProvider>().ok()?.QueryService(&IFolderView::IID).ok()?;
        view.GetSelection(false).ok()
    }
}

/// Starts the app, once for each line. `site`: whoever shows the menu. `folder`: in which it works.
///
/// Explorer does it, as with the entries of the other menu. What this process started itself would belong to the package like this one does: Windows
/// would show the app twice in the taskbar, and end it when the package is updated or removed.
pub fn start(site: Option<&IUnknown>, program: &str, lines: &[Vec<u16>], folder: &HSTRING) -> Result<()> {
    // the window is to come to the front, whoever opens it
    _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    let explorer = site.and_then(|site| explorer_of(site).ok()).or_else(|| explorer_of_desktop().ok());
    for line in lines {
        let there = explorer.as_ref().is_some_and(|explorer| by(explorer, program, line, folder).is_ok());
        if !there {
            alone(program, line, folder)?;
        }
    }
    Ok(())
}

fn explorer_of(site: &IUnknown) -> Result<IShellDispatch2> {
    unsafe {
        let browser: IShellBrowser = site.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
        let view: IDispatch = browser.QueryActiveShellView()?.GetItemObject(SVGIO_BACKGROUND)?;
        view.cast::<IShellFolderViewDual>()?.Application()?.cast()
    }
}
fn explorer_of_desktop() -> Result<IShellDispatch2> {
    unsafe {
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
        let (mut window, nothing) = (0, VARIANT::default());
        let desktop = windows.FindWindowSW(&nothing, &nothing, SWC_DESKTOP, &mut window, SWFO_NEEDDISPATCH)?;
        explorer_of(&desktop.cast()?)
    }
}
fn by(explorer: &IShellDispatch2, program: &str, line: &[u16], folder: &HSTRING) -> Result<()> {
    let text = |text: &[u16]| VARIANT::from(BSTR::from_wide(text));
    let nothing = VARIANT::default();
    let show = VARIANT::from(SW_SHOWNORMAL.0);
    unsafe { explorer.ShellExecute(&BSTR::from(program), &text(line), &text(folder), &nothing, &show) }
}
fn alone(program: &str, line: &[u16], folder: &HSTRING) -> Result<()> {
    let quoted = format!("\"{program}\" ");
    let mut line: Vec<u16> = quoted.encode_utf16().chain(line.iter().copied()).chain([0]).collect();
    let (how, mut made) =
        (STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() }, PROCESS_INFORMATION::default());
    unsafe {
        let line = Some(PWSTR(line.as_mut_ptr()));
        CreateProcessW(
            &HSTRING::from(program),
            line,
            None,
            None,
            false,
            Default::default(),
            None,
            folder,
            &how,
            &mut made,
        )?;
        _ = CloseHandle(made.hThread);
        _ = CloseHandle(made.hProcess);
    }
    Ok(())
}
