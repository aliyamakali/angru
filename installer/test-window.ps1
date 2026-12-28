# Installs angru, uses its window like a user would and saves pictures of it.
# Usage: test-window.ps1 -Setup dist\angru-setup.exe -Out pictures
# It really installs angru and ends Notepad, so run it on a build machine only.
param([string]$Setup, [string]$Out)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class Win {
  delegate bool Callback(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Callback c, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", EntryPoint = "PostMessageW")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr c);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
  public struct Rect { public int L, T, R, B; }
  public static IntPtr Find(int pid, string cls) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      uint p; GetWindowThreadProcessId(h, out p);
      var s = new StringBuilder(256); GetClassName(h, s, 256);
      if (p == pid && IsWindowVisible(h) && s.ToString() == cls) found = h;
      return true; }, IntPtr.Zero);
    return found;
  }
  public static void Post(IntPtr h, int m, int w, int l) { PostMessage(h, (uint)m, (IntPtr)w, (IntPtr)l); }
}
'@
[void][Win]::SetProcessDpiAwarenessContext([IntPtr](-4))
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
function Assert($condition, $text) { if (-not $condition) { throw "Failed: $text" }; Write-Host "OK: $text" }
function Wait-Window($class) {
  for ($i = 0; $i -lt 60; $i++) {
    $h = [Win]::Find($app.Id, $class)
    if ($h -ne [IntPtr]::Zero) { Start-Sleep -Milliseconds 500; return $h }
    Start-Sleep -Milliseconds 100
  }
  Save-Screen "missing-$class"
  throw "Window $class did not appear"
}
function Save-Area($name, $l, $t, $w, $h) {
  $bitmap = New-Object System.Drawing.Bitmap $w, $h
  [System.Drawing.Graphics]::FromImage($bitmap).CopyFromScreen($l, $t, 0, 0, $bitmap.Size)
  $bitmap.Save("$Out\$name.png", [System.Drawing.Imaging.ImageFormat]::Png)
  $bitmap
}
function Save-Screen($name) { Save-Area $name 0 0 1024 768 | Out-Null }
function Save-Window($name, $h) {
  $r = New-Object Win+Rect
  [void][Win]::GetWindowRect($h, [ref]$r)
  Save-Area $name $r.L $r.T ($r.R - $r.L) ($r.B - $r.T)
}
function Start-Angru($theme) {
  Set-Content "$data\config.json" "{`"language`":`"tr`",`"check_updates`":false,`"theme`":`"$theme`"}"
  Set-Content "$data\groups\main.json" (@{ id = 'main'; name = 'ANGRU'; active_tab_id = 't1'; tabs = @(
    @{ id = 't1'; name = 'Bir'; items = @(@{ id = 'n'; name = 'Notepad'; target = "$env:WINDIR\System32\notepad.exe" }) }
    @{ id = 't2'; name = 'Iki'; items = @() }) } | ConvertTo-Json -Depth 6)
  Start-Process $exe -PassThru
}
function Stop-Angru { [Win]::Post($flyout, 0x10, 0, 0); Assert ($app.WaitForExit(5000)) 'angru ends when its window closes' }
function Read-Tabs { (Get-Content "$data\groups\main.json" -Raw -Encoding utf8 | ConvertFrom-Json).tabs }
function Get-Point($x) { $s = [Win]::GetDpiForWindow($flyout) / 96; ([int](14 * $s) -shl 16) -bor [int]($x * $s) }

$build = [Environment]::OSVersion.Version.Build
Write-Host "Windows build $build"
Assert ($build -lt 22000) 'this Windows is older than Windows 11'

