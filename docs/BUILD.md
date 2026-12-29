# Сборка и тестирование

## Одна команда

Из корня репозитория на компьютере разработчика (Windows 10):

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build.ps1
```

На Linux или macOS:

```bash
./scripts/build.sh
```

Скрипты выполняют именно:

```text
rustc --version
cargo --version
cargo build
cargo test
cargo build --target wasm32-wasip1 -p meng-cli
```

## По шагам

Все команды ниже выполняются из корня репозитория — той папки, где лежит
`Cargo.toml`.

```powershell
# Проверить, что выбран правильный Rust:
rustc --version
cargo --version

# Собрать библиотеку ядра и CLI:
cargo build

# Запустить все тесты:
cargo test

# Проверить стиль и статические предупреждения:
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings

# Собрать CLI для WebAssembly System Interface:
cargo build --target wasm32-wasip1 -p meng-cli
```

Первые команды `rustup` могут скачать закреплённый Rust 1.85.0,
`rustfmt`, `clippy` и цель `wasm32-wasip1`. Это одноразовая подготовка;
размер загрузки может составлять несколько сотен мегабайт.

## Проверка CLI

```powershell
cargo run -p meng-cli -- version
cargo run -p meng-cli -- demo
cargo run -p meng-cli -- check examples\demo-module\meng.module
```

Ожидаемые результаты:

- `version` печатает версию API `0.1.0`;
- `demo` демонстрирует регистрацию модулей, изолированное хранилище,
  отказ на запись без возможности и выполнение задачи только при `tick`;
- `check` печатает `Ядро: API 0.1.0 — OK` для примерного манифеста.

## Коды завершения CLI

| Код | Значение |
|---|---|
| `0` | Успех |
| `1` | Ошибка Meng или файла манифеста; текст содержит `MENG-xxxx` |
| `2` | Неверные аргументы команды |

## Что сейчас проверено, а что ещё нет

В песочнице сборка и тесты выполнены для цели `wasm32-wasip1` с помощью
rustc 1.100.1, запущенного через WebAssembly. Это проверяет сам код ядра,
но **не заменяет сборку MSVC на вашем компьютере с Windows 10**. Команда
`powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build.ps1`
создана для проверки рабочей среды разработчика.

На Android и в браузере сборка будет проверена отдельно на соответствующих
этапах; результат `wasm32-wasip1` здесь не означает готовность приложения
к Android или браузеру.

## GitHub Actions

Файл [`.github/workflows/ci.yml`](../.github/workflows/ci.yml) запускается
при `push`, `pull_request` и вручную через `workflow_dispatch`.
Матрица использует `windows-2022` и `ubuntu-latest`, установку Rust 1.85.0
и цель `wasm32-wasip1`. Workflow выполняет:

```text
cargo build --workspace --locked
cargo test --workspace --locked
cargo build --workspace --target wasm32-wasip1 --locked
cargo run --quiet --locked -p meng-cli -- version
cargo run --quiet --locked -p meng-cli -- demo
cargo run --quiet --locked -p meng-cli -- check examples/demo-module/meng.module
```

GitHub-hosted Windows проверяет среду разработки, а не целевое
Android-приложение. Локальный запуск `scripts/build.ps1` на вашем ПК с
Windows 10 остаётся отдельной проверкой рабочей среды.

## Фактический результат первой проверки

Проверка выполнена 2026-12-29 в песочнице Linux с rustc 1.100.1
(`20ddd0171`, сборка из исходного архива) через wasmtime:

- ядро, unit-тесты, интеграционные тесты и CLI собраны для
  `wasm32-wasip1` без предупреждений компилятора;
- unit-тесты: **30 passed, 0 failed**;
- интеграционные тесты: **7 passed, 0 failed**;
- `meng version` и `meng demo`: код завершения `0`;
- `meng check` для правильного манифеста: код `0`;
- `meng check` для манифеста с требованием `>=9.0.0`: код `1` и ошибка
  `MENG-1006` (несовместимость с ядром `0.1.0`).

Это не результат `cargo test` на Windows/MSVC и не тест Android или браузера.
Финальную проверку рабочей среды Windows 10 выполняет команда из начала
dокумента; Android-приложение будет проверено отдельно на Android-этапах.
