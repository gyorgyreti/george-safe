# Perecix Safe

[Magyarul](README.hu.md)

A password manager that is always at hand, for Windows, macOS and Android. A small tab sits at the edge of the screen:
move the mouse over it and the list of your passwords opens, each with a copy button; move the mouse away and it closes.
Editing and the settings are in a separate window. The data is encrypted, and syncs between your computers through a
hidden folder of your own Google Drive. The app is available in English and Hungarian.

The app used to be called George Safe; existing installs move over with the built-in updater (see *What kept its old
name*).

- `crates/vault-core`: the core: encryption, data model, merging, generator, TOTP, checks (Rust, with tests)
- `app/src-tauri`: the desktop app (Tauri 2): tab, panel, editor window, tray icon, sync
- `app/src`: the interface (Svelte + TypeScript), the same one runs in the Android app
- [perecix-common](https://github.com/gyorgyreti/perecix-common): what the Perecix apps have in common (the tabs keeping beside
  each other, the look of the tab, the logo, the colours) is in a repository of its own
- `.github/workflows`: GitHub builds the installers with these

## Installing

### Windows

1. Download `Perecix Safe_…_x64-setup.exe` from the **Releases** page
   (https://github.com/gyorgyreti/perecix-safe/releases/latest) and start it. The app is not signed, so Windows
   (SmartScreen) warns the first time: **More info → Run anyway**.
2. No administrator rights are needed: it is installed into your own user folder (`%LOCALAPPDATA%\Perecix Safe`; if it was
   installed earlier as George Safe, it stays in its old folder).

The data is in `%APPDATA%\George Safe` (the vault: `vault.gsafe`, its previous version: `vault.gsafe.bak`, the settings of
this computer: `settings.json`). **Updating:** the app looks for updates by itself (at start and every 6 hours); if there
is one, a bar appears at the top of the editor: **Update now**. It installs over the existing one, without the
uninstaller, then restarts and goes on unlocked (it does not ask for the master password again: for the time of the
install, 5 minutes at most, the vault key is in the system's keychain). Updates are signed: the app accepts only one made
with its own signing key. **Uninstalling:** in Settings, among the apps; the vault's folder stays, you can delete it by
hand.

### macOS (Apple silicon and Intel)

1. Download the `.dmg` from the **Releases** page.
2. Open the `.dmg` and drag **Perecix Safe** onto the **Applications** folder.
3. **First start:** the app is not signed with an Apple certificate. Double-click it → **Done**, then **System Settings →
   Privacy & Security** → "Perecix Safe was blocked…" → **Open Anyway**. This is needed only once.
4. The app runs in the menu bar (no Dock icon). The data is in `~/Library/Application Support/George Safe`.

### Android

1. Open the **Releases** page on the phone and download `perecix-safe-<version>.apk`.
2. Open the downloaded file. If the phone asks, allow the browser to install unknown apps.
3. At the first start you can create a new vault, or sign in to your Google account on the **Settings › Sync** page, and
   the vault on your computers is downloaded.
4. **Floating padlock:** it is on by default, the app asks once for the permission to display over other apps. (If the phone
   does not let you turn that on: Settings › Apps › Perecix Safe › ⋮ › Allow restricted settings.) The padlock is shown
   while Perecix Safe is in the background, after a restart of the phone too. A tap opens a small panel above the app in
   use, with only the entries put on the tab; a locked vault asks for the fingerprint or the master password first. One tap
   on an entry copies its password and closes the panel; the arrow at the top opens Perecix Safe itself. The panel can't be
   seen in screenshots. Drag the padlock to move it, or onto the X at the bottom to hide it until Perecix Safe is opened
   again. Press it long to turn it off; the switch is under Settings › General.
5. **Fingerprint unlock:** the app offers it after you have typed the master password; later Settings › Security › Quick
   unlock.
6. The app tells you about a new version; after "Download" the new APK installs over the old one, and the data is kept.

## Language

The app speaks English and Hungarian: it starts in Hungarian on a Hungarian system and in English on any other. You can
switch under **Settings › General › Language**, separately on each device. Where it was already used before 0.8.0, it stays
Hungarian. The browser extension follows the app's language, the installer that of Windows.

In the code every user-facing text stands in the two languages side by side: `tr!`/`trf!` in Rust
(`crates/vault-core/src/lang.rs`), `tr('Hungarian', 'English')` in the interface (`app/src/lib/i18n.ts`) and in the
extension. Everything else in the code is in English.

## Using it

**First start:** create a new vault with a master password, or, if you already use it on another computer, download the
existing vault from your Google account. After unlocking it is worth making a **recovery key** (Settings › Security): if
you forget the master password, only this can unlock the vault.

**The tab:** mouse over it → the panel opens at once; mouse off the tab and the panel → it closes after 100 ms. A click on
the tab opens or closes it. The panel's pin button keeps it open. Grab it and drag: it can go to the
left, right, top or bottom edge of any monitor, and it lands exactly where you see it while dragging;
its place is saved separately on each computer. Right-click on the tab: editor, lock, settings, hide the tab. The tabs of the other Perecix
apps make room for it on the way (one it has only pushed aside springs back), and it makes room for them (they share only where their tabs are). If you lost
it, the editor's **Where is the tab?** button (or the tray icon's menu) shows it and makes it flash. Opening by a click can
be chosen in the Settings.

**The panel:** searches as you type; the green copy icon copies the password (it turns into a tick); a click on the grey
user name under the title copies the user name; the six-digit number is the 2FA code (a click copies it). With the
keyboard: ↑/↓ choose, Enter copies the password, Esc closes. When locked, the titles are visible, but copying works only
after unlocking, which can be done on the panel too.

**The editor:** adding and editing entries (user name, password, several web addresses, 2FA key, notes, custom and hidden
fields, tags, expiry date, colour), favourites, "Shown on the tab" (on by default for a new entry); in the On the tab view
the order can be changed by dragging. Deleting asks first (it is permanent, and the entry disappears from every synced
computer), password history, password generator (characters or passphrase), security check (weak, reused, old and expired
passwords, and a leak check with Have I Been Pwned), encrypted backup and CSV export.

**Import** (Settings › Import): KeePass and KeePassXC database (.kdbx, with its password) or CSV, Bitwarden (unencrypted
JSON or CSV), 1Password (CSV), Chrome, Edge, Firefox and LastPass (CSV). The app recognises the format; it imports after a
preview, and skips the entries that already exist (same title, user name and password). Folders and groups become tags;
imported entries do not go on the tab.

**Quick unlock** (Settings › Security): with Windows Hello (PIN, fingerprint, face) or Touch ID, turned on separately on
each computer. On Windows the vault key is sealed with a key derived from a challenge signed with Windows Hello's key held
in the TPM; on macOS it is in the keychain, and the app reads it only after Touch ID. The master password is still asked
for at the interval set (every 14 days by default); if the master password changes, quick unlock has to be turned on
again. The prompt comes up by itself when the window is opened; after locking, the vault stays locked until you ask for
it or open the window again.

**Chrome extension** (Settings › Browser): fills in the sign-in fields on the given pages, signs in too if asked, and
offers to save new or changed passwords. It stores no data of its own, it asks the running app for everything (over
Chrome's native messaging, through the `george-safe-bridge` bridge), so the app has to be running; if it is not, the
extension starts it at the press of a button. Installing: turn it on on the Browser page, then load the given folder as an
unpacked extension on the `chrome://extensions` page (Developer mode), and allow the pairing in the app. When the app is
updated, the extension is updated too.

- Match mode for each web address: **Domain** (every page of the domain; on a subdomain it fills in only on a click),
  **URL** (this address, the part after `?` and `#` can be anything; a deeper address needs its own rule), **Exact
  match**. The host always matches exactly, so nothing happens on phishing sites with similar names.
- For each entry **Automatic fill** (fills in when the page loads) and **Automatic sign-in** (submits the form too; if the
  same sign-in page comes back within a minute, it does not try again).
- Popup at a sign-in field that gets the focus, password generation in sign-up fields, sign-in with several steps and
  filling in 2FA codes, the number of entries matching the page on the extension's icon, excluded sites.
- For the list the extension gets only the title and the user name; a password only for a fill, only for an entry that
  matches the page, and the app checks the match too.

**Keys:** for a new entry the *Keys* type can be chosen next to *Password*, for signing keys, tokens and other secrets.
They have a list of their own; they are not shown among the *Passwords*, but the search there finds them too. The
favorites and the tags show both types, with the keys at the end under their own heading.

- Key-value pairs; a value can have several lines (64 KB at most), or be a file (256 KB at most, e.g. an Android
  keystore). 3 MB together at most, because the vault is uploaded as a whole at every change.
- The name and the value of a key can be copied separately. Copying the value puts the text of a text file, or the base64 form of a binary file, on the clipboard; the button for saving to a
  file writes out the original bytes, unencrypted.
- Replaced and deleted values stay among the *Previous values* (20 at most for each entry).
- They do not go on the tab, into the browser extension or into the CSV export.
- An older version that does not know the type (up to 0.8.2) shows it as a plain entry with hidden fields. Do not edit it
  there: the line breaks of a value with several lines can get lost.

**Tray icon** (next to the clock on Windows, in the menu bar on macOS): click: editor; right-click: panel, lock,
show/hide the tab, put the tab back in its place, quit. When its window is closed, the app goes on running in the
background.

## Security

- Key derivation: **Argon2id** (64 MiB, 3 rounds); the vault key (256 bits) is sealed with the key derived from the master
  password; the content is protected with **XChaCha20-Poly1305** authenticated encryption, with a new nonce at every save.
  The header and the wrapped keys are bound to the vault's identifier.
- The master password and the decrypted data never leave the computer; Google sees only an encrypted file.
- The interface gets only what it is showing: the lists hold no passwords.
- There is no local web server between the interface and the app: any local program or web page could talk to a server on
  127.0.0.1, which is too great a risk for a password manager.
- It can be set (Settings › Security) that the tab, the panel and the editor are **not visible in screen sharing**,
  screenshots and remote access (e.g. TeamViewer). Off by default, so that it can be used over remote access too.
- A copied password **does not get into Windows's clipboard history** or the cloud clipboard, and on macOS clipboard
  managers do not save it either (this may differ on some devices). It is not cleared by default; under Settings ›
  Security it can be set to be cleared after e.g. 15 seconds (only if it is still on the clipboard).
- **Automatic lock:** after 5 minutes of idle time, when the screen is locked, and after sleep.
- The **titles** of the entries on the tab are saved unencrypted too (`tab-names.json`), so that the locked panel can show
  them. It holds no password, user name or other data.

## Sync with a Google account

The vault goes into Google Drive's **hidden app folder** (`vault.gsafe`, `drive.appdata` permission), which you can't see
on Drive's interface, and the app sees nothing else of your Drive. The Google sign-in is stored in the system's keychain
(Windows Credential Manager, macOS keychain). It uploads within about 1 second after a local change, and looks at Drive
every 10 seconds. In a conflict the version changed later wins for each entry, and the other one's password goes into the
password history; deletions are synced too. A change of the master password goes over as well: the other computers need the
new master password at the next unlock. The tab's place and the settings of each computer are not synced.

The Google client gets into the installer from the repository's **GOOGLE_CLIENT_JSON** secret (repository → *Settings →
Secrets and variables → Actions*; its value is the whole content of `google_client.json`, the same as for Perecix Notes).
If it is missing, `google_client.json` has to be loaded by hand in the app (Settings › Sync).

## Development

```
cargo test -p vault-core          # the core's tests (URL matching too)
cd app && npm ci && npm run check # type check of the interface
cd app && npx tauri dev           # run in development mode
cd app && npx tauri build         # installer for this machine
```

The Chrome extension is in the `extension/` folder and can be loaded unpacked, without a build (the manifest's `key` field
gives its fixed identifier). During development the app builds the bridge with `npm run bridge` into the
`app/src-tauri/binaries/` folder (`tauri dev` and `tauri build` do this by themselves).

On Linux it needs Tauri's dependencies (webkit2gtk-4.1, libsoup-3, ayatana-appindicator).

## Releasing

1. In the pull request, raise the version in `tauri.conf.json`, `Cargo.toml`, `package.json` and `extension/manifest.json`
   (and in the two lock files).
2. The **Build** workflow makes and tries the installers of every system, side by side. Once it is green, merge.
3. Push the tag `v<version>` on `main`. The **Release** workflow publishes the very files that Build has tried: it signs the
   update packages, checks every signature, and looks whether installed copies are offered the update. Nothing is built
   again, unless something else got to `main` in the meantime. If everything has passed but the Mac, which may wait long for
   a free machine, the rest comes out after five minutes, and the Mac's files are added to the same release later; until
   then Macs are not offered the update.

Secrets: `GOOGLE_CLIENT_JSON`, `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, `ANDROID_KEYSTORE`,
`ANDROID_KEYSTORE_PASSWORD`. The release stops if the APK is not signed with the key of the released one: phones would not
install it as an update.

**Which number goes up** (X.Y.Z): X if something people are used to stops working or the version before can no longer open
their vault; Y for a new feature; Z for fixes and for changes of texts.

**How deep the trials go** depends on the files changed since the last release (`.github/scripts/scope.py`), as a Z version
may be a corrected word and a corrected sync too:

- only texts and translations: the installers are made and checked, and the app has to start on every system;
- only a part of the interface or the floating padlock: the trials of that part too;
- anything else (encryption, storage, unlocking, sync, sign-in, the updater), a new X or Y, or if it cannot be told: every
  trial.

### Building on our own Mac

GitHub's free Macs are slow, and sometimes there is none. `.github/scripts/build-here.sh` makes the Mac's installer and the
APK on our own Mac, side by side, runs the core's tests and the Android trials in emulators, and hands the files over to
Build:

1. Commit, then start `.github/scripts/build-here.sh`. In a few seconds it says "push now".
2. Push and open the pull request. Build sees that the Mac is at work, makes only the Windows installer itself, and waits.
3. Build tries the Mac's installer on a clean Mac of GitHub, and signs the APK. Merging and releasing are the same as above.

If the computer is off, there is nothing to do: Build makes everything itself, only slower. If the script fails, *Re-run all
jobs* at Build does the same. Twice a week Build makes everything itself anyway.

The computer has no signing key, and nothing runs on it that GitHub could start: only what is started there by hand. **Never
start it on someone else's pull request.**

It needs, once, all in `~/.perecix-build` (nothing goes to the system or to the shell's settings): `rustup` and `cargo` with
the Mac's and Android's targets, a JDK 17 in `jdk`, the Android tools in `sdk` (command line tools, platform tools, platform
and build tools, NDK, emulator, the `android-35;google_apis;arm64-v8a` image), and `google_client.json`. Without
`--no-hand` it also needs a signed in `gh`.

### Building on our own PC

`.github/scripts/build-here-windows.sh` is the same for a Windows PC: it makes the Windows installer and the APK, runs the
Android trials in emulators, and hands the files over. Build makes the Mac's installer meanwhile, tries the Windows one on a
clean machine, and signs the APK; a release can come out before the Mac is ready, as always. Commit, then start it from
PowerShell, and push when it says "push now":

```
& "$env:ProgramFiles\Git\bin\bash.exe" .github/scripts/build-here-windows.sh
```

The installer is not tried on the PC: that would stop the Safe installed there and write into the folder of its vault. What is
said above about signing keys, someone else's pull requests and failures holds here too. Only one of the two computers should
work on the same content.

It needs, once, all in `~/.perecix-build` (or in the folder named in `PERECIX_BUILD`): `rustup` and `cargo` with Android's
targets (`aarch64`, `armv7`), a JDK 17 in `jdk`, the Android tools in `sdk` as on the Mac, but with the
`android-35;google_apis;x86_64` image, `jq` and a signed in `gh` in `bin`, and `google_client.json`. On the computer itself it
needs Git, Node 22, Python 3, the C++ tools of Visual Studio, and *Windows Hypervisor Platform* turned on among the Windows
features, which the emulator runs on.

## What kept its old name

Before 0.7.0 the app was called George Safe. The following **must not be renamed**, because the users' existing vault,
sign-in or updates depend on them. None of them is visible on the interface.

| What | Why |
|---|---|
| App identifier (`hu.gyorgyreti.georgesafe`) | Android can update only an app with the same identifier and signature; on desktops the WebView data belongs to it |
| Data folder (`George Safe`) | the vault, the settings and the pairings are here |
| The Google sign-in's keychain entry (`George Safe`) | without it the app would have to be connected to Google Drive again |
| The vault's format mark and the labels used for encryption (`george-safe…`) | without them the existing vault or recovery key can't be used |
| Program files (`george-safe.exe`, `george-safe-bridge.exe`), the entry of the automatic start | the shortcuts, the automatic start and the running Chrome bridge point to these |
| The browser bridge's name and the extension's key | an extension already loaded reaches the app with these |
| The Android signing key's name, and the release's `george-safe-*.apk` file | the 0.6.x on phones downloads the update under this name |

Since 0.9.2 the entries of quick unlock (`Perecix Safe quick unlock`) and of the restart after an update (`Perecix Safe
update`) have a new name; the app still reads the old ones. On a Mac quick unlock moves over at its first use; on Windows
the Windows Hello key keeps its old name until quick unlock is turned on again, because a Hello key can't be renamed.

The name of the file on Drive (`vault.gsafe`) did not hold the old name. The `GOOGLE_CLIENT_JSON` client must not be
replaced with another one either: the hidden folder belongs to the Google project. The updates' signing key is unchanged
too. No new repository may be created under the old `gyorgyreti/george-safe` name: the updater of 0.6.x reaches the
releases through GitHub's redirect.
