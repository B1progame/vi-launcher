; Inno Setup script for GTA VI Launcher.
; Build:  iscc /DAppVersion=1.0.0 installer\vi-launcher.iss   (after cargo build --release)

#define AppName "GTA VI Launcher"
#define AppExe "vi-launcher.exe"
#ifndef AppVersion
  #define AppVersion "1.0.0"
#endif

[Setup]
AppId={{7E2C5B54-6C0B-4A5E-9B1D-3F6A0D2C9E11}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=B1progame
AppPublisherURL=https://github.com/B1progame/vi-launcher
AppSupportURL=https://github.com/B1progame/vi-launcher/issues
AppUpdatesURL=https://github.com/B1progame/vi-launcher/releases
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
; Per-user install by default so the launcher can update itself without admin rights.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\dist
OutputBaseFilename=vi-launcher-setup
SetupIconFile=..\assets\icons\launcher.ico
UninstallDisplayIcon={app}\{#AppExe}
LicenseFile=..\LICENSE
InfoBeforeFile=disclaimer.txt
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; left behind by the in-app updater
Type: files; Name: "{app}\vi-launcher.old"
Type: files; Name: "{app}\vi-launcher.update.tmp"
