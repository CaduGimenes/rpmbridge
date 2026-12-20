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

Shift lights for the Logitech G29 on Linux and Windows. RPM Bridge reads telemetry from Forza
Horizon 5, DiRT Rally 2.0, Automobilista 2, Assetto Corsa, Euro Truck Simulator 2 and American
Truck Simulator and lights up the wheel's rev LEDs. It's a desktop app written in Rust with
[Tauri 2](https://tauri.app), in English and Brazilian Portuguese.

<p align="center">
  <img
    src="assets/screenshot.png"
    alt="RPM Bridge showing Forza Horizon 5 at 6,900 RPM with three LEDs lit"
    width="560"
  />
</p>

Still early. If it doesn't work on your setup,
[open an issue](https://github.com/CaduGimenes/rpmbridge/issues/new/choose).

## How it works

```
Game ──UDP──▶ RPM Bridge ──▶ G29 LEDs
                             Linux:   sysfs (/sys/class/leds/*::RPM1..5, hid-lg4ff driver)
                             Windows: HID report, the same command the Linux driver sends
```

- The games send telemetry over UDP (current and max RPM, gear, speed). ETS2 and ATS don't, so
  RPM Bridge ships a small plugin that runs inside the game and sends it.
- The app listens to all the games at once and follows whichever one is sending data.
- On Linux it drives the LEDs through the kernel driver (`hid-lg4ff`), without root once the
  udev rule is installed. On Windows it talks to the wheel over HID.

## Requirements

- Logitech G29 or G27. Set the G29's mode switch (on the base) to PS3/PC on Linux (older wheels
  say PS3, newer ones PC) and to PC/PS4 on Windows.
- x86_64.
- Linux: the `hid-lg4ff` driver, which mainstream kernels ship (CachyOS included). The AppImage
  bundles everything else; the tarball and source builds need WebKitGTK 4.1 (`webkit2gtk-4.1`
  on Arch/CachyOS).
- Windows 10 or 11.

To check that the kernel exposed the LEDs on Linux:

```sh
ls /sys/class/leds | grep RPM
```

## Install

### Windows

Download `rpmbridge-<version>-x64-setup.exe` from the
[latest release](https://github.com/CaduGimenes/rpmbridge/releases/latest) and run it. It
installs for your user only, no admin rights needed. The installer isn't code-signed yet, so
SmartScreen may warn about an unknown publisher: click **More info → Run anyway**.

### Linux

1. Download `rpmbridge-<version>-x86_64.AppImage` from the
   [latest release](https://github.com/CaduGimenes/rpmbridge/releases/latest).
2. Make it executable and run it:

   ```sh
   chmod +x rpmbridge-*-x86_64.AppImage
   ./rpmbridge-*-x86_64.AppImage
   ```

   On Arch/CachyOS, AppImages need `fuse2` (`sudo pacman -S fuse2`).

3. The first time, the app says it has no permission to control the LEDs. Click
   **Fix permissions** and enter your password. This installs a udev rule that lets regular
   users drive the wheel's RPM LEDs and nothing else.

<details>
<summary>Using the tarball instead of the AppImage</summary>

`rpmbridge-<version>-x86_64-unknown-linux-gnu.tar.gz` has just the binary (a few MB) and the
udev rule. It uses the system WebKitGTK, so install `webkit2gtk-4.1` first
(`libwebkit2gtk-4.1-0` on Debian/Ubuntu), then extract it and run `./rpmbridge`.

</details>

<details>
<summary>Installing the udev rule by hand</summary>

The rule is also attached to each release (`99-rpmbridge-leds.rules`):

```sh
sudo install -m644 99-rpmbridge-leds.rules /etc/udev/rules.d/
sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=leds --action=add
```

</details>

### Updates

The app checks for a new release when it starts (you can turn this off under **About**). Click
**Update and restart** and it downloads the new AppImage or installer, checks its signature and
installs it. The tarball can't update itself; it only links to the new release.

## Game setup

Each game needs its telemetry turned on once. See [GAMES.md](GAMES.md).

## Troubleshooting

- The LEDs don't light up: check that the app shows "Wheel connected" and that the mode switch
  is on PS3/PC (Linux) or PC/PS4 (Windows). On Linux, if the app says it has no permission, click
  **Fix permissions** or install the udev rule by hand (see [Install](#install)).
- A game stays on "Waiting on …": its telemetry is off or the port doesn't match the one in the
  app. See [GAMES.md](GAMES.md).
- ETS2/ATS under Proton: the plugin always uses port `20900`, so keep that port in the app.

## Building from source

```sh
# Arch / CachyOS
sudo pacman -S --needed base-devel rustup webkit2gtk-4.1 xdotool librsvg
rustup default stable

cargo run --release
```

On Windows, install [Rust](https://rustup.rs) with the MSVC build tools and run
`cargo run --release`.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Release notes are in [CHANGELOG.md](CHANGELOG.md).

## License

[MIT](LICENSE). Code from other projects is listed in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
