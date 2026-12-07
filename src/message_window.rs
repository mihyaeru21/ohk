//! メッセージ専用ウィンドウを作るヘルパー。
//!
//! 画面には出ず、自スレッドのメッセージループ経由でメッセージを受け取るためだけのウィンドウ。

use windows::{
    Win32::{
        Foundation::HWND,
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, HWND_MESSAGE, RegisterClassW, WINDOW_EX_STYLE, WINDOW_STYLE,
            WNDCLASSW, WNDPROC,
        },
    },
    core::{Error, PCWSTR, Result},
};

/// `class_name` でウィンドウクラスを登録し、メッセージ専用ウィンドウを作る。
///
/// 作ったウィンドウは呼び出したスレッドに属するので、
/// そのスレッドでメッセージループを回す必要がある。
pub fn create(class_name: PCWSTR, window_proc: WNDPROC) -> Result<HWND> {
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
            WINDOW_EX_STYLE(0),
            class_name,
            class_name,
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
