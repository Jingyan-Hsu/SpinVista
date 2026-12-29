@echo off
setlocal
cd /d "%~dp0"
py -3.13 -m venv .build-env || exit /b 1
.build-env\Scripts\python.exe -m pip install -r engine\requirements.txt || exit /b 1
.build-env\Scripts\python.exe -m unittest discover -s engine || exit /b 1
cargo test --locked --release || exit /b 1
.build-env\Scripts\python.exe package.py || exit /b 1
echo Ready in %CD%\dist

