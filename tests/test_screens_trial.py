#!/usr/bin/python3
"""raye-desktop-screens --list, --try, --keep and --back against a made-up
wlr-randr: a change goes back by itself unless it is kept, whoever dies.
test_screens_trial.py <raye-desktop-screens>"""
import json
import os
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

TOOL = sys.argv[1]
WAIT = 17
FOLDER = tempfile.TemporaryDirectory()
ROOT = Path(FOLDER.name)
NOW, KWIN, OURS = ROOT / "now.json", ROOT / "config/kwinoutputconfig.json", ROOT / "config/raye-desktop/screens.json"
RUN = ROOT / "run/raye-desktop/screens-trial.json"

FAKE = '''#!/usr/bin/python3
import json, os, sys
path = os.environ["FAKE_SCREENS"]
screens = json.load(open(path))
args = sys.argv[1:]
if args == ["--json"]:
    # like the real one: a screen that is off does not tell these
    print(json.dumps([s if s["enabled"] else {k: v for k, v in s.items() if k not in ("scale", "transform", "position")} for s in screens])); sys.exit()
if os.path.exists(path + ".refuse"):
    sys.exit("failed to apply configuration")
open(path + ".calls", "a").write(" ".join(args) + "\\n")
at, args, stuck = None, iter(args), os.path.exists(path + ".stuck")
for a in args:
    if a == "--output":
        name = next(args); at = next(s for s in screens if s["name"] == name)
    elif a == "--on" and stuck:
        json.dump(screens, open(path, "w")); sys.exit("failed to apply configuration")
    elif a in ("--on", "--off"): at["enabled"] = a == "--on"
    elif a == "--scale": at["scale"] = float(next(args))
    elif a == "--transform": at["transform"] = next(args)
    elif a == "--pos": at["position"] = dict(zip("xy", map(int, next(args).split(","))))
    elif a == "--mode":
        size, rate = next(args)[:-2].split("@")
        for m in at["modes"]: m["current"] = "%dx%d" % (m["width"], m["height"]) == size and abs(m["refresh"] - float(rate)) < 0.01
        assert any(m["current"] for m in at["modes"])
    else: sys.exit("what is " + a)
json.dump(screens, open(path, "w"))
'''

(ROOT / "bin").mkdir()
for program, text in (("wlr-randr", FAKE), ("systemd-run", "#!/bin/sh\nexit 1\n")):  # no systemd of the user here
    (ROOT / "bin" / program).write_text(text)
    (ROOT / "bin" / program).chmod(0o755)
(ROOT / "run").mkdir()
(ROOT / "config").mkdir()
ENV = {"PATH": "%s:/usr/bin:/bin" % (ROOT / "bin"), "XDG_RUNTIME_DIR": str(ROOT / "run"), "XDG_CONFIG_HOME": str(ROOT / "config"),
       "FAKE_SCREENS": str(NOW), "HOME": str(ROOT)}


def screen(name, serial, **more):
    modes = [{"width": w, "height": h, "refresh": r, "current": r == 60.0} for w, h, r in ((1920, 1080, 60.0), (1920, 1080, 143.98), (1280, 720, 59.94))]
    return {"name": name, "make": "Dell", "model": "U27", "serial": serial, "enabled": True, "modes": modes,
            "position": {"x": 0, "y": 0}, "transform": "normal", "scale": 1.0, **more}


def run(*args, fails=None, **how):
    done = subprocess.run([TOOL, *args], env=ENV, capture_output=True, text=True, timeout=15, check=False, **how)
    assert (done.returncode != 0) == bool(fails) and (fails or "") in done.stderr, (args, done)
    return done.stdout


def attempt(*wishes, **how):
    return run("--try", json.dumps(wishes), **how)


def now(at=0):
    return json.loads(NOW.read_text())[at]


def fresh(*screens):
    OURS.unlink(missing_ok=True)
    KWIN.unlink(missing_ok=True)
    NOW.write_text(json.dumps(screens))
    run("--start")


fresh(screen("DP-1", "A"))
listed = json.loads(run("--list"))
assert listed["trying"] == 0 and listed["screens"][0]["name"] == "DP-1"
run("--keep", fails="nothing to keep")
run("--back")

# what is refused changes nothing and leaves nothing behind
before = NOW.read_text()
for wish, why in (({"name": "DP-9"}, "no such screen"), ({"name": "DP-1", "mode": {"width": 800, "height": 600, "refresh": 60}}, "not list"),
                  ({"name": "DP-1", "mode": {"width": 1920, "height": 1080, "refresh": 240}}, "not list"),
                  ({"name": "DP-1", "enabled": False}, "must stay on"), ({"name": "DP-1", "scale": 40}, "scale"),
                  ({"name": "DP-1", "scale": True}, "scale"), ({"name": "DP-1", "mode": None}, "mode"),
                  ({"name": "DP-1", "transform": "x; reboot"}, "transform"), ({"name": "DP-1", "color": 1}, "color"), ({"name": ["DP-1"]}, "no such")):
    attempt(wish, fails=why)
for text in ("", "{", "7", "[]", "[7]", "{}"):
    run("--try", text, fails=" ")
attempt({"name": "DP-1"}, {"name": "DP-1"}, fails="twice")
assert NOW.read_text() == before and not RUN.exists()

# the screens say no
Path(str(NOW) + ".refuse").touch()
attempt({"name": "DP-1", "scale": 2}, fails="did not take")
assert not RUN.exists()
Path(str(NOW) + ".refuse").unlink()

