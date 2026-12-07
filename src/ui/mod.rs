//! UI 層。
//!
//! 外部に公開するのは [`run`] と [`notify_already_running`] だけにしてある。
//! GUI フレームワークを導入したくなったら、このモジュールの中身を差し替える。
//!
//! # 差し替えるときの制約
//! [`run`] は、呼び出したスレッドでメッセージループを回し、
//! ユーザーが終了を選ぶまで戻ってはならない。
//! 低レベルキーボードフック（`crate::hook`）は、登録したスレッドで
//! メッセージループが回っていないと呼ばれないため。

mod tray;

use windows::{
    Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MessageBoxW},
    core::w,
};

/// トレイ常駐の UI を起動し、終了が選ばれるまでメッセージループを回す。
pub fn run() -> windows::core::Result<()> {
    tray::run()
}

/// すでに ohk が起動していることをユーザーに知らせる。
pub fn notify_already_running() {
    unsafe {
        MessageBoxW(
            None,
            w!("ohk is already running."),
            w!("ohk"),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}
