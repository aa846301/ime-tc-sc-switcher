//! 切換微軟注音的簡體輸出，並讓目前視窗的輸入法重新載入設定。

use std::ptr::null_mut;
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, GetKeyboardLayoutList, HKL, KLF_NOTELLSHELL, LoadKeyboardLayoutW,
    UnloadKeyboardLayout,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GUITHREADINFO, GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, PostMessageW,
    WM_INPUTLANGCHANGEREQUEST,
};
use windows_sys::w;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};

const PATH: &str = r"SOFTWARE\Microsoft\IME\15.0\IMETC";
const VALUE: &str = "Enable Simplified Chinese Output";
const ZH_TW: u16 = 0x0404;
const EN_US: u16 = 0x0409;

/// 切換輸出設定，回傳切換後是否為簡體；呼叫 [`reload`] 後才會在目前視窗生效。
pub fn toggle() -> Result<bool, String> {
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(PATH, KEY_READ | KEY_WRITE)
        .map_err(|e| format!("找不到輸入法登錄檔設定：{PATH}\n\n{e}"))?;
    let current: String =
        key.get_value(VALUE).map_err(|e| format!("讀不到「{VALUE}」：\n\n{e}"))?;
    let simplified =
        !parse(&current).ok_or_else(|| format!("登錄檔數值無法辨識：{current}"))?;
    key.set_value(VALUE, &if simplified { "0x00000001" } else { "0x00000000" })
        .map_err(|e| format!("寫入輸入法設定失敗：{e}"))?;
    Ok(simplified)
}

fn parse(value: &str) -> Option<bool> {
    let value = value.trim().to_ascii_lowercase();
    match u32::from_str_radix(value.strip_prefix("0x").unwrap_or(&value), 16) {
        Ok(0) => Some(false),
        Ok(1) => Some(true),
        _ => None,
    }
}

fn language(layout: HKL) -> u16 {
    layout as usize as u16
}

/// 請目前視窗切到另一個鍵盤再切回來，輸入法重新啟用時會讀取新設定。不改變焦點。
pub fn reload() {
    // SAFETY: 都是以值傳遞或指向本函式區域變數的 Win32 呼叫。
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return;
        }
        let mut thread = GetWindowThreadProcessId(window, null_mut());
        let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        // 有些程式的輸入框和外框屬於不同執行緒。
        let mut target = window;
        if GetGUIThreadInfo(0, &mut info) != 0 && !info.hwndFocus.is_null() {
            target = info.hwndFocus;
            thread = GetWindowThreadProcessId(target, null_mut());
        }
        let original = GetKeyboardLayout(thread);
        // 沒在用中文輸入法的視窗，下次切回中文時自然會讀到新設定。
        if language(original) != ZH_TW {
            return;
        }
        let mut layouts: [HKL; 32] = [null_mut(); 32];
        let count = GetKeyboardLayoutList(layouts.len() as i32, layouts.as_mut_ptr()).max(0);
        let installed = &layouts[..count as usize];
        let other = (installed.iter().find(|&&l| language(l) == EN_US))
            .or_else(|| installed.iter().find(|&&l| language(l) != ZH_TW))
            .copied();
        let temporary = other.is_none();
        let other = other.unwrap_or_else(|| LoadKeyboardLayoutW(w!("00000409"), KLF_NOTELLSHELL));
        if other.is_null() {
            return;
        }
        // 確認真的切過去才切回來；連續送出會讓輸入法留在英文模式。
        switch(target, thread, other);
        sleep(Duration::from_millis(30));
        if !switch(target, thread, original) {
            switch(target, thread, original);
        }
        if temporary {
            UnloadKeyboardLayout(other);
        }
    }
}

/// 要求 `window` 改用 `layout`，等到生效為止；逾時回傳 `false`。
fn switch(window: HWND, thread: u32, layout: HKL) -> bool {
    // SAFETY: 視窗已關閉時 PostMessageW 只會失敗。
    unsafe {
        if PostMessageW(window, WM_INPUTLANGCHANGEREQUEST, 0, layout as isize) == 0 {
            return false;
        }
        let deadline = Instant::now() + Duration::from_millis(400);
        while Instant::now() < deadline {
            if language(GetKeyboardLayout(thread)) == language(layout) {
                return true;
            }
            sleep(Duration::from_millis(5));
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn reads_registry_text() {
        for (text, expected) in
            [("0x00000000", Some(false)), (" 0X00000001 ", Some(true)), ("1", Some(true)), ("2", None), ("", None)]
        {
            assert_eq!(parse(text), expected, "{text}");
        }
    }
}
