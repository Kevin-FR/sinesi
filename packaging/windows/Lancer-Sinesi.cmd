@echo off
setlocal
set "SINESI_SETTINGS_PATH=%~dp0Profil-recette\settings.json"
set "SINESI_SESSION_DIR=%~dp0Profil-recette\sessions"
start "" "%~dp0sns-desktop.exe"
