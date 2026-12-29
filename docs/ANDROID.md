# Android — целевая платформа

**Итоговое приложение Meng должно быть для Android.** Windows 10 используется
только как среда разработки и сборки host-инструментов. Android-слой пока не
реализован: текущий репозиторий содержит Rust Core, CLI и CI, но не APK/AAB.

Этот документ фиксирует согласованный набор инструментов для первого
Android-проекта и требования компьютера разработчика с Windows 10.

## Целевой результат

Итоговым результатом будет реальный Android-проект в `platforms/android`,
собирающий native library и APK/AAB. Rust Core и CLI сами по себе не являются
Android-приложением.

## Закреплённый набор

| Инструмент | Версия | Назначение |
|---|---|---|
| Rust + Cargo | 1.85.0 | Уже закреплены в `rust-toolchain.toml` |
| Android Gradle Plugin | 8.7.0 | Сборка Android-проекта; поддерживает API level 35 |
| Gradle | 8.9 | Требуемая Gradle-версия для AGP 8.7 |
| JDK | 17 | Запуск Gradle и Android build plugin |
| Android SDK Platform | 35 (Android 15) | `compileSdk = 35` |
| Android SDK Build Tools | 34.0.0 | Версия по умолчанию для AGP 8.7 |
| Android NDK | 27.0.12077973 (r27 LTS) | Native/C++ слой для Android |
| CMake | 3.22.1 | Фиксированная версия для первого CMake-проекта |
| Целевой ABI | `aarch64-linux-android` | Большинство современных Android-устройств |
| ABI эмулятора | `x86_64-linux-android` | Вторая цель для тестирования |

AGP 8.7 требует Gradle 8.9 и JDK 17, поддерживает API level 35 и использует
NDK 27.0.12077973 и Build Tools 34.0.0 как версии по умолчанию. Gradle
официально поддерживает Windows 10 AMD64. Поэтому предложенный набор
согласован между собой, а не взят из несвязанных инструкций.

**CMake 3.22.1 фиксируется как версия первого проекта.** Её фактическая
сборка с выбранным NDK будет проверена на Android-этапе; до появления C++
код не считаем проверенным только потому, что версии известны.

Источники совместимости:

- [AGP 8.7 — таблица версий](https://developer.android.com/build/releases/agp-8-7-0-release-notes)
- [Gradle — Compatibility Matrix](https://docs.gradle.org/current/userguide/compatibility.html)
- [Java versions in Android builds](https://developer.android.com/build/jdks)
- [NDK — CMake](https://developer.android.com/ndk/guides/cmake)

## Почему без Android Studio сразу

Android Studio не нужна для минимальной сборки. Для Windows 10 проще
использовать Android Command-line Tools, SDK Manager, Gradle Wrapper и
консоль. Это заранее исключает зависимость от системных требований новой
версии IDE. При необходимости Android Studio можно добавить позже, но
версии Gradle/AGP/JDK останутся теми же.

## Порядок реализации

1. Завершить и проверить Rust core на компьютере разработчика Windows 10.
2. Реализовать C++ Native Layer и интеграцию Rust/C++ (этапы 3–4).
3. Зафиксировать C ABI и формат ошибок для Android.
4. Добавить Android target Rust и NDK toolchain для `aarch64-linux-android`.
5. Создать реальный Android-проект с Gradle Wrapper и pinned версией AGP.
6. Собрать native library через CMake и NDK.
7. Проверить на эмуляторе и физическом устройстве, включая жизненный цикл
   приложения и отсутствие фоновой работы движка.

До выполнения этих шагов инструкции по сборке APK не должны выдаваться
за проверенные. Тестирование Android — отдельный финальный критерий этапа 15.
