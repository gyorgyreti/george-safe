"""Tries the Android app on an emulator with real touches: its icon among the apps, the way back from the Google
sign-in, the phone's Back button, unlocking with a fingerprint, and the floating padlock with its panel. The parts
don't need each other, so each can have an emulator of its own. Usage: android-trial.py <apk> <folder of the pictures>
<start | sign-in | app | panel | restart>"""

import os
import re
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
import xml.etree.ElementTree as ET
from contextlib import closing
from urllib.parse import parse_qs, urlencode, urlparse

APK, SHOTS, PART = sys.argv[1:4]
PKG = "hu.gyorgyreti.georgesafe"
ADB = os.path.join(os.environ["ANDROID_HOME"], "platform-tools", "adb")
CHROME = "/data/data/com.android.chrome/app_chrome/Default"
os.makedirs(SHOTS, exist_ok=True)
count = 0
began = time.time()
eyes = None


def adb(*args, check=True, binary=False):
    for _ in range(15):
        r = subprocess.run([ADB, *args], capture_output=True, timeout=200)
        if not re.search(rb"device offline|device '.*' not found", r.stderr):
            break
        time.sleep(1)  # the connection is lost for a moment: nothing has reached the phone, so it can be asked again
    if check and r.returncode:
        raise RuntimeError(f"adb {args}: {r.stderr.decode()}")
    return r.stdout if binary else r.stdout.decode(errors="replace")


def sh(cmd, check=True):
    if check and cmd.startswith("dumpsys"):  # a busy phone now and then drops a question: that is not the app's fault
        for _ in range(2):
            try:
                return adb("shell", cmd)
            except RuntimeError as e:
                print("asked again:", e, flush=True)
                time.sleep(1)
    return adb("shell", cmd, check=check)


def shot(name):
    global count
    count += 1
    with open(f"{SHOTS}/{count:02}-{name}.png", "wb") as f:
        f.write(adb("exec-out", "screencap", "-p", binary=True))


def tool(name):
    """A program of the newest Android build tools."""
    folder = os.path.join(os.environ["ANDROID_HOME"], "build-tools")
    path = os.path.join(folder, max(os.listdir(folder), key=lambda v: [int(n) for n in re.findall(r"\d+", v)]), name)
    return path if os.path.exists(path) else path + ".bat"  # on Windows


def reader():
    """Screen.java on the phone: "uiautomator dump" would start again for every look, over two seconds each time."""
    platforms = os.path.join(os.environ["ANDROID_HOME"], "platforms")
    android = os.path.join(platforms, max(os.listdir(platforms), key=lambda v: [int(n) for n in re.findall(r"\d+", v)]), "android.jar")
    with tempfile.TemporaryDirectory() as d:
        subprocess.run(["javac", "-nowarn", "--release", "11", "-cp", android, "-d", d, os.path.join(os.path.dirname(os.path.abspath(__file__)), "Screen.java")], check=True, capture_output=True)
        subprocess.run([tool("d8"), "--min-api", "34", "--lib", android, "--output", d, f"{d}/Screen.class"], check=True, capture_output=True)
        adb("push", f"{d}/classes.dex", "/data/local/tmp/screen.dex")


