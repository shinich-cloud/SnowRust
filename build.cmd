@echo off
cd /d "%~dp0"
cargo test --locked || exit /b 1
cargo build --release --locked || exit /b 1
rustc --edition=2021 icon.rs -o target\icon.exe || exit /b 1
target\icon.exe target\release\SnowRust.exe || exit /b 1
