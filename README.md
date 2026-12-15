# Drape

A small Windows privacy utility by **N3moStudio**, written in Rust. Blur a rectangle, cover every monitor or bring up a solid curtain instantly. Home keeps all five shortcuts visible.

**Download for Windows 11** · [x64 for Intel and AMD](https://github.com/N3moStudio/Drape/releases/download/v0.2.0/Drape-0.2.0-windows-x64.exe) · [ARM64 for Windows on Arm](https://github.com/N3moStudio/Drape/releases/download/v0.2.0/Drape-0.2.0-windows-arm64.exe) · [SHA-256 checksums](https://github.com/N3moStudio/Drape/releases/download/v0.2.0/SHA256SUMS.txt)

Open the executable to start. Both builds are portable and unsigned.

![Drape Home in the dark Minimal layout](docs/split.png)

## Cover part of your screen

Press **Ctrl + Alt + B** or click **Blur an area**, then drag over the content you want to hide. Repeat to cover more areas. Press **Esc** or right-click to cancel a selection. Remove the latest area with **Ctrl + Alt + U**, or choose **Cover areas → Clear all**.

If another app owns a default shortcut, Drape tries adding **Shift** and remembers the available combination. Check **Home** or the tray menu for the keys that work on your PC. Change them in **Shortcuts**. A busy custom shortcut stays marked **Busy** until you change it or it becomes available on restart.

| Action | Default shortcut |
| --- | --- |
| Draw an area | Ctrl + Alt + B |
| Cover or restore all displays | Ctrl + Alt + H |
| Remove the last area | Ctrl + Alt + U |
| Show an instant solid cover | Ctrl + Alt + P |
| Cycle through blur, solid and wallpaper | Ctrl + Alt + N |

Double-click a full-screen cover or press **Esc** while it has focus to restore your displays. Closing the settings window keeps shortcuts available by default. Use **General → Quit** to exit.

## Appearance and performance

Choose the **Night** theme and **Minimal** layout for the view above. [Compact](docs/compact.png) and [Panorama](docs/panorama.png) are also available under **Appearance**. The preview moves below the shortcuts when the window is narrow.

Drape uses native Win32 controls and a one-time, reduced-resolution snapshot for each frosted cover. It blurs the pixels in memory and changes only the window opacity during fades. Reversing a fade reuses the same cover. The animation timer stops when the fade ends. **Reduce motion** skips fades, as does disabling Windows animations. **AutoVeil** checks inactivity once a second when enabled.

## Privacy

- **Solid** covers hide details that can remain visible through a blur. Selections stay in place when content moves beneath them. New settings apply to new areas.
- Drape provides visual cover. Apps, system previews and recordings can still expose content. Use **Win + L** to lock Windows when you step away.
- Optional Windows Hello verification applies to quitting and turning off that option. It does not gate removal of covers.
- Settings live in `%LOCALAPPDATA%\N3moStudio\Drape\settings.json`. The eight most recent actions stay in memory for the session when Activity is enabled. Drape saves no captured pixels to disk.

## Build and test

Use Windows 11, stable Rust with the MSVC toolchain, the Windows SDK and Visual Studio C++ Build Tools. Run these commands in the project folder.

```powershell
cargo build --release --locked
cargo test --release --locked
cargo clippy --release --locked --all-targets -- -D warnings
```

To include native integration tests and regenerate the previews, run `cargo test --release --locked -- --include-ignored`. These tests briefly register global hotkeys and exercise hidden layered windows using a small in-memory desktop sample. The published previews use generated scenery.

To package ARM64 and x64 executables, install both Rust MSVC targets and matching C++ build tools, then run `.\scripts\package.ps1`. It writes unsigned builds and SHA-256 checksums to `dist`. Windows on Arm can run both test suites with x64 emulation.

## Credits

The original [ScreenVeil](https://github.com/SalmaGz/ScreenVeil-Download) application and concept are by **SalmaGz** (© 2026). Drape is an independent Rust implementation by **N3moStudio** with its own interface, artwork and code. No ScreenVeil source, assets or binaries are included.
