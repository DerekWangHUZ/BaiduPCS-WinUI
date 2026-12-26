#define AppName "BaiduPCS-WinUI"
#ifndef ProductVersion
#define ProductVersion "0.26.1226.0"
#endif
#define AppVersion ProductVersion
#define AppPublisher "壹次心"
#define AppExeName "BaiduPCS-WinUI.exe"
#define StageDir "..\dist\stage"
#ifndef BuildTag
#define BuildTag "dev"
#endif

[Setup]
AppId={{7B9D4B2E-3C1A-4F0B-9D6E-6E4A2D6C8F51}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=BaiduPCS-WinUI-x64-Setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\desktop\assets\icon.ico
UninstallDisplayIcon={app}\{#AppExeName}
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
CloseApplicationsFilter={#AppExeName},BaiduPCS.exe,baidu-netdisk-rust.exe
RestartApplications=no
LicenseFile=..\LICENSE
VersionInfoVersion={#ProductVersion}
VersionInfoCompany={#AppPublisher}
VersionInfoCopyright=Copyright (c) 2026 壹次心
VersionInfoDescription=BaiduPCS-WinUI native WinUI 3 desktop client
VersionInfoProductName={#AppName}
VersionInfoProductVersion={#ProductVersion}

[Languages]
Name: "chs"; MessagesFile: "ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "附加任务:"; Flags: unchecked

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Description: "启动 {#AppName}"; Flags: nowait postinstall skipifsilent

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{cmd}'), '/c taskkill /IM {#AppExeName} /F /T >nul 2>nul', '',
       SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec(ExpandConstant('{cmd}'), '/c taskkill /IM BaiduPCS.exe /F /T >nul 2>nul', '',
       SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec(ExpandConstant('{cmd}'), '/c taskkill /IM baidu-netdisk-rust.exe /F /T >nul 2>nul', '',
       SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Result := '';
end;
