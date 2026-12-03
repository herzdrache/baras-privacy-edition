@echo off
setlocal EnableExtensions DisableDelayedExpansion
set "APP_DIR=%~dp0app"
set "BARAS_PRIVACY_TEST_PROFILE=%~dp0profile"
set "LOG_DIR=%BARAS_PRIVACY_TEST_PROFILE%\synthetic-logs"
set "CONFIG=%BARAS_PRIVACY_TEST_PROFILE%\config.toml"
set "BARAS_PRIVACY_TEST_RAID=1"
if /i "%~1"=="-WithoutFictionalRaid" set "BARAS_PRIVACY_TEST_RAID="

if not exist "%APP_DIR%\baras-privacy.exe" (
    echo Die BARAS-Test-EXE fehlt.
    goto :failed
)

for /f "tokens=2,3" %%A in ('netstat.exe -an -p tcp') do (
    if "%%B"=="0.0.0.0:0" (
        for /f "tokens=2 delims=:" %%P in ("%%A") do if "%%P"=="47685" goto :busy
    )
)

if not exist "%LOG_DIR%\." mkdir "%LOG_DIR%"
if not exist "%LOG_DIR%\." goto :failed
if exist "%CONFIG%" goto :launch

set "TOML_LOG_DIR=%LOG_DIR:\=\\%"
(
    echo log_directory = "%TOML_LOG_DIR%"
    echo web_overlay_enabled = true
    echo auto_scan_history = false
    echo minimize_to_tray = false
    echo active_profile_name = "Test"
    echo [overlay_settings.enabled]
    echo raid = true
    echo [[profiles]]
    echo name = "Test"
    echo [profiles.settings.enabled]
    echo raid = true
)>"%CONFIG%"
if errorlevel 1 goto :failed

:launch
start "" /D "%APP_DIR%" "%APP_DIR%\baras-privacy.exe"
if errorlevel 1 goto :failed
exit /b 0

:busy
echo OBS-Testport 47685 ist bereits belegt. Bitte die andere Testinstanz schliessen.

:failed
pause
exit /b 1
