# Opens the app on the real desktop and uses its window like a person: the title bar buttons,
# Snap Layouts, dragging, the app menu. Pictures go to `-Out`.
param([Parameter(Mandatory)] [string] $Exe, [string] $Out = ".context/window")
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path

Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Win {
  public struct Rect { public int Left, Top, Right, Bottom; }
  public struct Point { public int X, Y; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr w, out Rect r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr w);
  [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr w);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr w);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr w, int how);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr w);
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Point p);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr w, uint msg, IntPtr wp, IntPtr lp);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
}
"@

function Assert($ok, $what) {
  if (-not $ok) { Shot "failed"; throw "FAILED: $what" }
  Write-Host "ok: $what"
}
function Shot($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $image = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($image)
  $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $image.Save((Join-Path $Out "$name.png"))
}
function Until($seconds, $check) {
  for ($i = 0; $i -lt $seconds * 10; $i++) { if (& $check) { return $true }; Start-Sleep -Milliseconds 100 }
  return $false
}
function Rect { $r = New-Object Win+Rect; [void][Win]::GetWindowRect($script:w, [ref]$r); $r }
function MoveTo($x, $y) { [void][Win]::SetCursorPos($x, $y); [Win]::mouse_event(1, 1, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 150 }
function Down { [Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80 }
function Up { [Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80 }
function Click($x, $y) { MoveTo $x $y; Down; Up }
# Middle of a title bar button: 0 = close, 1 = maximize, 2 = minimize (46 px each, 100 % scaling).
function Button($n) { $r = Rect; @(($r.Right - 23 - 46 * $n), ($r.Top + 16)) }
function HitTest($x, $y) {
  $p = New-Object Win+Point; $p.X = $x; $p.Y = $y
  [int][Win]::SendMessage([Win]::WindowFromPoint($p), 0x84, [IntPtr]::Zero, [IntPtr](($y -shl 16) -bor ($x -band 0xffff)))
}

if (Get-Command Set-DisplayResolution -ErrorAction SilentlyContinue) { Set-DisplayResolution -Width 1920 -Height 1080 -Force }
$env:TW_DEMO_DIR = Join-Path ([IO.Path]::GetTempPath()) "window-test"
$app = Start-Process -FilePath $Exe -ArgumentList "--demo" -PassThru
try {
  $script:w = [IntPtr]::Zero
  Assert (Until 60 { $script:w = [Win]::FindWindow("Tauri Window", "Paper Writer"); $script:w -ne [IntPtr]::Zero -and [Win]::IsWindowVisible($script:w) }) "the window opens"
  [void][Win]::SetForegroundWindow($script:w)
  Start-Sleep -Seconds 6
  Shot "1-open"

  $x, $y = Button 1
  Assert (Until 10 { (HitTest $x $y) -eq 9 }) "Windows knows the maximize button (HTMAXBUTTON)"
  MoveTo $x $y
  Start-Sleep -Seconds 2
  Shot "2-snap-layouts"

  Click $x $y
  Assert (Until 5 { [Win]::IsZoomed($script:w) }) "the button maximizes"
  Start-Sleep -Seconds 1
  Shot "3-maximized"
  $x, $y = Button 1
  Click $x $y
  Assert (Until 5 { -not [Win]::IsZoomed($script:w) }) "the button restores"

  $before = Rect
  MoveTo ($before.Left + 700) ($before.Top + 12)
  Down
  MoveTo ($before.Left + 720) ($before.Top + 30)
  MoveTo ($before.Left + 760) ($before.Top + 52)
  Up
  $after = Rect
  Assert ($after.Left -ne $before.Left -and $after.Top -ne $before.Top) "the title bar moves the window"

  $r = Rect
  Click ($r.Left + 35) ($r.Top + 30)
  Start-Sleep -Seconds 1
  Shot "4-app-menu"
  [System.Windows.Forms.SendKeys]::SendWait("{ESC}")

  $x, $y = Button 2
  Click $x $y
  Assert (Until 5 { [Win]::IsIconic($script:w) }) "the button minimizes"
  [void][Win]::ShowWindow($script:w, 9)
  Start-Sleep -Seconds 1
  $x, $y = Button 0
  Click $x $y
  Assert ($app.WaitForExit(20000)) "the button closes the app"

  # Again, now that the demo project exists and WebView2 ran once: the start a user sees every day.
  $app = Start-Process -FilePath $Exe -ArgumentList "--demo" -PassThru
  Start-Sleep -Seconds 12
  Shot "5-second-start"
  [void]$app.CloseMainWindow()
  Assert ($app.WaitForExit(20000)) "closes when Windows asks"
} finally {
  if (-not $app.HasExited) { $app.Kill() }
  # Start times of the release build on this machine.
  Get-ChildItem (Join-Path $env:TW_DEMO_DIR "logs") -File -ErrorAction SilentlyContinue |
    Select-String "starting|startup:|first_paint_ms|interactive_ms" | ForEach-Object { Write-Host $_.Line }
}
