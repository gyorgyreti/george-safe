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
import time
import xml.etree.ElementTree as ET
from urllib.parse import parse_qs, urlencode, urlparse

APK, SHOTS, PART = sys.argv[1:4]
PKG = "hu.gyorgyreti.georgesafe"
ADB = os.path.join(os.environ["ANDROID_HOME"], "platform-tools", "adb")
CHROME = "/data/data/com.android.chrome/app_chrome/Default"
os.makedirs(SHOTS, exist_ok=True)
count = 0


def adb(*args, check=True, binary=False):
    r = subprocess.run([ADB, *args], capture_output=True, timeout=200)
    if check and r.returncode:
        raise RuntimeError(f"adb {args}: {r.stderr.decode()}")
    return r.stdout if binary else r.stdout.decode(errors="replace")


def sh(cmd, check=True):
    return adb("shell", cmd, check=check)


def shot(name):
    global count
    count += 1
    with open(f"{SHOTS}/{count:02}-{name}.png", "wb") as f:
        f.write(adb("exec-out", "screencap", "-p", binary=True))


def nodes():
    sh("uiautomator dump /sdcard/ui.xml", check=False)
    raw = sh("cat /sdcard/ui.xml", check=False)
    try:
        return list(ET.fromstring(raw).iter("node"))
    except ET.ParseError:
        return []


def find(text, seconds=20):
    """The first element whose text or description matches the pattern."""
    end = time.time() + seconds
    while time.time() < end:
        for n in nodes():
            if re.search(text, n.get("text", "")) or re.search(text, n.get("content-desc", "")):
                x1, y1, x2, y2 = map(int, re.findall(r"\d+", n.get("bounds")))
                if x2 > x1 and y2 > y1:
                    return (x1 + x2) // 2, (y1 + y2) // 2
        time.sleep(0.7)
    shot("not-found")
    seen = [n.get("text") or n.get("content-desc") for n in nodes()]
    raise AssertionError(f"not visible: {text}; what is visible: {[s for s in seen if s]}")


def tap(text, seconds=20, hold=0):
    x, y = find(text, seconds)
    sh(f"input swipe {x} {y} {x} {y} {hold}" if hold else f"input tap {x} {y}")
    time.sleep(1.2)


def wait(what, condition, seconds=20):
    end = time.time() + seconds
    while time.time() < end:
        if condition():
            print("fine:", what, flush=True)
            return
        time.sleep(0.7)
    shot("error")
    adb("pull", "/sdcard/ui.xml", f"{SHOTS}/error.xml", check=False)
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
            with sqlite3.connect(f"{d}/History") as db:
                rows = db.execute("select url from urls where url like 'https://accounts.google.com/o/oauth2/v2/auth%' order by id desc").fetchall()
        except sqlite3.Error:
            return None
    return rows[0][0] if rows else None


def quiet_chrome():
    """Chrome without its first questions."""
    sh("echo 'chrome --disable-fre --no-first-run --no-default-browser-check' > /data/local/tmp/chrome-command-line")
    sh("am set-debug-app --persistent com.android.chrome")
    sh("pm grant com.android.chrome android.permission.POST_NOTIFICATIONS", check=False)  # so that Chrome does not ask


def sign_in(button):
    """The Google sign-in up to Google's answer: the browser comes back with a made-up code, the app has to come forward
    by itself, and it has to get Google's refusal. Without a network it would go on trying for a minute."""
    quiet_chrome()
    wait("the phone is online", lambda: "VALIDATED" in sh("dumpsys connectivity | grep 'NetworkAgentInfo{'", check=False), 60)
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
    return any(re.search(text, n.get("text", "")) or re.search(text, n.get("content-desc", "")) for n in nodes())


def press_back(what, there, gone=None):
    """The phone's Back: one step inside the app. With the keyboard open, the first one only closes that."""
    if "mInputShown=true" in sh("dumpsys input_method"):
        sh("input keyevent BACK")
        time.sleep(1.5)
    sh("input keyevent BACK")
    time.sleep(1.5)
    shot("back")
    wait(f"Back: {what}", lambda: in_front() and visible(there) and not (gone and visible(gone)), 10)


def leave():
    """Back on the first screen leaves the app, which has to be there unchanged when it is opened again."""
    sh("input keyevent BACK")
    wait("Back on the first screen leaves the app", lambda: not in_front(), 10)
    time.sleep(2)
    start()


def start():
    sh(f"monkey -p {PKG} -c android.intent.category.LAUNCHER 1")
    wait("the app is in front", in_front, 60)


def back_button():
    """The first Back after an unlock is the one that once showed an empty page and closed the app."""
    tap("^Create a new vault")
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
    time.sleep(1)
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
    time.sleep(1)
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


def add_fingerprint():
    """A screen lock and a fingerprint in the phone's own settings."""
    sh("locksettings set-pin 1111")
    sh("am start -a android.settings.FINGERPRINT_ENROLL")
    time.sleep(3)
    sh("input text 1111")
    sh("input keyevent ENTER")
    time.sleep(3)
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
    sh("input keyevent HOME")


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
    find("^Turn on quick unlock$")
    finger()
    wait("quick unlock is on", lambda: visible("^Lock$") and not visible("^Not now$"))
    tap("^Lock$")
    tap("^Unlock: Fingerprint$")
    find("^Unlock the vault$")
    finger()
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
    time.sleep(2)
    for f in set(os.listdir(SHOTS)) - before:
        count += 1
        os.rename(f"{SHOTS}/{f}", f"{SHOTS}/{count:02}-{name}.png")


