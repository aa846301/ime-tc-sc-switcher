; 安裝程式。由 build.ps1 呼叫，不需要單獨執行。
; 只裝給目前使用者，不需要系統管理員權限；解除安裝程式由 Inno Setup 自動產生。
#ifndef App
  #define App "ime-tc-sc-switcher"
  ; 固定不變：Windows 靠它認出是同一個程式，才能升級與解除安裝。
  #define Id "{B0A3F6D2-5C0E-4E0B-9A56-7C1D5D3B7E41}"
#endif

[Setup]
AppId={#StringChange(Id, "{", "{{")}
AppName={#App}
AppVersion={#Version}
AppVerName={#App}
AppPublisher=aa846301
AppPublisherURL=https://github.com/aa846301/ime-tc-sc-switcher
VersionInfoVersion={#Version}
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#App}
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile=..\assets\app-icon.ico
UninstallDisplayIcon={app}\{#App}.exe
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
; 執行中的程式由下面的 [Code] 請它正常結束。
CloseApplications=no
OutputDir={#Out}
OutputBaseFilename={#OutName}

[Languages]
Name: "zh_TW"; MessagesFile: "ChineseTraditional.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Exe}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#App}"; Filename: "{app}\{#App}.exe"
Name: "{autodesktop}\{#App}"; Filename: "{app}\{#App}.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\{#App}.exe"; Description: "{cm:LaunchProgram,{#App}}"; Flags: nowait postinstall skipifsilent

[Code]
const
  Running = 'Local\{#App}.instance';
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  ApprovedKey = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run';
  StillRunning = '{#App} 還在執行。請在右下角的系統匣圖示按右鍵，選「結束」，再試一次。';

{ 請執行中的程式結束，回傳是否已經沒有在執行。 }
function CloseApp(Exe: String): Boolean;
var
  Code: Integer;
begin
  if CheckForMutexes(Running) then
    Exec(Exe, '--exit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := not CheckForMutexes(Running);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  ExtractTemporaryFile('{#App}.exe');
  if not CloseApp(ExpandConstant('{tmp}\{#App}.exe')) then
    Result := StillRunning;
end;

function InitializeUninstall(): Boolean;
begin
  Result := CloseApp(ExpandConstant('{app}\{#App}.exe'));
  if not Result then
    SuppressibleMsgBox(StillRunning, mbError, MB_OK, IDOK);
end;

{ 熱鍵設定 config.json 刻意留著，重新安裝後沿用；開機自動啟動只在指向這份程式時移除。 }
procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Command: String;
begin
  if (Step = usUninstall)
    and RegQueryStringValue(HKCU, RunKey, '{#App}', Command)
    and (CompareText(RemoveQuotes(Command), ExpandConstant('{app}\{#App}.exe')) = 0) then
  begin
    RegDeleteValue(HKCU, RunKey, '{#App}');
    RegDeleteValue(HKCU, ApprovedKey, '{#App}');
  end;
end;
