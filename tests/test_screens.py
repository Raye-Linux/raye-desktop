#!/usr/bin/python3
"""raye-desktop-screens: only what differs from the saved choice is set, a
wrong or strange file sets nothing. test_screens.py <raye-desktop-screens>"""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

TOOL = sys.argv[1]


def call(kwin, now, ours=""):
    with tempfile.TemporaryDirectory() as folder:
        files = [Path(folder, name) for name in ("kwin", "ours", "now")]
        for file, what in zip(files, (kwin, ours, now)):
            file.write_text(what if isinstance(what, str) else json.dumps(what))
        return subprocess.run([TOOL, *files], capture_output=True, text=True, check=True).stdout.strip()


def screen(name, **more):
    modes = [{"width": 1920, "height": 1080, "refresh": r, "current": r == 60.0} for r in (60.0, 143.98)]
    return {"name": name, "enabled": True, "modes": modes, "position": {"x": 0, "y": 0}, "transform": "normal", "scale": 1.0, **more}


def config(*outputs, places=()):
    sets = [{"lidClosed": False, "outputs": [{"outputIndex": i, "enabled": e, "position": {"x": x, "y": 0}} for i, e, x in places]}]
    return [{"name": "outputs", "data": list(outputs)}, {"name": "setups", "data": sets if places else []}]


A = {"connectorName": "DP-1", "scale": 1.5, "transform": "Normal", "mode": {"width": 1920, "height": 1080, "refreshRate": 143981}}
B = {"connectorName": "HDMI-A-1", "scale": 1, "transform": "Rotated90"}

assert call(config(A), [screen("DP-1")]) == "--output DP-1 --mode 1920x1080@143.980000Hz --scale 1.5"
assert call(config(A), [screen("DP-2")]) == "", "a screen that is not known"
# the place counts for exactly this set of screens
both = config(A, B, places=[(0, True, 1080), (1, True, 0)])
assert call(both, [screen("DP-1", scale=1.5), screen("HDMI-A-1")]).endswith("--pos 1080,0 --output HDMI-A-1 --transform 90")
assert "--pos" not in call(both, [screen("DP-1")])
# one that was switched off, but never all of them
assert "--output HDMI-A-1 --off" in call(config(A, B, places=[(0, True, 0), (1, False, 0)]), [screen("DP-1"), screen("HDMI-A-1")])
assert "--off" not in call(config(A, places=[(0, False, 0)]), [screen("DP-1")])
assert call(config(A), [screen("DP-9", enabled=False)]) == "--output DP-9 --on"
for strange in ("", "{", "[]", "7", '[{"name":"outputs","data":7}]', '[{"name":"outputs","data":[7,{"connectorName":["x"]}]}]',
                [{"name": "outputs", "data": [{"connectorName": "DP-1", "scale": 90, "transform": ["x"], "mode": {"width": "x"}}]}]):
    assert call(strange, [screen("DP-1")]) == "", strange

# two screens that were on the same port: the last one counts
assert call(config(A, {**A, "scale": 2}, places=[(0, True, 0), (1, True, 0)]), [screen("DP-1")]).endswith("--scale 2")
several = [{"name": "outputs", "data": [{**A, "scale": 2}, B, A]},
           {"name": "setups", "data": [{"outputs": [{"outputIndex": 0, "enabled": True}, {"outputIndex": 1, "enabled": True}]}]}]
assert call(several, [screen("DP-1")]).endswith("--scale 1.5")
# one that is off does not tell its scale and rotation
dark = {k: v for k, v in screen("DP-1", enabled=False).items() if k not in ("scale", "transform", "position")}
assert call(config({**A, "scale": 1}, B, places=[(0, True, 0), (1, True, 0)]), [dark, screen("HDMI-A-1", transform="90")]) == \
    "--output DP-1 --on --mode 1920x1080@143.980000Hz --scale 1 --transform normal --pos 0,0"

# --- our own file, by what a screen is and not only where it is plugged in


def kept(connector, serial=None, **more):
    return {"connector": connector, **({"make": "Dell", "model": "U27", "serial": serial} if serial is not None else {}), "enabled": True, **more}


def dell(name, serial, **more):
    return screen(name, make="Dell", model="U27", serial=serial, **more)


def ours(*sets):
    return {"version": 1, "sets": list(sets)}


# our file counts, KWin's no longer, and a file that cannot be read is no file
assert call(config(A), [screen("DP-1")], ours([kept("DP-1", scale=2)])) == "--output DP-1 --scale 2"
assert call(config(A), [screen("DP-1")], ours([kept("HDMI-A-1", scale=2)])) == ""
for broken in ("{", "[]", '{"sets":7}', '{"sets":[7]}'):
    assert "--scale 1.5" in call(config(A), [screen("DP-1")], broken), broken
for strange in ('{"sets":[[]]}', '{"sets":[[7]]}', '{"sets":[[{"connector":"DP-1","scale":"x","mode":7,"transform":[],"position":{"x":NaN,"y":0}}]]}'):
    assert call("", [screen("DP-1")], strange) == "", strange
# the same screen on another port, and another screen on the same port
one = ours([kept("DP-1", "A1", scale=1.5)])
assert call("", [dell("DP-7", "A1")], one) == "--output DP-7 --scale 1.5"
assert call("", [dell("DP-1", "B2")], one) == ""
# a dock that names its ports anew: each keeps its own
two = ours([kept("DP-5", "A1", scale=1.5, position={"x": 0, "y": 0}), kept("DP-6", "B2", scale=2, position={"x": 1280, "y": 0})])
assert call("", [dell("DP-6", "A1"), dell("DP-8", "B2")], two) == "--output DP-6 --scale 1.5 --output DP-8 --scale 2 --pos 1280,0"
# two of the same kind without a serial number: the port tells them apart
twins = ours([kept("DP-1", "", scale=1.5), kept("DP-2", "", scale=2)])
assert call("", [dell("DP-2", ""), dell("DP-1", "")], twins) == "--output DP-2 --scale 2 --output DP-1 --scale 1.5"
# off only counts with the other screen there
off = ours([kept("eDP-1", "L", enabled=False), kept("DP-1", "A1")])
assert call("", [dell("eDP-1", "L"), dell("DP-1", "A1")], off) == "--output eDP-1 --off"
assert call("", [dell("eDP-1", "L", enabled=False)], off) == "--output eDP-1 --on"
assert call("", [dell("eDP-1", "L", enabled=False), dell("DP-1", "A1", enabled=False)], ours([kept("eDP-1", "L", enabled=False), kept("DP-1", "A1", enabled=False)])).count("--on") == 2
print("ok")
