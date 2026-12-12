@echo off
chcp 950 >nul
setlocal EnableExtensions EnableDelayedExpansion
title 系統清理工具 v4.0 繁體中文優化版

rem ============================================================
rem 系統清理工具 v4.0
rem 功能：清理暫存檔與瀏覽器快取
rem 預設不刪除 Cookie、最近開啟紀錄、Prefetch，也不執行 DISM
rem ============================================================

set "DRYRUN=0"
set "ASSUME_YES=0"
set "NO_KILL=0"
set "PRIVACY=0"
set "CLEAN_PREFETCH=0"
set "RUN_DISM=0"
set "NO_PAUSE=0"

for %%A in (%*) do (
    if /i "%%~A"=="/dryrun" set "DRYRUN=1"
    if /i "%%~A"=="/y" set "ASSUME_YES=1"
    if /i "%%~A"=="/nokill" set "NO_KILL=1"
    if /i "%%~A"=="/privacy" set "PRIVACY=1"
    if /i "%%~A"=="/prefetch" set "CLEAN_PREFETCH=1"
    if /i "%%~A"=="/dism" set "RUN_DISM=1"
    if /i "%%~A"=="/nopause" set "NO_PAUSE=1"
    if /i "%%~A"=="/?" goto :Help
    if /i "%%~A"=="/help" goto :Help
)

fltmc >nul 2>&1
if errorlevel 1 (set "IS_ADMIN=0") else (set "IS_ADMIN=1")

echo ============================================
echo 系統清理工具 v4.0 繁體中文優化版
echo ============================================
echo.
echo 將清理：使用者與系統暫存檔、瀏覽器快取、資源回收筒
echo 不會刪除：下載、文件、桌面、瀏覽器密碼與書籤
if "%PRIVACY%"=="1" echo 隱私模式：另外清理 Cookie 文字檔與最近開啟紀錄
if "%CLEAN_PREFETCH%"=="1" echo 進階模式：另外清理 Prefetch
if "%RUN_DISM%"=="1" echo 進階模式：另外執行 DISM 元件清理，所需時間較長
if "%IS_ADMIN%"=="0" echo 目前不是系統管理員身分，系統暫存檔與進階項目會略過
if "%DRYRUN%"=="1" echo 目前是預覽模式，只列出項目，不會刪除任何檔案
echo.

if "%DRYRUN%"=="0" if "%ASSUME_YES%"=="0" (
    echo 警告：瀏覽器會被強制關閉，未儲存的表單或分頁狀態可能遺失
    set /p "CONFIRM=確定要執行嗎？輸入 Y 後按 Enter："
    if /i not "!CONFIRM!"=="Y" goto :Cancelled
    echo.
)

call :ShowFreeSpace "清理前"

rem ------------------------------------------------------------
rem 1. 關閉會鎖定快取檔案的瀏覽器
rem ------------------------------------------------------------
if "%DRYRUN%"=="1" (
    echo [預覽] 將關閉正在執行的瀏覽器
) else if "%NO_KILL%"=="1" (
    echo [略過] 依參數設定，不關閉瀏覽器；被鎖定的快取可能無法刪除
) else (
    set "KILLED_ANY=0"
    for %%P in (iexplore chrome brave firefox msedge opera opera_gx) do (
        taskkill /F /IM "%%P.exe" >nul 2>&1 && (
            echo [關閉] %%P.exe
            set "KILLED_ANY=1"
        )
    )
    if "!KILLED_ANY!"=="1" timeout /t 1 /nobreak >nul
)

rem ------------------------------------------------------------
rem 2. Windows 暫存與網際網路快取
rem ------------------------------------------------------------
call :CleanDir "網際網路快取" "%LOCALAPPDATA%\Microsoft\Windows\INetCache"
call :CleanDir "舊版 Temporary Internet Files" "%LOCALAPPDATA%\Microsoft\Windows\Temporary Internet Files"
call :CleanDir "使用者暫存檔" "%TEMP%"

