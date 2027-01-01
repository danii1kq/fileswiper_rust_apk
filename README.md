<p align="center">
  <img src="src/ui/logo.svg" width="92" alt="">
</p>

<h1 align="center">FileSwiper</h1>

<p align="center">
  <strong>Sort through your Android files one swipe at a time.</strong><br>
  Pick a month, open a file to take a closer look, and review your choices before moving anything to Trash.
</p>

<p align="center">
  <strong>English</strong> · <a href="README-ru.md">Русский</a>
  &nbsp;&nbsp;|&nbsp;&nbsp;
  <a href="#how-it-works">How it works</a> · <a href="#build-the-apk">Build the APK</a> · <a href="#development">Development</a>
</p>

<p align="center">
  <img src="docs/screenshots/months-light.png" width="30%" alt="Month picker showing file counts and sizes">
  &nbsp;
  <img src="docs/screenshots/deck-dark.png" width="30%" alt="A card with a sample image and a folder button">
  &nbsp;
  <img src="docs/screenshots/review-light.png" width="30%" alt="The review list with one file marked and an option to remove it from the list">
</p>

<p align="center">
  <sub>FileSwiper 1.6.0 · Russian interface · Light and dark themes · Sample data in NSH and Chromium</sub>
</p>

## How it works

After [granting access](docs/screenshots/access-light.png), you see [the month picker](docs/screenshots/months-dark.png) with file counts, sizes, and progress. Choose a month to open [the first card](docs/screenshots/deck-dark.png), or choose **За всё время** for all dates. Files with no usable date appear under **Без даты**.

As you scroll, month covers load from accessible photos and video frames. A file-type icon stands in for missing thumbnails. Tap a cover to start or resume. Months always start with the most recent. Each month opens on the earliest unreviewed file by default. Cards show the local date and time to the second. The viewer identifies whether the timestamp is the capture, modification or addition time. Select [Случайно](docs/screenshots/shuffle.png) and tap a month or **За всё время** to shuffle without replacement. Resume across launches or reshuffle a finished selection with **Посмотреть заново**. Pending marks are preserved.

Combine types such as photos and videos. Use **Все** to reset the filter. [Progress](docs/screenshots/progress.png) reflects decisions across modes for the selected types. Swipe the file-type strip sideways to reach documents. The [bottom sheet](docs/screenshots/filters-dark.png) controls sorting and storage access. Marks stay in one list across months.

| Action | What happens |
| :--- | :--- |
| **Tap the card** | Open the built-in viewer. Go back to the same card without making a decision. |
| **Tap the folder by the file name** · Показать в папке | Ask the file manager to show the containing folder from the card or the viewer. If no app handles directories, FileSwiper opens the system picker. Some providers ignore the starting location. |
| **Swipe left** · Убрать | Mark the file for review. The original stays in place. |
| **Swipe right** · Оставить | Keep the file and move to the next card. |
| **Tap the center arrow** | Undo the last swipe. |
| **Open the trash icon** | Check the list and total size, unmark individual files, then confirm up to 100 files at once. |

Drag [left](docs/screenshots/swipe-left.png) or [right](docs/screenshots/swipe-right.png) to uncover the next card. Release when the corresponding button grows, or tap the button directly. Undo brings the file back from the same side. Reduced motion disables the flight.

The last swipe in a month opens only that month's marks for the active file types. If there are none, you can undo the last decision on the completion screen. The trash icon on the home screen always opens all marks, including other months and types.

Swipe as many files as you want. Review up to 100 per confirmation. Tap a thumbnail to inspect a file, then go back to the same row. Removing a mark never adds another file to the group. For 105 photos, keeping one of the first 100 leaves 99 to confirm and 5 to review separately. Unconfirmed files stay marked.

[Продолжить](docs/screenshots/resume-dark.png) returns to the last unfinished selection with its original month, file types, and order, even after changing the home filters.

### Built-in viewer

Pinch to zoom and pan photos, flip through PDF pages, or read text. Tap a device video or audio track to play inside the card. Pause, scrub or jump ten seconds at a time. Tap its name for the separate viewer. Playback depends on Android's codecs.

Eligible JPEG, PNG and WebP photos up to 3 MiB and 13 MP use original bytes. Other images up to 24 MiB use bounded decoding with orientation correction. The card falls back to a thumbnail when needed. Text is limited to the first 128 KiB. You can also open supported files in another app with temporary read access to that file alone.

