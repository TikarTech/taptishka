# Taptishka Terminal

Taptishka is a Windows-focused branded build of [Rio Terminal](https://github.com/raphamorim/rio), based on upstream version **0.6.1**.

On top of Rio, Taptishka has its own branding, icon and installer look, and a short fade-in for typed characters. Everything else follows the original Rio 0.6.1 source.

## Shortcuts

- Ctrl+C copies the selection; without a selection it interrupts as usual.
- Ctrl+V pastes. Programs no longer receive Ctrl+V themselves.
- Ctrl+Alt+P opens a PowerShell tab, Ctrl+Alt+C a cmd tab.

## Typing animation

A character you type fades in over 90 ms when the shell echoes it. Input is not delayed. Program output, scrollback, pasted text and full-screen (alternate screen) programs are not animated. To turn it off:

```toml
[effects]
input-fade = false
```

## Build (Windows x64)

Open **Actions → Build Taptishka (Windows x64) → Run workflow**, then download the `Taptishka-windows-x64` artifact from the completed run. It contains `Taptishka-Setup.exe`, `taptishka.exe` and the ConPTY files. The workflow also installs and uninstalls the result on the runner before uploading it.

To build locally on Windows you need the Rust toolchain from `rust-toolchain.toml`, the MSVC build tools and Inno Setup 6.7 or newer 6.x. Run the steps in `.github/workflows/build.yml`. The installer script is `misc/windows/installer/taptishka.iss`.

## Installer

- Windows 11 rounds the window corners (`[window] windows-corner-preference` overrides this).
- With tabs enabled, tabs and the window buttons share one title bar. `[window] decorations = "Disabled"` removes it.
- Installs to `C:\Program Files\Taptishka` (x64 Windows 10 1809 or newer).
- Optional: user PATH entry, desktop shortcut, Start Menu shortcut.
- Uninstalling removes the files, the shortcuts and the PATH entry the installer added. If that user is not signed in during uninstall, the PATH entry remains.

Existing Rio configuration files remain in their original configuration directory for compatibility.

## Credits and license

Based on Rio Terminal by Raphael Amorim and contributors. Original license notices and source licenses are preserved. See [LICENSE](LICENSE).
