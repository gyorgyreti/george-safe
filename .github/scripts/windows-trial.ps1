# Installs, starts, updates and uninstalls Perecix Safe on a clean Windows: windows-trial.ps1 <the installer> <depth of the
# trials, see scope.py>
# Only for GitHub's machines: it stops the installed app, and writes into the folder where the vault is.
param([Parameter(Mandatory)][string]$Installer, [Parameter(Mandatory)][string]$Depth)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { echo "only on GitHub's machines: it would overwrite the vault"; exit 1 }

$setup = Get-Item $Installer
echo "Installer: $($setup.Name) ($([math]::Round($setup.Length/1MB,1)) MB)"
$p = Start-Process $setup.FullName -ArgumentList "/S" -Wait -PassThru
if ($p.ExitCode) { echo "::error title=Install::exit code $($p.ExitCode)"; exit 1 }
$dir = Join-Path $env:LOCALAPPDATA "Perecix Safe"
$exe = Get-ChildItem $dir -Filter *.exe | Where-Object { $_.Name -notlike "uninstall*" -and $_.Name -notlike "*bridge*" } | Select-Object -First 1
if (-not $exe) { echo "::error title=Install::the app is not in the folder $dir"; Get-ChildItem $dir; exit 1 }
$bridge = Join-Path $dir "george-safe-bridge.exe"
if (-not (Test-Path $bridge)) { echo "::error title=Install::the browser bridge is missing (george-safe-bridge.exe)"; Get-ChildItem $dir; exit 1 }
if (-not (Test-Path (Join-Path $dir "extension\manifest.json"))) { echo "::error title=Install::the Chrome extension is missing"; Get-ChildItem $dir -Recurse; exit 1 }
# The browser extension starts turned on, so that the bridge can be tried too.
# The data folder has kept its old name.
$data = Join-Path $env:APPDATA "George Safe"
New-Item -ItemType Directory -Force $data | Out-Null
[IO.File]::WriteAllText((Join-Path $data "settings.json"), '{"browser_enabled": true}')
$proc = Start-Process $exe.FullName -PassThru
Start-Sleep 15
if ($proc.HasExited) { echo "::error title=Trial start::the app has quit ($($proc.ExitCode))"; exit 1 }
echo "::notice title=Trial start (Windows)::Perecix Safe has started and is running (data folder: $data)"
python .github\scripts\tab-trial.py
if ($LASTEXITCODE) { exit 1 }
$reg = (Get-ItemProperty "HKCU:\Software\Google\Chrome\NativeMessagingHosts\hu.gyorgyreti.georgesafe" -ErrorAction SilentlyContinue)."(default)"
if (-not $reg -or -not (Test-Path $reg)) { echo "::error title=Browser bridge::not registered with Chrome"; exit 1 }
if (-not (Test-Path (Join-Path $data "chrome-extension\manifest.json"))) { echo "::error title=Browser bridge::the extension was not put into the data folder"; exit 1 }
# The bridge gets two introductions one after the other in Chrome's native messaging format
# (the second goes over an already open connection), and it has to answer both from the app.
$psi = New-Object Diagnostics.ProcessStartInfo $bridge, "chrome-extension://hddmibpmdhgncihjhnadmlcbkfadobni/"
$psi.RedirectStandardInput = $true; $psi.RedirectStandardOutput = $true; $psi.UseShellExecute = $false
$b = [Diagnostics.Process]::Start($psi)
$in = $b.StandardInput.BaseStream
$out = $b.StandardOutput.BaseStream
foreach ($i in 1..2) {
  $msg = [Text.Encoding]::UTF8.GetBytes("{`"id`":$i,`"type`":`"hello`",`"key`":`"0123456789abcdef0123456789abcdef`",`"pair`":false}")
  $in.Write([BitConverter]::GetBytes([int]$msg.Length), 0, 4); $in.Write($msg, 0, $msg.Length); $in.Flush()
  $len = New-Object byte[] 4
  $rt = $out.ReadAsync($len, 0, 4)
  if (-not $rt.Wait(10000)) { echo "::error title=Browser bridge::no answer came to request $i"; exit 1 }
  $n = [BitConverter]::ToInt32($len, 0); $buf = New-Object byte[] $n; $got = 0
  while ($got -lt $n) { $got += $out.Read($buf, $got, $n - $got) }
  $resp = [Text.Encoding]::UTF8.GetString($buf)
  echo "The bridge's answer ($i): $resp"
  $j = $resp | ConvertFrom-Json
  if ($j.id -ne $i -or $j.paired -ne $false -or -not $j.state) { echo "::error title=Browser bridge::unexpected answer: $resp"; exit 1 }
}
$b.StandardInput.Close(); $b.WaitForExit(5000) | Out-Null
echo "::notice title=Browser bridge (Windows)::the bridge forwarded two requests one after the other (state: $($j.state))"
Stop-Process -Id $proc.Id -Force
Start-Sleep 2
# Update next to a running bridge. Chrome restarts a stopped bridge at once at the next
# request; a restarter in the background imitates this, so stopping it is not enough in itself.
$respawn = Join-Path $env:RUNNER_TEMP "respawn.ps1"
$stop = Join-Path $env:RUNNER_TEMP "respawn.stop"
@"
while (-not (Test-Path '$stop')) {
  if (-not (Get-Process george-safe-bridge -ErrorAction SilentlyContinue)) {
    Start-Process cmd -ArgumentList '/c','powershell -NoProfile -Command Start-Sleep 120 | "$bridge"' -WindowStyle Hidden -ErrorAction SilentlyContinue
  }
  Start-Sleep -Milliseconds 50
}
"@ | Set-Content $respawn
# The old file is marked, to see whether the installer has overwritten it.
(Get-Item $bridge).LastWriteTimeUtc = [datetime]'2000-01-01'
$rp = Start-Process powershell -ArgumentList '-NoProfile','-File',$respawn -WindowStyle Hidden -PassThru
$t0 = Get-Date
while (-not (Get-Process george-safe-bridge -ErrorAction SilentlyContinue) -and ((Get-Date) - $t0).TotalSeconds -lt 30) { Start-Sleep -Milliseconds 300 }
if (-not (Get-Process george-safe-bridge -ErrorAction SilentlyContinue)) { echo "::error title=Update::the trial bridge did not start"; exit 1 }
Start-Sleep 2
$p2 = Start-Process $setup.FullName -ArgumentList "/S" -PassThru
if (-not $p2.WaitForExit(180000)) { echo "::error title=Update::the installer got stuck next to a running bridge"; $p2 | Stop-Process -Force; exit 1 }
New-Item $stop -ItemType File | Out-Null
Start-Sleep 1
Get-Process george-safe-bridge -ErrorAction SilentlyContinue | Stop-Process -Force
if ($p2.ExitCode) { echo "::error title=Update::the installer failed next to a running bridge ($($p2.ExitCode))"; exit 1 }
if (-not (Test-Path $bridge)) { echo "::error title=Update::the bridge is missing after the reinstall"; exit 1 }
if ((Get-Item $bridge).LastWriteTimeUtc.Year -eq 2000) { echo "::error title=Update::the bridge was not overwritten"; exit 1 }
Get-ChildItem $dir -Filter "george-safe-bridge*" | ForEach-Object { echo "  $($_.Name)" }
echo "::notice title=Update (Windows)::the installer overwrote it even next to a bridge that kept restarting"
# The app deletes the old bridges put aside when it starts.
$proc2 = Start-Process $exe.FullName -PassThru
Start-Sleep 10
Stop-Process -Id $proc2.Id -Force
Start-Sleep 1
$left = Get-ChildItem $dir -Filter "george-safe-bridge.old*.exe"
if ($left) { echo "::error title=Update::the app did not delete the bridges put aside: $($left.Name -join ', ')"; exit 1 }
echo "::notice title=Cleanup::the app deleted the old bridges put aside"
$un = Join-Path $dir "uninstall.exe"
if (Test-Path $un) {
  $u = Start-Process $un -ArgumentList "/S" -Wait -PassThru
  echo "Exit code of the uninstall: $($u.ExitCode)"
}

