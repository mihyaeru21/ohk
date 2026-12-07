//! フォーカス中のウィンドウの IME をオン / オフする。
//!
//! 他プロセスのウィンドウに対しては `ImmSetOpenStatus` や TSF が使えないため、
//! 対象ウィンドウの既定 IME ウィンドウに `WM_IME_CONTROL` / `IMC_SETOPENSTATUS` を送る。
//!
//! キーボードフックのコールバック内で他プロセスへ同期的にメッセージを送ると、
//! 相手が固まっていたときにフックのタイムアウトを超え、Windows にフックを外されてしまう。
//! そのためフックからは [`request_open_status`] で依頼を投げるだけにして、
//! 実際の切り替えはメッセージループ側（このモジュールのウィンドウプロシージャ）で行う。

use std::cell::Cell;
use windows::{
    Win32::{
        Foundation::{E_FAIL, HWND, LPARAM, LRESULT, WPARAM},
        UI::{
            Input::Ime::{IMC_SETOPENSTATUS, ImmGetDefaultIMEWnd},
            WindowsAndMessaging::{
                DefWindowProcW, GUITHREADINFO, GetForegroundWindow, GetGUIThreadInfo,
                GetWindowThreadProcessId, PostMessageW, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
                WM_APP, WM_IME_CONTROL,
            },
        },
    },
    core::{Error, Result, w},
};

use crate::message_window;

/// IME の切り替え依頼。wparam が 0 ならオフ、それ以外ならオン。
const WM_SET_IME_OPEN: u32 = WM_APP + 1;
/// 対象ウィンドウが応答しないときに待つ最大時間
const SEND_TIMEOUT_MS: u32 = 100;

thread_local! {
    static WINDOW: Cell<Option<HWND>> = const { Cell::new(None) };
}

/// 依頼を受け取るウィンドウを作る。
///
/// [`request_open_status`] を呼ぶスレッド（= キーボードフックを登録し、
/// メッセージループを回すスレッド）で、フックを登録する前に呼ぶこと。
pub fn init() -> Result<()> {
    let hwnd = message_window::create(w!("ohk_ime"), Some(window_proc))?;
    WINDOW.set(Some(hwnd));
    Ok(())
}

/// フォーカス中のウィンドウの IME をオン / オフするよう依頼する。すぐに戻る。
pub fn request_open_status(open: bool) {
    let Some(hwnd) = WINDOW.get() else {
        log::error!("ime::init() has not been called");
        return;
    };
    if let Err(e) = unsafe {
        PostMessageW(
            Some(hwnd),
            WM_SET_IME_OPEN,
            WPARAM(open as usize),
            LPARAM(0),
        )
    } {
        log::error!("failed to post IME request: {e}");
    }
}

fn focused_window() -> Result<HWND> {
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.is_invalid() {
            return Err(Error::new(E_FAIL, "no foreground window"));
        }

        // トップレベルウィンドウ内の子ウィンドウ（エディタ部分など）がフォーカスを持っていることがある
        let thread_id = GetWindowThreadProcessId(foreground, None);
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        GetGUIThreadInfo(thread_id, &mut info)?;

        Ok(if info.hwndFocus.is_invalid() {
            foreground
        } else {
            info.hwndFocus
        })
    }
}

fn set_open_status(open: bool) -> Result<()> {
    let target = focused_window()?;

    let ime_window = unsafe { ImmGetDefaultIMEWnd(target) };
    if ime_window.is_invalid() {
        return Err(Error::new(E_FAIL, "focused window has no IME window"));
    }

    let ret = unsafe {
        SendMessageTimeoutW(
            ime_window,
            WM_IME_CONTROL,
            WPARAM(IMC_SETOPENSTATUS as usize),
            LPARAM(open as isize),
            SMTO_ABORTIFHUNG,
            SEND_TIMEOUT_MS,
            None,
        )
    };
    if ret.0 == 0 {
        return Err(Error::from_thread());
    }

    log::info!("set IME open status to {open} (target: {target:?})");
    Ok(())
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_SET_IME_OPEN => {
            let open = wparam.0 != 0;
            if let Err(e) = set_open_status(open) {
                log::warn!("failed to set IME open status to {open}: {e}");
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
