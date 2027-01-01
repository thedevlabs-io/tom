; The installer for Windows. It installs Tom for one user, which needs no password.

[Setup]
AppId=io.thedevlabs.tom
AppName=Tom
AppVersion={#Version}
AppPublisher=The Dev Labs
AppPublisherURL=https://github.com/thedevlabs-io/tom
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
PrivilegesRequired=lowest
DefaultDirName={autopf}\Tom
DisableProgramGroupPage=yes
DisableDirPage=yes
SetupIconFile=..\Tom.ico
UninstallDisplayIcon={app}\Tom.exe
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir=..\..\dist
OutputBaseFilename=Tom-{#Version}-windows-x86_64

; If an update breaks off, what it has replaced stays. Tom itself is the last one, so that it still knows that there is a newer version.
[Files]
Source: "..\..\build\windows\*"; DestDir: "{app}"; Excludes: "\Tom.exe"; Flags: ignoreversion
Source: "..\..\build\windows\Tom.exe"; DestDir: "{app}"; Flags: ignoreversion

; They are there since the first installation. An update that breaks off would delete them.
[Icons]
Name: "{autoprograms}\Tom"; Filename: "{app}\Tom.exe"; Check: not IsUpdate

; Tom adds this itself when the user wants it to open at login.
[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Tom"; Flags: uninsdeletevalue; Check: not IsUpdate

[Run]
Filename: "{app}\Tom.exe"; Description: "Open Tom"; Flags: nowait postinstall skipifsilent
Filename: "{app}\Tom.exe"; Parameters: "{param:open}"; Flags: nowait; Check: IsUpdate

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/F /IM Tom.exe"; Flags: runhidden; RunOnceId: "CloseTom"

; Tom runs the installer itself to update. It says where it is, and how it wants to be opened after that. Older versions do that in
; the same way, so it can't change.
[Code]
var
  LastStep: TSetupStep;

function IsUpdate: Boolean;
begin
  Result := ExpandConstant('{param:open}') <> '';
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  LastStep := CurStep;
end;

// The installation closes what is left of Tom. If it then breaks off, the old one comes back and says so. Until then, Tom still
// waits for the installer and notices that itself.
procedure DeinitializeSetup;
var
  Status: Integer;
begin
  if IsUpdate and (LastStep = ssInstall) then
    Exec(ExpandConstant('{param:program}'), ExpandConstant('{param:open}') + ' --update-failed=', '', SW_SHOWNORMAL, ewNoWait, Status);
end;
