@echo off

:: ============================================================
::  System Cleaner v2.0 - Optimized Cache & Junk File Remover
:: ============================================================

echo ============================================
echo    System Cache Cleanup Tool v2.0
echo    Please close all running programs first
echo ============================================
echo.

:: ============================================================
::  STEP 1: End browser processes (only if they are running)
:: ============================================================
for %%P in (iexplore chrome brave firefox msedge opera) do (
    tasklist /FI "IMAGENAME eq %%P.exe" 2>nul | find /i "%%P.exe" >nul && (
        echo [End] %%P.exe ...
        taskkill /F /IM "%%P.exe" >nul 2>&1
        timeout /t 1 /nobreak >nul
    )
)

:: ============================================================
::  STEP 2: User Temporary Internet Files
:: ============================================================
echo.
echo [Clean] Temporary Internet Files ...
for /d %%D in ("%USERPROFILE%\AppData\Local\Microsoft\Windows\Temporary Internet Files\*") do rd /s /q "%%D" 2>nul
del /f /s /q "%USERPROFILE%\AppData\Local\Microsoft\Windows\Temporary Internet Files\*.bin" 2>nul

:: ============================================================
::  STEP 3: Windows Temp (user)
:: ============================================================
echo [Clean] User Temp folder ...
if exist "%TEMP%" (
    for /d %%D in ("%TEMP%\*") do rd /s /q "%%D" 2>nul
    del /f /s /q "%TEMP%\*.*" >nul 2>&1
)

:: ============================================================
::  STEP 4: Windows Temp (system-wide)
:: ============================================================
echo [Clean] System Temp folder ...
if exist "%SYSTEMROOT%\Temp" (
    for /d %%D in ("%SYSTEMROOT%\Temp\*") do rd /s /q "%%D" 2>nul
    del /f /s /q "%SYSTEMROOT%\Temp\*.*" >nul 2>&1
)

:: ============================================================
::  STEP 5: Cookies (safe - text cookies only, skips NTAuth)
:: ============================================================
echo [Clean] Cookies ...
del /f /q "%USERPROFILE%\AppData\Roaming\Microsoft\Windows\Cookies\*.txt" 2>nul

:: ============================================================
::  STEP 6: Google Chrome cache (Default + all profiles)
:: ============================================================
echo.
echo [Clean] Google Chrome caches ...
if exist "%LOCALAPPDATA%\Google\Chrome\User Data\Default\Cache" (
    del /f /s /q "%LOCALAPPDATA%\Google\Chrome\User Data\Default\Cache\*.*" >nul 2>&1
    for /d %%D in ("%LOCALAPPDATA%\Google\Chrome\User Data\Default\Cache\*") do rd /s /q "%%D" >nul 2>&1
)
if exist "%LOCALAPPDATA%\Google\Chrome\User Data\Default\Code Cache" del /f /s /q "%LOCALAPPDATA%\Google\Chrome\User Data\Default\Code Cache\*.*" >nul 2>&1
if exist "%LOCALAPPDATA%\Google\Chrome\User Data\Default\GPUCache" del /f /s /q "%LOCALAPPDATA%\Google\Chrome\User Data\Default\GPUCache\*.*" >nul 2>&1
for /d %%P in ("%LOCALAPPDATA%\Google\Chrome\User Data\Profile*\Cache") do (
    del /f /s /q "%%P\*.*" >nul 2>&1
)

:: ============================================================
::  STEP 7: Microsoft Edge cache (Default + all profiles)
:: ============================================================
echo [Clean] Microsoft Edge caches ...
if exist "%LOCALAPPDATA%\Microsoft\Edge\User Data\Default\Cache" (
    del /f /s /q "%LOCALAPPDATA%\Microsoft\Edge\User Data\Default\Cache\*.*" >nul 2>&1
    for /d %%D in ("%LOCALAPPDATA%\Microsoft\Edge\User Data\Default\Cache\*") do rd /s /q "%%D" >nul 2>&1
)
if exist "%LOCALAPPDATA%\Microsoft\Edge\User Data\Default\Code Cache" del /f /s /q "%LOCALAPPDATA%\Microsoft\Edge\User Data\Default\Code Cache\*.*" >nul 2>&1
if exist "%LOCALAPPDATA%\Microsoft\Edge\User Data\Default\GPUCache" del /f /s /q "%LOCALAPPDATA%\Microsoft\Edge\User Data\Default\GPUCache\*.*" >nul 2>&1
for /d %%P in ("%LOCALAPPDATA%\Microsoft\Edge\User Data\Profile*\Cache") do (
    del /f /s /q "%%P\*.*" >nul 2>&1
)

:: ============================================================
::  STEP 8: Brave Browser cache (Default + all profiles)
:: ============================================================
echo [Clean] Brave Browser caches ...
if exist "%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\Default\Cache" (
    del /f /s /q "%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\Default\Cache\*.*" >nul 2>&1
    for /d %%D in ("%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\Default\Cache\*") do rd /s /q "%%D" >nul 2>&1
)
if exist "%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\Default\Code Cache" del /f /s /q "%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\Default\Code Cache\*.*" >nul 2>&1
if exist "%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\Default\GPUCache" del /f /s /q "%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\Default\GPUCache\*.*" >nul 2>&1
for /d %%P in ("%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\Profile*\Cache") do (
    del /f /s /q "%%P\*.*" >nul 2>&1
)

:: ============================================================
::  STEP 9: Prefetch cleanup
:: ============================================================
echo.
echo [Clean] Prefetch ...
if exist "%SYSTEMROOT%\Prefetch" del /f /q "%SYSTEMROOT%\Prefetch\*.pf" 2>nul

:: ============================================================
::  STEP 10: Recycle Bin (empty)
:: ============================================================
echo [Clean] Recycle Bin ...
rd /s /q "C:\$Recycle.Bin" 2>nul
if not exist "C:\$Recycle.Bin" mkdir "C:\$Recycle.Bin" 2>nul

:: ============================================================
::  STEP 11: DISM Component Store (requires admin)
:: ============================================================
echo.
echo [Clean] Windows update cache (DISM) ...
Dism /Online /Cleanup-Image /StartComponentCleanup >nul 2>&1
if errorlevel 1 (
    echo  Skipped - needs administrator privileges.
) else (
    echo  Done.
)

:: ============================================================
echo.
echo ============================================
echo    Cleanup complete!
echo ============================================
echo.
pause
