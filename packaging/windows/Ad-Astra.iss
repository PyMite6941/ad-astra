; Inno Setup script for the Windows installer. Built by .github/workflows/windows-release.yml
; (APP_VERSION comes from the git tag). Per-user install: no administrator rights needed.

#define AppVersion GetEnv("APP_VERSION")

[Setup]
AppId={{1C7F11FC-AB5C-4AD4-891E-C27A2B0D5B6E}
AppName=Ad Astra
AppVersion={#AppVersion}
AppPublisher=PyMite6941
DefaultDirName={localappdata}\Programs\Ad Astra
DefaultGroupName=Ad Astra
SetupIconFile=ad-astra.ico
UninstallDisplayIcon={app}\ad-astra.exe
OutputDir=..\..\dist
OutputBaseFilename=Ad-Astra-Setup
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
DisableProgramGroupPage=yes
WizardStyle=modern

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

[Files]
Source: "..\..\dist\Ad-Astra\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
; The Start menu shortcut is what you right-click to "Pin to taskbar" / "Pin to Start".
Name: "{autoprograms}\Ad Astra"; Filename: "{app}\ad-astra.exe"; WorkingDir: "{app}"; Comment: "Solar-system, spacecraft and base simulation workbench"
Name: "{autodesktop}\Ad Astra"; Filename: "{app}\ad-astra.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\ad-astra.exe"; Description: "Start Ad Astra"; Flags: nowait postinstall skipifsilent

; User data (designs, materials, settings, exports) lives in %LOCALAPPDATA%\Ad Astra,
; outside {app}, so updating or uninstalling never deletes it.
