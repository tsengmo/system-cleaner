# 系統清理工具 System Cleaner

【[下載最新版](https://github.com/tsengmo/system-cleaner/releases/latest)】·【[所有版本](https://github.com/tsengmo/system-cleaner/releases)】

Windows 系統暫存檔與瀏覽器快取清理工具。最新版 **v5.2.4**（GUI 版 `system-cleaner-gui-5.2.4-win-x64.exe`／ARM64 版另附，CLI 版 `system-cleaner-5.2.4-win-x64.exe`），下載後直接執行，免安裝。程式啟動時會檢查 GitHub 是否有新版，有新版只提示下載連結，不自動下載執行。

**SHA-256 校驗**：Release 附 `SHA256SUMS` 檔，下載後在 PowerShell 比對：

```powershell
Get-FileHash .\system-cleaner-gui-5.2.4-win-x64.exe -Algorithm SHA256
```

輸出雜湊與 `SHA256SUMS` 中對應行一致才執行。未簽章 exe 首次執行 Windows SmartScreen 可能跳警告，確認來源為本 repo Release 後選「其他資訊 → 仍要執行」。

**v1～v4 是 bat 版**（根目錄的 `system-cleaner-v1.bat`～`system-cleaner-v4.bat`），**v5 起以 Rust 重寫**（原始碼在 [`rust/`](rust/)，單一 exe 執行檔，含清理容量統計）。

## 版本沿革

| 版本 | 形式 | 狀態 | 說明 |
|---|---|---|---|
| v1.0 | bat | 歷史版 | 初版：清除 IE / Chrome / Firefox 暫存檔與系統垃圾（Big5） |
| v2.0 | bat | 歷史版 | Optimized：結束瀏覽器程序後清除快取（英文介面） |
| v3.0 | bat | 歷史版 | Full Edition：完整版，含 Discord / Telegram / WhatsApp 快取（英文介面） |
| v4.0 | bat | 歷史版 | 繁體中文優化版（Big5/CP950 + CRLF）：預設不刪 Cookie、最近開啟紀錄、Prefetch，不執行 DISM |
| v5.0 | Rust exe | 歷史版 | v4 的 Rust 重寫：行為與 v4 一致，新增每項與總計的釋放容量統計，UTF-8 中文介面 |
| v5.1 | Rust GUI exe | 歷史版 | 新增圖形介面版（勾選選項、預覽掃描、即時 log、容量總計）與程式圖示 |
| v5.2 | Rust GUI exe | 歷史版 | GUI 美化：深色主題、卡片化版面、選項說明、總計大字顯示；非管理員時可一鍵以系統管理員身分重新啟動 |
| v5.2.1 | Rust GUI exe | 歷史版 | 修正版面寬度：卡片、按鈕列與 log 區撐滿視窗寬度 |
| v5.3.0～v5.3.3 | Rust GUI/CLI exe | **已取消／Release 已刪除** | 卡片牆版面實機跑版，功能已併入 v5.2.2，請勿下載舊備份 |
| v5.2.2 | Rust GUI/CLI exe | 歷史版 | 版面回到 v5.2.1 原版（不要卡片牆），功能保留六模組與一鍵清理勾選（預設快取＋系統），殘留/重複只掃描、勾選確認才刪 |
| v5.2.3 | Rust GUI/CLI exe | 歷史版（版本標示有誤） | 功能與版面同 v5.2.2；但版本標示不一致（Release v5.2.3／檔名 5.2.2／CLI 自稱 v5.3），且 `--version` 未實作、未知參數會落入清理確認，請改用 v5.2.4 |
| v5.2.4 | Rust GUI/CLI exe | **最新版** | 版本號改讀 Cargo.toml（CLI/GUI 不再寫死）；CLI 新增 `--version`／`-V`／`/version`，未知參數印用法並以錯誤碼結束、不落入清理確認；啟動檢查 GitHub 新版（只提示）；修正 GUI 提權後管理員狀態顯示；Release 附 SHA256SUMS；功能與版面同 v5.2.2 |

下載：[最新版](https://github.com/tsengmo/system-cleaner/releases/latest)／[所有版本](https://github.com/tsengmo/system-cleaner/releases)（v1～v4 為 bat 檔，v5.0 為 CLI 版 `system-cleaner-5.0.0-win-x64.exe`，v5.2.4 為 GUI 版＋CLI 版，x64 與 ARM64 皆附；舊版 GUI 亦保留）

## GUI 版（v5.2.4，v5.2.1 版面＋六模組）

下載 `system-cleaner-gui-5.2.4-win-x64.exe`（ARM64 機器下載 ARM64 版）後直接雙擊開啟視窗（760×680）；放到桌面使用時可改名為「清理系統小程式2026.exe」（視窗標題仍顯示版本）。版面照 v5.2.1：標題列、說明卡、清理模組選項卡（六模組勾選，預設勾快取＋系統，每列右側掃描按鈕）、一鍵清理按鈕、結果總計與 Log；勾好按一鍵依序掃描＋清理：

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
- `--version`／`-V`／`/version` 顯示版本（v5.2.4 起，版本讀 Cargo.toml）；未知參數印用法並以錯誤碼結束，不會進入清理確認
- `--module <名稱>` 六工具模組：`cache` / `residue` / `system` / `apps` / `storage` / `duplicates`（duplicates 可加資料夾路徑，預設下載資料夾）；先掃描報告，`/dryrun` 只看不刪，殘留與重複檔案預設不勾選、CLI 不自動刪（請用 GUI 逐項勾選）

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

## 授權

MIT License，見 [LICENSE](LICENSE)。
