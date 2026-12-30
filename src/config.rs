//! `config.json`：與執行檔放在同一個資料夾。

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};

use crate::hotkey::Hotkey;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct File {
    toggle_hotkey: String,
    notification_hotkey: String,
    show_notification: bool,
}

impl Default for File {
    fn default() -> File {
        File {
            toggle_hotkey: "Shift+Alt+F".into(),
            notification_hotkey: "Ctrl+Shift+Alt+X".into(),
            show_notification: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub toggle: Hotkey,
    pub notification: Hotkey,
    pub show_notification: bool,
}

impl Config {
    fn parse(text: &str) -> Result<Config, String> {
        // 記事本可能存成帶 BOM 的 UTF-8。
        let file: File = serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("JSON 格式錯誤：{e}"))?;
        Config::from_file(&file)
    }

    fn from_file(file: &File) -> Result<Config, String> {
        let toggle = Hotkey::parse(&file.toggle_hotkey)
            .map_err(|e| format!("toggle_hotkey 無效：{}\n{e}", file.toggle_hotkey))?;
        let notification = Hotkey::parse(&file.notification_hotkey)
            .map_err(|e| format!("notification_hotkey 無效：{}\n{e}", file.notification_hotkey))?;
        if toggle == notification {
            return Err("兩組熱鍵不能相同。".into());
        }
        Ok(Config { toggle, notification, show_notification: file.show_notification })
    }

    /// 讀取設定；檔案不存在時建立預設檔，並回傳 `true` 表示第一次啟動。
    pub fn load(path: &Path) -> Result<(Config, bool), String> {
        match fs::read_to_string(path) {
            Ok(text) => Ok((Config::parse(&text)?, false)),
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let config = Config::from_file(&File::default())?;
                config.save(path).map_err(|e| format!("無法建立設定檔：{e}"))?;
                Ok((config, true))
            }
            Err(e) => Err(e.to_string()),
        }
    }

    /// 先寫暫存檔再取代，中途失敗不會弄壞原本的設定。
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let file = File {
            toggle_hotkey: self.toggle.to_string(),
            notification_hotkey: self.notification.to_string(),
            show_notification: self.show_notification,
        };
        let temp = path.with_extension("json.tmp");
        fs::write(&temp, serde_json::to_string_pretty(&file)? + "\n")?;
        fs::rename(&temp, path).inspect_err(|_| drop(fs::remove_file(&temp)))
    }
}

pub fn path() -> io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name("config.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_old_format() {
        let text = "\u{feff}{\"toggle_hotkey\":\"Ctrl+F9\",\"notification_hotkey\":\"Alt+1\",\"show_notification\":false}";
        let config = Config::parse(text).unwrap();
        assert_eq!(config.toggle.to_string(), "Ctrl+F9");
        assert!(!config.show_notification);
        assert!(Config::parse("{}").unwrap().show_notification);
    }

    #[test]
    fn rejects_equal_hotkeys_and_bad_json() {
        assert!(Config::parse("{\"toggle_hotkey\":\"Ctrl+Shift+Alt+X\"}").is_err());
        assert!(Config::parse("{").is_err());
    }

    #[test]
    fn first_start_creates_the_file_and_saves_replace_it() {
        let dir = std::env::temp_dir().join(format!("ime-switcher-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        let (mut config, first) = Config::load(&path).unwrap();
        assert!(first);
        config.show_notification = false;
        config.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), (config, false));
        fs::remove_dir_all(&dir).unwrap();
    }
}
