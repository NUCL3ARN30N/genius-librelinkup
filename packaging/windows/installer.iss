; Inno Setup script – builds a per-user installer (no admin rights needed).
; iscc /DAppVersion=1.5.0 packaging\windows\installer.iss

#ifndef AppVersion
  #define AppVersion "1.5.0"
#endif

; OpenDeck plugin, built before this script by gllu-opendeck-package (see opendeck/README.md)
#define PluginId "io.github.nucl3arn30n.genius-librelinkup"
#define PluginBuild "..\..\target\opendeck"
; OpenDeck keeps its plugins in %APPDATA%\opendeck\plugins
#define PluginDir "{userappdata}\opendeck\plugins\" + PluginId + ".sdPlugin"

[Setup]
; same AppId as "Better LibreLinkUp" (the former name), so its setup updates that installation
AppId={{7B8E5C2A-3D41-4E8B-9F0A-BE77A1D0C0DE}
AppName=Genius LibreLinkUp
AppVersion={#AppVersion}
AppPublisher=Lukas Kulmer
DefaultDirName={localappdata}\Programs\Genius LibreLinkUp
DefaultGroupName=Genius LibreLinkUp
PrivilegesRequired=lowest
OutputDir=..\..\target\installer
OutputBaseFilename=genius-librelinkup-{#AppVersion}-setup
SetupIconFile=..\..\assets\app.ico
UninstallDisplayIcon={app}\genius-librelinkup.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
; move installations of the former name to the new folder
UsePreviousAppDir=no
UsePreviousGroup=no

[Files]
Source: "..\..\target\release\genius-librelinkup.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\assets\app.ico"; DestDir: "{app}"; DestName: "genius-librelinkup.ico"; Flags: ignoreversion
; licence of the Noto Sans font embedded for the PDF reports
Source: "..\..\core\assets\fonts\OFL.txt"; DestDir: "{app}"; DestName: "fonts-OFL.txt"; Flags: ignoreversion
; the plugin file for OpenDeck's Plugins → Install from file (always), and the plugin itself (task)
Source: "{#PluginBuild}\genius-librelinkup.streamDeckPlugin"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PluginBuild}\{#PluginId}.sdPlugin\*"; DestDir: "{#PluginDir}"; Flags: ignoreversion recursesubdirs createallsubdirs; Tasks: opendeck

[Icons]
Name: "{group}\Genius LibreLinkUp"; Filename: "{app}\genius-librelinkup.exe"; AppUserModelID: "io.genius-librelinkup"
Name: "{userdesktop}\Genius LibreLinkUp"; Filename: "{app}\genius-librelinkup.exe"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked
; preselected on a first install when OpenDeck is found (CurPageChanged); updates keep the choice
Name: "opendeck"; Description: "Install the OpenDeck plugin (glucose on a Stream Deck key; restart OpenDeck afterwards)"; Flags: unchecked

[Run]
Filename: "{app}\genius-librelinkup.exe"; Description: "Start Genius LibreLinkUp"; Flags: nowait postinstall skipifsilent
; in-app updates run the setup with /SILENT – start the new version afterwards
Filename: "{app}\genius-librelinkup.exe"; Parameters: "--updated"; Flags: nowait; Check: WizardSilent

[InstallDelete]
; leftovers of the former name "Better LibreLinkUp"
Type: filesandordirs; Name: "{localappdata}\Programs\Better LibreLinkUp"
Type: filesandordirs; Name: "{userprograms}\Better LibreLinkUp"
Type: files; Name: "{userdesktop}\Better LibreLinkUp.lnk"

[UninstallRun]
Filename: "taskkill"; Parameters: "/IM genius-librelinkup.exe /F"; Flags: runhidden; RunOnceId: "KillApp"
Filename: "taskkill"; Parameters: "/IM gllu-opendeck.exe /F"; Flags: runhidden; RunOnceId: "KillPlugin"; Tasks: opendeck

[UninstallDelete]
; plugin.log and executables renamed during updates
Type: filesandordirs; Name: "{#PluginDir}"; Tasks: opendeck

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "GeniusLibreLinkUp"; Flags: uninsdeletevalue dontcreatekey

[Code]
var
  TasksPreset: Boolean;

function OpenDeckFound: Boolean;
begin
  Result := DirExists(ExpandConstant('{userappdata}\opendeck'));
end;

function InstalledBefore: Boolean;
begin
  Result := RegKeyExists(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{7B8E5C2A-3D41-4E8B-9F0A-BE77A1D0C0DE}_is1');
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  // only once, so unticking it and going back keeps it unticked
  if (CurPageID = wpSelectTasks) and not TasksPreset then
  begin
    TasksPreset := True;
    if OpenDeckFound and not InstalledBefore then
      WizardSelectTasks('opendeck');
  end;
end;

// OpenDeck keeps the plugin running, so its exe is locked. Windows allows renaming a running
// exe: move it aside and install the new one next to it. OpenDeck starts the new version on
// its next start, and the plugin then deletes the *.old file.
procedure MovePluginAside;
var
  Exe: String;
begin
  Exe := ExpandConstant('{#PluginDir}\bin\gllu-opendeck.exe');
  if FileExists(Exe) and not DeleteFile(Exe) then
    RenameFile(Exe, Exe + '.' + GetDateTimeString('yyyymmddhhnnss', #0, #0) + '.old');
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  ResultCode: Integer;
begin
  if CurStep = ssInstall then
  begin
    // the former exe may still be shutting down after starting this setup as an update
    Exec('taskkill', '/IM better-librelinkup.exe /F', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    if WizardIsTaskSelected('opendeck') then
      MovePluginAside;
  end;
end;
