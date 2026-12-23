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
| v5.3.0 | Rust GUI/CLI exe | 工具卡片牆模組化：快取清理、殘留清理、系統清理、應用管理、空間分析、重複檔案；卡片勾選後按頂部「一鍵清理」依序掃描＋清理（預設勾快取＋系統），殘留/重複只掃描、勾選確認才刪 |
| v5.3.1 | Rust GUI/CLI exe | 修正卡片牆版面跑掉：固定初始視窗 980×760、卡片固定兩欄、長說明換行不撐寬內容，右側卡片不再被截斷 |
| v5.3.3 | Rust GUI/CLI exe | UI 對齊＋美化：六列固定等高（104px）、圖示/文字/勾選/掃描按鈕全部垂直置中、單行截斷不換行、一鍵清理全寬突出 |
| v5.2.2 | Rust GUI/CLI exe | 版面回到 v5.2.1 原版（說明卡＋選項卡＋按鈕列，不要卡片牆），功能保留 v5.3 六模組與一鍵清理勾選（預設勾快取＋系統），殘留/重複只掃描、勾選確認才刪 |
| v5.3.2 | Rust GUI/CLI exe | 5.3.1 實機仍跑版，改回 v5.2.1 單欄撐滿版面（760×680）：六模組單欄列表，每列圖示＋名稱＋說明換行＋勾選框＋掃描按鈕，欄寬鎖定不溢出；頂部一鍵清理保留 |

下載：[Releases](https://github.com/tsengmo/system-cleaner/releases)（v1～v4 為 bat 檔，v5.0 為 CLI 版 `system-cleaner-5.0.0-win-x64.exe`，v5.2.2 為 GUI 版 `system-cleaner-gui-5.2.2-win-x64.exe`＋CLI 版 `system-cleaner-5.2.2-win-x64.exe`；舊版 GUI 亦保留）

## GUI 版（v5.2.2，v5.2.1 版面＋v5.3 六模組）

下載 `system-cleaner-gui-5.2.2-win-x64.exe` 後直接雙擊開啟視窗（760×680）。版面照 v5.2.1：標題列、說明卡、清理模組選項卡（六模組勾選，預設勾快取＋系統，每列右側掃描按鈕）、一鍵清理按鈕、結果總計與 Log；勾好按一鍵依序掃描＋清理：

| 模組 | 功能 | 刪除行為 |
|---|---|---|
| 快取清理 AppCleaner | Chrome / Edge / Brave / Firefox / Opera 快取 | 掃描後勾選清理（預設勾選） |
| 殘留清理 CorpseFinder | AppData / ProgramData 對照已安裝清單找殘留資料夾（白名單保護系統資料夾） | 預設不勾選，逐項確認 |
| 系統清理 SystemCleaner | 暫存檔、INetCache、資源回收筒；含隱私模式 / Prefetch / DISM / 不關閉瀏覽器選項與完整清理 | 掃描勾選，或一鍵完整清理（行為同 v5.2） |
| 應用管理 AppControl | 已安裝程式清單、大小、解除安裝指令 | 唯讀報告 |
| 空間分析 StorageAnalyzer | 使用者資料夾與 LocalAppData 最大資料夾排行（長條圖） | 唯讀報告 |
| 重複檔案 Deduplicator | 下載資料夾大小分組＋SHA-256 比對 | 每組保留一份，其餘預設不勾選 |

每模組流程統一：掃描 → 結果清單（勾選）→ 預覽容量 → 確認清理 → 結果總計。預設不刪 Cookie/Prefetch、不跑 DISM。需要完整清理系統暫存檔時，按視窗內的「以系統管理員身分重新啟動」，或右鍵以系統管理員身分執行。

## Android 版

Android 版（v1.0.0 APK）為同一套工具模組化介面：快取清理、殘留清理、系統清理、應用管理、空間分析、重複檔案。受 Android 安全限制，只刪除本 App 自己的快取；其他模組先掃描報告，刪除動作導向系統設定頁由使用者確認。不上傳任何資料、無廣告、無追蹤。APK 透過 GitHub Release 下載側載安裝（未上架 Play 商店）。原始碼與圖示見 `android/`（`MainActivity.java` 單檔實作）。

## 使用方式（v4 bat / v5 CLI exe 通用）

直接雙擊執行會先要求確認。參數（v5 同時接受 `/xxx` 與 `--xxx`）：

- `/dryrun` 只列出將刪除的項目與容量，不實際刪除
- `/y` 跳過確認直接執行
- `/nokill` 不結束瀏覽器程序
- `/privacy` 連 Cookie 與最近開啟紀錄一起清
- `/prefetch` 清理 Prefetch
- `/dism` 執行 DISM 元件清理
- `/nopause` 結束後不暫停
- `--module <名稱>` v5.3 工具模組：`cache` / `residue` / `system` / `apps` / `storage` / `duplicates`（duplicates 可加資料夾路徑，預設下載資料夾）；先掃描報告，`/dryrun` 只看不刪，殘留與重複檔案預設不勾選、CLI 不自動刪（請用 GUI 逐項勾選）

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
