#!/usr/bin/env bash
# Сборка и тестирование Meng — Linux / macOS.
#
# Запуск:  ./scripts/build.sh
# Скрипт сам переходит в корень репозитория.
set -euo pipefail

cd "$(dirname "$0")/.."

echo "==> Проверка инструментов (ожидается Rust 1.85.0, см. rust-toolchain.toml)"
rustc --version
cargo --version

echo ""
echo "==> Сборка ядра и CLI"
cargo build

echo ""
echo "==> Тесты (юнит + интеграционные + примеры в документации)"
cargo test

echo ""
echo "==> Сборка для WebAssembly (цель wasm32-wasip1)"
cargo build --target wasm32-wasip1 -p meng-cli

echo ""
echo "Готово. Быстрые проверки:"
echo "  cargo run -p meng-cli -- version"
echo "  cargo run -p meng-cli -- demo"
echo "  cargo run -p meng-cli -- check examples/demo-module/meng.module"
