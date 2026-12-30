//! Native Windows Shell context menus for the shortcuts on Start's rail.
use windows::core::*;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Show the shell's own menu for a path or a `shell:` name at the pointer. Runs on a worker thread.
pub fn context_menu(target: String) {
    crate::util::thread("shell-menu", move || unsafe {
        CoUninitialize();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = show(&target);
    });
}

unsafe fn show(target: &str) -> Result<()> {
    unsafe {
        let desktop: IShellFolder = SHGetDesktopFolder()?;
        let name = HSTRING::from(target);
        let mut pidl: *mut ITEMIDLIST = core::ptr::null_mut();
        desktop.ParseDisplayName(HWND::default(), None, PCWSTR(name.as_ptr()), None, &mut pidl, core::ptr::null_mut())?;
        let menu: IContextMenu = desktop.GetUIObjectOf(HWND::default(), &[pidl as *const ITEMIDLIST], None)?;
        let hmenu = CreatePopupMenu()?;
        let _ = menu.QueryContextMenu(hmenu, 0, 1, 0x7fff, CMF_NORMAL | CMF_EXPLORE);
        let mut at = POINT::default();
        GetCursorPos(&mut at)?;
        let flags = (TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NOANIMATION).0;
        let cmd = TrackPopupMenuEx(hmenu, flags, at.x, at.y, HWND::default(), None).0;
        if cmd != 0 {
            let info = CMINVOKECOMMANDINFOEX {
                cbSize: core::mem::size_of::<CMINVOKECOMMANDINFOEX>() as u32,
                hwnd: HWND::default(),
                lpVerb: PCSTR((cmd as usize - 1) as *const u8),
                nShow: 1,
                ptInvoke: at,
                ..Default::default()
            };
            let _ = menu.InvokeCommand(&info as *const CMINVOKECOMMANDINFOEX as *const CMINVOKECOMMANDINFO);
        }
        let _ = DestroyMenu(hmenu);
        CoTaskMemFree(Some(pidl as *const core::ffi::c_void));
        Ok(())
    }
}
