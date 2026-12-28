# FileSwiper

Минимальный шаблон [Native Shell](https://nsh.dev/docs/getting-started/) для Android 8.0 и новее. На экране один счётчик. TSX обрабатывает нажатия, Rust хранит число до закрытия приложения. Эта версия не просматривает и не удаляет файлы.

## Быстрый старт в PowerShell

Выполняйте команды из корня проекта. Обёртка `nsh.cmd` подставляет локальные пути к инструментам только на время команды.

```powershell
.\nsh.cmd check
.\nsh.cmd test
.\nsh.cmd package App.tsx --target android --abi arm64-v8a
```

APK появится в `.nsh\out\FileSwiper.apk`. Для первого запуска на подключённом телефоне включите отладку по USB, подтвердите подключение и выполните одну из команд.

```powershell
# Режим разработки с обновлением TSX при сохранении
.\nsh.cmd run App.tsx --target android

# Установить и открыть автономную сборку
.\nsh.cmd package App.tsx --target android --abi arm64-v8a --run
```

Чтобы включить в APK также 32-битный ARM и x86_64 для эмулятора, укажите все три архитектуры.

```powershell
.\nsh.cmd package App.tsx --target android --abi arm64-v8a,armeabi-v7a,x86_64
```

Первый запуск Cargo для каждой архитектуры занимает время. По умолчанию NSH подписывает APK отладочным ключом. Для публикации нужен [собственный ключ](https://nsh.dev/docs/packaging/).

## Где менять приложение

- `App.tsx` содержит экран и импорт `Counter` из `fileswiper-native`.
- `ext/fileswiper-native/src/lib.rs` содержит класс на Rust и его регистрацию через `#[native_module]`.
- `App.test.tsx` проверяет нажатия и сброс счётчика без телефона.
- Для нового приложения задайте свои `name` и `id` в `nsh.json`. Этот пример использует `io.github.danii1kq.fileswiper`. Поле `dependencies` связывает TSX с локальным модулем.
- После изменения API Rust выполните `.\nsh.cmd check`. NSH обновит типы в `.nsh/types/` автоматически.
- В шаблоне задано `"capabilities": {}`. Счётчику не нужны уведомления или доступ к файлам. При добавлении функций явно настройте [возможности NSH](https://nsh.dev/docs/sandbox-and-capabilities/) и нужные разрешения Android.

## На другом компьютере

Установите [NSH 0.11.1 и Rust](https://nsh.dev/docs/installation/), JDK 21 и [Android SDK](https://nsh.dev/docs/android/) с платформой 36, Build Tools 35.0.1, Platform Tools и NDK r29. Для Rust на Windows нужен также подходящий компилятор C/C++. Сборка проверена с Rust GNU и MinGW-w64.

Укажите `JAVA_HOME` и `ANDROID_HOME`, если инструменты находятся вне стандартных путей. Обёртка ищет JDK 21 в `%USERPROFILE%\sdk`, Android SDK в `%LOCALAPPDATA%\Android\Sdk`, а NSH в `%LOCALAPPDATA%\nsh\bin` и PATH. Версия CLI должна совпадать с версией `nsh-core` в `ext/fileswiper-native/Cargo.toml`.

```powershell
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
.\nsh.cmd component add android
```

Чтобы создать ещё один проект в соседней папке с теми же настройками Windows, выполните команды ниже. Файл `.cargo/config.toml` включает для MinGW функции Windows 10, которые использует QuickJS.

```powershell
.\nsh.cmd init ..\my-app --template mixed
Copy-Item .\nsh.cmd ..\my-app\
Copy-Item .\.cargo ..\my-app\ -Recurse
```

Подробнее о [модулях на Rust](https://nsh.dev/docs/nshm/).
