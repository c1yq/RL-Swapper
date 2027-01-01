@echo off
python -B "%~dp0release.py" publish
exit /b %errorlevel%
