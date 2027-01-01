# Installs Tom from dist and uses it: Tom writes down a recording, shows its window, and types what it hears while a key is
# held. That last part needs a sound card whose microphone hears what the speakers play. Usage, after
# scripts/fetch-test-files.sh: scripts/smoke-test-windows.ps1 [-HasSound]
param([switch] $HasSound)
$ErrorActionPreference = "Stop"
Set-Location "$PSScriptRoot/.."
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace Native -Name Keyboard -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
'@
[Native.Keyboard]::SetProcessDPIAware() | Out-Null
$sentence = "what you can do for your country"
$pictures = New-Item -ItemType Directory -Force build/test/pictures

function Save-Screen($name) {
    $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
    [System.Drawing.Graphics]::FromImage($picture).CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
    $picture.Save("$pictures/$name.png")
}

function Wait-Until($what, [scriptblock] $condition) {
    for ($try = 0; $try -lt 100; $try++) {
        if (& $condition) { return }
        [System.Windows.Forms.Application]::DoEvents()
        Start-Sleep -Milliseconds 200
    }
    Save-Screen "windows-problem"
    throw "Waited too long for $what"
}

$installer = Get-Item dist/Tom-*-windows-x86_64.exe
Start-Process $installer -ArgumentList /VERYSILENT -Wait
$tom = "$env:LOCALAPPDATA/Programs/Tom/Tom.exe"
$env:TOM_HOME = Resolve-Path build/test/home

foreach ($model in "tinyasr-en", "cohere-2-nano") {
    $text = & $tom --file build/test/speech.wav $model | Out-String
    "$model wrote: $text"
    if ($text -notmatch $sentence) { throw "That isn't what the recording says." }
}

$app = Start-Process $tom -PassThru
Wait-Until "Tom's window" { Get-Process Tom | Where-Object MainWindowTitle -eq "Tom" }
Start-Sleep 2
Save-Screen "windows-window"
Get-Process Tom, tom-engine -ErrorAction SilentlyContinue | Sort-Object Id |
    Format-Table Id, MainWindowTitle, @{ n = "MB"; e = { [math]::Round($_.PrivateMemorySize64 / 1e6, 1) } } | Out-String

if ($HasSound) {
    # The code of the right Ctrl key. The flags say that it is one of the additional keys, and that it is let go.
    $rightControl, $isAdditional, $isReleased = 0xA3, 1, 2
    $form = New-Object System.Windows.Forms.Form -Property @{ Text = "Notes"; TopMost = $true }
    $notes = New-Object System.Windows.Forms.TextBox -Property @{ Multiline = $true; Dock = "Fill" }
    $form.Controls.Add($notes)
    $form.Show()
    [Native.Keyboard]::SetForegroundWindow($form.Handle) | Out-Null
    $notes.Focus() | Out-Null
    [System.Windows.Forms.Application]::DoEvents()

    [Native.Keyboard]::keybd_event($rightControl, 0x1D, $isAdditional, [UIntPtr]::Zero)
    Start-Sleep 1
    (New-Object System.Media.SoundPlayer (Resolve-Path build/test/speech.wav)).PlaySync()
    Save-Screen "windows-listening"
    [Native.Keyboard]::keybd_event($rightControl, 0x1D, $isAdditional -bor $isReleased, [UIntPtr]::Zero)
    Wait-Until "the text" { $notes.Text }
    "Tom typed: $($notes.Text)"
    if ($notes.Text -notmatch $sentence) { throw "That isn't what the recording says." }
}
Stop-Process -Name Tom
"Tom works"
