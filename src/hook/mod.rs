mod key_event;
mod keys;
mod mapping;
mod state;

use key_event::KeyEvent;
use state::State;
use windows::{
    Win32::{
        Foundation::{LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{
                INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
                SendInput, VIRTUAL_KEY,
            },
            WindowsAndMessaging::{
                CallNextHookEx, HHOOK, KBDLLHOOKSTRUCT, SetWindowsHookExW, UnhookWindowsHookEx,
                WH_KEYBOARD_LL,
            },
        },
    },
    core::{PCWSTR, Result},
};

// 全体的には以下を参考にして作った
// http://steavevaivai.hatenablog.com/entry/2018/07/24/220350

static mut H_HOOK: HHOOK = HHOOK(std::ptr::null_mut());
static mut STATE: State = State {
    last_event: None,
    sending_same_key: false,
    ohk_meta_pressed: false,
    left_ctrl_pressed: false,
    right_ctrl_pressed: false,
};

// SetWindowsHookExW については以下を参照
// https://docs.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowshookexw
//
// 低レベルキーボードフックは、登録したスレッドでメッセージループが回っている間だけ呼ばれる。
pub fn register_hook() -> Result<()> {
    unsafe {
        let instance = GetModuleHandleW(PCWSTR::null())?;
        H_HOOK = SetWindowsHookExW(WH_KEYBOARD_LL, Some(handler), Some(instance.into()), 0)?;
    }
    Ok(())
}

// UnhookWindowsHookEx
// https://docs.microsoft.com/ja-jp/windows/win32/api/winuser/nf-winuser-unhookwindowshookex
pub fn unregister_hook() -> Result<()> {
    unsafe {
        let h_hook = H_HOOK;
        if !h_hook.is_invalid() {
            UnhookWindowsHookEx(h_hook)?;
            H_HOOK = HHOOK::default();
        }
    }
    Ok(())
}

// INPUT については以下を参照
// https://docs.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-input
// https://docs.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-keybdinput
fn create_input(code: u16, is_up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(code),
                dwFlags: if is_up {
                    KEYEVENTF_KEYUP
                } else {
                    KEYBD_EVENT_FLAGS(0)
                },
                ..Default::default()
            },
        },
    }
}

// SendInput については以下を参照
// https://docs.microsoft.com/ja-jp/windows/win32/api/winuser/nf-winuser-sendinput
fn send_inputs(inputs: &[INPUT]) {
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        log::warn!(
            "SendInput sent only {} of {} inputs: {}",
            sent,
            inputs.len(),
            windows::core::Error::from_thread()
        );
    }
}

// この関数のインタフェースについては以下を参照
// https://docs.microsoft.com/ja-jp/windows/win32/api/winuser/nc-winuser-hookproc
// https://docs.microsoft.com/ja-jp/windows/win32/api/winuser/ns-winuser-kbdllhookstruct
unsafe extern "system" fn handler(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        // code が負のときは何もせず次のフックに渡す決まりになっている
        // https://learn.microsoft.com/ja-jp/windows/win32/winmsg/lowlevelkeyboardproc
        if code >= 0
            && let Some(result) = handle_key_event(*(lp.0 as *const KBDLLHOOKSTRUCT))
        {
            return result;
        }

        CallNextHookEx(Some(H_HOOK), code, wp, lp)
    }
}

/// キーイベントを処理する。イベントを握りつぶす場合は handler の戻り値を返す。
unsafe fn handle_key_event(raw: KBDLLHOOKSTRUCT) -> Option<LRESULT> {
    const SUPPRESS: Option<LRESULT> = Some(LRESULT(-1));

    let event = KeyEvent::new(raw);

    // 単一キーを別のキーにマッピングする挙動
    // このときだけは injected なイベントはスルーする
    if !event.is_injected()
        && let Some(mapped_code) = mapping::map_simply(event.vk_code())
    {
        send_inputs(&[create_input(mapped_code, event.is_up())]);
        return SUPPRESS;
    }

    // static mut への参照を直接作らないよう、生ポインタ経由でアクセスする
    let global_state = &raw mut STATE;

    unsafe {
        if !(*global_state).sending_same_key {
            let state = (*global_state).as_mapping_state(&event);

            if let Some(mapped_code) = mapping::map(event.vk_code(), &state) {
                send_inputs(&[create_input(mapped_code, event.is_up())]);
                return SUPPRESS;
            }

            // up に合わせた挙動
            if event.is_up()
                && let Some(actions) = mapping::map_on_up(event.vk_code(), &state)
            {
                let mut inputs = Vec::new();
                let mut sends_same_key = false;
                let mut ime_open = None;
                for action in &actions {
                    match *action {
                        mapping::Action::Key(code, ref ud) => {
                            inputs.push(create_input(code, *ud == mapping::UD::Up));
                            sends_same_key |= code == event.vk_code();
                        }
                        mapping::Action::SetIme(open) => ime_open = Some(open),
                    }
                }

                if sends_same_key {
                    (*global_state).sending_same_key = true;
                    send_inputs(&inputs);
                    (*global_state).sending_same_key = false;
                } else {
                    send_inputs(&inputs);
                }

                // IME の切り替えはメッセージループ側で行われるので、必ず上のキー送信の後になる
                if let Some(open) = ime_open {
                    crate::ime::request_open_status(open);
                }
                return SUPPRESS;
            }
        }

        log::info!("{:?}", event);

        (*global_state).update(event);
    }

    None
}
