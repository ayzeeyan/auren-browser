# Drives the real app with a throwaway profile and takes a screenshot after every step.
#
#   .\scripts\drive.ps1 -Name demo -Urls https://example.com -Steps 'size:1500,900 ctrl:F type:example enter esc'
#
# Steps, separated by spaces, with _ for a space inside text:
#   size:W,H   click:X,Y   ctrlclick:X,Y   shiftclick:X,Y   middle:X,Y   right:X,Y   hover:X,Y   wheel:X,Y,DELTA   type:TEXT   enter   esc
#   drag:X1,Y1,X2,Y2   rdrag:X1,Y1,X2,Y2 (with the right button)
#   hold:X1,Y1,X2,Y2 (a drag with the real button that is not let go)   carry:X,Y (takes it on)   letgo
#   giveup (presses the real Esc while something is held)
#   crash (ends the engine's main process, as a crash would)   crashpage (ends the processes of pages)
#   film (records the window from here on, without pictures of the steps)   cut (ends it: artifacts\drive\NAME.mp4)
#   close (asks the window to close, as its button does)
#   press:NAME (a button in one of the engine's own prompts)
#   ctrl:K     shift:K (Ctrl and Shift)   key:VIRTUAL_KEY   wait:SECONDS   minimize   maximize   restore
#   point:X,Y[,MS] (moves the real pointer, puts it back at the end, and takes one more picture after MS)
#   roll:NOTCHES (turns the real wheel where the real pointer is, down if negative; Auren's own lists only hear this one)
#   soon:MS (the next step gets one more picture, so long after it)
#   hit:X,Y (prints what Windows is told lies there)
#   place:W,H (makes the window's inside exactly that large, in the corner of the screen)
#   glide:X,Y,MS (moves the real pointer there as a hand would; it takes along what is held)   press (its real left button)
#   rest:MS
#   front (makes Auren the window in use, which a hidden sidebar asks for)
# K is a capital letter, a digit or the number of a virtual key, such as ctrl:9 for the digit
# and ctrl:187 for plus.
# Coordinates are client pixels. Screenshots go to artifacts\drive.
param(
    [Parameter(Mandatory)][string]$Name,
    [string[]]$Urls = @('auren://newtab'),
    [string]$Steps = '',
    [string]$Session,   # a session.json to start from, instead of -Urls
    [string]$Library,   # a library.json with history and bookmarks
    [string]$Shield,    # a folder with shield.json and lists, as a profile keeps them
    [string]$Icons,     # an icons.bin with the icons of sites; each run leaves its own in artifacts\drive
    [switch]$Release,
    [string]$Exe,       # another copy of auren.exe, such as a packaged one
    [string]$Look,      # afterwards names every file of the profile that holds this text
    [int]$Pause = 3     # seconds after each step
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
if (-not $Exe) { $Exe = Join-Path $root "target\$(if ($Release) { 'release' } else { 'debug' })\auren.exe" }
$out = Join-Path $root 'artifacts\drive'
$data = Join-Path $env:TEMP "auren-drive-$PID"
New-Item -ItemType Directory -Force $out, $data | Out-Null

Add-Type -ReferencedAssemblies System.Drawing @'
using System;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Threading;

public static class Drive {
    public struct Rect { public int Left, Top, Right, Bottom; }
    public struct Pt { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)]
    public struct Gui { public int Size, Flags; public IntPtr Active, Focus, Capture, Menu, Move, Caret; public Rect R; }
    public delegate bool Each(IntPtr window, IntPtr extra);

    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool EnumWindows(Each each, IntPtr extra);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int command);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr window, ref Pt point);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr w, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] public static extern bool GetGUIThreadInfo(uint thread, ref Gui info);
    [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint from, uint to, bool on);
    [DllImport("user32.dll")] public static extern bool SetKeyboardState(byte[] keys);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out Pt point);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Pt point);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr window, uint which);
    [DllImport("user32.dll")] static extern void mouse_event(uint what, int x, int y, uint data, IntPtr extra);
    [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint what, IntPtr extra);
    [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();

    /// The process's largest visible window.
    public static IntPtr Window(uint process) {
        IntPtr found = IntPtr.Zero; long best = 0;
        EnumWindows((window, extra) => {
            uint owner; Rect r;
            GetWindowThreadProcessId(window, out owner);
            if (owner == process && IsWindowVisible(window) && GetWindowRect(window, out r)) {
                long area = (long)(r.Right - r.Left) * (r.Bottom - r.Top);
                if (area > best) { best = area; found = window; }
            }
            return true;
        }, IntPtr.Zero);
        return found;
    }

    /// The window with the keyboard: Auren's, or a page's.
    public static IntPtr Focus(IntPtr main) {
        uint process; var info = new Gui(); info.Size = Marshal.SizeOf(typeof(Gui));
        GetGUIThreadInfo(GetWindowThreadProcessId(main, out process), ref info);
        return info.Focus == IntPtr.Zero ? main : info.Focus;
    }

    static IntPtr At(int x, int y) { return (IntPtr)((y << 16) | (x & 0xFFFF)); }

    public static void Click(IntPtr main, int x, int y, uint down, int held) {
        // Pages read the keys held with it from the message, Auren from the keyboard.
        uint process; uint theirs = GetWindowThreadProcessId(main, out process), mine = GetCurrentThreadId();
        AttachThreadInput(mine, theirs, true);
        var keys = new byte[256];
        if ((held & 8) != 0) { keys[0x11] = keys[0xA2] = 0x80; }
        if ((held & 4) != 0) { keys[0x10] = keys[0xA0] = 0x80; }
        SetKeyboardState(keys);
        PostMessage(main, 0x200, (IntPtr)(held & 12), At(x, y)); Thread.Sleep(80);
        PostMessage(main, down, (IntPtr)held, At(x, y)); Thread.Sleep(60);
        PostMessage(main, down + 1, (IntPtr)(held & 12), At(x, y)); Thread.Sleep(60);
        SetKeyboardState(new byte[256]);
        AttachThreadInput(mine, theirs, false);
    }

    public static void Hover(IntPtr main, int x, int y) {
        PostMessage(main, 0x200, (IntPtr)0, (IntPtr)((y << 16) | (x & 0xffff)));
    }
    /// Takes hold with the real button, since Windows takes a posted drag for one that has left. Only of Auren itself.
    public static bool Held;
    public static bool Hold(IntPtr main, int x, int y) {
        SetWindowPos(main, (IntPtr)(-1), 0, 0, 0, 0, 0x13);
        Point(main, x, y); Thread.Sleep(80);
        Pt at; GetCursorPos(out at);
        if (GetAncestor(WindowFromPoint(at), 2) != main) { return false; }
        mouse_event(2, 0, 0, 0, IntPtr.Zero); Held = true; Thread.Sleep(60);
        return true;
    }
    /// Turns the real wheel by whole notches, if the window is what lies under the pointer.
    public static bool Roll(IntPtr main, int notches) {
        Pt at; GetCursorPos(out at);
        if (GetAncestor(WindowFromPoint(at), 2) != main) { return false; }
        for (int i = 0; i < Math.Abs(notches); i++) {
            mouse_event(0x800, 0, 0, unchecked((uint)(Math.Sign(notches) * 120)), IntPtr.Zero); Thread.Sleep(30);
        }
        return true;
    }
    public static void Carry(IntPtr main, int x, int y) {
        var point = new Pt { X = x, Y = y }; ClientToScreen(main, ref point);
        Pt from; GetCursorPos(out from);
        for (int i = 1; i <= 16; i++) {
            SetCursorPos(from.X + (point.X - from.X) * i / 16, from.Y + (point.Y - from.Y) * i / 16); Thread.Sleep(16);
        }
    }
    /// Moves the real pointer slowly at both ends, sixty times a second or more.
    public static void Glide(IntPtr main, int x, int y, int ms) {
        var point = new Pt { X = x, Y = y }; ClientToScreen(main, ref point);
        Pt from; GetCursorPos(out from);
        var clock = System.Diagnostics.Stopwatch.StartNew();
        for (double t = 0; t < 1; Thread.Sleep(8)) {
            t = Math.Min(1, clock.ElapsedMilliseconds / (double)Math.Max(1, ms));
            double e = t * t * t * (t * (6 * t - 15) + 10);
            SetCursorPos((int)Math.Round(from.X + (point.X - from.X) * e), (int)Math.Round(from.Y + (point.Y - from.Y) * e));
        }
    }
    /// Presses the real button where the pointer is, if the window is what lies there.
    public static bool Tap(IntPtr main) {
        Pt at; GetCursorPos(out at);
        if (GetAncestor(WindowFromPoint(at), 2) != main) { return false; }
        mouse_event(2, 0, 0, 0, IntPtr.Zero); Thread.Sleep(60); mouse_event(4, 0, 0, 0, IntPtr.Zero);
        return true;
    }
    public static void Place(IntPtr main, int w, int h) {
        for (int i = 0; i < 2; i++) {
            Rect r, c; var o = new Pt(); GetWindowRect(main, out r); GetClientRect(main, out c); ClientToScreen(main, ref o);
            SetWindowPos(main, IntPtr.Zero, r.Left - o.X, r.Top - o.Y, r.Right - r.Left - c.Right + w, r.Bottom - r.Top - c.Bottom + h, 0x14);
            Thread.Sleep(200);
        }
    }
    public static bool GiveUp(IntPtr main) {
        if (!Held || GetForegroundWindow() != main) { return false; }
        keybd_event(27, 1, 0, IntPtr.Zero); Thread.Sleep(80); keybd_event(27, 1, 2, IntPtr.Zero);
        return true;
    }
    public static void LetGo() { if (Held) { mouse_event(4, 0, 0, 0, IntPtr.Zero); Held = false; } }

    public static void Drag(IntPtr main, int x1, int y1, int x2, int y2) {
        PostMessage(main, 0x200, IntPtr.Zero, At(x1, y1)); Thread.Sleep(80);
        PostMessage(main, 0x201, (IntPtr)1, At(x1, y1)); Thread.Sleep(60);
        for (int i = 1; i <= 12; i++) {
            PostMessage(main, 0x200, (IntPtr)1, At(x1 + (x2 - x1) * i / 12, y1 + (y2 - y1) * i / 12)); Thread.Sleep(30);
        }
        Thread.Sleep(150);
        PostMessage(main, 0x202, IntPtr.Zero, At(x2, y2));
    }

    public static void RightDrag(IntPtr main, int x1, int y1, int x2, int y2) {
        PostMessage(main, 0x200, IntPtr.Zero, At(x1, y1)); Thread.Sleep(80);
        PostMessage(main, 0x204, (IntPtr)2, At(x1, y1)); Thread.Sleep(60);
        for (int i = 1; i <= 12; i++) {
            PostMessage(main, 0x200, (IntPtr)2, At(x1 + (x2 - x1) * i / 12, y1 + (y2 - y1) * i / 12)); Thread.Sleep(30);
        }
        PostMessage(main, 0x205, IntPtr.Zero, At(x2, y2));
    }

    /// What Windows is told lies there: 1 the window's inside, 2 a part that moves it, 10 its left edge.
    public static int Hit(IntPtr main, int x, int y) {
        var point = new Pt { X = x, Y = y }; ClientToScreen(main, ref point);
        return (int)SendMessage(main, 0x84, IntPtr.Zero, At(point.X, point.Y));
    }

    public static void Wheel(IntPtr main, int x, int y, int delta) {
        var point = new Pt { X = x, Y = y }; ClientToScreen(main, ref point);
        PostMessage(main, 0x20A, (IntPtr)(delta << 16), At(point.X, point.Y));
    }

    public static void Type(IntPtr main, string text) {
        foreach (char c in text) { PostMessage(Focus(main), 0x102, (IntPtr)c, (IntPtr)1); Thread.Sleep(30); }
    }

    /// Shares the app's keyboard state for a moment, so that a posted key arrives with its modifiers.
    public static void Key(IntPtr main, int key, bool ctrl, bool shift) {
        uint process; IntPtr target = Focus(main);
        uint theirs = GetWindowThreadProcessId(target, out process), mine = GetCurrentThreadId();
        AttachThreadInput(mine, theirs, true);
        var keys = new byte[256];
        if (ctrl) { keys[0x11] = keys[0xA2] = 0x80; }
        if (shift) { keys[0x10] = keys[0xA0] = 0x80; }
        SetKeyboardState(keys);
        PostMessage(target, 0x100, (IntPtr)key, (IntPtr)1); Thread.Sleep(150);
        SetKeyboardState(new byte[256]);
        PostMessage(target, 0x101, (IntPtr)key, (IntPtr)0xC0000001L);
        AttachThreadInput(mine, theirs, false);
    }

    /// Makes the window the one in use, which Windows allows to whoever shares the input of the one that is.
    public static bool Front(IntPtr main) {
        uint process; uint mine = GetCurrentThreadId();
        uint theirs = GetWindowThreadProcessId(GetForegroundWindow(), out process);
        AttachThreadInput(mine, theirs, true);
        SetForegroundWindow(main);
        AttachThreadInput(mine, theirs, false);
        Thread.Sleep(200);
        return GetForegroundWindow() == main;
    }

    /// Moves the real pointer, since a posted move does not last: Windows says at once that it has left.
    public static void Point(IntPtr main, int x, int y) {
        var point = new Pt { X = x, Y = y }; ClientToScreen(main, ref point);
        Pt from; GetCursorPos(out from);
        for (int i = 1; i <= 6; i++) {
            SetCursorPos(from.X + (point.X - from.X) * i / 6, from.Y + (point.Y - from.Y) * i / 6); Thread.Sleep(8);
        }
    }

    /// From the screen, because composed pages are missing from a window's own picture.
    public static void Shot(IntPtr main, string path, bool now = false) {
        if (!now) { SetWindowPos(main, (IntPtr)(-1), 0, 0, 0, 0, 0x13); Thread.Sleep(250); }
        Rect r; GetClientRect(main, out r);
        if (r.Right == 0) { return; } // minimized
        var origin = new Pt(); ClientToScreen(main, ref origin);
        using (var image = new Bitmap(r.Right, r.Bottom)) using (var g = Graphics.FromImage(image)) {
            g.CopyFromScreen(origin.X, origin.Y, 0, 0, image.Size); image.Save(path);
        }
        if (!now) { SetWindowPos(main, (IntPtr)(-2), 0, 0, 0, 0, 0x13); }
    }
}
'@
# A letter or digit, or the number of any other virtual key.
function Code([string]$key) { if ($key.Length -eq 1) { [int][char]$key } else { [int]$key } }
# The engine's prompts are windows of their own, which posted clicks do not reach.
function Press([string]$name) {
    Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
    $auto = [System.Windows.Automation.AutomationElement]
    $named = [System.Windows.Automation.PropertyCondition]::new($auto::NameProperty, $name)
    $engine = Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" |
        Where-Object { $_.CommandLine -like "*auren-drive-$PID*" }
    foreach ($id in @($engine.ProcessId) + $app.Id) {
        $own = [System.Windows.Automation.PropertyCondition]::new($auto::ProcessIdProperty, [int]$id)
        foreach ($top in $auto::RootElement.FindAll('Children', $own)) {
            $button = $top.FindFirst('Descendants', $named)
            if ($button) {
                $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
                return
            }
        }
    }
    Write-Warning "No button called $name."
}
[void][Drive]::SetProcessDpiAwarenessContext([IntPtr](-4))

