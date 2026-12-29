# Android host для Meng

Это минимальный реальный Android-проект, а не пустой shell. `MainActivity`
вызывает Rust `meng-core` через C++/JNI-мост и показывает:

- версию API ядра;
- результат проверки примерного манифеста `demo-module`.

Сейчас собирается debug APK только для `arm64-v8a`. Это первый Android host;
полная функциональность движка и тесты на устройстве ещё впереди.

## Сборка в GitHub Actions

Workflow [Android APK](../../.github/workflows/android.yml) устанавливает
JDK 17, Rust 1.85.0 с target `aarch64-linux-android`, Android SDK 35,
Build Tools 34.0.0, NDK 27.0.12077973 и CMake 3.22.1. После успешной сборки
APK загружается как artifact `meng-android-debug-apk`.

Запустить workflow можно в разделе **Actions → Android APK → Run workflow**
на ветке `arena/ffcb9845-meng`.

## Локальная сборка на Windows 10

Windows 10 здесь — только среда разработки. Нужны JDK 17, Android SDK/NDK,
CMake и Rust с target `aarch64-linux-android`. В PowerShell из корня
репозитория:

```powershell
rustup target add aarch64-linux-android
Set-Location platforms\android
.\gradlew.bat --no-daemon assembleDebug
```

Перед запуском задайте `ANDROID_HOME` на установленный Android SDK и установите
NDK `27.0.12077973` и CMake `3.22.1` через SDK Manager. Готовый файл:

```text
platforms\android\app\build\outputs\apk\debug\app-debug.apk
```

Не публикуйте `local.properties` и каталог `app/build` в Git: они содержат
локальные пути и собранные артефакты.
