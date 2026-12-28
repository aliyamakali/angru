# Opens the installer like a user would and saves a picture of its last page.
# Usage: screenshot.ps1 -Setup dist\angru-setup.exe -Language en -Out page.png
# It really installs angru into -Dir, so run it on a build machine only.
param([string]$Setup, [string]$Language, [string]$Dir, [string]$Out)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class Wizard {
  delegate bool Callback(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Callback c, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr p, Callback c, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr h);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
  public struct Rect { public int L, T, R, B; }
  static string Class(IntPtr h) { var s = new StringBuilder(256); GetClassName(h, s, 256); return s.ToString(); }
  static string Text(IntPtr h) { var s = new StringBuilder(2048); GetWindowText(h, s, 2048); return s.ToString().Replace("&", ""); }
  public static IntPtr Find() {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => { if (IsWindowVisible(h) && Class(h) == "TWizardForm") found = h; return true; }, IntPtr.Zero);
    return found;
  }
  // Visible controls as "class|enabled|text", in the order Windows lists them.
  public static List<KeyValuePair<IntPtr, string>> Controls(IntPtr w) {
    var list = new List<KeyValuePair<IntPtr, string>>();
    EnumChildWindows(w, (h, l) => { if (IsWindowVisible(h)) list.Add(new KeyValuePair<IntPtr, string>(h, Class(h) + "|" + IsWindowEnabled(h) + "|" + Text(h))); return true; }, IntPtr.Zero);
    return list;
  }
  public static void Click(IntPtr h) { PostMessage(h, 0x00F5, IntPtr.Zero, IntPtr.Zero); }
}
'@
$labels = @{
  en = @{ Accept = '^I accept'; Next = '^(Next >|Install)$'; Finish = '^Finish$' }
  tr = @{ Accept = 'kabul ediyorum'; Next = '^(Sonraki >|Kur)$'; Finish = '^Bitti$' }
}[$Language]
Start-Process $Setup "/LANG=$Language /DIR=`"$Dir`" /NORESTART"
$window = [IntPtr]::Zero
$seen = ''
for ($i = 0; $i -lt 120; $i++) {
  Start-Sleep -Milliseconds 500
  $window = [Wizard]::Find()
  if ($window -eq [IntPtr]::Zero) { continue }
  $controls = [Wizard]::Controls($window)
  $seen = ($controls | ForEach-Object Value) -join "`n"
  if ($controls | Where-Object { ($_.Value -split '\|', 3)[2] -match $labels.Finish }) { break }
  foreach ($c in $controls) {
    $class, $enabled, $text = $c.Value -split '\|', 3
    if ($class -eq 'TNewRadioButton' -and $text -match $labels.Accept) { [Wizard]::Click($c.Key) }
  }
  Start-Sleep -Milliseconds 200
  foreach ($c in [Wizard]::Controls($window)) {
    $class, $enabled, $text = $c.Value -split '\|', 3
    if ($class -eq 'TNewButton' -and $enabled -eq 'True' -and $text -match $labels.Next) { [Wizard]::Click($c.Key); break }
  }
}
if ($i -ge 120) { throw "The last page did not appear. Last controls:`n$seen" }
Start-Sleep 1
$r = New-Object Wizard+Rect
[void][Wizard]::GetWindowRect($window, [ref]$r)
$bitmap = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$dc = $graphics.GetHdc()
[void][Wizard]::PrintWindow($window, $dc, 2)
$graphics.ReleaseHdc($dc)
$bitmap.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
# Ends here instead of pressing Finish, which would start angru.
Get-Process | Where-Object { $_.Path -and $_.ProcessName -like 'angru-setup*' } | Stop-Process -Force
"Saved $Out"