if ($Icons) { Copy-Item $Icons "$data\icons.bin" }
if ($Shield) { Copy-Item -Recurse $Shield "$data\Shield" }
if ($Library) { Copy-Item $Library "$data\library.json" }
if ($Session) { Copy-Item $Session "$data\session.json" }
else {
    $tabs = @($Urls | ForEach-Object { @{ url = $_ } })
    @{ version = 1; active = 0; workspaces = @(@{ name = 'Personal'; active = 0; tabs = $tabs }) } |
        ConvertTo-Json -Depth 5 | ForEach-Object { [IO.File]::WriteAllText("$data\session.json", $_) }
}
$env:AUREN_DATA = $data
$app = Start-Process $Exe -PassThru -RedirectStandardError "$out\$Name-errors.txt"
$null = $app.Handle
$env:AUREN_DATA = $null
Start-Sleep 6
$window = [Drive]::Window($app.Id)
if ($window -eq [IntPtr]::Zero) { throw 'No window appeared.' }
[void][Drive]::ShowWindow($window, 9)
Start-Sleep 1
[Drive]::Shot($window, "$out\$Name-0.png")
$index = 0
$soon = 0
$film = $null
$pointer = New-Object Drive+Pt
[void][Drive]::GetCursorPos([ref]$pointer)
try {
    foreach ($step in ($Steps -split ' ' | Where-Object { $_ })) {
        $index++
        $verb, $rest = $step -split ':', 2
        $n = @("$rest" -split ',')
        switch ($verb) {
            'size' { [void][Drive]::SetWindowPos($window, [IntPtr]0, 0, 0, [int]$n[0], [int]$n[1], 0x16) }
            'click' { [Drive]::Click($window, [int]$n[0], [int]$n[1], 0x201, 1) }
            'shiftclick' { [Drive]::Click($window, [int]$n[0], [int]$n[1], 0x201, 5) }
            'ctrlclick' { [Drive]::Click($window, [int]$n[0], [int]$n[1], 0x201, 9) }
            'right' { [Drive]::Click($window, [int]$n[0], [int]$n[1], 0x204, 2) }
            'middle' { [Drive]::Click($window, [int]$n[0], [int]$n[1], 0x207, 16) }
            'hover' { [Drive]::Hover($window, [int]$n[0], [int]$n[1]) }
            'drag' { [Drive]::Drag($window, [int]$n[0], [int]$n[1], [int]$n[2], [int]$n[3]) }
            'hold' {
                if ([Drive]::Hold($window, [int]$n[0], [int]$n[1])) { [Drive]::Carry($window, [int]$n[2], [int]$n[3]) }
                else { Write-Warning 'Another window lies there. Nothing was taken hold of.' }
            }
            'carry' { [Drive]::Carry($window, [int]$n[0], [int]$n[1]) }
            'letgo' { [Drive]::LetGo() }
            'giveup' { if (-not [Drive]::GiveUp($window)) { Write-Warning 'Nothing is held, or Auren is not in front.' } }
            'wheel' { [Drive]::Wheel($window, [int]$n[0], [int]$n[1], [int]$n[2]) }
            'roll' { if (![Drive]::Roll($window, [int]$rest)) { Write-Warning 'Another window is in front.' } }
            'rdrag' { [Drive]::RightDrag($window, [int]$n[0], [int]$n[1], [int]$n[2], [int]$n[3]) }
            'type' { [Drive]::Type($window, $rest.Replace('_', ' ')) }
            'enter' { [Drive]::Key($window, 13, $false, $false) }
            'esc' { [Drive]::Key($window, 27, $false, $false) }
            'ctrl' { [Drive]::Key($window, (Code $rest), $true, $false) }
            'shift' { [Drive]::Key($window, (Code $rest), $true, $true) }
            'key' { [Drive]::Key($window, [int]$rest, $false, $false) }
            'crash' {
                Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" |
                    Where-Object { $_.CommandLine -like "*auren-drive-$PID*" -and $_.CommandLine -notlike '*--type=*' } |
                    ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
            }
            'crashpage' {
                Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" |
                    Where-Object { $_.CommandLine -like "*auren-drive-$PID*" -and $_.CommandLine -like '*--type=renderer*' } |
                    ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
            }
            'film' {
                # The window stays above the others, so that nothing else can come into the picture.
                [void][Drive]::SetWindowPos($window, [IntPtr](-1), 0, 0, 0, 0, 0x13)
                Start-Sleep -Milliseconds 400
                $area = New-Object Drive+Rect; [void][Drive]::GetClientRect($window, [ref]$area)
                $corner = New-Object Drive+Pt; [void][Drive]::ClientToScreen($window, [ref]$corner)
                $w = $area.Right - $area.Right % 2; $h = $area.Bottom - $area.Bottom % 2
                $info = [Diagnostics.ProcessStartInfo]::new('ffmpeg', "-y -loglevel error -f gdigrab -framerate 30 -offset_x $($corner.X) -offset_y $($corner.Y) -video_size ${w}x$h -i desktop -c:v libx264 -preset veryfast -crf 16 -pix_fmt yuv420p `"$out\$Name.mp4`"")
                $info.RedirectStandardInput = $true; $info.UseShellExecute = $false
                $film = [Diagnostics.Process]::Start($info)
                Start-Sleep 1
            }
            'cut' {
                if ($film) { $film.StandardInput.Write('q'); [void]$film.WaitForExit(20000); $film = $null }
            }
            'close' { [void][Drive]::PostMessage($window, 0x10, [IntPtr]0, [IntPtr]0) }
            'maximize' { [void][Drive]::ShowWindow($window, 3) }
            'minimize' { [void][Drive]::ShowWindow($window, 6) }
            'restore' { [void][Drive]::ShowWindow($window, 9) }
            'place' { [Drive]::Place($window, [int]$n[0], [int]$n[1]) }
            'glide' { [Drive]::Glide($window, [int]$n[0], [int]$n[1], [int]$n[2]) }
            'press' { if (-not $rest) { if (-not [Drive]::Tap($window)) { Write-Warning 'Another window lies there.' } } else { Press $rest.Replace('_', ' ') } }
            'rest' { Start-Sleep -Milliseconds ([int]$rest) }
            'front' { if (-not [Drive]::Front($window)) { Write-Warning 'Auren is not the window in use.' } }
            'point' {
                [Drive]::Point($window, [int]$n[0], [int]$n[1])
                if ($n.Count -gt 2) {
                    Start-Sleep -Milliseconds ([int]$n[2])
                    [Drive]::Shot($window, "$out\$Name-$index-midway.png", $true)
                }
            }
            'soon' { }
            'hit' { "$rest is $([Drive]::Hit($window, [int]$n[0], [int]$n[1]))" }
            'wait' { Start-Sleep ([int]$rest) }
            default { Write-Warning "Unknown step: $step" }
        }
        if ($soon) {
            Start-Sleep -Milliseconds $soon
            [Drive]::Shot($window, "$out\$Name-$index-midway.png", $true)
            $soon = 0
        }
        if ($verb -eq 'soon') { $soon = [int]$rest; continue }
        if ($film) { continue }
        Start-Sleep $Pause
        [Drive]::Shot($window, "$out\$Name-$index.png")
    }
    Copy-Item "$data\session.json" "$out\$Name-session.json"
    Copy-Item "$data\library.json" "$out\$Name-library.json" -ErrorAction SilentlyContinue
    Copy-Item "$data\icons.bin" "$out\$Name-icons.bin" -ErrorAction SilentlyContinue
}
finally {
    [Drive]::LetGo()
    if ($film) { $film.StandardInput.Write('q'); [void]$film.WaitForExit(20000) }
    [void][Drive]::SetCursorPos($pointer.X, $pointer.Y)
    [void][Drive]::PostMessage($window, 0x10, [IntPtr]0, [IntPtr]0)
    if ($app.WaitForExit(10000)) { "Exit code $($app.ExitCode)" }
    else { Write-Warning 'Auren did not close by itself.'; Stop-Process -Id $app.Id }
    # What it said when it ended by itself, such as a panic.
    if ($app.HasExited -and $app.ExitCode) { Get-Content "$out\$Name-errors.txt" -Tail 12 }
    Start-Sleep 3
    if ($Look) {
        $found = @(Get-ChildItem -Recurse -File $data | Where-Object {
                try { $all = [IO.File]::ReadAllBytes($_.FullName) } catch { return $false }
                $texts = [Text.Encoding]::GetEncoding(28591).GetString($all), [Text.Encoding]::Unicode.GetString($all)
                $texts[0].Contains($Look) -or $texts[1].Contains($Look)
            })
        "Files holding ${Look}: $($found.Count) $(@($found | ForEach-Object { $_.FullName.Substring($data.Length) }) -join ', ')"
    }
    Copy-Item "$data\Shield\shield.json" "$out\$Name-shield.json" -ErrorAction SilentlyContinue
}
$left = @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" |
        Where-Object { $_.CommandLine -like "*auren-drive-$PID*" })
"Engine processes left: $($left.Count)"
Remove-Item -Recurse -Force $data -ErrorAction SilentlyContinue
"Screenshots: $out\$Name-*.png"