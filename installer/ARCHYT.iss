#ifndef AppVersion
  #define AppVersion "0.4.1"
#endif
#ifndef SourceDir
  #define SourceDir "..\target\release"
#endif

#define AppName "ARCHYT"
#define AppExe "archyt.exe"

[Setup]
AppId={{E4F7B2C1-8A3D-4E9B-B612-7C5D9A0E3F81}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=ARCHYT contributors
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
LicenseFile=..\LICENSE.md
OutputDir=..\dist
OutputBaseFilename=ARCHYT-Setup-{#AppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayName={#AppName}
UninstallDisplayIcon={app}\{#AppExe}
SetupIconFile=..\assets\archyt.ico
CloseApplications=no

[Tasks]
Name: "autostart"; Description: "Launch ARCHYT when I sign in to Windows"; Flags: unchecked
Name: "startmenu"; Description: "Create a Start menu shortcut"

[Files]
Source: "{#SourceDir}\archyt.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\archyt-guard.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\fonts\*"; DestDir: "{app}\fonts"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\PANDUAN.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: startmenu

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "ARCHYT"; ValueData: """{app}\{#AppExe}"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\{#AppExe}"; Description: "Launch ARCHYT now"; Flags: nowait postinstall skipifsilent

[Code]
procedure StopArchyt();
var
  rc: Integer;
  guardExe: String;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM archyt.exe', '', SW_HIDE, ewWaitUntilTerminated, rc);
  Sleep(2500);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM archyt-guard.exe', '', SW_HIDE, ewWaitUntilTerminated, rc);
  Sleep(300);
  guardExe := ExpandConstant('{app}\archyt-guard.exe');
  if FileExists(guardExe) then
    Exec(guardExe, '--restore', '', SW_HIDE, ewWaitUntilTerminated, rc);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopArchyt();
  Result := '';
end;

function InitializeUninstall(): Boolean;
begin
  StopArchyt();
  Result := True;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
  begin
    RegDeleteValue(HKEY_CURRENT_USER, 'Software\Microsoft\Windows\CurrentVersion\Run', 'ARCHYT');
    if MsgBox('Also delete your ARCHYT settings (%APPDATA%\ARCHYT)?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      DelTree(ExpandConstant('{userappdata}\ARCHYT'), True, True, True);
  end;
end;
