; Inno Setup script for BPM AI Studio
; Компилируется через: iscc installer\bpm_ai_studio.iss

#define MyAppName "BPM AI Studio"
#define MyAppVersion "0.1.0"
#define MyAppPublisher "BPM AI Studio Team"
#define MyAppURL "https://github.com/ltsamif-creator/bpm-ai-studio"

[Setup]
AppId={{A1B2C3D4-E5F6-7890-ABCD-1234567890AB}}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppName}
DisableProgramGroupPage=yes
LicenseFile=..\LICENSE
SetupIconFile=..\assets\bpm-ai-studio.ico
UninstallDisplayIcon={app}\bpm-ai-studio.exe
OutputDir=output
OutputBaseFilename=BPM_AI_Studio_Setup_{#MyAppVersion}
Compression=lzma
SolidCompression=yes
PrivilegesRequired=admin
CloseApplications=force
RestartApplications=no

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\release\bpm-ai-studio.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\src-tauri\gen\dist\*"; DestDir: "{app}\www"; Flags: ignoreversion recursesubdirs
Source: "..\skills\*"; DestDir: "{app}\skills"; Flags: ignoreversion recursesubdirs
Source: "..\examples\*"; DestDir: "{app}\examples"; Flags: ignoreversion recursesubdirs
Source: "..\knowledge\*"; DestDir: "{app}\knowledge"; Flags: ignoreversion recursesubdirs

[Registry]
; Фоновая служба: автозапуск при входе пользователя без окна терминала.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "BPM AI Studio"; ValueData: """{app}\bpm-ai-studio.exe"" --background"; Flags: uninsdeletevalue

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\bpm-ai-studio.exe"; Comment: "Открыть BPM AI Studio в браузере (сервер уже работает в фоне)"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{commondesktop}\{#MyAppName}"; Filename: "{app}\bpm-ai-studio.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\bpm-ai-studio.exe"; Description: "{cm:LaunchProgram,BPM AI Studio}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Останавливаем фоновый сервер до удаления файлов.
Filename: "{app}\bpm-ai-studio.exe"; Parameters: "--shutdown"; Flags: runhidden waituntilterminated; RunOnceId: "StopBpmAiStudioServer"

[UninstallDelete]
Type: filesandordirs; Name: "{app}\skills"
Type: filesandordirs; Name: "{app}\examples"
Type: filesandordirs; Name: "{app}\knowledge"