if "%IS_ADMIN%"=="1" (
    call :CleanDir "系統暫存檔" "%SYSTEMROOT%\Temp"
) else (
    echo [略過] 系統暫存檔：需要系統管理員身分
)

rem ------------------------------------------------------------
rem 3. 隱私項目，只有加上 /privacy 才執行
rem ------------------------------------------------------------
if "%PRIVACY%"=="1" (
    if "%DRYRUN%"=="1" (
        echo [預覽] 將清理 Cookie 文字檔與最近開啟紀錄
    ) else (
        echo [清理] Cookie 文字檔與最近開啟紀錄...
        del /f /q "%APPDATA%\Microsoft\Windows\Cookies\*.txt" >nul 2>&1
        del /f /q "%APPDATA%\Microsoft\Windows\Recent\*.lnk" >nul 2>&1
    )
)

rem ------------------------------------------------------------
rem 4. Chromium 系瀏覽器快取
rem ------------------------------------------------------------
call :CleanChromium "Google Chrome" "%LOCALAPPDATA%\Google\Chrome\User Data"
call :CleanChromium "Microsoft Edge" "%LOCALAPPDATA%\Microsoft\Edge\User Data"
call :CleanChromium "Brave" "%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data"

rem ------------------------------------------------------------
rem 5. Firefox 快取
rem ------------------------------------------------------------
set "FIREFOX_FOUND=0"
for /d %%P in ("%LOCALAPPDATA%\Mozilla\Firefox\Profiles\*.default*") do (
    set "FIREFOX_FOUND=1"
    call :CleanFirefoxProfile "%%P"
)
if "%FIREFOX_FOUND%"=="0" echo [略過] Firefox：找不到設定檔快取

rem ------------------------------------------------------------
rem 6. Opera 與 Opera GX 快取
rem ------------------------------------------------------------
call :CleanDir "Opera 快取" "%APPDATA%\Opera Software\Opera Stable\Cache"
call :CleanDir "Opera GX 快取" "%APPDATA%\Opera Software\Opera GX Stable\Cache"

rem ------------------------------------------------------------
rem 7. Prefetch，只有加上 /prefetch 且為管理員才執行
rem ------------------------------------------------------------
if "%CLEAN_PREFETCH%"=="1" (
    if "%IS_ADMIN%"=="0" (
        echo [略過] Prefetch：需要系統管理員身分
    ) else if "%DRYRUN%"=="1" (
        echo [預覽] 將清理 Prefetch
    ) else (
        echo [清理] Prefetch...
        del /f /q "%SYSTEMROOT%\Prefetch\*.pf" >nul 2>&1
    )
)

rem ------------------------------------------------------------
rem 8. 資源回收筒，清理所有磁碟
rem ------------------------------------------------------------
if "%DRYRUN%"=="1" (
    echo [預覽] 將清空資源回收筒
) else (
    echo [清理] 資源回收筒...
    where powershell >nul 2>&1
    if errorlevel 1 (
        echo [略過] 找不到 PowerShell，無法使用 Clear-RecycleBin
    ) else (
        powershell -NoProfile -ExecutionPolicy Bypass -Command "Clear-RecycleBin -Force -ErrorAction SilentlyContinue" >nul 2>&1
    )
)

rem ------------------------------------------------------------
rem 9. DISM 元件清理，只有加上 /dism 且為管理員才執行
rem ------------------------------------------------------------
if "%RUN_DISM%"=="1" (
    if "%IS_ADMIN%"=="0" (
        echo [略過] DISM：需要系統管理員身分
    ) else if "%DRYRUN%"=="1" (
        echo [預覽] 將執行 DISM 元件清理
    ) else (
        echo [清理] DISM 元件清理，執行中請勿關閉視窗...
        Dism /Online /Cleanup-Image /StartComponentCleanup
        if errorlevel 1 echo [警告] DISM 未成功完成，請查看上方訊息
    )
)

echo.
call :ShowFreeSpace "清理後"
echo ============================================
if "%DRYRUN%"=="1" (
    echo 預覽完成，未刪除任何檔案
) else (
    echo 清理完成
)
echo ============================================
goto :End

rem ============================================================
rem 子程式
rem ============================================================

:CleanDir
rem %~1 顯示名稱，%~2 要清理內容的資料夾
if "%~2"=="" exit /b 0
if /i "%~2"=="%SystemDrive%\" goto :UnsafePath
if /i "%~2"=="%USERPROFILE%" goto :UnsafePath
if /i "%~2"=="%LOCALAPPDATA%" goto :UnsafePath
if /i "%~2"=="%APPDATA%" goto :UnsafePath
if /i "%~2"=="%SYSTEMROOT%" goto :UnsafePath
if not exist "%~2\" (
    echo [略過] %~1：找不到資料夾
    exit /b 0
)
if "%DRYRUN%"=="1" (
    echo [預覽] %~1：%~2
    exit /b 0
)
echo [清理] %~1...
for /d %%D in ("%~2\*") do rd /s /q "%%D" >nul 2>&1
del /f /s /q "%~2\*.*" >nul 2>&1
exit /b 0

:UnsafePath
echo [略過] %~1：路徑不安全，未執行刪除
exit /b 0

:CleanChromium
rem %~1 瀏覽器名稱，%~2 User Data 資料夾
if not exist "%~2\" (
    echo [略過] %~1：找不到使用者資料
    exit /b 0
)
call :CleanChromiumProfile "%~1 Default" "%~2\Default"
call :CleanChromiumProfile "%~1 Guest Profile" "%~2\Guest Profile"
call :CleanChromiumProfile "%~1 System Profile" "%~2\System Profile"
for /d %%P in ("%~2\Profile*") do call :CleanChromiumProfile "%~1 %%~nxP" "%%P"
exit /b 0

:CleanChromiumProfile
rem %~1 顯示名稱，%~2 瀏覽器設定檔資料夾
if not exist "%~2\" exit /b 0
call :CleanDir "%~1 Cache" "%~2\Cache"
call :CleanDir "%~1 Code Cache" "%~2\Code Cache"
call :CleanDir "%~1 GPUCache" "%~2\GPUCache"
exit /b 0

:CleanFirefoxProfile
rem %~1 Firefox 設定檔資料夾
call :CleanDir "Firefox cache2" "%~1\cache2"
call :CleanDir "Firefox startupCache" "%~1\startupCache"
exit /b 0

:ShowFreeSpace
rem %~1 顯示標籤
set "FREE_GB="
set "DRIVE_LETTER=%SystemDrive:~0,1%"
where powershell >nul 2>&1
if errorlevel 1 exit /b 0
for /f %%F in ('powershell -NoProfile -Command "[math]::Round((Get-PSDrive -Name %DRIVE_LETTER%).Free / 1GB, 2)" 2^>nul') do set "FREE_GB=%%F"
if defined FREE_GB echo %~1 %SystemDrive% 可用空間：!FREE_GB! GB
exit /b 0

:Help
echo 系統清理工具 v4.0
echo.
echo 用法：%~nx0 [參數]
echo.
echo   /dryrun     只預覽將清理的項目，不刪除檔案
echo   /y          不詢問確認，直接執行
echo   /nokill     不強制關閉瀏覽器
echo   /privacy    另外清理 Cookie 文字檔與最近開啟紀錄
echo   /prefetch   另外清理 Prefetch，需要系統管理員身分
echo   /dism       另外執行 DISM 元件清理，需要系統管理員身分
echo   /nopause    完成後不暫停等待按鍵
echo   /?          顯示說明
echo.
echo 範例：%~nx0 /dryrun
echo 範例：%~nx0 /privacy
goto :End

:Cancelled
echo 已取消，未刪除任何檔案。

:End
if "%NO_PAUSE%"=="0" pause
endlocal
exit /b 0
