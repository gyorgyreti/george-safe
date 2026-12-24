"""Checks a finished release's files before they go public: every file is there, the updater's signatures are good for the
key built into the installed apps, latest.json points to the files of this version, and the APK is signed with the same
key as the one before it. Usage: check-release.py <folder of the files> <version> [<APK of the last release>]"""

import base64
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile

DIR, VERSION = sys.argv[1:3]
OLD_APK = sys.argv[3] if len(sys.argv) > 3 else None
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
SITE = f"https://github.com/gyorgyreti/perecix-safe/releases/download/v{VERSION}/"
# The Mac's files may be added to the release later; until then nothing may offer them.
MAC = any("universal" in n for n in os.listdir(DIR))
PLATFORMS = ("windows-x86_64", "darwin-aarch64", "darwin-x86_64") if MAC else ("windows-x86_64",)


def path(name):
    return os.path.join(DIR, name)


def ed25519(key, data, signature):
    """Python has no Ed25519 of its own; openssl is on every runner."""
    with tempfile.TemporaryDirectory() as d:
        for name, content in (("key", bytes.fromhex("302a300506032b6570032100") + key), ("data", data), ("sig", signature)):
            with open(f"{d}/{name}", "wb") as f:
                f.write(content)
        return subprocess.run(["openssl", "pkeyutl", "-verify", "-pubin", "-inkey", f"{d}/key", "-keyform", "DER", "-rawin",
                               "-in", f"{d}/data", "-sigfile", f"{d}/sig"], capture_output=True).returncode == 0


def check_signature(name, text):
    """The minisign format: an algorithm, the key's id, then the signature; the last line signs the comment too."""
    with open(os.path.join(ROOT, "app/src-tauri/tauri.conf.json"), encoding="utf-8") as f:
        conf = json.load(f)
    pub = base64.b64decode(base64.b64decode(conf["plugins"]["updater"]["pubkey"]).decode().splitlines()[1])
    lines = base64.b64decode(text).decode().splitlines()
    sig = base64.b64decode(lines[1])
    assert sig[2:10] == pub[2:10], f"{name}: signed with another key ({sig[2:10][::-1].hex().upper()})"
    with open(path(name), "rb") as f:
        data = f.read()
    if sig[:2] == b"ED":
        data = hashlib.blake2b(data).digest()
    assert ed25519(pub[10:], data, sig[10:]), f"{name}: the signature is not good"
    comment = lines[2].removeprefix("trusted comment: ").encode()
    assert ed25519(pub[10:], sig[10:] + comment, base64.b64decode(lines[3])), f"{name}: the signature's comment is not good"
    print(f"fine: {name} is signed with the key {pub[2:10][::-1].hex().upper()}")


def signer(apk):
    tools = os.path.join(os.environ["ANDROID_HOME"], "build-tools")
    newest = max(os.listdir(tools), key=lambda v: [int(n) for n in re.findall(r"\d+", v)])
    out = subprocess.run([os.path.join(tools, newest, "apksigner"), "verify", "--print-certs", apk], capture_output=True, text=True, check=True).stdout
    return re.search(r"certificate SHA-256 digest: (\w+)", out).group(1)


with open(path("latest.json"), encoding="utf-8") as f:
    latest = json.load(f)
assert latest["version"] == VERSION, f"latest.json is for {latest['version']}"
for p in PLATFORMS:
    assert p in latest["platforms"], f"latest.json has no {p}"
assert MAC or not any(p.startswith("darwin") for p in latest["platforms"]), "latest.json offers a Mac file that is not there"
for p, entry in latest["platforms"].items():
    assert entry["url"].startswith(SITE), f"{p}: {entry['url']}"
for url, signature in {(e["url"], e["signature"]) for e in latest["platforms"].values()}:
    check_signature(url.removeprefix(SITE), signature)
assert not MAC or any(n.endswith(".dmg") and VERSION in n for n in os.listdir(DIR)), "there is no .dmg"
apks = [path(f"{n}-safe-{VERSION}.apk") for n in ("perecix", "george")]
if OLD_APK:
    was = signer(OLD_APK)
    for apk in apks:
        assert signer(apk) == was, f"{apk} is signed with another key, it can't be installed over the old version"
    print("fine: the APK is signed with the same key as the last one")
else:
    assert all(map(os.path.exists, apks)), "there is no APK"
print(f"{VERSION} can go public")
