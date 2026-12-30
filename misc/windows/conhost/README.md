# Bundled ConPTY

Taptishka's Windows installer ships `conpty.dll` and
`OpenConsole.exe` from the Windows Terminal project next to `taptishka.exe`,
so Taptishka drives a modern pseudoconsole instead of the one built into
Windows. The in-box ConPTY on most Windows builds predates 1.22 and
rewrites what programs print: image protocols (sixel, iTerm2, kitty
graphics) never reach Taptishka, and the cursor position a TUI leaves behind
is lost, which puts the IME candidate window in the wrong place. The
modern host passes the output through unchanged (rio#1759, rio#2031).

The files are not in the repository. `fetch.ps1` downloads the
`Microsoft.Windows.Console.ConPTY` NuGet package (MIT, published by
Microsoft, <https://www.nuget.org/packages/Microsoft.Windows.Console.ConPTY>),
checks its SHA-256 against the one pinned in the script, checks that
each file carries a valid Microsoft Authenticode signature, and lays out
the x64 files in `amd64/` here, which git ignores. The build workflow
runs it before packaging. Run it yourself on Windows to build a package
locally; elsewhere it checks the hash and lays out nothing, since
signatures cannot be checked there. The binaries keep Microsoft's
Authenticode signature and must not be re-signed. `LICENSE` here is
the project's MIT notice and ships beside the files as
`LICENSE-ConPTY.txt`, as the license requires.

## Layout

- `conpty.dll` sits next to `taptishka.exe` and matches its architecture.
  Taptishka loads it from that directory only, by full path; a copy on `PATH`
  or in the working directory is never used, and without one Taptishka falls
  back to the Windows API. The log line `Using conpty.dll for
  pseudoconsole` confirms the bundled host is in use; a DLL that is
  there but cannot be loaded (wrong architecture, say) is logged with
  the reason.
- `OpenConsole.exe` matches the machine. `conpty.dll` looks for it
  beside itself, then in an `x64/` folder, and without one it silently
  falls back to the in-box `conhost.exe`. Taptishka ships it in `x64/`.
- The installer can append `C:\Program Files\Taptishka` to the user PATH.

## Updating

1. Pick a version from the package's version list. Stable versions have
   no `-preview` suffix.
2. In `fetch.ps1`, set `$Version`, then run
   `pwsh misc/windows/conhost/fetch.ps1 -SkipHash` and copy the printed
   SHA-256 into `$Sha256`.
3. Run the script again without `-SkipHash`, build the installer,
   and check on a Windows machine that images render in a program such
   as yazi and that leaving a TUI restores the screen.

Pin nothing below 1.25.260930003. Early 1.22 builds did not restore
the main screen when a TUI exited and repainted stale content on
resize (microsoft/terminal #17817, #16879); 1.24.260710001 still broke
yazi previews for one reporter; 1.25.260930003 and later fixed every
report so far.