def another_app():
    """Chrome, as the phone's own settings hide every such padlock."""
    quiet_chrome()
    sh("am start -a android.intent.action.VIEW -d about:blank com.android.chrome")
    wait("another app is in front with the padlock above it", lambda: other_in_front() and padlock(), 30)
    time.sleep(2)


def other_in_front():
    return "com.android.chrome" in sh("dumpsys activity activities | grep topResumedActivity", check=False)


def open_panel():
    x, y = middle(padlock_there())
    sh(f"input tap {x} {y}")
    wait("a tap on the padlock opens the panel", panel_open, 20)


def with_finger():
    find("^Unlock the vault$")
    finger()
    find("^Copy password: Bank$")


def closed():
    wait("the panel is closed, the other app is in front again", lambda: not panel_open() and other_in_front(), 10)


def no_crash():
    crash = [l for l in sh("logcat -d -b crash").splitlines() if PKG in l]
    assert not crash, crash


def new_vault():
    tap("^Create a new vault")
    tap("^Master password$")
    sh("input text 'trial-password'")
    tap("^Master password again$")
    sh("input text 'trial-password'")
    sh("input keyevent ENTER")
    find("^Menu$", 60)


def with_password():
    if visible("^Unlock the vault$"):
        tap("^Master password$")
    find("^Unlock$")
    time.sleep(2)
    sh("input text 'trial-password'")
    sh("input keyevent ENTER")
    find("^Copy password: Bank$", 60)


def allow_padlock():
    """It is offered by itself, then there is an entry on the tab (a new password is there by default), and a key,
    which never is."""
    find("^The floating padlock brings up")
    shot("padlock-offer")
    tap("^Allow$")
    tap("^Perecix Safe$")  # Android opens the list of all apps
    tap("(?i)^Allow display over other apps$")
    shot("permission")
    sh("input keyevent BACK")
    time.sleep(1)
    sh("input keyevent BACK")
    wait("the padlock is allowed, the question is gone", lambda: in_front() and visible("^Menu$") and not visible("^The floating padlock brings up"))
    assert not padlock(), "the padlock is above Safe itself"

    tap("^New entry$")
    time.sleep(1)
    sh("input text 'Bank'")
    for field, text in (("^Username$", "trial-user"), ("^Password$", "bank-password")):
        # The label comes first, then the field itself.
        fields = [n for n in nodes() if n.get("class") == "android.widget.EditText"]
        x1, y1, x2, y2 = map(int, re.findall(r"\d+", fields[1 if field == "^Username$" else 2].get("bounds")))
        sh(f"input tap {(x1 + x2) // 2} {(y1 + y2) // 2}")
        time.sleep(1)
        sh(f"input text '{text}'")
    sh("input keyevent BACK")  # the keyboard
    time.sleep(1)
    shot("entry")
    tap("^Save$")
    find("^Edit$")
    tap("^Back$")
    tap("^New entry$")
    time.sleep(1)
    sh("input text 'Private'")
    tap("^Keys$")
    tap("^Save$")
    find("^Edit$")


def switched(name):
    """Whether the only checkbox on the page is filled: its state is not among what the webview tells about it."""
    box = next(n for n in nodes() if n.get("class") == "android.widget.CheckBox")
    x1, y1, x2, y2 = map(int, re.findall(r"\d+", box.get("bounds")))
    shot(name)
    raw = adb("exec-out", "screencap", binary=True)
    width = int.from_bytes(raw[:4], "little")
    at = len(raw) - width * int.from_bytes(raw[4:8], "little") * 4 + (((y1 + y2) // 2) * width + x1 + (x2 - x1) // 5) * 4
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
    x1, y1, x2, y2 = next(map(int, re.findall(r"\d+", n.get("bounds"))) for n in nodes() if n.get("resource-id", "").endswith("id/url_bar"))
    sh(f"input tap {(x1 + x2) // 2} {(y1 + y2) // 2}")
    time.sleep(2)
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
    with_password()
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
    time.sleep(3)
    shot("padlock-turned")
    turned = padlock_there()
    assert turned and turned[0] < 300 and 0 <= turned[1] and turned[3] <= 1080, f"on the turned phone it is at {turned}"
    open_panel()
    find("^Copy password: Bank$")
    screen("panel-turned")
    sh("input keyevent BACK")
    sh("settings put system user_rotation 0")
    time.sleep(3)
    back = padlock_there()
    assert back == left, f"turned back it is at {back}"
    print("fine: dragging and turning", flush=True)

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


def padlock_stays():
    """The padlock and its panel outlive the app's screen, the app itself and the phone's restart."""
    # Safe is swiped away from the recent apps, then opened again.
    start()
    sh("input keyevent APP_SWITCH")
    time.sleep(3)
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
    time.sleep(20)
    adb("wait-for-device")
    wait("the phone restarted", lambda: sh("getprop sys.boot_completed", check=False).strip() == "1", 180)
    time.sleep(10)
    sh("input keyevent WAKEUP")
    sh("wm dismiss-keyguard")
    time.sleep(3)
    sh("input text 1111")
    sh("input keyevent ENTER")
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
    time.sleep(3)
    adb("wait-for-device")
    for s in ("window_animation_scale", "transition_animation_scale", "animator_duration_scale"):
        sh(f"settings put global {s} 0")
    adb("install", APK)

    # The icon among the apps.
    sh("input keyevent HOME")
    time.sleep(3)
    sh("input swipe 540 1900 540 500 200")
    time.sleep(3)
    shot("apps")

    start()
    find("Existing vault from my Google account", 60)
    shot("first-start")
    if PART == "sign-in":
        if os.environ.get("GOOGLE_CLIENT") == "true":
            tap("Existing vault from my Google account")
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
