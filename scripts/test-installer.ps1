# Installs the freshly built NSIS setup silently, runs the installed app, updates
# over it and uninstalls it. Fails when the app does not start, when a shortcut or
# the uninstaller is missing, or when the user's files do not survive.
$ErrorActionPreference = "Stop"

function Assert($ok, $what) {
  if (-not $ok) { throw "FAILED: $what" }
  Write-Host "ok: $what"
}

function Run($file, $arguments) {
  $p = Start-Process -FilePath $file -ArgumentList $arguments -PassThru -Wait
  Assert ($p.ExitCode -eq 0) "$(Split-Path $file -Leaf) $arguments (exit code $($p.ExitCode))"
}

$setup = (Get-ChildItem target/release/bundle/nsis/*-setup.exe | Select-Object -First 1).FullName
$app = Join-Path $env:LOCALAPPDATA "Paper Writer"
$data = Join-Path $env:LOCALAPPDATA "io.github.edtechstack.paperwriter"
$shortcut = Join-Path $env:APPDATA "Microsoft/Windows/Start Menu/Programs/Paper Writer.lnk"
$uninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Paper Writer"

# What a user owns: a project and the app's data. Neither belongs to the installer.
$project = Join-Path $env:USERPROFILE "Thesis/installer-test/main.typ"
$settings = Join-Path $data "installer-test.toml"
foreach ($file in $project, $settings) {
  New-Item -ItemType File -Force -Path $file -Value "mine" | Out-Null
}

Run $setup "/S"
$exe = Join-Path $app "paper-writer.exe"
Assert (Test-Path $exe) "installed for this user only, in $app"
Assert (Test-Path (Join-Path $app "pdfium.dll")) "PDFium sits next to the app"
Assert (Test-Path (Join-Path $app "extension\manifest.json")) "browser extension sits in the app's resources"
Assert (Test-Path $shortcut) "Start menu entry"
Assert (Test-Path $uninstallKey) "listed in Settings > Apps"
$installed = Get-ChildItem $app -Recurse -File | Measure-Object Length -Sum
Write-Host ("installed size: {0:N1} MB, {1} files" -f ($installed.Sum / 1MB), $installed.Count)

# A connected browser left a registry value into our data folder. Another program's
# value with the same name must stay.
$chromeKey = "HKCU:\Software\Google\Chrome\NativeMessagingHosts\io.github.edtechstack.paperwriter"
$edgeKey = "HKCU:\Software\Microsoft\Edge\NativeMessagingHosts\io.github.edtechstack.paperwriter"
New-Item -Force -Path $chromeKey | Out-Null
Set-Item -Path $chromeKey -Value (Join-Path $data "browser\io.github.edtechstack.paperwriter.json")
New-Item -Force -Path $edgeKey | Out-Null
Set-Item -Path $edgeKey -Value "C:\Program Files\Other\registration.json"
$registration = Join-Path $data "browser\io.github.edtechstack.paperwriter.json"
$extensionCopy = Join-Path $data "browser\extension\Paper Writer for Chrome\manifest.json"
foreach ($file in $registration, $extensionCopy) {
  New-Item -ItemType File -Force -Path $file -Value "ours" | Out-Null
}

$env:TW_DEMO_DIR = Join-Path $env:RUNNER_TEMP "installed-smoke"
# The app has no console of its own, so its words go to files.
$out = Join-Path $env:RUNNER_TEMP "smoke-out.txt"
$err = Join-Path $env:RUNNER_TEMP "smoke-err.txt"
$p = Start-Process $exe "--smoke" -PassThru -Wait -RedirectStandardOutput $out -RedirectStandardError $err
Get-Content $out, $err | Write-Host
Assert ($p.ExitCode -eq 0) "the installed app runs its smoke flow (exit code $($p.ExitCode))"

& (Join-Path $PSScriptRoot "test-window.ps1") -Exe $exe

# The updater runs the setup like this.
Run $setup "/S /UPDATE"
Assert (Test-Path $exe) "still there after an update over it"

Run (Join-Path $app "uninstall.exe") "/S"
# NSIS copies the uninstaller to TEMP and returns before that copy is done.
for ($i = 0; $i -lt 60 -and (Test-Path $exe); $i++) { Start-Sleep -Milliseconds 500 }
Assert (-not (Test-Path $exe)) "app removed"
Assert (-not (Test-Path $shortcut)) "Start menu entry removed"
Assert (-not (Test-Path $chromeKey)) "Chrome registration removed when it points into our data folder"
Assert (Test-Path $edgeKey) "another program's Edge registration stays"
Assert (-not (Test-Path $registration)) "browser registration file removed"
Assert (-not (Test-Path $extensionCopy)) "copied extension removed"
Remove-Item -Recurse -Force "HKCU:\Software\Microsoft\Edge\NativeMessagingHosts\io.github.edtechstack.paperwriter" -ErrorAction SilentlyContinue
foreach ($file in $project, $settings) {
  Assert ((Get-Content -Raw $file) -eq "mine") "kept: $file"
}
