# 完整實測

真的按熱鍵、在記事本打「ㄍㄨㄛˊ」，存檔後讀檔比對是 `国` 還是 `國`。只看登錄檔有沒有改變不算通過。

## 開始之前

- Windows 11、PowerShell 7、微軟注音，輸入法在中文模式。
- 結束正在執行的 ime-tc-sc-switcher（含 AHK 版）。
- 測試會操作鍵盤與前景視窗，期間不要碰鍵盤滑鼠。
- **長按 `Esc` 1 秒可中止。** 不論怎麼結束，都會關掉受測程式並還原原本的簡繁設定。

## 執行

```powershell
cargo test
cargo build --release
```

先跑第一段（`Ctrl+Alt` 全部按鍵，約 1.5 分鐘），確認有真的打字、存檔：

```powershell
pwsh -File tests/e2e/run.ps1
```

第一段沒有失敗，再跑全部（約 25 分鐘）：

```powershell
pwsh -File tests/e2e/run.ps1 -Phase all
```

只重測一部分時，用 `-Only` 選項目、`-Mods` 選修飾鍵（Alt=1、Ctrl=2、Shift=4、Win=8，相加）、`-Keys` 選按鍵：

```powershell
pwsh -Command "tests/e2e/run.ps1 -Phase all -Only matrix -Mods 3,5 -Keys F,J"
```

## 測試項目

| `-Only` | 內容 |
| ---- | ---- |
| `matrix` | 16 種修飾鍵組合 × 91 個按鍵。每個都寫設定檔、啟動程式、按熱鍵、打字、從系統匣選單結束 |
| `side` | 左右 Ctrl、Shift、Alt、Win 分開按 |
| `order` | 修飾鍵的各種按下順序 |
| `numpad` | 數字鍵盤 |
| `state` | 字還沒選就切換、Caps Lock 開著、英文模式 |
| `repeat` | 不重新啟動，連續切換並打字 |
| `focus` | 先單獨按過 Alt 再按熱鍵，焦點要留在輸入區；按住修飾鍵連按兩下 |
| `record` | 在設定視窗錄製，每種修飾鍵組合一個代表，錄完回記事本打字 |
| `notify` | 開關通知的熱鍵，每種修飾鍵組合一個代表；只確認有開關並存檔，不打字 |

沒有修飾鍵或只有 Shift 時只測 F1–F24，其他按鍵會讓人無法打字，設定視窗也不接受。

## 看結果

結果在 `target/e2e/`：`result.txt` 是總表，`result.csv` 是每一筆，`typed.txt` 是實際打出來的字。

| 分類 | 意思 |
| ---- | ---- |
| 通過 | 打出來的字正確 |
| 重測通過 | 第一次不對，單獨重測後正確；數量多或集中在同一類時要查原因 |
| 失敗 | 重測仍不對，**有任何一筆就不能發布** |
| 被占用 | Windows 或其他程式已註冊，無法使用，不測 |
| 被攔走 | 註冊得到，但不開本程式時按了也收不到，例如 PowerToys 的熱鍵，不測 |
| 刻意不測 | 會鎖定螢幕或由系統保留的組合，附原因 |

被占用和被攔走的清單依每台電腦安裝的程式而不同。
