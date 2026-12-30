//! 熱鍵的解析與顯示，格式如 `Ctrl+Shift+F`。

use std::fmt;

pub const MOD_ALT: u32 = 0x1;
pub const MOD_CTRL: u32 = 0x2;
pub const MOD_SHIFT: u32 = 0x4;
pub const MOD_WIN: u32 = 0x8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hotkey {
    pub mods: u32,
    pub vk: u32,
}

/// 按鍵名稱；同一個鍵的第一個名稱用於顯示，其餘是解析時可接受的別名。
const KEYS: &[(&str, u32)] = &[
    ("Backspace", 0x08),
    ("Back", 0x08),
    ("Tab", 0x09),
    ("Enter", 0x0D),
    ("Return", 0x0D),
    ("Pause", 0x13),
    ("CapsLock", 0x14),
    ("Esc", 0x1B),
    ("Escape", 0x1B),
    ("Space", 0x20),
    ("Spacebar", 0x20),
    ("PageUp", 0x21),
    ("PgUp", 0x21),
    ("PageDown", 0x22),
    ("PgDn", 0x22),
    ("End", 0x23),
    ("Home", 0x24),
    ("Left", 0x25),
    ("Up", 0x26),
    ("Right", 0x27),
    ("Down", 0x28),
    ("Insert", 0x2D),
    ("Ins", 0x2D),
    ("Delete", 0x2E),
    ("Del", 0x2E),
    ("WinLeft", 0x5B),
    ("WinRight", 0x5C),
    ("Apps", 0x5D),
    ("NumLock", 0x90),
    ("ScrollLock", 0x91),
    (";", 0xBA),
    ("=", 0xBB),
    (",", 0xBC),
    ("-", 0xBD),
    (".", 0xBE),
    ("/", 0xBF),
    ("`", 0xC0),
    ("[", 0xDB),
    ("\\", 0xDC),
    ("]", 0xDD),
    ("'", 0xDE),
];

impl Hotkey {
    pub fn parse(text: &str) -> Result<Hotkey, String> {
        let (mut mods, mut vk) = (0, None);
        for part in text.split('+').map(str::trim) {
            if part.is_empty() {
                return Err("格式必須像 Ctrl+Shift+F".into());
            }
            let modifier = match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => MOD_CTRL,
                "shift" => MOD_SHIFT,
                "alt" => MOD_ALT,
                "win" | "windows" | "meta" => MOD_WIN,
                _ => {
                    if vk.replace(parse_key(part)?).is_some() {
                        return Err("只能設定一個按鍵".into());
                    }
                    continue;
                }
            };
            if mods & modifier != 0 {
                return Err(format!("{part} 重複"));
            }
            mods |= modifier;
        }
        let vk = vk.ok_or("缺少按鍵")?;
        Ok(Hotkey { mods, vk })
    }

    /// 錄製時的檢查：一般按鍵單獨（或只搭 Shift）當全域熱鍵會讓人無法打字。
    pub fn is_safe_global(self) -> bool {
        self.mods & (MOD_CTRL | MOD_ALT | MOD_WIN) != 0 || (0x70..=0x87).contains(&self.vk)
    }
}

fn parse_key(text: &str) -> Result<u32, String> {
    let lower = text.to_ascii_lowercase();
    if let [c] = lower.as_bytes()
        && c.is_ascii_alphanumeric()
    {
        return Ok(u32::from(c.to_ascii_uppercase()));
    }
    if let Some(n) = lower.strip_prefix('f').and_then(|n| n.parse::<u32>().ok())
        && (1..=24).contains(&n)
    {
        return Ok(0x6F + n);
    }
    if let Some(n) = lower.strip_prefix("0x").and_then(|n| u32::from_str_radix(n, 16).ok())
        && (1..=0xFE).contains(&n)
    {
        return Ok(n);
    }
    KEYS.iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(text))
        .map(|&(_, vk)| vk)
        .ok_or_else(|| format!("不支援按鍵：{text}"))
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (bit, name) in
            [(MOD_CTRL, "Ctrl"), (MOD_SHIFT, "Shift"), (MOD_ALT, "Alt"), (MOD_WIN, "Win")]
        {
            if self.mods & bit != 0 {
                write!(f, "{name}+")?;
            }
        }
        match self.vk {
            vk @ (0x30..=0x39 | 0x41..=0x5A) => write!(f, "{}", vk as u8 as char),
            vk @ 0x70..=0x87 => write!(f, "F{}", vk - 0x6F),
            vk => match KEYS.iter().find(|&&(_, key)| key == vk) {
                Some((name, _)) => f.write_str(name),
                None => write!(f, "0x{vk:02X}"),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_defaults() {
        let key = Hotkey::parse("Ctrl+Shift+Alt+X").unwrap();
        assert_eq!(key, Hotkey { mods: MOD_CTRL | MOD_SHIFT | MOD_ALT, vk: u32::from(b'X') });
        assert_eq!(Hotkey::parse("shift + alt + f").unwrap().to_string(), "Shift+Alt+F");
    }

    #[test]
    fn rejects_bad_input() {
        for text in ["", "Ctrl+Shift", "Ctrl+", "A+B", "Ctrl+Ctrl+A", "F25", "0x00", "Ctrl+Nope"] {
            assert!(Hotkey::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn every_key_round_trips() {
        for vk in 1..=0xFE {
            let key = Hotkey { mods: MOD_CTRL | MOD_WIN, vk };
            assert_eq!(Hotkey::parse(&key.to_string()), Ok(key));
        }
    }

    #[test]
    fn plain_typing_keys_are_not_global_hotkeys() {
        for (text, ok) in [("A", false), ("Shift+A", false), ("Esc", false), ("F9", true), ("Alt+A", true)] {
            assert_eq!(Hotkey::parse(text).unwrap().is_safe_global(), ok, "{text}");
        }
    }
}
