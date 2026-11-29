#define AppName "RapidBot"
#define AppVersion "0.1.0"
#define AppPublisher "RapidBot Team"
#define AppId "{{12345678-1234-5678-9ABC-DEF012345678}}"
#define AppExeName "rapidbot-rs.exe"

[Setup]
AppId={#AppId}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
AppVerName={#AppName} {#AppVersion}
AppPublisherURL=https://github.com/rapidbot
AppSupportURL=https://github.com/rapidbot/issues
AppUpdatesURL=https://github.com/rapidbot/releases
DefaultDirName={autopf}\{#AppName}
DisableProgramGroupPage=yes
DefaultGroupName={#AppName}
DisableDirPage=no
OutputDir=installer
OutputBaseFilename=RapidBot_Setup_v{#AppVersion}
SetupIconFile=assets\logo.ico
Compression=lzma
SolidCompression=yes
WizardStyle=modern
ArchitecturesInstallIn64BitMode=x64
ArchitecturesAllowed=x64
PrivilegesRequired=lowest
RestartIfNeededByRun=restart

[Files]
Source: "target\release\rapidbot-rs.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "target\release\config.toml"; DestDir: "{app}"; Flags: ignoreversion
Source: "assets\*"; DestDir: "{app}\assets"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"
Name: "{commondesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}\*"

[UninstallDelete]
Type: dirifempty; Name: "{app}"

[Registry]
Root: HKCU; Subkey: "Software\{#AppName}"; ValueType: string; ValueName: "InstallPath"; ValueData: "{app}"

[Messages]
ExitSetupClick2Run=Launch {#AppName} now.

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "turkish"; MessagesFile: "compiler:Turkish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[CustomMessages]
english.closeappmessage=The application {#AppName} is currently running. Please close it before continuing.
turkish.closeappmessage=Uygulama {#AppName} şu anda çalışıyor. Devam etmeden önce lütfen kapatın.

[Code]
function InitializeSetup(): Boolean;
begin
  if not IsAdminLoggedOn() then begin
    MsgBox('Bu programı kurmak için yönetici hakları gerekmez, ancak yönetici olarak çalıştırmanız önerilir.', mbInformation, MB_OK);
  end;
  Result := True;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpReady then begin
    WizardForm.StatusLabel.Caption := 'Dosyalar kopyalanıyor...';
  end;
end;