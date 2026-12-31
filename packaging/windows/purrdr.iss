#define Program "purrdr-desktop.exe"

[Setup]
AppId={{FECFED26-0C5B-4B61-AB03-6CCBF5971161}
AppName=Purrdr
AppVersion={#Version}
AppVerName=Purrdr
AppPublisher=raychiutw
AppPublisherURL=https://github.com/raychiutw/purrdr.desktop
AppSupportURL=https://github.com/raychiutw/purrdr.desktop/issues
VersionInfoVersion={#Version}
DefaultDirName={autopf}\Purrdr
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
MinVersion=10.0.22000
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutputFolder}
OutputBaseFilename={#OutputName}
SetupIconFile={#Icon}
UninstallDisplayIcon={app}\{#Program}
UninstallDisplayName=Purrdr
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=force
RestartApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "zhHant"; MessagesFile: "{#ChineseMessages}"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Binary}"; DestDir: "{app}"; DestName: "{#Program}"; Flags: ignoreversion
Source: "{#Licenses}"; DestDir: "{app}"; DestName: "THIRD-PARTY-LICENSES.html"; Flags: ignoreversion
Source: "{#Picture}"; DestDir: "{app}"; DestName: "purrdr.png"; Flags: ignoreversion

[Registry]
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\com.raychiu.purrdr.desktop"; Flags: dontcreatekey uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Purrdr"; Flags: dontcreatekey uninsdeletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"; ValueType: none; ValueName: "Purrdr"; Flags: dontcreatekey uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\purrdr"; ValueType: string; ValueData: "URL:Purrdr"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\purrdr"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\purrdr\DefaultIcon"; ValueType: string; ValueData: "{app}\{#Program},0"
Root: HKCU; Subkey: "Software\Classes\purrdr\shell\open\command"; ValueType: string; ValueData: """{app}\{#Program}"" ""%1"""

[Icons]
Name: "{autoprograms}\Purrdr"; Filename: "{app}\{#Program}"
Name: "{autodesktop}\Purrdr"; Filename: "{app}\{#Program}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#Program}"; Description: "{cm:LaunchProgram,Purrdr}"; Flags: nowait postinstall skipifsilent

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Outcome, Tries: Integer;
begin
  if CurUninstallStep <> usUninstall then
    Exit;
  for Tries := 1 to 20 do
  begin
    if not Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM {#Program}', '', SW_HIDE, ewWaitUntilTerminated, Outcome) then
      Exit;
    if Outcome <> 0 then
      Exit;
    Sleep(250);
  end;
end;
