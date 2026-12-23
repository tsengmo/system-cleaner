# 系統清理工具 Android 版 v1.0.0

與 Windows 版 v5.3 同一套工具模組化介面（卡片牆），繁體中文。
未上架 Play 商店，APK 透過 GitHub Release 下載側載安裝。

## 模組

| 模組 | 功能 |
|---|---|
| 快取清理 AppCleaner | 清除本 App 快取；其他 App 導向系統設定 |
| 殘留清理 CorpseFinder | 外部儲存空資料夾掃描報告 |
| 系統清理 SystemCleaner | 下載資料夾與暫存掃描報告 |
| 應用管理 AppControl | 已安裝應用清單，開啟系統應用設定 |
| 空間分析 StorageAnalyzer | 總量/可用空間與最大資料夾排行 |
| 重複檔案 Deduplicator | 下載資料夾 SHA-256 比對報告 |

## 安全原則

- 只刪除本 App 自己的快取；其他刪除動作交給系統設定頁由使用者確認。
- 不用無障礙服務硬刪、不上傳任何資料、無廣告、無追蹤。
- 外部儲存掃描受 Android scoped storage 限制，無權限時可能掃不到完整結果。

## 原始碼

`src/tw/tseng/systemcleaner/MainActivity.java` 單檔實作（無第三方函式庫）。
圖示各尺寸與打包好的 APK 在本機 store-packaging 產出中，Release 資產為
`system-cleaner-1.0.0-android.apk`。