$dir = "$env:RUNNER_TEMP\angru window"
$p = Start-Process $Setup "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR=`"$dir`"" -Wait -PassThru
$exe = "$dir\angru.exe"
Assert ($p.ExitCode -eq 0 -and (Test-Path $exe)) 'the installer runs'
$data = "$dir\data"
New-Item -ItemType Directory -Force "$data\groups" | Out-Null

foreach ($theme in 'light', 'dark') {
  $app = Start-Angru $theme
  $flyout = Wait-Window 'angru_flyout_class'
  $picture = Save-Window "window-$theme" $flyout
  $pixel = $picture.GetPixel([int]($picture.Width / 2), [int]($picture.Height * 0.75))
  $want = @{ light = 246, 247, 250; dark = 24, 24, 28 }[$theme]
  $off = [Math]::Max([Math]::Max([Math]::Abs($pixel.R - $want[0]), [Math]::Abs($pixel.G - $want[1])), [Math]::Abs($pixel.B - $want[2]))
  Assert ($off -le 2) "the $theme background is opaque ($pixel)"
  if ($theme -eq 'light') { Stop-Angru }
}
Save-Screen 'screen'

# Desktop and Start Menu tab
[Win]::Post($flyout, 0x201, 1, (Get-Point 114)); [Win]::Post($flyout, 0x202, 0, (Get-Point 114)); Start-Sleep 2
Save-Window 'desktop-tab' $flyout | Out-Null
[Win]::Post($flyout, 0x201, 1, (Get-Point 142)); [Win]::Post($flyout, 0x202, 0, (Get-Point 142)); Start-Sleep 3
Save-Window 'start-menu-tab' $flyout | Out-Null
[Win]::Post($flyout, 0x201, 1, (Get-Point 45)); [Win]::Post($flyout, 0x202, 0, (Get-Point 45)); Start-Sleep 1

# Rename with an emoji
[Win]::Post($flyout, 0x100, 0x71, 0)
$dialog = Wait-Window 'angru_input_dlg'
[Win]::Post($dialog, 0x111, 103, 0)
$emoji = Wait-Window 'angru_emoji_dlg'
Save-Window 'emoji' $emoji | Out-Null
[Win]::Post($emoji, 0x100, 0x0D, 0); Start-Sleep 1
Save-Window 'rename' $dialog | Out-Null
[Win]::Post($dialog, 0x111, 1, 0); Start-Sleep 1
Assert ((Read-Tabs)[0].emoji) 'the emoji is saved'

# Settings, with an update check
[Win]::Post($flyout, 0x8001, 0, 0)
$settings = Wait-Window 'angru_settings_dlg'
Save-Window 'settings' $settings | Out-Null
[Win]::Post($settings, 0x111, 443, 0); Start-Sleep 6
Save-Screen 'update-check'
$box = [Win]::Find($app.Id, '#32770')
if ($box -ne [IntPtr]::Zero) { [Win]::Post($box, 0x111, 2, 0); Start-Sleep 1 }
[Win]::Post($settings, 0x111, 2, 0); Start-Sleep 1

# Middle click, Delete, Yes
[Win]::Post($flyout, 0x207, 0x10, (Get-Point 80)); [Win]::Post($flyout, 0x208, 0, (Get-Point 80))
$box = Wait-Window '#32770'
Save-Window 'close-tab' $box | Out-Null
[Win]::Post($box, 0x466, 101, 0); Start-Sleep 1
$box = Wait-Window '#32770'
Save-Window 'delete-tab' $box | Out-Null
[Win]::Post($box, 0x111, 6, 0); Start-Sleep 1
Assert (@(Read-Tabs).Count -eq 1) 'the tab is deleted'

# Start the shortcut with the keyboard
Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
[Win]::Post($flyout, 0x100, 0x28, 0); Start-Sleep -Milliseconds 300
[Win]::Post($flyout, 0x100, 0x0D, 0); Start-Sleep 3
Save-Screen 'after-start'
Assert (Get-Process notepad -ErrorAction SilentlyContinue) 'the shortcut starts its program'
Get-Process notepad | Stop-Process -Force
if (-not $app.HasExited) { Stop-Angru }

$app = Start-Process $exe '--bench' -PassThru
if (-not $app.WaitForExit(5000)) { Stop-Process $app -Force }
if (Test-Path "$data\bench.log") { Get-Content "$data\bench.log" }
