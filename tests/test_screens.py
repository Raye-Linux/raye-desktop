#!/usr/bin/python3
"""raye-desktop-screens: only what differs from the saved choice is set, a
wrong or strange file sets nothing. test_screens.py <raye-desktop-screens>"""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

TOOL = sys.argv[1]


def call(saved, now):
    with tempfile.TemporaryDirectory() as folder:
        files = [Path(folder, "saved"), Path(folder, "now")]
        files[0].write_text(saved if isinstance(saved, str) else json.dumps(saved))
        files[1].write_text(json.dumps(now))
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
print("ok")