def look(calm=300):
    """The screen's XML, once nothing has moved on it for so many milliseconds."""
    global eyes
    for _ in range(3):  # it ends when the phone restarts
        if not eyes or eyes.poll() is not None:
            eyes = subprocess.Popen([ADB, "shell", "-T", "CLASSPATH=/system/framework/uiautomator.jar:/data/local/tmp/screen.dex app_process /system/bin Screen"],
                                    stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        try:
            eyes.stdin.write(b"%d\n" % calm)
            eyes.stdin.flush()
            length = eyes.stdout.readline()
            if length:
                return eyes.stdout.read(int(length)).decode(errors="replace")
        except BrokenPipeError:
            pass
        eyes.wait(20)
        time.sleep(1)
    return ""


def nodes(calm=300):
    try:
        return list(ET.fromstring(look(calm)).iter("node"))
    except ET.ParseError:
        return []


def settle():
    """What was touched has its effect: the screen changes, then it is calm again."""
    time.sleep(0.3)
    look()


def find(text, seconds=20):
    """The first element whose text or description matches the pattern."""
    end = time.time() + seconds
    while time.time() < end:
        for n in nodes():
            if re.search(text, n.get("text", "")) or re.search(text, n.get("content-desc", "")):
                x1, y1, x2, y2 = map(int, re.findall(r"\d+", n.get("bounds")))
                if x2 > x1 and y2 > y1:
                    return (x1 + x2) // 2, (y1 + y2) // 2
        time.sleep(0.3)
    shot("not-found")
    seen = [n.get("text") or n.get("content-desc") for n in nodes()]
    raise AssertionError(f"not visible: {text}; what is visible: {[s for s in seen if s]}")


def tap_first(text, then, later=0):
    """The first touch on a window that has just opened can get lost on a busy phone: then once more."""
    tap(text, later=later)
    end = time.time() + 6
    while not visible(then):
        if time.time() > end:
            print("tapped again:", text, flush=True)
            return tap(text)


def tap(text, seconds=20, hold=0, later=0):
    """Later: the phone's own windows show their buttons some time before they take a touch."""
    x, y = 0, 0
    if later:
        find(text, seconds)
        time.sleep(later)
    while (x, y) != (at := find(text, seconds)):  # a page still being laid out would move it from under the finger
        x, y = at
        time.sleep(0.3)
    sh(f"input swipe {x} {y} {x} {y} {hold}" if hold else f"input tap {x} {y}")
    settle()


def wait(what, condition, seconds=20):
    end = time.time() + seconds
    while time.time() < end:
        if condition():
            print(f"{time.time() - began:4.0f} s  fine: {what}", flush=True)
            return
        time.sleep(0.3)
    shot("error")
    with open(f"{SHOTS}/error.xml", "w") as f:
        f.write(look())
    pid = sh(f"pidof {PKG}", check=False).strip()
    if pid:  # where the app is, in case it hangs
        with open(f"{SHOTS}/stacks.txt", "w") as f:
            f.write(sh(f"dumpsys activity activities; dumpsys -t 20 activity {PKG}; cat /proc/{pid}/cgroup; dumpsys activity services {PKG}; debuggerd -j {pid}", check=False))
    raise AssertionError(what)


def in_front():
    return PKG if re.search(rf"topResumedActivity.*{re.escape(PKG)}/", sh("dumpsys activity activities")) else ""


def sign_in_address():
    """The address the app opened in Chrome, from Chrome's own history (the emulator lets root read it)."""
    with tempfile.TemporaryDirectory() as d:
        for f in ("History", "History-journal", "History-wal"):
            data = adb("exec-out", f"cat {CHROME}/{f} 2>/dev/null", check=False, binary=True)
            if data:
                with open(f"{d}/{f}", "wb") as out:
                    out.write(data)
        if not os.path.exists(f"{d}/History"):
            return None
        try:
            with closing(sqlite3.connect(f"{d}/History")) as db:  # Windows does not delete an open file
                rows = db.execute("select url from urls where url like 'https://accounts.google.com/o/oauth2/v2/auth%' order by id desc").fetchall()
        except sqlite3.Error:
            return None
    return rows[0][0] if rows else None


def quiet_chrome():
    """Chrome without its first questions."""
    sh("echo 'chrome --disable-fre --no-first-run --no-default-browser-check' > /data/local/tmp/chrome-command-line")
    sh("am set-debug-app --persistent com.android.chrome")
    sh("pm grant com.android.chrome android.permission.POST_NOTIFICATIONS", check=False)  # so that Chrome does not ask


def online():
    """There is a network and Google's name is known on it (its answer does not matter: some networks don't let a ping out)."""
    return "VALIDATED" in sh("dumpsys connectivity | grep 'NetworkAgentInfo{'", check=False) and "PING " in sh("ping -c 1 -W 1 accounts.google.com", check=False)


def sign_in(button):
    """The Google sign-in up to Google's answer: the browser comes back with a made-up code, the app has to come forward
    by itself, and it has to get Google's refusal. Without a network it would go on trying for a minute."""
    quiet_chrome()
    wait("the phone is online", online, 60)
    tap(button)
    wait("the browser opened for the sign-in", lambda: not in_front())
    wait("the sign-in's address is known", sign_in_address, 60)
    q = parse_qs(urlparse(sign_in_address()).query)
    # A user needs this long for the password and the second step; an app left alone is frozen by then.
    time.sleep(75)
    shot("google")
    assert "SignInService" in sh(f"dumpsys activity services {PKG}"), "nothing keeps the app awake during the sign-in"
    back = f"{q['redirect_uri'][0]}/?{urlencode({'state': q['state'][0], 'code': 'made-up'})}"
    sh(f"am start -a android.intent.action.VIEW -d '{back}' com.android.chrome")
    try:
        wait("the app came forward by itself", in_front, 15)
    except AssertionError:
        # Chrome follows such a link by itself only after a touch on the page before it; then our page has a button.
        tap("^Back to Perecix")
        wait("the page's button brought the app forward", in_front, 15)
    wait("Google answered the app, the sign-in has ended", lambda: "SignInService" not in sh(f"dumpsys activity services {PKG}"), 15)
    time.sleep(1)
    shot("back-in-the-app")


def visible(text):
    return any(re.search(text, n.get("text", "")) or re.search(text, n.get("content-desc", "")) for n in nodes(1000))


def press_back(what, there, gone=None):
    """The phone's Back: one step inside the app. With the keyboard open, the first one only closes that."""
    if "mInputShown=true" in sh("dumpsys input_method"):
        sh("input keyevent BACK")
        settle()
    sh("input keyevent BACK")
    settle()
    shot("back")
    wait(f"Back: {what}", lambda: in_front() and visible(there) and not (gone and visible(gone)), 10)


def leave():
    """Back on the first screen leaves the app, which has to be there unchanged when it is opened again."""
    look(1000)
    sh("input keyevent BACK")
    wait("Back on the first screen leaves the app", lambda: not in_front(), 10)
    time.sleep(2)
    start()


def start():
    # just as the icon among the apps does it
    sh(f"am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -f 0x10200000 -n {PKG}/.MainActivity")
    wait("the app is in front", in_front, 60)
    settle()
    look(1000)


def back_button():
    """The first Back after an unlock is the one that once showed an empty page and closed the app."""
    tap_first("^Create a new vault", "^Create vault$")
    press_back("from the new vault to the choice", "^Existing vault from my", "^Create vault$")
    tap("^Create a new vault")
    tap("^Master password$")
    sh("input text 'trial-password'")
    tap("^Master password again$")
    sh("input text 'trial-password'")
    sh("input keyevent ENTER")
    find("^Menu$", 60)

    tap("^Menu$")
    shot("menu")
    press_back("the menu closes", "^Menu$", "^Close menu$")
    tap("^Menu$")
    tap("^Keys")
    tap("^New$|^New entry$")
    sh("input text 'Signing'")
    sh("input keyevent ENTER")
    find("^Edit$")
    shot("a-key")
    press_back("from a key to the list of keys", "Signing", "^Edit$")
    find("^Keys$")

    tap("^Lock$")
    tap("^Master password$")
    sh("input text 'trial-password'")
    sh("input keyevent ENTER")
    # Right after the unlock, with a single touch on the page.
    tap("Signing", 60)
    find("^Edit$")
    press_back("from a key to the list, right after an unlock", "Signing", "^Edit$")
    tap("Signing")
    tap("^Edit$")
    press_back("from editing to the key", "^Edit$", "^Save$")
    tap("^Edit$")
    sh("input text 'X'")
    press_back("it asks before throwing away what was written", "(?i)^Keep editing$")
    tap("(?i)^Keep editing$")
    assert visible("^Save$"), "the form is gone"
    press_back("it asks again", "(?i)^Discard$")
    tap("(?i)^Discard$")
    find("^Edit$")
    assert not visible("SigningX|XSigning"), "the discarded change was saved"
    press_back("from the key to the list", "Signing", "^Edit$")
    press_back("from the keys to the passwords", "^New entry$", "Signing")
    leave()
    find("^New entry$")
    shot("opened-again")


def finger():
    adb("emu", "finger", "touch", "1")
    time.sleep(0.4)
    adb("emu", "finger", "remove")
    time.sleep(0.8)


def finger_for(title):
    """The phone shows its question some time before the sensor listens, so the finger may have to touch it again."""
    find(title)
    for _ in range(5):
        time.sleep(0.5)
        finger()
        if not visible("^Touch the fingerprint sensor$"):
            return


def add_fingerprint():
    """A screen lock and a fingerprint in the phone's own settings."""
    sh("locksettings set-pin 1111")
    sh("am start -a android.settings.FINGERPRINT_ENROLL")
    wait("the phone asks for its PIN", lambda: any(n.get("password") == "true" for n in nodes(1000)))
    sh("input text 1111")
    sh("input keyevent ENTER")
    settle()
    end = time.time() + 90
    while time.time() < end and "\"count\":1" not in sh("dumpsys fingerprint").replace(" ", ""):
        for text in ("(?i)^More$", "(?i)^I agree$", "(?i)^Next$", "(?i)^Start$", "(?i)^Continue$"):
            if visible(text):
                tap(text, 3)
                break
        else:
            finger()
    shot("fingerprint-added")
    assert "\"count\":1" in sh("dumpsys fingerprint").replace(" ", ""), "the phone has no fingerprint"
    # A busy phone takes HOME late, and would leave the app that has been started in the meantime.
    sh("input keyevent HOME")
    wait("the home screen is in front", lambda: re.search(r"topResumedActivity.*[Ll]auncher", sh("dumpsys activity activities")))


def quick_unlock():
    """After the master password the app offers the fingerprint by itself, and then it opens with that."""
    add_fingerprint()
    start()
    tap("^Lock$")
    tap("^Master password$")
    sh("input text 'trial-password'")
    sh("input keyevent ENTER")
    find("^Unlock with your fingerprint next time", 60)
    shot("offer")
    tap("^Turn on$")
    finger_for("^Turn on quick unlock$")
    wait("quick unlock is on", lambda: visible("^Lock$") and not visible("^Not now$"))
    tap("^Lock$")
    tap("^Unlock: Fingerprint$")
    finger_for("^Unlock the vault$")
    find("^Menu$")
    print("fine: the fingerprint opened the vault", flush=True)
    time.sleep(2)
    assert not visible("^Not now$"), "it is offered again although it is on"
    shot("opened-with-the-fingerprint")


def padlock():
    """Where the floating padlock is on the screen, or None if it can't be seen."""
    for w in re.split(r"\n  Window #", sh("dumpsys window windows")):
        if PKG in w.split("\n")[0] and "APPLICATION_OVERLAY" in w and "isVisible=true" in w:
            m = re.search(r"[ ]frame=\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]", w)
            if m:
                return tuple(map(int, m.groups()))
    return None


def shown_overlays():
    """The titles of the windows that are shown above the apps."""
    windows = re.split(r"\n  Window #", sh("dumpsys window windows"))
    return " ".join(w.split("\n")[0] for w in windows if "APPLICATION_OVERLAY" in w and "isVisible=true" in w)


def padlock_there(seconds=15):
    """Its place, once it is visible: after the panel has closed it needs a moment."""
    end = time.time() + seconds
    while time.time() < end:
        if padlock():
            time.sleep(1)  # it is there, but may not take a touch yet
            return padlock()
        time.sleep(0.5)
    shot("no-padlock")
    raise AssertionError("the padlock is not there")


def middle(r):
    return (r[0] + r[2]) // 2, (r[1] + r[3]) // 2


def panel_open():
    return bool(re.search(r"topResumedActivity.*PanelActivity", sh("dumpsys activity activities")))


def screen(name):
    """A picture from outside the phone: the panel is left out of the phone's own screenshots."""
    global count
    before = set(os.listdir(SHOTS))
    adb("emu", "screenrecord", "screenshot", os.path.abspath(SHOTS), check=False)
    end = time.time() + 3
    while set(os.listdir(SHOTS)) == before and time.time() < end:
        time.sleep(0.1)
    time.sleep(0.3)
    for f in set(os.listdir(SHOTS)) - before:
        count += 1
        os.replace(f"{SHOTS}/{f}", f"{SHOTS}/{count:02}-{name}.png")


def another_app():
    """Chrome, as the phone's own settings hide every such padlock."""
    quiet_chrome()
    sh("am start -a android.intent.action.VIEW -d about:blank com.android.chrome")
    wait("another app is in front with the padlock above it", lambda: other_in_front() and padlock(), 30)
    settle()


def other_in_front():
    return "com.android.chrome" in sh("dumpsys activity activities | grep topResumedActivity", check=False)


def open_panel():
    x, y = middle(padlock_there())
    sh(f"input tap {x} {y}")
    wait("a tap on the padlock opens the panel", panel_open, 20)


def with_finger():
    finger_for("^Unlock the vault$")
    find("^Copy password: Bank$")


def closed():
    wait("the panel is closed, the other app is in front again", lambda: not panel_open() and other_in_front(), 10)


def no_crash():
    crash = [l for l in sh("logcat -d -b crash").splitlines() if PKG in l]
    assert not crash, crash


def new_vault():
    tap_first("^Create a new vault", "^Master password$")
    tap("^Master password$")
    sh("input text 'trial-password'")
    tap("^Master password again$")
    sh("input text 'trial-password'")
    sh("input keyevent ENTER")
    find("^Menu$", 60)


def with_password(instead_of_finger=False):
    if instead_of_finger:
        find("^Unlock the vault$")
        tap("^Master password$", later=1)
    find("^Unlock$")
    settle()
    sh("input text 'trial-password'")
    sh("input keyevent ENTER")
    find("^Copy password: Bank$", 60)


def allow_padlock():
    """It is offered by itself, then there is an entry on the tab (a new password is there by default), and a key,
    which never is."""
    find("^The floating padlock brings up")
    shot("padlock-offer")
    tap("^Allow$")
    tap_first("^Perecix Safe$", "(?i)^Allow display over other apps$", later=1.5)  # Android opens the list of all apps
    tap("(?i)^Allow display over other apps$", later=1)
    shot("permission")
    sh("input keyevent BACK")
    settle()
    sh("input keyevent BACK")
    wait("the padlock is allowed, the question is gone", lambda: in_front() and visible("^Menu$") and not visible("^The floating padlock brings up"))
    assert not padlock(), "the padlock is above Safe itself"

    tap("^New entry$")
    sh("input text 'Bank'")
    for field, text in (("^Username$", "trial-user"), ("^Password$", "bank-password")):
        # The label comes first, then the field itself.
        fields = [n for n in nodes() if n.get("class") == "android.widget.EditText"]
        x1, y1, x2, y2 = map(int, re.findall(r"\d+", fields[1 if field == "^Username$" else 2].get("bounds")))
        sh(f"input tap {(x1 + x2) // 2} {(y1 + y2) // 2}")
        settle()
        sh(f"input text '{text}'")
    sh("input keyevent BACK")  # the keyboard
    settle()
    shot("entry")
    tap("^Save$")
    find("^Edit$")
    tap("^Back$")
    tap("^New entry$")
    sh("input text 'Private'")
    tap("^Keys$")
    tap("^Save$")
    find("^Edit$")


def switched(name):
    """Whether the only checkbox on the page is filled: its state is not among what the webview tells about it."""
    box = next(n for n in nodes(1000) if n.get("class") == "android.widget.CheckBox")
    x1, y1, x2, y2 = map(int, re.findall(r"\d+", box.get("bounds")))
    shot(name)
    for _ in range(5):  # a busy phone now and then sends only a part of the picture
        raw = adb("exec-out", "screencap", binary=True)
        width = int.from_bytes(raw[:4], "little")
        size = width * int.from_bytes(raw[4:8], "little") * 4
        if len(raw) > size > 0:
            break
        print(f"only {len(raw)} bytes of the picture came", flush=True)
    at = len(raw) - size + (((y1 + y2) // 2) * width + x1 + (x2 - x1) // 5) * 4
    assert 0 <= at < len(raw), f"the box is at {box.get('bounds')}, the picture is {width} wide and has {len(raw)} bytes"
    return raw[at] < 128


def floating_panel():
    another_app()
    shot("padlock")
    open_panel()
    find("^Copy password: Bank$")
    screen("panel")
    assert not visible("Private"), "an entry that is not on the tab is in the panel"
    assert "SECURE" in "".join(w for w in re.split(r"\n  Window #", sh("dumpsys window windows")) if "PanelActivity" in w.split("\n")[0]), "the panel can be seen in screenshots"
    tap("^Copy password: Bank$")
    closed()
    bar = lambda: [n.get("bounds") for n in nodes() if n.get("resource-id", "").endswith("id/url_bar")]
    wait("the browser's address can be typed", bar)
    x1, y1, x2, y2 = map(int, re.findall(r"\d+", bar()[0]))
    sh(f"input tap {(x1 + x2) // 2} {(y1 + y2) // 2}")
    settle()
    sh("input keyevent PASTE")
    find("^bank-password$")
    print("fine: the password can be pasted in the other app", flush=True)
    sh("am force-stop com.android.chrome")

    another_app()
    open_panel()
    tap("^Lock$")
    closed()
    open_panel()
    find("^Unlock the vault$")
    screen("panel-fingerprint")
    with_finger()
    print("fine: the locked panel opens with the fingerprint", flush=True)
    tap("^Lock$")
    closed()
    open_panel()
    with_password(instead_of_finger=True)
    print("fine: the locked panel opens with the master password", flush=True)
    sh("input keyevent BACK")
    closed()

    # Dragged to the other edge, and the phone turned.
    x, y = middle(padlock_there())
    sh(f"input swipe {x} {y} 200 {y + 400} 600")
    time.sleep(1)
    left = padlock_there()
    assert left and left[0] == 0 and abs(middle(left)[1] - y - 400) < 60, f"after dragging it is at {left}"
    sh("settings put system accelerometer_rotation 0")
    sh("settings put system user_rotation 1")
    settle()
    shot("padlock-turned")
    turned = padlock_there()
    assert turned and turned[0] < 300 and 0 <= turned[1] and turned[3] <= 1080, f"on the turned phone it is at {turned}"
    open_panel()
    find("^Copy password: Bank$")
    screen("panel-turned")
    sh("input keyevent BACK")
    sh("settings put system user_rotation 0")
    wait("turned back, it is where it was", lambda: padlock() == left, 10)
    print("fine: dragging and turning", flush=True)

    open_panel()
    tap("^Open Perecix Safe$")
    wait("the button of the panel opens Safe itself", lambda: in_front() and visible("^Menu$"), 20)

    # Dropped on the cross at the bottom: it is gone, but only until Safe is opened again.
    another_app()
    x, y = middle(padlock_there())
    drag = threading.Thread(target=sh, args=(f"input swipe {x} {y} 540 2390 5000",))
    drag.start()
    wait("the cross is there while the padlock is dragged", lambda: "Padlock target" in shown_overlays(), 5)
    time.sleep(2.5)
    shot("padlock-over-the-cross")
    drag.join()
    wait("dropped on the cross the padlock is gone", lambda: not padlock() and "Padlock target" not in shown_overlays())
    time.sleep(3)
    assert not padlock() and "BubbleService" not in sh(f"dumpsys activity services {PKG}"), "it came back by itself"
    start()
    another_app()
    assert padlock_there() == left, "it did not come back to its place"
    print("fine: the padlock can be thrown away", flush=True)

    start()
    tap("^Menu$", 60)
    tap("^Settings$")
    find("^Floating padlock over other apps$")
    wait("the switch in the settings is on", lambda: switched("settings-on"))
    another_app()
    x, y = middle(padlock_there())
    sh(f"input swipe {x} {y} {x} {y} 1500")
    wait("a long press turns it off", lambda: not padlock())
    start()
    wait("the switch in the settings is off", lambda: not switched("settings-off"))
    sh("input keyevent HOME")
    time.sleep(3)
    assert not padlock() and "BubbleService" not in sh(f"dumpsys activity services {PKG}"), "it came back although it was turned off"
    start()
    assert not visible("^The floating padlock brings up"), "it is offered again although it was turned off"


def unlock():
    """The restarted phone's PIN, touched on its number pad: the lock screen does not always hand typed keys to it."""
    end = time.time() + 120
    while "KeyguardShowing=true" in sh("dumpsys window"):
        assert time.time() < end, "the phone can't be unlocked"
        sh("wm dismiss-keyguard")
        settle()
        if not visible("(?i)PIN"):
            continue
        x, y = find("^1$")
        for _ in range(4):
            sh(f"input tap {x} {y}")
        tap("^Enter$")
        until = time.time() + 6
        while "KeyguardShowing=true" in sh("dumpsys window") and time.time() < until:
            time.sleep(0.3)
        if time.time() >= until:
            shot("pin-not-taken")


def padlock_stays():
    """The padlock and its panel outlive the app's screen, the app itself and the phone's restart."""
    # Safe is swiped away from the recent apps, then opened again.
    start()
    sh("input keyevent APP_SWITCH")
    settle()
    shot("recent-apps")
    sh("input swipe 540 1200 540 100 150")
    time.sleep(3)
    task = re.search(rf"{re.escape(PKG)}/\.MainActivity t(\d+)\b(?! f)", sh("dumpsys activity activities"))
    if task:  # the emulator does not always take the swipe; the recent apps make this same call
        print("the swipe was not taken, the task is removed by its number", flush=True)
        sh(f"am stack remove {task.group(1)}", check=False)
    sh("input keyevent HOME")  # the phone may finish closing it only after the recent apps are left
    wait("Safe is swiped away", lambda: f"{PKG}/.MainActivity" not in sh("dumpsys activity activities"), 15)
    another_app()
    open_panel()
    find("^Copy password: Bank$")
    sh("input keyevent BACK")
    start()
    find("^Menu$", 40)
    shot("opened-after-swiping-away")
    press_back_twice()
    no_crash()

    # The system stops the whole app: the padlock has to come back by itself, and work before the app is opened.
    another_app()
    pid = sh(f"pidof {PKG}").strip()
    sh(f"kill -9 {pid}")
    wait("the padlock came back after the app was stopped", lambda: sh(f"pidof {PKG}", check=False).strip() not in ("", pid) and padlock(), 90)
    open_panel()
    with_password()
    tap("^Copy password: Bank$")
    closed()
    start()
    find("^Menu$", 60)
    print("fine: the app opens unlocked after the panel", flush=True)
    no_crash()

    adb("reboot")
    adb("wait-for-disconnect")
    adb("wait-for-device")
    wait("the phone restarted", lambda: sh("getprop sys.boot_completed", check=False).strip() == "1", 180)
    sh("input keyevent WAKEUP")
    wait("the phone is locked", lambda: "KeyguardShowing=true" in sh("dumpsys window", check=False), 60)
    settle()
    unlock()
    wait("the padlock is there after a restart", padlock, 120)
    another_app()
    open_panel()
    with_password()
    screen("panel-after-restart")
    sh("input keyevent BACK")
    closed()


def press_back_twice():
    """Back works on the screen that was opened again too: the menu closes, then the app is left."""
    tap("^Menu$")
    press_back("the menu closes on the reopened screen", "^Menu$", "^Close menu$")
    sh("input keyevent BACK")
    wait("Back leaves the reopened screen", lambda: not in_front(), 10)


def main():
    adb("root", check=False)
    adb("wait-for-device")
    wait("root", lambda: sh("id -u", check=False).strip() == "0")
    reader()
    for s in ("window_animation_scale", "transition_animation_scale", "animator_duration_scale"):
        sh(f"settings put global {s} 0")
    adb("install", "--no-incremental", APK)

    # The icon among the apps.
    sh("input keyevent HOME")
    settle()
    sh("input swipe 540 1900 540 500 200")
    settle()
    shot("apps")

    start()
    find("Existing vault from my Google account", 60)
    shot("first-start")
    if PART == "sign-in":
        if os.environ.get("GOOGLE_CLIENT") == "true":
            tap_first("Existing vault from my Google account", "^Sign in with Google$")
            sign_in("^Sign in with Google$")
            press_back("from the sign-in to the choice", "^Create a new vault", "^Sign in with Google$")
    elif PART == "app":
        back_button()
        quick_unlock()
    elif PART == "panel":
        new_vault()
        quick_unlock()
        allow_padlock()
        floating_panel()
    elif PART == "restart":
        sh("locksettings set-pin 1111")
        new_vault()
        allow_padlock()
        padlock_stays()

    no_crash()
    print("all is well")


try:
    main()
finally:
    log = sh("logcat -d", check=False)
    with open(f"{SHOTS}/logcat.txt", "w") as f:
        f.write(log)