if ($Depth -eq "texts") { exit 0 }

# 0.6.7 still installed itself as George Safe. The updater starts the new installer with exactly these
# switches (tauri-plugin-updater, passive mode); it has to install into the old folder, as a single copy.
function Fail($m) { echo "::error title=Upgrade::$m"; exit 1 }
$old = Join-Path $env:RUNNER_TEMP "george-safe-0.6.7.exe"
Invoke-WebRequest "https://github.com/gyorgyreti/perecix-safe/releases/download/v0.6.7/George.Safe_0.6.7_x64-setup.exe" -OutFile $old
$new = Get-Item $Installer
$dir = Join-Path $env:LOCALAPPDATA "George Safe"
$exe = Join-Path $dir "george-safe.exe"
$data = Join-Path $env:APPDATA "George Safe"
$run = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
$uninst = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall"
$menu = [Environment]::GetFolderPath("Programs")
Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
$p = Start-Process $old -ArgumentList "/S" -Wait -PassThru
if ($p.ExitCode -or -not (Test-Path $exe)) { Fail "0.6.7 was not installed" }
if (-not (Test-Path "$menu\George Safe.lnk")) { Fail "0.6.7 did not put a shortcut into the Start menu" }
New-Item -ItemType Directory -Force $data | Out-Null
Copy-Item crates\vault-core\tests-data\george-safe-0.6.7.json "$data\vault.gsafe"
[IO.File]::WriteAllText("$data\settings.json", '{"version": 3, "browser_enabled": true, "autolock_minutes": 7}')
$hash = (Get-FileHash "$data\vault.gsafe").Hash
if (-not (Test-Path $run)) { New-Item $run | Out-Null }
Set-ItemProperty $run "George Safe" "`"$exe`" --autostart"
$a = Start-Process $exe -PassThru
Start-Sleep 8
if ($a.HasExited) { Fail "0.6.7 is not running" }
$p = Start-Process $new.FullName -ArgumentList "/P","/UPDATE","/R","/ARGS" -PassThru
if (-not $p.WaitForExit(180000)) { $p | Stop-Process -Force; Fail "the new installer got stuck" }
if ($p.ExitCode) { Fail "the new installer failed ($($p.ExitCode))" }
Start-Sleep 12
$version = (Get-Content app\src-tauri\tauri.conf.json -Raw | ConvertFrom-Json).version
$info = (Get-Item $exe).VersionInfo
if ($info.ProductName -ne "Perecix Safe" -or $info.ProductVersion -notlike "$version*") { Fail "the old folder does not hold the new app: $($info.ProductName) $($info.ProductVersion)" }
if (Test-Path (Join-Path $env:LOCALAPPDATA "Perecix Safe")) { Fail "a second copy was installed" }
$running = Get-Process george-safe -ErrorAction SilentlyContinue
if (-not $running) { Fail "the new app did not start again after the update" }
if ($running.Path -ne $exe) { Fail "it is not the updated app that is running: $($running.Path)" }
if (Test-Path "$uninst\George Safe") { Fail "the old name was left among the installed programs" }
if ((Get-ItemProperty "$uninst\Perecix Safe").InstallLocation.Trim('"') -ne $dir) { Fail "wrong install location in the registry" }
if ((Test-Path "$menu\George Safe.lnk") -or -not (Test-Path "$menu\Perecix Safe.lnk")) { Fail "the Start menu shortcut did not get the new name" }
if ((Get-ItemProperty $run)."George Safe" -ne "`"$exe`" --autostart") { Fail "the automatic start has changed" }
if ((Get-FileHash "$data\vault.gsafe").Hash -ne $hash) { Fail "the vault file has changed" }
$s = Get-Content "$data\settings.json" -Raw | ConvertFrom-Json
if ($s.autolock_minutes -ne 7 -or -not $s.browser_enabled) { Fail "the settings were not kept" }
if ((Get-Content "$data\chrome-extension\manifest.json" -Raw | ConvertFrom-Json).version -ne $version) { Fail "the extension was not updated" }
echo "::notice title=Upgrade::Perecix Safe $version was installed in the place of George Safe 0.6.7; the vault, the settings and the automatic start were kept"
# Uninstall: the app and its entries disappear, the vault stays.
$running | Stop-Process -Force
Start-Process (Join-Path $dir "uninstall.exe") -ArgumentList "/S" -Wait
Start-Sleep 8
if (Test-Path $exe) { Fail "the uninstaller left the app there" }
if ((Get-ItemProperty $run)."George Safe") { Fail "the uninstaller left the automatic start there" }
if (-not (Test-Path "$data\vault.gsafe")) { Fail "the uninstaller deleted the vault" }