> [!WARNING]
> **Confirmation moves real files to Android's Trash.** This debug build still needs on-device verification. Try it with disposable files first. Recovery depends on your device and storage provider. FileSwiper cannot restore files or empty Trash, and moving files there may not free space immediately.

## Storage and privacy

| Mode | Access |
| :--- | :--- |
| **Android 11+** | Choose **Дать доступ ко всем файлам** and enable *All files access* in Android settings. FileSwiper uses Android's MediaStore index to find files and request moves to Trash. |
| **Android 8-10** | Read-only browsing of shared storage. |
| **Manual selection** | Choose **Выбрать вручную** to open up to 200 files in the Android picker. This mode is read-only and works without broad storage access. |

The automatic list excludes hidden files, `Android/data`, `Android/obb`, and anything outside the MediaStore index. Android may decline a move to Trash. FileSwiper checks the result before counting a file as moved.

No account is required. FileSwiper keeps decisions and progress in a private SQLite database excluded from backups. It does not upload files or the catalog. External viewers and cloud document providers may use the network.

To clear shared-storage history, revoke *All files access* in Android settings and reopen FileSwiper. Permissions for manually selected documents are managed separately.

## Build the APK

Install Node.js and npm to build [Konsta UI](https://github.com/konstaui/konsta) locally. Tested with Node.js 26. The `nsh.cmd` wrapper builds the page for the embedded WebView. It loads directly from the APK at runtime.

The following commands use **PowerShell on Windows** from the repository root.

1. Install [NSH 0.11.1 and Rust](https://nsh.dev/docs/installation/), JDK 21, and a C/C++ toolchain. The Windows build was tested with Rust GNU and MinGW-w64.
2. Install the [Android SDK](https://nsh.dev/docs/android/) with Platform 36, Build Tools 35.0.1, Platform Tools, and NDK r29. Set `JAVA_HOME` and `ANDROID_HOME` if you use custom paths.
3. Add the ARM64 target and build:

```powershell
npm ci --prefix web
npm run check --prefix web
rustup target add aarch64-linux-android
.\nsh.cmd component add android
.\nsh.cmd check
.\nsh.cmd build App.tsx
.\nsh.cmd test
.\nsh.cmd package App.tsx --target android --abi arm64-v8a
```

**Output:** `.nsh\out\FileSwiper.apk` · ARM64 · min SDK 26 · target SDK 36. NSH uses a debug key by default. For distribution, use [your own signing key](https://nsh.dev/docs/packaging/).

<details>
<summary>Run on a phone or build for an emulator</summary>

Enable USB debugging and authorize the computer on the phone, then choose one command:

```powershell
# Development mode with live TSX updates
.\nsh.cmd run App.tsx --target android

# Install and launch a standalone APK
.\nsh.cmd package App.tsx --target android --abi arm64-v8a --run
```

To include 32-bit ARM and x86_64 alongside ARM64:

```powershell
rustup target add armv7-linux-androideabi x86_64-linux-android
.\nsh.cmd package App.tsx --target android --abi arm64-v8a,armeabi-v7a,x86_64
```

</details>

## Development

| Path | Responsibility |
| :--- | :--- |
| [`App.tsx`](App.tsx) · [`src/FileSwiper.tsx`](src/FileSwiper.tsx) | Native module setup, navigation, and app lifecycle |
| [`web/`](web/) · [`src/controller.ts`](src/controller.ts) | Konsta UI, gestures and command handling |
| [`src/ui/`](src/ui/) · [`nsh.json`](nsh.json) | Native viewer and Android configuration |
| [`ext/fileswiper-native/`](ext/fileswiper-native/) | Rust review queue, file identity checks, SQLite, and Android storage operations |
| [`App.test.tsx`](App.test.tsx) · [`web/test.mjs`](web/test.mjs) | NSH and Chromium tests without a phone |

Keep the NSH CLI version aligned with `nsh-core` in [`Cargo.toml`](ext/fileswiper-native/Cargo.toml). Run `.\nsh.cmd check` after changing the Rust API to regenerate TypeScript definitions. To run the Rust tests separately:

```powershell
cargo test --manifest-path ext/fileswiper-native/Cargo.toml --target-dir target --locked
```

**More documentation (in Russian):** [Android storage and Trash](docs/android.md) · [Verification checklist](docs/verification.md) · [Android test app](android/probe/README.md)

## License

FileSwiper is available under the [MIT License](LICENSE). Third-party dependencies retain their own licenses.

See [photo, font and component credits](web/NOTICE.md).
