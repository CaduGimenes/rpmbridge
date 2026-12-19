# Security policy

## Reporting a vulnerability

Please report vulnerabilities privately through
[GitHub's private vulnerability reporting](https://github.com/CaduGimenes/rpmbridge/security/advisories/new),
not in public issues. You should get an answer within a week.

## Supported versions

Only the latest release gets fixes.

## Scope

RPM Bridge listens for game telemetry on UDP ports (only on `127.0.0.1` unless "accept telemetry
from other devices" is turned on) and writes to the wheel's LED files in `/sys/class/leds`.
The optional udev rule makes only the `brightness` files of `*::RPM1`–`*::RPM5` LEDs writable
by regular users.
