# 系統清理工具 System Cleaner (.bat)

Windows 系統暫存檔與瀏覽器快取清理批次檔，v1～v4 四個版本演進保存。

## 版本

| 檔案 | 說明 |
|---|---|
| `system-cleaner-v1.bat` | 初版：清除 IE / Chrome / Firefox 暫存檔與系統垃圾（Big5） |
| `system-cleaner-v2.bat` | v2.0 Optimized：結束瀏覽器程序後清除快取（英文介面） |
| `system-cleaner-v3.bat` | v3.0 Full Edition：完整版，含 Discord / Telegram / WhatsApp 快取（英文介面） |
| `system-cleaner-v4.bat` | v4.0 繁體中文優化版（Big5/CP950 + CRLF）：預設不刪 Cookie、最近開啟紀錄、Prefetch，不執行 DISM |

## v4 使用方式

直接雙擊執行會先要求確認。參數：

- `/dryrun` 只列出將刪除的項目，不實際刪除
- `/y` 跳過確認直接執行
- `/nokill` 不結束瀏覽器程序
- `/privacy` 連 Cookie 與最近開啟紀錄一起清
- `/prefetch` 清理 Prefetch
- `/dism` 執行 DISM 元件清理
- `/nopause` 結束後不暫停

> 注意：v1、v4 為 Big5 編碼，請勿用 UTF-8 重新存檔，否則中文會亂碼且批次解析錯誤。
