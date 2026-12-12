@echo off

:: ============================================================
:: System Cleaner v3.0 - Full Cache and Junk File Remover
:: ============================================================

echo ============================================
echo    System Cleaner v3.0 (Full Edition)
echo    Killing browsers ^> clearing caches ...
echo ============================================
echo.

:: ---- STEP 1: Kill processes that lock cache files ----------
for %%P in (iexplore chrome brave firefox msedge opera discord telegram whatsapp) do (
    tasklist /FI "IMAGENAME eq %%P.exe" 2>nul | find /i "%%P.exe" >nul && (
        echo [Kill] %%P.exe ...
        taskkill /F /IM "%%P.exe" >nul 2>&1
        timeout /t 1 /nobreak >nul
    )
)

:: ---- STEP 2: Temporary Internet Files ---------------------
echo.
echo [Clean] Temporary Internet Files ...
for /d %%D in ("%USERPROFILE%\AppData\Local\Microsoft\Windows\Temporary Internet Files\*") do rd /s /q "%%D" 2>nul
del /f /s /q "%USERPROFILE%\AppData\Local\Microsoft\Windows\Temporary Internet Files\*.bin" 2>nul

:: ---- STEP 3: User Temp folder -----------------------------
echo [Clean] User Temp (%TEMP%) ...
if exist "%TEMP%" (
    for /d %%D in ("%TEMP%\*") do rd /s /q "%%D" 2>nul
    del /f /s /q "%TEMP%\*.*" >nul 2>&1
)

:: ---- STEP 4: System-wide Temp folder ----------------------
echo [Clean] System Temp (%SYSTEMROOT%\Temp) ...
if exist "%SYSTEMROOT%\Temp" (
    for /d %%D in ("%SYSTEMROOT%\Temp\*") do rd /s /q "%%D" 2>nul
    del /f /s /q "%SYSTEMROOT%\Temp\*.*" >nul 2>&1
)

:: ---- STEP 5: Text cookies (skip NTAuth ^| index files) -----
echo [Clean] Text cookies ...
del /f /q "%USERPROFILE%\AppData\Roaming\Microsoft\Windows\Cookies\*.txt" 2>nul

:: ---- STEP 6: Recent documents history ---------------------
echo [Clean] Recent files history ...
del /f /q "%USERPROFILE%\AppData\Roaming\Microsoft\Windows\Recent\*.lnk" 2>nul

:: ---- STEP 7: Google Chrome cache --------------------------
echo.
echo [Clean] Google Chrome caches ...
if exist "%LOCALAPPDATA%\Google\Chrome\User Data\Default\Cache" (
    for /d %%D in ("%LOCALAPPDATA%\Google\Chrome\User Data\Default\Cache\*") do rd /s /q "%%D" >nul 2>&1
    del /f /s /q "%LOCALAPPDATA%\Google\Chrome\User Data\Default\Cache\*.*" >nul 2>&1
)
del /f /s /q "%LOCALAPPDATA%\Google\Chrome\User Data\Default\Code Cache\*.*" >nul 2>&1
del /f /s /q "%LOCALAPPDATA%\Google\Chrome\User Data\Default\GPUCache\*.*" >nul 2>&1
for /d %%P in ("%LOCALAPPDATA%\Google\Chrome\User Data\Profile*\Cache") do (
    del /f /s /q "%%P\*.*" >nul 2>&1
)

:: ---- STEP 8: Microsoft Edge cache -------------------------
echo [Clean] Microsoft Edge caches ...
if exist "%LOCALAPPDATA%\Microsoft\Edge\User Data\Default\Cache" (
    for /d %%D in ("%LOCALAPPDATA%\Microsoft\Edge\User Data\Default\Cache\*") do rd /s /q "%%D" >nul 2>&1
    del /f /s /q "%LOCALAPPDATA%\Microsoft\Edge\User Data\Default\Cache\*.*" >nul 2>&1
)
del /f /s /q "%LOCALAPPDATA%\Microsoft\Edge\User Data\Default\Code Cache\*.*" >nul 2>&1
del /f /s /q "%LOCALAPPDATA%\Microsoft\Edge\User Data\Default\GPUCache\*.*" >nul 2>&1
for /d %%P in ("%LOCALAPPDATA%\Microsoft\Edge\User Data\Profile*\Cache") do (
    del /f /s /q "%%P\*.*" >nul 2>&1
)

:: ---- STEP 9: Brave Browser cache --------------------------
echo [Clean] Brave Browser caches ...
if exist "%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\Default\Cache" (
    for /d %%D in ("%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\Default\Cache\*") do rd /s /q "%%D" >nul 2>&1
    del /f /s /q "%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\Default\Cache\*.*" >nul 2>&1
)
del /f /s /q "%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\Default\Code Cache\*.*" >nul 2>&1
del /f /s /q "%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\Default\GPUCache\*.*" >nul 2>&1
for /d %%P in ("%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\Profile*\Cache") do (
    del /f /s /q "%%P\*.*" >nul 2>&1
)

:: ---- STEP 10: Firefox cache -------------------------------
echo [Clean] Firefox caches ...
for /d %%P in ("%USERPROFILE%\AppData\Local\Mozilla\Firefox\Profiles\*.default*") do (
    if exist "%%P\cache2" del /f /s /q "%%P\cache2\*.*" >nul 2>&1
    if exist "%%P\startupCache" del /f /s /q "%%P\startupCache\*.*" >nul 2>&1
)

:: ---- STEP 11: Opera cache ---------------------------------
if exist "%USERPROFILE%\AppData\Roaming\Opera Software" (
    echo [Clean] Opera caches ...
    del /f /s /q "%USERPROFILE%\AppData\Roaming\Opera Software\Opera Stable\Cache\*.*" >nul 2>&1
    for /d %%D in ("%USERPROFILE%\AppData\Roaming\Opera Software\Opera Stable\Cache\*") do rd /s /q "%%D" >nul 2>&1
)

:: ---- STEP 12: Prefetch ------------------------------------
echo.
echo [Clean] Prefetch ...
del /f /q "%SYSTEMROOT%\Prefetch\*.pf" 2>nul

:: ---- STEP 13: Recycle Bin ---------------------------------
echo [Clean] Recycle Bin ...
rd /s /q "C:\$Recycle.Bin" 2>nul
if not exist "C:\$Recycle.Bin" mkdir "C:\$Recycle.Bin" 2>nul

:: ---- STEP 14: DISM Component Store (needs admin) ----------
echo.
echo [Clean] DISM Component Store (admin only) ...
Dism /Online /Cleanup-Image /StartComponentCleanup >nul 2>&1
if errorlevel 1 echo  Skipped - not running as administrator.

:: ---- FINISHED ---------------------------------------------
echo.
echo ============================================
echo    Cleanup complete!
echo ============================================
echo.
pause
