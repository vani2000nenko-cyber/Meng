# Meng

Meng — переиспользуемый движок для приложений и игр. Ядро написано на Rust,
поверх него будут строиться нативный C++-слой, Android- и Web-интеграции,
а также SDK для создания модулей и приложений.

**Целевой продукт — Android-приложение.** Windows 10 используется только
как среда разработки и сборки инструментов, а не как целевая платформа.

## Что уже работает — этап 1

- `meng-core`: версии и совместимость, манифесты модулей, реестр модулей,
  жизненный цикл `registered → enabled ⇄ disabled`, возможности модулей,
  кооперативный TaskMang и изолированное хранилище.
- `meng-cli`: команды `version`, `check` и `demo`.
- 30 юнит-тестов и 7 интеграционных тестов ядра.
- Сборка ядра, тестов и CLI для `wasm32-wasip1` проверена в песочнице.
- Инструкции для Windows 10: [docs/INSTALL.md](docs/INSTALL.md).

**Важно:** пока это не Android-приложение: нет загрузки внешних модулей
и браузерного runtime. C++, Android, WebAssembly-модули, SDK и остальные
этапы идут после
проверенной сборки и тестирования предыдущих этапов. Подробный план —
[docs/ROADMAP.md](docs/ROADMAP.md).

## Подготовка рабочей среды на Windows 10

Откройте PowerShell **в корне папки репозитория** и выполните:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build.ps1
```

Затем проверьте CLI:

```powershell
cargo run -p meng-cli -- version
cargo run -p meng-cli -- demo
cargo run -p meng-cli -- check examples\demo-module\meng.module
```

Перед первой сборкой установите Rust и Microsoft C++ Build Tools;
пошагово это описано в [документации по установке](docs/INSTALL.md).
GitHub для локальной работы не нужен.

## Структура

```text
crates/meng-core/   Rust-ядро движка
crates/meng-cli/    Командная строка Meng
examples/           Примеры манифестов
docs/               Архитектура, установка, сборка, API и безопасность
scripts/            Автоматическая сборка и тестирование
```

## GitHub Actions

Workflow [CI](.github/workflows/ci.yml) проверяет сборку ядра, тесты,
Wasm-сборку и команды CLI на Windows и Ubuntu с Rust 1.85.0. Это проверка
среды разработки, а не готового Android-приложения. Локальная проверка на
вашем компьютере с Windows 10 описана в [инструкции](docs/INSTALL.md).

## Документация

- [Архитектура](docs/ARCHITECTURE.md)
- [Установка](docs/INSTALL.md)
- [Сборка и тестирование](docs/BUILD.md)
- [Справочник API](docs/API_REFERENCE.md)
- [Разработка модулей](docs/MODULE_DEVELOPMENT.md)
- [Безопасность](docs/SECURITY.md)
- [Android](docs/ANDROID.md)
- [Web](docs/WEB.md)
- [SDK](docs/SDK.md)
- [Дорожная карта](docs/ROADMAP.md)

Будущий проект **MMine Host** останется отдельным репозиторием. Meng будет
предоставлять ему стабильный API движка, не смешивая чужой код с ядром.
