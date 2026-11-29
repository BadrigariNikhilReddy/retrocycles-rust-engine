[Setup]
AppId=RetrocyclesRustIntegrationPreview
AppName=Retrocycles
AppVersion=0.4.1
AppPublisher=Retrocycles Rust Engine
DefaultDirName={autopf}\Retrocycles Integration Preview
DefaultGroupName=Retrocycles Integration Preview
DisableProgramGroupPage=yes
PrivilegesRequired=admin
UninstallDisplayIcon={app}\Retrocycles.exe
OutputDir={#OutputPath}
OutputBaseFilename=Retrocycles-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Files]
Source: "{#PackagePath}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{commondesktop}\Retrocycles Integration Preview"; Filename: "{app}\Retrocycles.exe"; WorkingDir: "{app}"
Name: "{group}\Retrocycles"; Filename: "{app}\Retrocycles.exe"; WorkingDir: "{app}"

[Run]
Filename: "{app}\Retrocycles.exe"; WorkingDir: "{app}"; Description: "Launch Retrocycles"; Flags: nowait postinstall skipifsilent
