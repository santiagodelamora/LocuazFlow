; Inno Setup script for the LocuazFlow desktop app on Windows.
;
; Built by .github/workflows/windows-installer.yml:
;   iscc /DAppVersion=0.0.1 /DSourceExe=path\to\locuazflow-desktop.exe ^
;        /DOutputDir=dist packaging\windows\locuazflow.iss
;
; Installs per user (no administrator rights) in %LOCALAPPDATA%\Programs.
; Uninstalling keeps the downloaded models and the settings
; (%LOCALAPPDATA%\LocuazFlow and %APPDATA%\LocuazFlow).

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceExe
  #define SourceExe "..\..\target\x86_64-pc-windows-msvc\release\locuazflow-desktop.exe"
#endif
#ifndef OutputDir
  #define OutputDir "..\..\dist"
#endif

[Setup]
AppId={{6E0C3D5A-4F1B-4C8E-9B7D-2A61F0C4E9B3}
AppName=LocuazFlow
AppVersion={#AppVersion}
AppVerName=LocuazFlow {#AppVersion}
AppPublisher=LocuazFlow contributors
AppPublisherURL=https://github.com/santiagodelamora/LocuazFlow
AppSupportURL=https://github.com/santiagodelamora/LocuazFlow/issues
DefaultDirName={autopf}\LocuazFlow
DefaultGroupName=LocuazFlow
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile=..\..\LICENSE
OutputDir={#OutputDir}
OutputBaseFilename=LocuazFlow-{#AppVersion}-windows-x64-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\locuazflow-desktop.exe
UninstallDisplayName=LocuazFlow

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
es.StartupTask=Abrir LocuazFlow al iniciar sesión
en.StartupTask=Open LocuazFlow when I sign in
es.RunApp=Abrir LocuazFlow
en.RunApp=Open LocuazFlow

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "startup"; Description: "{cm:StartupTask}"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\LocuazFlow"; Filename: "{app}\locuazflow-desktop.exe"
Name: "{autodesktop}\LocuazFlow"; Filename: "{app}\locuazflow-desktop.exe"; Tasks: desktopicon
Name: "{userstartup}\LocuazFlow"; Filename: "{app}\locuazflow-desktop.exe"; Tasks: startup

[Run]
Filename: "{app}\locuazflow-desktop.exe"; Description: "{cm:RunApp}"; Flags: nowait postinstall skipifsilent
