# Drape

A small Windows privacy utility by **N3moStudio**, written in Rust. Blur a rectangle, cover every monitor or bring up a solid curtain instantly. Home keeps all five shortcuts visible.

**[Download for Windows 11](https://github.com/N3moStudio/Drape/releases/latest)** · Choose **x64** for Intel and AMD or **ARM64** for Windows on Arm. Each release includes SHA-256 checksums.

If an older version is running, quit it from the tray first. Open the new executable to start. Both builds are portable and unsigned.

![Drape Home with the five current keyboard shortcuts](docs/split.png)

## Cover part of your screen

Press **Ctrl + Alt + B** or click **Blur an area**, then drag over the content you want to hide. Repeat to cover more areas. Press **Esc** or right-click to cancel a selection. Remove the latest area with **Ctrl + Alt + U**, or choose **Settings → Cover areas → Clear all**.

If another app owns a default shortcut, Drape tries adding **Shift** and remembers the available combination. Check **Home** or the tray menu for the keys that work on your PC. Change them in **Shortcuts**. A busy custom shortcut stays marked **Busy** until you change it or it becomes available on restart.

| Action | Default shortcut |
| --- | --- |
| Draw an area | Ctrl + Alt + B |
| Cover or restore all displays | Ctrl + Alt + H |
| Remove the last area | Ctrl + Alt + U |
| Show an instant solid cover | Ctrl + Alt + P |
| Cycle through blur, solid and wallpaper | Ctrl + Alt + N |

Double-click a full-screen cover or press **Esc** while it has focus to restore your displays. Closing the settings window keeps shortcuts available by default. Use **Settings → General → Quit** or **Quit Drape** in the tray to exit.

## Appearance and performance

Home puts area selection first and shows each registered shortcut as individual keys. Open **Settings → Appearance** for the **Night** theme and **Drape** layout shown above, or try [List](docs/compact.png) and [Panorama](docs/panorama.png). **Esc** goes back one level.

Drape uses native Win32 controls and a one-time, reduced-resolution snapshot for each frosted cover. It blurs the pixels in memory and changes only the window opacity during fades. Reversing a fade reuses the same cover. The animation timer stops when the fade ends. **Reduce motion** skips fades, as does disabling Windows animations. **AutoVeil** checks inactivity once a second when enabled.

## Privacy

- **Solid** covers hide details that can remain visible through a blur. Selections stay in place when content moves beneath them. New settings apply to new areas.
- Drape provides visual cover. Apps, system previews and recordings can still expose content. Use **Win + L** to lock Windows when you step away.
- **Settings → Protection → Verify before closing** uses the Windows Security prompt for the close button, Alt+F4, Quit from General or the tray, and changes to the protection switch. Cancelling or failing verification leaves Drape running. Windows handles verification. Drape never sees your PIN or fingerprint.
- The first time Drape 0.3 detects Windows Hello on a new or upgraded setup, it enables verification. An explicit opt-out in 0.3 persists. On a PC without Windows Hello set up, the switch starts off. Once enabled, a verification error will keep the window open.
- This setting covers normal app exits. Minimizing, drawing or dismissing a cover, ending the process externally and signing out are outside its scope.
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

[Geist Sans and Geist Mono](https://vercel.com/font) by the Geist Project Authors are bundled as [subsets](assets/fonts) under the [SIL Open Font License 1.1](assets/fonts/OFL.txt). The fonts load privately in Drape.

The original [ScreenVeil](https://github.com/SalmaGz/ScreenVeil-Download) application and concept are by **SalmaGz** (© 2026). Drape is an independent Rust implementation by **N3moStudio** with its own interface, artwork and code. No ScreenVeil source, assets or binaries are included.
