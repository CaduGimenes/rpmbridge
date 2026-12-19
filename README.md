# RPM Bridge

Real shift lights on Linux: lights up the **Logitech G29 rev LEDs** from **Forza Horizon 5** and
**DiRT Rally 2.0** telemetry, with a native desktop app (Rust + [Tauri 2](https://tauri.app)).

> **Status:** early development, no release yet.

## How it works

```
Game (Proton) ──UDP──▶ RPM Bridge ──sysfs──▶ /sys/class/leds/*::RPM1..5 ──▶ G29
```

- The games send telemetry over UDP (current and max RPM, gear, speed).
- RPM Bridge listens to both games at once and follows whichever is sending data.
- The LEDs are driven through the kernel driver (`hid-lg4ff`), without root once the udev rule
  is installed.

## Requirements

- Linux with the `hid-lg4ff` driver (shipped by default in mainstream kernels, CachyOS included)
- Logitech G29 in **PS4** mode (switch on the base)

To check that the kernel exposed the LEDs:

```sh
ls /sys/class/leds | grep RPM
```

## Game setup

### Forza Horizon 5

In the game: **Settings → HUD and Gameplay → Data Out**

| Option              | Value                           |
| ------------------- | ------------------------------- |
| Data Out            | On                              |
| Data Out IP Address | `127.0.0.1`                     |
| Data Out IP Port    | `5300` (same as set in the app) |

### DiRT Rally 2.0

Edit `hardware_settings_config.xml` in
`~/.local/share/Steam/steamapps/compatdata/690790/pfx/drive_c/users/steamuser/Documents/My Games/DiRT Rally 2.0/hardwaresettings/`
and set the `udp` line:

```xml
<udp enabled="true" extradata="3" ip="127.0.0.1" port="20777" delay="1" />
```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Commits follow
[Conventional Commits](https://www.conventionalcommits.org/) and versions are cut by
[release-plz](https://release-plz.dev).

## License

[MIT](LICENSE)
