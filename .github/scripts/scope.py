"""How much of the trials does this change need? Compares the files with the last released version and prints lines for
GITHUB_OUTPUT: depth (texts | part | full) and android (the parts of android-trial.py, as JSON).

  texts  only texts changed: the installers are made, signed and checked, and the app has to start
  part   only the interface or only the phone's own code changed: the trials of that part
  full   everything else, a new X or Y in the version X.Y.Z, and whenever it cannot be told

Usage: scope.py [full]"""

import json
import re
import subprocess
import sys

# Files of texts: a string that changed in them is a text. Elsewhere only the two texts given to tr(), tr!() and trf!() are.
TEXTS = [r"app/src-tauri/nsis/Hungarian\.nsh"]
# These carry the version number too: a change of that alone does not count.
VERSIONED = ["Cargo.toml", "Cargo.lock", "app/package.json", "app/package-lock.json", "app/src-tauri/tauri.conf.json", "extension/manifest.json"]
# The files whose trials can be told, and the parts of the Android trial they need. Encryption, storage, unlocking, sync,
# sign-in and the updater are left out on purpose: they need everything.
PARTS = {
    r"app/src/views/(Tab|Hint|Panel)\.svelte|extension/.*": ["start"],  # on computers only, where every trial runs
    r"app/src/(editor/(Audit|EntryDetail|EntryForm|EntryList|Generator|GeneratorPage|Strength)\.svelte|lib/(Icon|Logo)\.svelte|lib/base\.css)": ["app"],
    r"app/src/(editor/(Main|Settings)\.svelte|views/Editor\.svelte|lib/back\.ts)": ["sign-in", "app", "panel", "restart"],
    r"app/src/(editor/BubbleOffer\.svelte|lib/bubble\.ts)": ["app", "panel", "restart"],
    r"crates/tauri-plugin-gs-bubble/android/src/main/(res/.*|java/(Back|BubbleService|Padlock)\.kt)": ["app", "panel", "restart"],
}
EVERYTHING = ["sign-in", "app", "panel", "restart"]


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def without_texts(name, text):
    """The file with its texts emptied; what is filled into a text ({name}, ${name}) stays."""
    string = r'"(?:[^"\\\n]|\\.)*"' + ("" if name.endswith((".rs", ".kt")) else r"|'(?:[^'\\\n]|\\.)*'|`(?:[^`\\]|\\.)*`")
    empty = lambda m: re.sub(string, lambda s: '"' + "".join(re.findall(r"\$?\{[^}]*\}", s[0])) + '"', m[0])
    if any(re.fullmatch(p, name) for p in TEXTS):
        return re.sub(string, empty, text)
    return re.sub(rf"\btrf?!?\((?:\s*(?:this|ctx)\s*,)?\s*(?:{string})\s*,\s*(?:{string})", empty, text)


def only_texts(name, last):
    try:
        return without_texts(name, git("show", f"{last}:{name}")) == without_texts(name, git("show", f"HEAD:{name}"))
    except (subprocess.CalledProcessError, UnicodeDecodeError):
        return False  # a new, a deleted or a binary file


def depth():
    if "full" in sys.argv[1:]:
        return "full", EVERYTHING, "asked for"
    tags = [t for t in git("tag", "--merged", "HEAD", "--sort=-v:refname").split() if re.fullmatch(r"v\d+\.\d+\.\d+", t)]
    if not tags:
        return "full", EVERYTHING, "no released version to compare with"
    last = tags[0]
    version = json.loads(git("show", "HEAD:app/src-tauri/tauri.conf.json"))["version"]
    if version.split(".")[:2] != last[1:].split(".")[:2]:
        return "full", EVERYTHING, f"{last} -> {version}"
    parts, texts_only = {"start"}, True
    for f in git("diff", "--name-only", "--no-renames", last, "HEAD").splitlines():
        if f.endswith(".md") or only_texts(f, last):
            continue
        if f in VERSIONED:
            lines = [l[1:] for l in git("diff", "-U0", last, "HEAD", "--", f).splitlines() if re.match(r"[+-](?![+-]{2} )", l)]
            if all(re.fullmatch(r'\s*"?version"?\s*[:=]\s*"[\d.]+",?\s*', l) for l in lines):
                continue
        wanted = next((v for p, v in PARTS.items() if re.fullmatch(p, f)), None)
        if wanted is None:
            return "full", EVERYTHING, f"{f} changed since {last}"
        texts_only = False
        parts |= set(wanted)
    if len(parts) > 1:
        parts.discard("start")  # every other part starts the app too
    return "texts" if texts_only else "part", sorted(parts), f"since {last}"


name, android, why = depth()
print(f"depth={name}\nandroid={json.dumps(android)}")
print(f"::notice title=Trials::{name}: {', '.join(android)} ({why})", file=sys.stderr)
