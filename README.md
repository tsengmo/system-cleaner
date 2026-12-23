# 系統清理工具 System Cleaner

Windows 系統暫存檔與瀏覽器快取清理工具。**v1～v4 是 bat 版**（repo 根目錄的 `system-cleaner-v1.bat`～`system-cleaner-v4.bat`），**v5 起以 Rust 重寫**（原始碼在 [`rust/`](rust/)，單一 exe 執行檔，含清理容量統計）。

## 版本沿革

| 版本 | 形式 | 說明 |
|---|---|---|
| v1.0 | bat | 初版：清除 IE / Chrome / Firefox 暫存檔與系統垃圾（Big5） |
| v2.0 | bat | Optimized：結束瀏覽器程序後清除快取（英文介面） |
| v3.0 | bat | Full Edition：完整版，含 Discord / Telegram / WhatsApp 快取（英文介面） |
| v4.0 | bat | 繁體中文優化版（Big5/CP950 + CRLF）：預設不刪 Cookie、最近開啟紀錄、Prefetch，不執行 DISM |
| v5.0 | Rust exe | v4 的 Rust 重寫：行為與 v4 一致，新增每項與總計的釋放容量統計，UTF-8 中文介面，無 Big5 編碼問題 |
| v5.1 | Rust GUI exe | 新增圖形介面版（勾選選項、預覽掃描、即時 log、容量總計）與程式圖示；CLI 版行為不變，兩者共用同一套清理核心 |
| v5.2 | Rust GUI exe | GUI 美化：深色主題、卡片化版面、選項說明、總計大字顯示；非管理員時可一鍵以系統管理員身分重新啟動。清理功能與 CLI 行為不變 |
| v5.2.1 | Rust GUI exe | 修正版面寬度：卡片、按鈕列與 log 區撐滿視窗寬度，縮放時跟著伸縮 |

下載：[Releases](https://github.com/tsengmo/system-cleaner/releases)（v1～v4 為 bat 檔，v5.0 為 CLI 版 `system-cleaner-5.0.0-win-x64.exe`，v5.2.1 為 GUI 版 `system-cleaner-gui-5.2.1-win-x64.exe`（v5.1/v5.2 GUI 版亦保留））

## GUI 版（v5.1 起，v5.2 深色主題）

下載 `system-cleaner-gui-5.2.1-win-x64.exe` 後直接雙擊開啟視窗：勾選需要的選項（隱私模式、Prefetch、DISM、不關閉瀏覽器），先按「預覽掃描」看預計清出多少，確認後按「開始清理」。清理過程即時顯示在視窗下方，完成後顯示總計容量。需要完整清理系統暫存檔時，按視窗內的「以系統管理員身分重新啟動」，或右鍵以系統管理員身分執行。

## 使用方式（v4 bat / v5 CLI exe 通用）

直接雙擊執行會先要求確認。參數（v5 同時接受 `/xxx` 與 `--xxx`）：

- `/dryrun` 只列出將刪除的項目與容量，不實際刪除
- `/y` 跳過確認直接執行
- `/nokill` 不結束瀏覽器程序
- `/privacy` 連 Cookie 與最近開啟紀錄一起清
- `/prefetch` 清理 Prefetch
- `/dism` 執行 DISM 元件清理
- `/nopause` 結束後不暫停

預設清理：使用者與系統暫存、INetCache、Chrome / Edge / Brave / Firefox / Opera 快取、資源回收筒。預設不刪 Cookie、最近開啟紀錄、Prefetch，不執行 DISM；系統暫存清理需要系統管理員權限。

> 注意：v1、v4 bat 為 Big5 編碼，請勿用 UTF-8 重新存檔，否則中文會亂碼且批次解析錯誤。v5 exe 無此問題。

## v5 從原始碼建置

```powershell
cd rust
cargo build --release
```

產出 `rust/target/release/system-cleaner.exe`（CLI 版，只用標準函式庫）。GUI 版：`cargo build --release --bin system-cleaner-gui`（使用 eframe/egui，圖示在 `rust/assets/icon.ico`，由 `build.rs` 嵌入 exe）。

## 展示與下載

- 下載最新版（APK／EXE）：https://github.com/tsengmo/system-cleaner/releases/latest
