<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg" />
    <img src="assets/logo-light.svg" alt="RPM Bridge" width="320" />
  </picture>
</p>

# RPM Bridge

[![Latest release](https://img.shields.io/github/v/release/CaduGimenes/rpmbridge)](https://github.com/CaduGimenes/rpmbridge/releases/latest)
[![CI](https://github.com/CaduGimenes/rpmbridge/actions/workflows/rust.yml/badge.svg)](https://github.com/CaduGimenes/rpmbridge/actions/workflows/rust.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

Real shift lights on Linux and Windows: lights up the **Logitech G29 rev LEDs** from
**Forza Horizon 5**, **DiRT Rally 2.0**, **Automobilista 2**, **Assetto Corsa**,
**Euro Truck Simulator 2** and **American Truck Simulator** telemetry, with a native desktop app
(Rust + [Tauri 2](https://tauri.app)).
The UI is available in English and Brazilian Portuguese.

<p align="center">
  <img
    src="assets/screenshot.png"
    alt="RPM Bridge showing Forza Horizon 5 at 6,900 RPM with three LEDs lit"
    width="560"
  />
</p>

> **Status:** early versions. Bug reports and feedback from other setups are very welcome:
> [open an issue](https://github.com/CaduGimenes/rpmbridge/issues/new/choose).

## How it works

```
Game ──UDP──▶ RPM Bridge ──▶ G29 LEDs
                             Linux:   sysfs (/sys/class/leds/*::RPM1..5, hid-lg4ff driver)
                             Windows: HID report, the same command the Linux driver sends
```

- The games send telemetry over UDP (current and max RPM, gear, speed). ETS2 and ATS have no UDP
  telemetry, so RPM Bridge ships a small plugin that runs inside the game and sends it.
- RPM Bridge listens to all the games at once and follows whichever is sending data.
- On Linux the LEDs are driven through the kernel driver (`hid-lg4ff`), without root once the
  udev rule is installed. On Windows the app talks to the wheel over HID directly.

## Requirements

- Logitech G29, or a G27. The G29's mode switch (on the base) goes to **PS3/PC** on Linux
  (labeled PS3 on older wheels and PC on newer ones), where the kernel driver switches the wheel
  to its native mode, and to **PC/PS4** on Windows
- x86_64
- **Linux:** the `hid-lg4ff` driver (shipped by default in mainstream kernels, CachyOS
  included). The AppImage bundles everything else; the tarball and source builds need
  WebKitGTK 4.1 (`webkit2gtk-4.1` on Arch/CachyOS)
- **Windows:** Windows 10 or 11 (WebView2 is already part of the system)

On Linux, to check that the kernel exposed the LEDs:

```sh
ls /sys/class/leds | grep RPM
```

## Install

### Windows

Download `rpmbridge-<version>-x64-setup.exe` from the
[latest release](https://github.com/CaduGimenes/rpmbridge/releases/latest) and run it. It
installs for your user only, without admin rights. The installer isn't code-signed yet, so
Windows SmartScreen may warn about an unknown publisher: click **More info → Run anyway**.

### Linux

1. Download `rpmbridge-<version>-x86_64.AppImage` from the
   [latest release](https://github.com/CaduGimenes/rpmbridge/releases/latest) (see
   [Verifying downloads](#verifying-downloads)).
2. Make it executable and run it:

   ```sh
   chmod +x rpmbridge-*-x86_64.AppImage
   ./rpmbridge-*-x86_64.AppImage
   ```

   On Arch/CachyOS, AppImages need `fuse2` (`sudo pacman -S fuse2`).

3. The first time, the app will say it has no permission to control the LEDs. Click
   **Fix permissions** and enter your password: it installs a udev rule that lets regular
   users drive the wheel's RPM LEDs (and nothing else). This is only needed once.

### Updates

The app checks for a new release when it starts (you can turn this off under **About**).
When there is one, click **Update and restart**: it downloads the new AppImage or Windows
installer, checks its signature and installs it. The tarball can't update itself; it only links to
the new release.

In-app updates start with 0.2.0: if you're on 0.1.x, download the new AppImage by hand once.
Windows builds start with 0.3.0.

<details>
<summary>Using the tarball instead of the AppImage</summary>

`rpmbridge-<version>-x86_64-unknown-linux-gnu.tar.gz` has just the binary (a few MB) and the udev rule. It
uses the system WebKitGTK, so install `webkit2gtk-4.1` first (`libwebkit2gtk-4.1-0` on
Debian/Ubuntu), then extract it and run `./rpmbridge`.

</details>

<details>
<summary>Installing the udev rule by hand</summary>

The rule is also attached to each release (`99-rpmbridge-leds.rules`):

```sh
sudo install -m644 99-rpmbridge-leds.rules /etc/udev/rules.d/
sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=leds --action=add
```

</details>

## Verifying downloads

Every release has a `SHA256SUMS` file, and every file is attested by the GitHub Actions run that
built it. To check a download, put it next to `SHA256SUMS` and run:

```sh
sha256sum -c SHA256SUMS --ignore-missing
gh attestation verify rpmbridge-*-x86_64.AppImage --repo CaduGimenes/rpmbridge
```

On Windows, use `Get-FileHash rpmbridge-*-x64-setup.exe` in PowerShell and compare it with
`SHA256SUMS`; `gh attestation verify` works the same way.

The second command (needs the [GitHub CLI](https://cli.github.com)) proves the file was built
from this repository by its release workflow, not uploaded by hand.

## Game setup

### Forza Horizon 5

In the game: **Settings → HUD and Gameplay → Data Out**

| Option              | Value                           |
| ------------------- | ------------------------------- |
| Data Out            | On                              |
| Data Out IP Address | `127.0.0.1`                     |
| Data Out IP Port    | `5300` (same as set in the app) |

### DiRT Rally 2.0

Edit `hardware_settings_config.xml`. On Linux (Proton) it's in
`~/.local/share/Steam/steamapps/compatdata/690790/pfx/drive_c/users/steamuser/Documents/My Games/DiRT Rally 2.0/hardwaresettings/`;
on Windows, in `Documents\My Games\DiRT Rally 2.0\hardwaresettings\`. Set the `udp` line:

```xml
<udp enabled="true" extradata="3" ip="127.0.0.1" port="20777" delay="1" />
```

### Automobilista 2

In **Options → System**, set **UDP Frequency** above 0 and **UDP Protocol Version** to
**Project CARS 2**. The game broadcasts to the local network on port `5606`, so RPM Bridge
listens on every network interface for this game.

### Assetto Corsa

The original Assetto Corsa (2014). While you're on track, RPM Bridge connects to the game's
telemetry server on `127.0.0.1:9996` by itself.

That telemetry has no rev limit, so RPM Bridge comes with a small in-game app that reads it from
the game's shared memory and writes it to a file the app reads. Close the game, open
**How to enable telemetry in the games** and click **Install the Assetto Corsa app**, then enable
**RPM Bridge** once in the game's **Options → General → UI Modules** (or in Content Manager).
It works the same under Proton, since it runs inside the game.

<details>
<summary>Installing the Assetto Corsa app by hand</summary>

Copy the [`packaging/assetto-corsa/rpmbridge`](packaging/assetto-corsa/rpmbridge) folder into
`steamapps/common/assettocorsa/apps/python/`. To remove it, delete that folder.

</details>

Assetto Corsa Competizione and Assetto Corsa EVO aren't supported: their UDP telemetry has no
RPM.

### Euro Truck Simulator 2 / American Truck Simulator

Close the game, open **How to enable telemetry in the games** in the app and click
**Install the plugin**. It copies the plugin into every ETS2/ATS install it finds in your Steam
libraries: the native Linux build, the Windows build, or the Windows build running through
Proton. Start the game and accept the message about SDK features; it shows up on every start
while a telemetry plugin is installed.

<details>
<summary>Installing the plugin by hand</summary>

Download `rpmbridge-scs-plugin-<version>.zip` from the release and extract it into the game's
`bin` folder (for example `steamapps/common/Euro Truck Simulator 2/bin`). It contains
`linux_x64/plugins/rpmbridge_scs.so` and `win_x64/plugins/rpmbridge_scs.dll`; only the one for
the build you run is used. To remove it, delete that file.

</details>

The plugin reads the port from the app's settings when the game starts, so restart the game after
changing it. Under Proton it can't see the Linux settings and always uses the default port,
`20900`.

## Troubleshooting

- _The LEDs don't light up:_ check that the app shows the wheel as connected and that the mode
  switch is on PS3/PC (Linux) or PC/PS4 (Windows). On Linux, if the app says it has no
  permission, click **Fix permissions** or install the udev rule.
- _A game stays on "Waiting":_ its telemetry isn't on, or the port doesn't match. See the game's
  section above.
- _ETS2/ATS under Proton:_ the plugin always uses the default port; see the ETS2/ATS section.

## Building from source

```sh
# Arch / CachyOS
sudo pacman -S --needed base-devel rustup webkit2gtk-4.1 xdotool librsvg
rustup default stable

cargo run --release
```

On Windows, install [Rust](https://rustup.rs) (with the MSVC build tools) and run
`cargo run --release`.

## Contributing

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for the setup and the
checks to run. Commits follow [Conventional Commits](https://www.conventionalcommits.org/),
versions are cut by [release-plz](https://release-plz.dev), and every PR is reviewed by the
maintainer before merging. Release notes are in [CHANGELOG.md](CHANGELOG.md).

## License

[MIT](LICENSE)
