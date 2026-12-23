; Inno Setup script for BPM AI Studio
; Компилируется через: iscc installer\bpm_ai_studio.iss

#define MyAppName "BPM AI Studio"
#define MyAppVersion "0.1.0"
#define MyAppPublisher "BPM AI Studio Team"
#define MyAppURL "https://github.com/ltsamif-creator/bpm-ai-studio"

[Setup]
AppId={{{A1B2C3D4-E5F6-7890-ABCD-1234567890AB}}}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppName}
DisableProgramGroupPage=yes
LicenseFile=LICENSE
OutputDir=installer\output
OutputBaseFilename=BPM_AI_Studio_Setup_{#MyAppVersion}
SetupIconFile=installer\resources\app.ico
Compression=lzma
SolidCompression=yes
PrivilegesRequired=admin

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "quicklaunchicon"; Description: "{cm:CreateQuickLaunchIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "src-tauri\target\release\bpm-ai-studio.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "src-tauri\target\release\bpm_ai_studio.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "bpm_ai_studio.db"; DestDir: "{app}"; Flags: ignoreversion
Source: "skills\*"; DestDir: "{app}\skills"; Flags: ignoreversion createsubdirs
Source: "examples\*"; DestDir: "{app}\examples"; Flags: ignoreversion createsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppName}.exe"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{commondesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppName}.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppName}.exe"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}\skills"
Type: filesandordirs; Name: "{app}\examples"
