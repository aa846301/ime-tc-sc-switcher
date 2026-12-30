# ime-tc-sc-switcher

Windows 微軟注音的簡繁輸出切換工具，用 Rust 與 [CPUI](https://crates.io/crates/cpui) 撰寫。單一 exe，不需要安裝其他東西。

![1733573535747](https://github.com/user-attachments/assets/aa1d63ae-d569-42f3-9ac3-e475ce3c2bd0)

## 下載

[Releases](https://github.com/aa846301/ime-tc-sc-switcher/releases) 有三種，擇一使用即可；同時執行會搶同一組熱鍵。

| 檔案 | 說明 |
| ---- | ---- |
| `*_setup.exe` | 安裝版，裝給目前使用者，不需要系統管理員權限 |
| `*_portable.zip` | 免安裝版，解壓縮後直接執行 |
| `*_ahk.zip` | 原本的 AutoHotkey 版本，熱鍵固定、沒有設定視窗 |

安裝版裝在 `%LOCALAPPDATA%\Programs\ime-tc-sc-switcher`，可以在 Windows 設定的「應用程式」解除安裝。解除安裝會移除程式、捷徑與開機自動啟動，只留下熱鍵設定 `config.json`，重新安裝後沿用；不需要的話請自行刪除該資料夾。

## 使用方式

| 預設按鍵 | 功能 |
| ---- | ---- |
| Shift+Alt+F | 切換輸出簡體或繁體 |
| Ctrl+Shift+Alt+X | 開啟或關閉切換通知 |

程式啟動後會縮到右下角的系統匣。左鍵點圖示，或右鍵選「設定熱鍵」，即可開啟設定視窗：

- 點一下熱鍵，再按下新的組合鍵；單獨按 `Esc` 取消。
- 顯示切換通知、開機自動啟動可直接開關。

所有變更都會立即生效並儲存，不需要按儲存鍵。

切換時不會改變視窗焦點：程式會請目前視窗的輸入法重新載入設定。以系統管理員身分執行的視窗不接受這個要求，請手動切換一次輸入法。

## 設定檔

`config.json` 與 exe 放在同一個資料夾，第一次啟動時自動建立：

```json
{
  "toggle_hotkey": "Shift+Alt+F",
  "notification_hotkey": "Ctrl+Shift+Alt+X",
  "show_notification": true
}
```

可用 `Ctrl`、`Shift`、`Alt`、`Win` 搭配 A-Z、0-9、F1-F24、方向鍵與常用功能鍵。修飾鍵不分左右，例如 `Shift` 按左邊或右邊都可以；Windows 的全域熱鍵無法只指定其中一邊。直接修改檔案後，重新啟動程式即可套用。

## 編譯

前置條件：Windows、Rust 1.89 以上與 Visual Studio C++ 建置工具。

```powershell
cargo test
cargo build --release
```

產生的檔案在 `target/release/ime-tc-sc-switcher.exe`。

## 打包與發布

打包另外需要 PowerShell 7、[Inno Setup 6](https://jrsoftware.org/isinfo.php) 與 AutoHotkey v2（含 Ahk2Exe）：

```powershell
pwsh packaging/build.ps1
```

三種版本會放在 `target/dist`。GitHub Actions 執行的是同一支腳本，本機跑得過再推上去：

1. 跑完[完整實測](tests/e2e/README.md)。
2. 修改 `Cargo.toml` 的 `version`，在本機打包一次。
3. 推送後，可以先在 GitHub 的 Actions 頁面手動執行；這樣只打包，不發布。
4. 推送同版本的標籤，例如 `v2.0.0`，就會自動發布。下載頁的檔案說明在 `packaging/release-notes.md`。標籤與 `Cargo.toml` 的版本不一致時會停下來。

## 發布前的實測

編譯成功和 `cargo test` 通過不算測完。每次改完程式、發布之前，都要在自己的電腦上跑完整實測：真的按熱鍵、在記事本打字、存檔再讀檔比對。GitHub 的自動編譯環境跑不了這個測試。做法見 [tests/e2e/README.md](tests/e2e/README.md)。

## 資料夾

| 位置 | 內容 |
| ---- | ---- |
| `src/` | 程式碼 |
| `assets/` | 圖示 |
| `packaging/` | 打包腳本與安裝程式 |
| `tests/e2e/` | 實測腳本與流程 |
| `legacy/` | 原本的 AutoHotkey 與批次檔版本 |
| `target/` | 編譯、打包與實測的輸出，不進版本控制，可以整個刪除 |

## 感謝原作者

[LinYa](https://home.gamer.com.tw/artwork.php?sn=6002596)
