; The installer for Windows. It installs Tom for one user, which needs no password.

[Setup]
AppId=io.thedevlabs.tom
AppName=Tom
AppVersion={#Version}
AppPublisher=The Dev Labs
AppPublisherURL=https://github.com/thedevlabs-io/tom
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; An update ends here before it can open the old Tom again. So if a later version needs more, check that in InitializeSetup.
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

[Files]
Source: "..\..\build\windows\*"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Tom"; Filename: "{app}\Tom.exe"

; Tom adds this itself when the user wants it to open at login.
[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Tom"; Flags: uninsdeletevalue

[Run]
Filename: "{app}\Tom.exe"; Description: "Open Tom"; Flags: nowait postinstall skipifsilent
Filename: "{app}\Tom.exe"; Parameters: "{param:open}"; Flags: nowait; Check: IsUpdate

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/F /IM Tom.exe"; Flags: runhidden; RunOnceId: "CloseTom"

; Tom runs the installer itself to update. It says where it is, and how it wants to be opened after that. Older versions do that in
; the same way, so it can't change.
[Code]
var
  HasInstalled: Boolean;

function IsUpdate: Boolean;
begin
  Result := ExpandConstant('{param:open}') <> '';
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  HasInstalled := HasInstalled or (CurStep = ssPostInstall);
end;

// Tom has closed for the update. If that didn't work, the old one comes back and says so.
procedure DeinitializeSetup;
var
  Status: Integer;
begin
  if IsUpdate and not HasInstalled then
    Exec(ExpandConstant('{param:program}'), ExpandConstant('{param:open}') + ' --update-failed=', '', SW_SHOWNORMAL, ewNoWait, Status);
end;
