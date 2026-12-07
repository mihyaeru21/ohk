//! Win32 API を直接使ったトレイアイコンの実装。
//!
//! メッセージ専用ウィンドウを 1 つ作り、トレイアイコンからの通知と
//! 右クリックメニューのコマンドをそのウィンドウプロシージャで受け取る。

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
                DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, HWND_MESSAGE,
                IDI_APPLICATION, LoadIconW, MF_STRING, MSG, PostMessageW, PostQuitMessage,
                RegisterClassW, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_RIGHTBUTTON,
                TrackPopupMenu, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP,
                WM_COMMAND, WM_DESTROY, WM_NULL, WM_RBUTTONUP, WNDCLASSW,
            },
        },
    },
    core::{Error, PCWSTR, Result, w},
};

const CLASS_NAME: PCWSTR = w!("ohk_tray");
const TOOLTIP: &str = "ohk";

/// トレイアイコンからの通知を受け取るメッセージ
const WM_TRAY: u32 = WM_APP + 1;
/// トレイアイコンの ID（このアプリでは 1 つしか出さない）
const TRAY_ID: u32 = 1;
/// メニュー項目「Exit」のコマンド ID
const ID_EXIT: usize = 1;

pub fn run() -> Result<()> {
    let hwnd = create_window()?;

    if let Err(e) = add_tray_icon(hwnd) {
        unsafe { DestroyWindow(hwnd)? };
        return Err(e);
    }

    message_loop()
}

fn create_window() -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(PCWSTR::null())?;

        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            lpszClassName: CLASS_NAME,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(Error::from_thread());
        }

        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS_NAME,
            w!("ohk"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance.into()),
            None,
        )
    }
}

fn notify_icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        ..Default::default()
    }
}

fn add_tray_icon(hwnd: HWND) -> Result<()> {
    let mut data = notify_icon_data(hwnd);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    data.uCallbackMessage = WM_TRAY;
    data.hIcon = unsafe { LoadIconW(None, IDI_APPLICATION)? }; // TODO: original icon
    for (dst, src) in data.szTip.iter_mut().zip(TOOLTIP.encode_utf16()) {
        *dst = src;
    }

    unsafe { Shell_NotifyIconW(NIM_ADD, &data).ok() }
}

fn remove_tray_icon(hwnd: HWND) -> Result<()> {
    let data = notify_icon_data(hwnd);
    unsafe { Shell_NotifyIconW(NIM_DELETE, &data).ok() }
}

fn show_menu(hwnd: HWND) -> Result<()> {
    unsafe {
        let menu = CreatePopupMenu()?;
        let result = (|| {
            AppendMenuW(menu, MF_STRING, ID_EXIT, w!("Exit"))?;

            let mut pos = POINT::default();
            GetCursorPos(&mut pos)?;

            // 前面に出しておかないと、メニューの外をクリックしても閉じない
            // https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-trackpopupmenu#remarks
            let _ = SetForegroundWindow(hwnd);
            let _ = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                pos.x,
                pos.y,
                None,
                hwnd,
                None,
            );
            PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0))
        })();
        DestroyMenu(menu)?;
        result
    }
}

fn message_loop() -> Result<()> {
    let mut msg = MSG::default();
    loop {
        match unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 {
            0 => return Ok(()), // WM_QUIT
            -1 => return Err(Error::from_thread()),
            _ => unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            },
        }
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let result = match msg {
        WM_TRAY if lparam.0 as u32 == WM_RBUTTONUP => show_menu(hwnd),
        WM_COMMAND if wparam.0 & 0xffff == ID_EXIT => unsafe { DestroyWindow(hwnd) },
        WM_DESTROY => {
            let result = remove_tray_icon(hwnd);
            unsafe { PostQuitMessage(0) };
            result
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    };

    if let Err(e) = result {
        log::error!("failed to handle window message {msg:#x}: {e}");
    }
    LRESULT(0)
}
