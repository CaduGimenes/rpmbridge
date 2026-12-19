# RPM Bridge helper app for Assetto Corsa.
#
# Assetto Corsa's UDP telemetry has no rev limit, so this app reads it from the game's shared
# memory (the same `acpmf_static` page other apps use) and writes it to car.json next to this
# file. RPM Bridge reads that file; everything else still comes over UDP.
#
# Installed by RPM Bridge ("Install the Assetto Corsa app"). Enable it once in the game's
# Options > General > UI Modules (or in Content Manager).

import ctypes
import json
import mmap
import os

import ac

APP_NAME = "RPM Bridge"
CAR_FILE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "car.json")
CHECK_EVERY_S = 1.0


class StaticInfo(ctypes.Structure):
    """Start of SPageFileStatic, up to maxRpm."""

    _pack_ = 4
    _fields_ = [
        ("smVersion", ctypes.c_wchar * 15),
        ("acVersion", ctypes.c_wchar * 15),
        ("numberOfSessions", ctypes.c_int32),
        ("numCars", ctypes.c_int32),
        ("carModel", ctypes.c_wchar * 33),
        ("track", ctypes.c_wchar * 33),
        ("playerName", ctypes.c_wchar * 33),
        ("playerSurname", ctypes.c_wchar * 33),
        ("playerNick", ctypes.c_wchar * 33),
        ("sectorCount", ctypes.c_int32),
        ("maxTorque", ctypes.c_float),
        ("maxPower", ctypes.c_float),
        ("maxRpm", ctypes.c_int32),
    ]


_memory = None
_static = None
_written = None
_elapsed = CHECK_EVERY_S


def _write(car, max_rpm):
    tmp = CAR_FILE + ".tmp"
    with open(tmp, "w") as f:
        json.dump({"car": car, "max_rpm": max_rpm}, f)
    os.replace(tmp, CAR_FILE)


def acMain(ac_version):
    global _memory, _static
    app = ac.newApp(APP_NAME)
    ac.setSize(app, 160, 30)
    try:
        _memory = mmap.mmap(0, ctypes.sizeof(StaticInfo), "acpmf_static")
        _static = StaticInfo.from_buffer(_memory)
    except Exception as e:
        ac.log("RPM Bridge: can't open the shared memory: %s" % e)
    return APP_NAME


def acUpdate(delta_t):
    global _written, _elapsed
    _elapsed += delta_t
    if _static is None or _elapsed < CHECK_EVERY_S:
        return
    _elapsed = 0.0
    current = (_static.carModel, _static.maxRpm)
    if current != _written and current[0] and current[1] > 0:
        try:
            _write(*current)
            _written = current
        except Exception as e:
            ac.log("RPM Bridge: can't write %s: %s" % (CAR_FILE, e))


def acShutdown():
    if _memory is not None:
        _memory.close()
