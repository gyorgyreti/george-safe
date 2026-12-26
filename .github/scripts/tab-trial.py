"""Drags the tab of the running app with the machine's own mouse, over the tab of another Perecix app. If it has only pushed that
aside, that has to be told to spring back; if it has passed it, it has to land where it is seen. Only for GitHub's machines: it moves the mouse, and pretends to be Notes.

tab-trial.py [folder for pictures of the screen]"""

import ctypes
import json
import os
import pathlib
import subprocess
import sys
import time

if os.environ.get("GITHUB_ACTIONS") != "true":
    sys.exit("only on GitHub's machines: it takes the mouse")
MAC = sys.platform == "darwin"
TABS = (pathlib.Path.home() / "Library/Application Support" if MAC else pathlib.Path(os.environ["LOCALAPPDATA"])) / "Perecix" / "tabs"

if MAC:
    class Point(ctypes.Structure):
        _fields_ = [("x", ctypes.c_double), ("y", ctypes.c_double)]

    cg = ctypes.CDLL("/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices")
    cg.CGEventCreateMouseEvent.restype = cg.CGEventCreate.restype = ctypes.c_void_p
    cg.CGEventCreateMouseEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint32, Point, ctypes.c_uint32]
    cg.CGEventCreate.argtypes = [ctypes.c_void_p]
    cg.CGEventPost.argtypes = [ctypes.c_uint32, ctypes.c_void_p]
    cg.CGEventGetLocation.argtypes, cg.CGEventGetLocation.restype = [ctypes.c_void_p], Point

    def mouse(x, y, what="move"):
        cg.CGEventPost(0, cg.CGEventCreateMouseEvent(None, {"move": 5, "down": 1, "up": 2, "drag": 6}[what], Point(x, y), 0))

    def where():
        p = cg.CGEventGetLocation(cg.CGEventCreate(None))
        return p.x, p.y
else:
    from ctypes import wintypes

    ctypes.windll.shcore.SetProcessDpiAwareness(2)

    def mouse(x, y, what="move"):
        ctypes.windll.user32.SetCursorPos(round(x), round(y))
        if what in ("down", "up"):
            ctypes.windll.user32.mouse_event(2 if what == "down" else 4, 0, 0, 0, 0)

    def where():
        p = wintypes.POINT()
        ctypes.windll.user32.GetCursorPos(ctypes.byref(p))
        return p.x, p.y


def held(path):
    f = open(path, "wb+")
    if MAC:
        import fcntl
        fcntl.flock(f, fcntl.LOCK_EX)
    else:
        import msvcrt
        msvcrt.locking(f.fileno(), msvcrt.LK_NBLCK, 1)
    return f


def read(name):
    for _ in range(100):
        try:
            return json.loads((TABS / name).read_text())
        except (OSError, ValueError):
            time.sleep(0.05)
    sys.exit(f"::error title=Tab::there is no {name}")


def picture(name):
    if MAC and len(sys.argv) > 1:
        subprocess.run(["screencapture", "-x", f"{sys.argv[1]}/{name}.png"], check=False)


def check(ok, what):
    if not ok:
        picture("tab-failed")
        sys.exit(f"::error title=Tab::{what}; mouse {where()}; Safe {read('safe.json')}")


me = read("safe.json")
left, top, wide, tall = me["area"]
long, short = me["long"], me["short"]
room = tall - long
at = lambda ratio: round(room * ratio)
mouse(left + wide / 2, top + tall / 2)
time.sleep(0.3)
if abs(where()[0] - left - wide / 2) > 2:
    print("::notice title=Tab::this machine does not let the mouse be moved, dragging was not tried")
    sys.exit()

lock = held(TABS / "notes.lock")
other = {**me, "app": "notes", "rank": 1, "moved": 5, "ratio": 0.6}
(TABS / "notes.json").write_text(json.dumps(other))
time.sleep(1)
start, its = at(me["ratio"]), at(0.6)
x = left + wide - short / 2


def drag(start, to):
    """Takes hold of it under its middle where it begins at `start`, and drags it to `to`; returns where the mouse is."""
    y = top + start + long * 0.7
    mouse(x, y), time.sleep(0.05), mouse(x, y, "down"), time.sleep(0.1)
    for i in range(1, 41):
        mouse(x, y + (to - start) * i / 40, "drag")
        time.sleep(0.016)
    time.sleep(0.5)
    return y + to - start


picture("tab-1-before")
# The first press already has to take hold of it. It gets only a little over the other one.
goal = drag(start, its - long * 0.7)
moving = read("now.moving")
picture("tab-2-pushing")
check(at(dict(moving["places"]).get("notes", 0.6)) - its > long * 0.2, f"the other one is not told to make room: {moving}")
mouse(x, goal, "up")
time.sleep(0.1)
check(not read("now.moving")["places"], "the other one is not told to spring back")
time.sleep(1)
start = at(read("safe.json")["ratio"])
picture("tab-3-beside")
check(abs(start - its + long) <= 1, f"it did not settle beside the other one: {start}, {its}")

# Past the middle of the other one.
goal = drag(start, its + long / 4)
moving = read("now.moving")
seen, aside = at(moving["wish"]["ratio"]), at(dict(moving["places"]).get("notes", 0.6))
picture("tab-4-held")
check(abs(seen - its - long / 4) < 14 * short / 18, f"it is not under the mouse: at {seen} instead of {its + long / 4}")
check(abs(seen - aside) >= long - 1, f"the other one is not told to make room: {seen}, {aside}")
mouse(x, goal, "up")
time.sleep(0.1)
picture("tab-5-let-go")
(TABS / "notes.json").write_text(json.dumps({**other, "ratio": aside / room}))
time.sleep(1.5)
me = read("safe.json")
check(at(me["ratio"]) == seen and me["moved"] > 5 and not (TABS / "now.moving").exists(), f"it did not land where it was seen ({seen})")

# Another one is dragged over it: it makes room, and stays there.
mouse(left + wide / 2, top + tall / 2)
away = (seen + long) / room
(TABS / "now.moving").write_text(json.dumps({"wish": {**other, "ratio": seen / room, "moved": 9999999999999}, "places": [["safe", away]]}))
time.sleep(1)
picture("tab-6-made-room")
(TABS / "notes.json").write_text(json.dumps({**other, "ratio": seen / room, "moved": 9999999999999}))
(TABS / "now.moving").unlink()
time.sleep(1.5)
check(at(read("safe.json")["ratio"]) == round(seen + long), "it did not stay where it made room")
lock.close()
(TABS / "notes.json").unlink()
print("::notice title=Tab::dragged with the mouse the pushed one springs back, the passed one gives its place, and it makes room for another one")