# tried, then back at once: nothing is saved
attempt({"name": "DP-1", "scale": 1.5, "mode": {"width": 1280, "height": 720, "refresh": 60}})
assert now()["scale"] == 1.5 and now()["modes"][2]["current"] and not OURS.exists()
assert 14 <= json.loads(run("--list"))["trying"] <= WAIT
run()  # a screen that blinks during the change
assert now()["scale"] == 1.5
attempt({"name": "DP-1", "transform": "90"})
run("--back")
assert json.loads(NOW.read_text()) == json.loads(before), "both changes are undone"
run("--keep", fails="nothing to keep")

# kept: it is there at the next sign-in, on another port too, and what KWin knew stays known
other = {"connectorName": "HDMI-A-1", "scale": 2}
KWIN.write_text(json.dumps([{"name": "outputs", "data": [other]}, {"name": "setups", "data": []}]))
kwin = KWIN.read_text()
attempt({"name": "DP-1", "scale": 1.25})
run("--keep")
assert not RUN.exists() and KWIN.read_text() == kwin and OURS.stat().st_mode & 0o777 == 0o600
NOW.write_text(json.dumps([screen("DP-4", "A")]))
run("--start")
assert now()["scale"] == 1.25
NOW.write_text(json.dumps([screen("HDMI-A-1", "Z")]))
run("--start")
assert now()["scale"] == 2

# one of two switched off: the last one cannot follow
fresh(screen("eDP-1", "L"), screen("DP-1", "A", position={"x": 1920, "y": 0}))
attempt({"name": "eDP-1", "enabled": False})
run()
assert not now()["enabled"]
attempt({"name": "DP-1", "enabled": False}, fails="must stay on")
# its cable is pulled while it is only tried
NOW.write_text(json.dumps([now()]))
run()
assert now()["enabled"] and not RUN.exists()

# back on as it was, also what does not show while it is off
fresh(screen("eDP-1", "L"), screen("DP-1", "A", scale=2, transform="90"))
attempt({"name": "DP-1", "scale": 1, "transform": "normal"})
attempt({"name": "DP-1", "enabled": False})
run("--back")
assert now(1)["enabled"] and now(1)["scale"] == 2 and now(1)["transform"] == "90"

# half of a change is made and the other half refused
fresh(screen("eDP-1", "L"), screen("DP-1", "A", enabled=False))
Path(str(NOW) + ".stuck").touch()
attempt({"name": "eDP-1", "scale": 2}, {"name": "DP-1", "enabled": True}, fails="did not take")
assert now()["scale"] == 1 and not RUN.exists()
Path(str(NOW) + ".stuck").unlink()

# a screen comes during a try, and the next try is there before anybody noticed
fresh(screen("DP-1", "A"))
attempt({"name": "DP-1", "scale": 3})
NOW.write_text(json.dumps([now(), screen("DP-2", "B")]))
attempt({"name": "DP-2", "scale": 2})
run("--back")
assert now()["scale"] == 1 and now(1)["scale"] == 1

# too late to keep: the size that should be gone is not saved
attempt({"name": "DP-1", "scale": 3})
RUN.write_text(json.dumps({**json.loads(RUN.read_text()), "until": 0}))
run("--keep", fails="nothing to keep")
run()
assert now()["scale"] == 1 and not RUN.exists() and not OURS.exists()

# the one who asked is killed, with everything it started: the change still goes back
fresh(screen("DP-1", "A"))
asker = subprocess.Popen(["/bin/sh", "-c", '"$0" --try \'[{"name":"DP-1","scale":3}]\'; echo done; sleep 60', TOOL],
                         env=ENV, stdout=subprocess.PIPE, start_new_session=True)
assert asker.stdout.readline() == b"done\n"
os.killpg(asker.pid, signal.SIGKILL)
asker.wait()
# the first one that waits must not end a later try early
time.sleep(4)
attempt({"name": "DP-1", "scale": 2})
time.sleep(WAIT - 3)
assert now()["scale"] == 2, "still tried"
Path(str(NOW) + ".refuse").touch()  # and labwc does not answer when the time is up
time.sleep(9)
assert now()["scale"] == 2
Path(str(NOW) + ".refuse").unlink()
for _ in range(60):
    if now()["scale"] == 1:
        break
    time.sleep(0.1)
assert now()["scale"] == 1 and not RUN.exists() and not OURS.exists()

# with the user's systemd: the service gets what it needs, and nothing waits beside it
(ROOT / "bin/systemd-run").write_text('#!/bin/sh\necho "$@" > "%s"\n' % (ROOT / "service"))
attempt({"name": "DP-1", "scale": 3})
service = (ROOT / "service").read_text().split()
assert service[:3] == ["--user", "--quiet", "--collect"] and service[service.index("--") + 1:] == [
    TOOL, "--expire", json.loads(RUN.read_text())["token"]] and "XDG_RUNTIME_DIR" in service
run("--back")
(ROOT / "bin/systemd-run").write_text("#!/bin/sh\nexit 1\n")

# all that waits is gone as well (a power cut): the next sign-in has the old size
attempt({"name": "DP-1", "scale": 3})
token = json.loads(RUN.read_text())["token"].encode()
waiting = [int(p.parent.name) for p in Path("/proc").glob("[0-9]*/cmdline") if p.exists() and token in p.read_bytes()]
assert len(waiting) == 1
os.kill(waiting[0], signal.SIGKILL)
NOW.write_text(json.dumps([screen("DP-1", "A")]))
run("--start")
assert now()["scale"] == 1 and not RUN.exists()
print("ok")
