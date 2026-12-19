# Game setup

Turn on telemetry once in each game you play.

## Forza Horizon 5

In the game: **Settings → HUD and Gameplay → Data Out**

| Option              | Value                           |
| ------------------- | ------------------------------- |
| Data Out            | On                              |
| Data Out IP Address | `127.0.0.1`                     |
| Data Out IP Port    | `5300` (same as set in the app) |

## DiRT Rally 2.0

Edit `hardware_settings_config.xml`. On Linux (Proton) it's in
`~/.local/share/Steam/steamapps/compatdata/690790/pfx/drive_c/users/steamuser/Documents/My Games/DiRT Rally 2.0/hardwaresettings/`;
on Windows, in `Documents\My Games\DiRT Rally 2.0\hardwaresettings\`. Set the `udp` line:

```xml
<udp enabled="true" extradata="3" ip="127.0.0.1" port="20777" delay="1" />
```

## Automobilista 2

In **Options → System**, set **UDP Frequency** above 0 and **UDP Protocol Version** to
**Project CARS 2**. The game broadcasts to the local network on port `5606`, so RPM Bridge
listens on every network interface for this game.

## Assetto Corsa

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

## Euro Truck Simulator 2 / American Truck Simulator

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
