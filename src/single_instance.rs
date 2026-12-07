//! 多重起動の防止。
//!
//! 名前付きミューテックスを作り、すでに存在していれば別の ohk が動いているとみなす。
//! キーボードフックはログオンセッションごとなので、`Local\` 名前空間（セッション単位）を使う。

use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE},
        System::Threading::CreateMutexW,
    },
    core::{Result, w},
};

/// 生きている間、このプロセスが唯一の ohk であることを示す。
/// プロセスが終了すればミューテックスは OS が片付けるので、drop しなくても問題ない。
pub struct SingleInstance(HANDLE);

impl SingleInstance {
    /// すでに別の ohk が動いていれば `None` を返す。
    pub fn acquire() -> Result<Option<Self>> {
        unsafe {
            let handle = CreateMutexW(None, false, w!("Local\\mihyaeru21.ohk.single-instance"))?;
            // 既存のミューテックスを開いた場合も成功扱いになり、GetLastError で区別する
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                return Ok(None);
            }
            Ok(Some(Self(handle)))
        }
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
