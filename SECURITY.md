# Security policy

## Reporting a vulnerability

Please report vulnerabilities privately through
[GitHub's private vulnerability reporting](https://github.com/CaduGimenes/rpmbridge/security/advisories/new),
not in public issues. You should get an answer within a week.

## Supported versions

Only the latest release gets fixes.

## Scope

RPM Bridge listens for game telemetry on UDP ports (only on `127.0.0.1` unless "accept telemetry
from other devices" is turned on) and writes to the wheel's LED files in `/sys/class/leds` (Linux) or sends the LED report to the
wheel over HID (Windows).
The optional udev rule makes only the `brightness` files of `*::RPM1`–`*::RPM5` LEDs writable
by regular users.

Automobilista 2 broadcasts its telemetry, so for that game the app listens on every network
interface (port `5606`). For Assetto Corsa the app sends small handshake packets to the game on
`127.0.0.1:9996` and stores the rev limit it learns per car in `assetto_corsa_rpm.json`. The optional in-game
app for Assetto Corsa only reads the game's shared memory (car name and rev limit) and writes
them to `car.json` in its own folder.

The ETS2/ATS plugin runs inside the game process. It only reads the truck's RPM, RPM limit, gear
and speed from the game's telemetry SDK, reads the app's settings file for the port and sends a
small UDP packet to `127.0.0.1`. Installing it copies one file into the game's `bin` folder.

The app also checks GitHub for new releases (can be turned off under **About**). The AppImage
and the Windows build only install an update if its signature matches the updater key built into the app; the
private key exists only as a GitHub Actions secret.
