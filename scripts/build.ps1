# Сборка и тестирование Meng — Windows PowerShell.
#
# Запуск из любого места:
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build.ps1
# Скрипт сам переходит в корень репозитория.
#
# Каждая команда проверяется по коду завершения: при ошибке сборки или теста
# скрипт остановится и не напечатает «Готово».

$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

foreach ($tool in @("rustc", "cargo")) {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
        throw "Не найдена команда '$tool'. Сначала установите Rust по docs/INSTALL.md."
    }
}

function Invoke-Checked {
    param(
        [Parameter(Mandatory)] [scriptblock] $Command,
        [Parameter(Mandatory)] [string] $Description
    )

    Write-Host "==> $Description" -ForegroundColor Cyan
    & $Command
    if ($LASTEXITCODE -ne 0) {
        throw "Команда '$Description' завершилась с кодом $LASTEXITCODE"
    }
}

Invoke-Checked { rustc --version } "Проверка rustc"
Invoke-Checked { cargo --version } "Проверка Cargo"

Invoke-Checked { cargo build } "Сборка ядра и CLI"
Invoke-Checked { cargo test } "Юнит-, интеграционные тесты и примеры"
Invoke-Checked { cargo build --target wasm32-wasip1 -p meng-cli } "Сборка для WebAssembly"

Write-Host ""
Write-Host "Готово. Быстрые проверки:" -ForegroundColor Green
Write-Host "  cargo run -p meng-cli -- version"
Write-Host "  cargo run -p meng-cli -- demo"
Write-Host "  cargo run -p meng-cli -- check examples\demo-module\meng.module"
