//! 開機自動啟動：目前使用者的 Run 登錄機碼。

use std::io;

use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_WRITE};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// 使用者在工作管理員停用的項目記在這裡，第一個位元組為奇數表示停用。
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NAME: &str = "ime-tc-sc-switcher";

fn command() -> io::Result<String> {
    Ok(format!("\"{}\"", std::env::current_exe()?.display()))
}

pub fn is_enabled() -> bool {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let registered = (user.open_subkey(RUN))
        .and_then(|key| key.get_value::<String, _>(NAME))
        .is_ok_and(|value| command().is_ok_and(|command| value.eq_ignore_ascii_case(&command)));
    let blocked = (user.open_subkey(APPROVED))
        .and_then(|key| key.get_raw_value(NAME))
        .is_ok_and(|value| value.bytes.first().is_some_and(|flag| flag & 1 == 1));
    registered && !blocked
}

pub fn set_enabled(enabled: bool) -> io::Result<()> {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let (run, _) = user.create_subkey(RUN)?;
    if enabled {
        run.set_value(NAME, &command()?)?;
    } else {
        ignore_missing(run.delete_value(NAME))?;
    }
    // 清掉工作管理員留下的停用記號，讓開關的狀態與實際一致。
    match user.open_subkey_with_flags(APPROVED, KEY_WRITE) {
        Ok(key) => ignore_missing(key.delete_value(NAME)),
        Err(e) => ignore_missing(Err(e)),
    }
}

fn ignore_missing(result: io::Result<()>) -> io::Result<()> {
    result.or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
}
