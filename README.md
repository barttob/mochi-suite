<div align="center">

<picture>
<source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/barttob/mochi/main/assets/brand/logo-dark.svg">
<img src="https://raw.githubusercontent.com/barttob/mochi/main/assets/brand/logo.svg" alt="Mochi" height="130">
</picture>

# Mochi Suite

A small, soft desktop for Windows 11, in three native Rust programs.<br>
This is where they come together: what each one is, and one installer for all of them.

**[Website](https://barttob.github.io/mochi-suite/)** · **[Install](#install)** · **[Mochi Shell](#mochi-shell)** · **[Mochi Files](#mochi-files)** · **[Mochi Tiles](#mochi-tiles)** · **[This repository](#this-repository)**

</div>

| | What it does | Takes the place of | Repository |
| --- | --- | --- | --- |
| **Mochi Shell** | Bar, launcher, Start menu, window switcher, quick settings and an island | Taskbar, Start, Alt+Tab, Windows Search | [barttob/mochi](https://github.com/barttob/mochi) |
| **Mochi Files** | A quick, calm file explorer | File Explorer, if you want it to | [barttob/mochi-files](https://github.com/barttob/mochi-files) |
| **Mochi Tiles** | A tiling window manager | Placing windows by hand | [barttob/mochi-tiles](https://github.com/barttob/mochi-tiles) |

Each works without the others. Together they share one look: colours, corners, fonts and motion are set in Mochi Shell,
and the other two follow.

## Install

> [!WARNING]
> **Mochi is an alpha.** Expect rough edges, and please report them in the repository of the program concerned.

1. Download [`MochiSuiteSetup.exe`](https://github.com/barttob/mochi-suite/releases/latest/download/MochiSuiteSetup.exe).
2. Run it. It has no code signing certificate, so Windows SmartScreen may warn you: choose **More info**, then **Run anyway**.
3. Choose what you want and click **Install**.

The installer carries none of the three programs. It downloads the newest release of each one you choose from its own
repository, checks it, and installs it for your user only, without administrator rights. Run it again at any time to add
another program or to update the ones you have.

**When it is done**, Mochi Shell is running and hides the Windows taskbar until you quit it, and Mochi Files opens a window. Mochi
Tiles waits until you start it, since it moves the windows you have open.

**Uninstall:** open Windows **Settings → Apps → Installed apps**. Each program is listed there by itself and asks whether to
keep your settings.

Would you rather have a single program's own setup? Take it from the releases of
[Shell](https://github.com/barttob/mochi/releases/latest), [Files](https://github.com/barttob/mochi-files/releases/latest) or
[Tiles](https://github.com/barttob/mochi-tiles/releases/latest).

## Mochi Shell

A desktop shell: the Bar in place of the taskbar, Pop to find anything, Box as the Start menu, Flip for Alt+Tab, and the Blob, an
island for music, calendar, timers, clipboard and files.

<img src="https://raw.githubusercontent.com/barttob/mochi/main/docs/screenshots/desktop.png" alt="Mochi's Bar along the top of the screen, with the Blob open" width="100%">

[Read more](https://github.com/barttob/mochi#readme) · [Every setting](https://github.com/barttob/mochi/blob/main/docs/config.md) · [Privacy](https://github.com/barttob/mochi/blob/main/docs/privacy.md)

## Mochi Files

A file explorer with tabs, two folders side by side, columns, previews with Space, search while you type, renaming of many files at
once, and undo. Explorer stays as it is unless you choose to open folders here.

<img src="https://raw.githubusercontent.com/barttob/mochi-files/main/docs/screenshots/list.png" alt="Mochi Files showing a folder of pictures as a list" width="100%">

[Read more](https://github.com/barttob/mochi-files#readme) · [Every setting](https://github.com/barttob/mochi-files/blob/main/docs/config.md)

## Mochi Tiles

A tiling window manager with four layouts, workspaces for each screen, tabbed groups, a scratchpad and rules. Quitting puts every
window back where it was, and `mochi-tiles restore` does so whatever happens.

<img src="https://raw.githubusercontent.com/barttob/mochi-tiles/main/assets/pictures/dwindle-dark.png" alt="Six windows, each half as large as the one before it" width="50%">

[Read more](https://github.com/barttob/mochi-tiles#readme) · [Every setting](https://github.com/barttob/mochi-tiles/blob/main/docs/config.md) · [Privacy](https://github.com/barttob/mochi-tiles/blob/main/docs/privacy.md)

## This repository

| Branch | What is on it |
| --- | --- |
| `main` | This page, and nothing else |
| [`release`](https://github.com/barttob/mochi-suite/tree/release) | The installer's code. A push there with a new version in `Cargo.toml` publishes it |
| [`website`](https://github.com/barttob/mochi-suite/tree/website) | The [website](https://barttob.github.io/mochi-suite/): plain HTML, CSS and JavaScript, without a build step |

The programs themselves are developed in their own repositories; send bugs and ideas there. To build the installer you need Windows
11, Rust 1.88 or newer and the MSVC build tools:

```powershell
git clone --branch release https://github.com/barttob/mochi-suite.git
cd mochi-suite
cargo run --release
```

## License

[MIT](https://github.com/barttob/mochi-suite/blob/release/LICENSE), as are the three programs. Mochi is not affiliated with
Microsoft. Windows is a trademark of Microsoft.
