//! Win32 API を直接使ったトレイアイコンの実装。
//!
//! 表示しないウィンドウを 1 つ作り、トレイアイコンからの通知と
//! 右クリックメニューのコマンドをそのウィンドウプロシージャで受け取る。
//!
//! Explorer が再起動するとトレイアイコンは消えてしまうので、
//! 再起動時にブロードキャストされる `TaskbarCreated` を受けてアイコンを追加し直す。
//! このメッセージはメッセージ専用ウィンドウには届かないため、
//! 表示しないトップレベルウィンドウを使っている。

use std::sync::atomic::{AtomicU32, Ordering};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                AppendMenuW, ChangeWindowMessageFilterEx, CreatePopupMenu, DefWindowProcW,
                DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
                IDI_APPLICATION, LoadIconW, MF_STRING, MSG, MSGFLT_ALLOW, PostMessageW,
                PostQuitMessage, RegisterWindowMessageW, SetForegroundWindow, TPM_BOTTOMALIGN,
                TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_APP, WM_COMMAND, WM_DESTROY,
                WM_NULL, WM_RBUTTONUP,
            },
        },
    },
    core::{Error, PCWSTR, Result, w},
};

use crate::window;

const CLASS_NAME: PCWSTR = w!("ohk_tray");
const TOOLTIP: &str = "ohk";

/// トレイアイコンからの通知を受け取るメッセージ
const WM_TRAY: u32 = WM_APP + 1;
/// トレイアイコンの ID（このアプリでは 1 つしか出さない）
const TRAY_ID: u32 = 1;
/// メニュー項目「Exit」のコマンド ID
const ID_EXIT: usize = 1;

/// Explorer の起動（再起動）時にブロードキャストされる `TaskbarCreated` のメッセージ ID。
/// 実行時に登録して決まる値なので定数にできない。0 は未登録。
static WM_TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

pub fn run() -> Result<()> {
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    if taskbar_created == 0 {
        return Err(Error::from_thread());
    }
    WM_TASKBAR_CREATED.store(taskbar_created, Ordering::Relaxed);

    let hwnd = window::create_hidden(CLASS_NAME, Some(window_proc))?;

    // 管理者権限で動いているときも、Explorer からの TaskbarCreated を受け取れるようにする
    // https://learn.microsoft.com/en-us/windows/win32/shell/taskbar#taskbar-creation-notification
    if let Err(e) =
        unsafe { ChangeWindowMessageFilterEx(hwnd, taskbar_created, MSGFLT_ALLOW, None) }
    {
        log::warn!("failed to allow TaskbarCreated message: {e}");
    }

    // ログオン直後などで Explorer の準備ができていないと失敗する。
    // その場合も TaskbarCreated を受け取った時点で追加されるので、続行する
    if let Err(e) = add_tray_icon(hwnd) {
        log::warn!("failed to add tray icon, waiting for the taskbar: {e}");
    }

    message_loop()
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
        _ if msg != 0 && msg == WM_TASKBAR_CREATED.load(Ordering::Relaxed) => {
            log::info!("taskbar created, adding tray icon again");
            add_tray_icon(hwnd)
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    };

    if let Err(e) = result {
        log::error!("failed to handle window message {msg:#x}: {e}");
    }
    LRESULT(0)
}
