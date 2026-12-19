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

The app also checks GitHub for new releases (can be turned off under **About**). The AppImage
and the Windows build only install an update if its signature matches the updater key built into the app; the
private key exists only as a GitHub Actions secret.
