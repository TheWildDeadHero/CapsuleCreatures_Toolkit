@echo off
rem Starts the CapsuleCreatures plugin-panel launcher (one plugin panel on its own). The first run sets up the toolkit's
rem Python environment (.venv in this folder); see toolkit\env.py.
where py >nul 2>nul
if %errorlevel%==0 (
   py -3 "%~dp0toolkit\env.py" run plugin-panel %*
) else (
   python "%~dp0toolkit\env.py" run plugin-panel %*
)
exit /b %errorlevel%
