; Windows installer for Better PhotoPrint (Inno Setup 6).
;
; Build after `cargo build --release -p better-photoprint`:
;   iscc /DAppVersion=0.2.0 installer\better-photoprint.iss
; The setup file is written to dist\BetterPhotoPrint-Setup-<version>.exe.
;
; By default it installs for the current user only (no admin prompt) into
; %LOCALAPPDATA%\Programs\Better PhotoPrint; the wizard also offers an
; all-users install. Uninstall from Windows Settings > Apps.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
; Folder holding better-photoprint.exe (CI overrides it to check the script with a debug build).
#ifndef ExeDir
  #define ExeDir "..\target\release"
#endif

#define AppName "Better PhotoPrint"
#define AppExe "Better PhotoPrint.exe"

[Setup]
; Never change AppId: Windows uses it to recognise upgrades of the same app.
AppId={{CD736E46-4A53-4221-93D9-03E988FE03B7}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Kahald Team
AppPublisherURL=https://github.com/dotuananhz/better-photoprint
AppSupportURL=https://github.com/dotuananhz/better-photoprint/issues
AppUpdatesURL=https://github.com/dotuananhz/better-photoprint/releases
AppCopyright=© Kahald Team
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
LicenseFile=..\LICENSE.md
SetupIconFile=..\apps\photoprint\assets\app.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
OutputDir=..\dist
OutputBaseFilename=BetterPhotoPrint-Setup-{#AppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; Close a running copy of the app before updating it.
CloseApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#ExeDir}\better-photoprint.exe"; DestDir: "{app}"; DestName: "{#AppExe}"; Flags: ignoreversion
Source: "..\LICENSE.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent
