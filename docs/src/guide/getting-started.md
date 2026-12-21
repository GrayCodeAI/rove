# Getting Started

## Install

On macOS and Linux, run in a terminal:

```sh
curl -fsSL https://graycodeai.com/rove.sh | sh
```

On Windows, run in PowerShell:

```powershell
irm https://graycodeai.com/rove.ps1 | iex
```

The installer downloads the newest release for your machine, checks it
against the release's signed manifest and installs it where Rove keeps itself
up to date:

- **macOS:** `Rove.app` in `/Applications` (`~/Applications` when you can't
  write to `/Applications`).
- **Linux:** `~/.local/share/rove/build`, with the `rove` command linked in
  `~/.local/bin` and Rove added to your app menu.
- **Windows:** Rove's own installer, run for your account only: Rove in
  `%LOCALAPPDATA%\Programs\Rove`, a Start menu entry and the `rove` command
  on your `PATH`.

On Linux, browser blocks need a web engine, which Rove loads when it is
installed (optional): WPE WebKit 2.0 (Debian and Ubuntu `libwpewebkit-2.0-1
libwpebackend-fdo-1.0-1`, Fedora `wpewebkit wpebackend-fdo`, Arch
`wpewebkit`) or WebKitGTK 4.1 (`libwebkit2gtk-4.1-0`).

To install a given release, or to remove Rove (your settings and sessions
stay):

```sh
curl -fsSL https://graycodeai.com/rove.sh | sh -s -- --version 0.9.60
curl -fsSL https://graycodeai.com/rove.sh | sh -s -- --uninstall
```

```powershell
& ([scriptblock]::Create((irm https://graycodeai.com/rove.ps1))) -Version 0.9.60
& ([scriptblock]::Create((irm https://graycodeai.com/rove.ps1))) -Uninstall
```

Every build, its disk image, installer and archives, and the apps for
iPhone, iPad and Android are also on
[build.graycodeai.com/rove](https://build.graycodeai.com/rove):

- **macOS:** open the disk image and drag Rove to Applications. When your
  shell can't find the `rove` command, Rove links it into the first of
  `~/.local/bin`, `~/bin`, `/usr/local/bin` and `/opt/homebrew/bin` that
  your shell searches.
- **Windows:** run the installer. It, the portable ZIP's `rove.exe` and the
  `rove.com` console launcher are signed by **GrayCodeAI**, which
  **Properties › Digital Signatures** shows. The installer can add **Open in
  Rove** to folders and
  Rove to **Open with**; Settings › General › System › Explorer integration
  turns that on or off later.
- **Linux:** unpack the archive for your machine and run `rove/rove`. The
  build page lists each file's SHA-256 if you want to compare it with
  `sha256sum`.
- **Phones and tablets:** see [Rove on iPhone, iPad and
  Android](../guides/mobile.md).

## First launch

Rove opens a window with a shell block: a terminal running your login shell
in your start folder. Nothing needs configuring:

- The shell is your login shell. Settings › General › Shell › Shell picks
  another one.
- Rove's [shell integration](../guides/shell.md) loads by itself after your
  own startup files. It gives Rove prompts, commands and their exit status,
  the directory and the title.
- Your programs run in the session daemon, so they keep running when you
  close the window. See [Tabs, Panes and
  Sessions](tabs-panes-sessions.md#the-session-daemon).

On macOS, run **Set up macOS permissions** (also in Settings › General ›
System) once to let Rove and Rove Daemon reach your local network, read
every folder and start programs quickly. See
[Troubleshooting](troubleshooting.md#macos-permissions).

## Signing in

Rove works and updates itself without an account. **Sign in to Rove**
adds Rove Cloud; **Sign out of Rove** signs out.

## Updates

Settings › General shows the version Rove runs. With **Update
automatically** on, Rove checks every hour, downloads new builds in the
background and installs them when you quit. **Check for updates** checks
now, and **Restart to update** installs a downloaded build at once. On
macOS and Linux your programs keep running across the update.

Rove keeps the version an update replaced. If the new one misbehaves,
**Go back to <version>** beside **Check for updates** (or **Go back to the
previous version** in the palette) reinstalls it and restarts Rove. Rove
then skips the version you left, even when you check for updates, and
installs the next newer one as usual.

**What's new: release notes** shows what changed.
