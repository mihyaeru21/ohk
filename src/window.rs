//! 画面に表示しないウィンドウを作るヘルパー。
//!
//! どちらのウィンドウも、作ったスレッドのメッセージループ経由でメッセージを受け取るので、
//! そのスレッドでメッセージループを回す必要がある。

use windows::{
    Win32::{
        Foundation::HWND,
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, HWND_MESSAGE, RegisterClassW, WINDOW_EX_STYLE, WINDOW_STYLE,
            WNDCLASSW, WNDPROC, WS_EX_TOOLWINDOW, WS_POPUP,
        },
    },
    core::{Error, PCWSTR, Result},
};

/// メッセージ専用ウィンドウを作る。
///
/// 自分宛てのメッセージを受け取るだけならこちらで十分。
/// ただしブロードキャストされるメッセージは受け取れない。
pub fn create_message_only(class_name: PCWSTR, window_proc: WNDPROC) -> Result<HWND> {
    create(
        class_name,
        window_proc,
        WINDOW_EX_STYLE(0),
        WINDOW_STYLE(0),
        Some(HWND_MESSAGE),
    )
}

/// 表示しないトップレベルウィンドウを作る。
///
/// `TaskbarCreated` のようにトップレベルウィンドウへブロードキャストされる
/// メッセージを受け取りたいときに使う。
pub fn create_hidden(class_name: PCWSTR, window_proc: WNDPROC) -> Result<HWND> {
    // WS_VISIBLE を付けないので表示されない。WS_EX_TOOLWINDOW で Alt+Tab などにも出さない
    create(class_name, window_proc, WS_EX_TOOLWINDOW, WS_POPUP, None)
}

fn create(
    class_name: PCWSTR,
    window_proc: WNDPROC,
    ex_style: WINDOW_EX_STYLE,
    style: WINDOW_STYLE,
    parent: Option<HWND>,
) -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(PCWSTR::null())?;

        let class = WNDCLASSW {
            lpfnWndProc: window_proc,
            hInstance: instance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(Error::from_thread());
        }

        CreateWindowExW(
            ex_style,
            class_name,
            class_name,
            style,
            0,
            0,
            0,
            0,
            parent,
            None,
            Some(instance.into()),
            None,
        )
    }
}
