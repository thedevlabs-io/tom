# Installs Tom from dist and uses it: Tom writes down a recording and shows its window. Then it updates itself, is updated by
# hand while it runs, and is removed. With a sound card whose microphone hears what the speakers play, Tom also types what it
# hears while a key is held, and records a meeting.
# Usage, after scripts/fetch-test-files.sh: scripts/smoke-test-windows.ps1 [-HasSound]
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

function Send-Key([byte] $key, [byte] $scan, [uint32] $flags) {
    [Native.Keyboard]::keybd_event($key, $scan, $flags, [UIntPtr]::Zero)
}

function Invoke-Speech {
    (New-Object System.Media.SoundPlayer (Resolve-Path build/test/speech.wav)).PlaySync()
}

$installer = Get-Item dist/Tom-*-windows-x86_64.exe
Start-Process $installer -ArgumentList /VERYSILENT -Wait
$folder = "$env:LOCALAPPDATA/Programs/Tom"
$tom = "$folder/Tom.exe"
$env:TOM_HOME = Resolve-Path build/test/home
Set-Content "$env:TOM_HOME/settings.json" '{"shortcuts":{"recordMeeting":"F9"}}'

foreach ($model in "tinyasr-en", "cohere-2-nano") {
    $text = & $tom --file build/test/speech.wav $model | Out-String
    "$model wrote: $text"
    if ($text -notmatch $sentence) { throw "That isn't what the recording says." }
}

$times = & $tom --transcribe build/test/speech.wav en --times | Out-String
"With times: $times"
if ($times -notmatch "\[[0-9.]+-(9|10|11)\.[0-9]+\] .*your country") { throw "The times aren't right." }

$app = Start-Process $tom -PassThru
Wait-Until "Tom's window" { Get-Process Tom | Where-Object MainWindowTitle -eq "Tom" }
Start-Sleep 2
Save-Screen "windows-window"
Get-Process Tom, tom-engine -ErrorAction SilentlyContinue | Sort-Object Id |
    Format-Table Id, MainWindowTitle, @{ n = "MB"; e = { [math]::Round($_.PrivateMemorySize64 / 1e6, 1) } } | Out-String

if ($HasSound) {
    # The right Ctrl key. The flags say that it is one of the additional keys, and that it is let go.
    $rightControl, $isAdditional, $isReleased = @(0xA3, 0x1D), 1, 2
    $form = New-Object System.Windows.Forms.Form -Property @{ Text = "Notes"; TopMost = $true }
    $notes = New-Object System.Windows.Forms.TextBox -Property @{ Multiline = $true; Dock = "Fill" }
    $form.Controls.Add($notes)
    $form.Show()
    [Native.Keyboard]::SetForegroundWindow($form.Handle) | Out-Null
    $notes.Focus() | Out-Null
    [System.Windows.Forms.Application]::DoEvents()

    Send-Key @rightControl $isAdditional
    Start-Sleep 1
    Invoke-Speech
    Save-Screen "windows-listening"
    Send-Key @rightControl ($isAdditional -bor $isReleased)
    Wait-Until "the text" { $notes.Text }
    "Tom typed: $($notes.Text)"
    if ($notes.Text -notmatch $sentence) { throw "That isn't what the recording says." }

    $f9 = @(0x78, 0x43)
    Send-Key @f9 0; Send-Key @f9 $isReleased
    Start-Sleep 4
    Invoke-Speech
    Save-Screen "windows-meeting"
    Start-Sleep 3
    Send-Key @f9 0; Send-Key @f9 $isReleased
    Wait-Until "the meeting to end" { -not (Get-CimInstance Win32_Process | Where-Object CommandLine -match "--meeting") }
    $lines = Get-Content "$env:TOM_HOME/Meetings/*/lines.jsonl"
    "The meeting: $lines"
    foreach ($speaker in "you", "others") {
        if (-not ($lines -match "`"$speaker`".*$sentence")) { throw "The meeting doesn't have what '$speaker' said." }
    }
    $form.Close()
}

# GitHub's place is taken by a small server, which offers the same installer as a newer version.
$offer = "Tom-999.0.0-windows-x86_64.exe"
$releases = New-Item -ItemType Directory -Force build/test/releases
Copy-Item $installer "$releases/$offer"
$file = @{ name = $offer; size = $installer.Length; browser_download_url = "http://127.0.0.1:8765/$offer" }
$file.digest = "sha256:" + (Get-FileHash $installer -Algorithm SHA256).Hash.ToLower()
@{ tag_name = "v999.0.0"; assets = @($file) } | ConvertTo-Json -Depth 4 | Set-Content "$releases/latest"
$server = Start-Process python -ArgumentList "-m", "http.server", "8765", "--bind", "127.0.0.1", "--directory", $releases -PassThru
$env:TOM_RELEASES = "http://127.0.0.1:8765/latest"
Wait-Until "the server" { try { Invoke-WebRequest $env:TOM_RELEASES -UseBasicParsing } catch { $false } }

function Get-Tom($arguments) {
    $found = Get-CimInstance Win32_Process | Where-Object CommandLine -match "Tom\.exe`"? +$arguments$"
    if ($found) { Get-Process -Id $found.ProcessId }
}
Set-Content build/test/nothing ""
# Returns the Tom that is there after the update, which should have these arguments.
function Update-Tom($old, $arguments) {
    # Tom inherits these files. With a pipe, this script would wait until it closes.
    $news = "build/test/news-$(Get-Random)"
    $options = @{ RedirectStandardInput = "build/test/nothing"; RedirectStandardOutput = $news }
    $update = Start-Process $tom "--install-update", "--after-update" -PassThru @options
    Wait-Until "the update" { $update.HasExited }
    $news = Get-Content $news -Raw
    Write-Host "The update: $news"
    if ($news -notmatch "restarting") { throw "Tom can't update itself." }
    Wait-Until "the old Tom to close" { $old.HasExited }
    Wait-Until "Tom to open with $arguments" { Get-Tom $arguments }
    Get-Tom $arguments
}
# An installer that can't even unpack itself. Nobody else would bring Tom back, which has closed for the update.
Stop-Process $app
$closed = New-Item -ItemType Directory -Force build/test/closed
icacls $closed /deny "*S-1-1-0:(W)" | Out-Null
$temporary = $env:TEMP
$env:TMP = $env:TEMP = $closed
$app = Update-Tom $app '--after-update +"--update-failed=Its installer.*'
$env:TMP = $env:TEMP = $temporary
icacls $closed /reset | Out-Null
# One that can't replace a file, after it has closed Tom. So its script brings Tom back.
$lock = [System.IO.File]::Open("$folder/LICENSE", "Open", "Read", "None")
$app = Update-Tom $app "--after-update +--update-failed="
$lock.Close()
$app = Update-Tom $app "--after-update"
Stop-Process $server
# Whoever opens Tom now wants to see its window.
Start-Process $tom
Wait-Until "the window of the new Tom" { Get-Process Tom | Where-Object MainWindowTitle -eq "Tom" }

Start-Process $installer -ArgumentList /VERYSILENT -Wait
Wait-Until "the old Tom to close" { $app.HasExited }
if (-not (Test-Path $tom)) { throw "The update removed Tom." }
Start-Process $tom
Start-Sleep 3
Start-Process "$folder/unins000.exe" -ArgumentList /VERYSILENT -Wait
Wait-Until "Tom to be removed" { -not (Test-Path $tom) -and -not (Get-Process Tom -ErrorAction SilentlyContinue) }
"Tom works"
