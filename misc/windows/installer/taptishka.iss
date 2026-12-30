; Taptishka installer (Windows x64). Requires Inno Setup 6.7 or newer 6.x.
;
;   ISCC.exe /DAppVersion=0.6.1 /DStageDir=C:\path\to\stage /DOutputDir=C:\path\to\out taptishka.iss
;
; StageDir holds taptishka.exe, conpty.dll, x64\OpenConsole.exe,
; LICENSE.txt and LICENSE-ConPTY.txt.

#if Ver < EncodeVer(6, 7, 0)
  #error Inno Setup 6.7 or newer is required
#endif
#ifndef AppVersion
  #error Pass /DAppVersion=x.y.z
#endif
#ifndef StageDir
  #error Pass /DStageDir=<folder with the files to install>
#endif
#ifndef OutputDir
  #define OutputDir "output"
#endif

#define AppName "Taptishka"
#define AppExe "taptishka.exe"

[Setup]
AppId={{6F0C7B1E-3D54-4B8A-9C2F-7A1E5D9B4C60}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppName}
VersionInfoVersion={#AppVersion}
DefaultDirName={autopf}\{#AppName}
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
; ConPTY first shipped in Windows 10 1809.
MinVersion=10.0.17763
PrivilegesRequired=admin
ChangesEnvironment=yes
DisableWelcomePage=yes
DisableDirPage=no
DisableProgramGroupPage=yes
UninstallDisplayName={#AppName}
UninstallDisplayIcon={app}\{#AppExe}

OutputDir={#OutputDir}
OutputBaseFilename=Taptishka-Setup
Compression=lzma2/max
SolidCompression=yes

SetupIconFile=..\taptishka.ico
WizardStyle=modern dark hidebevels includetitlebar
WizardSizePercent=140,120
WizardKeepAspectRatio=no
WizardBackImageFile=background.png
WizardBackColor=#1C1C1C

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "addtopath"; Description: "Add {#AppName} to the user PATH"; GroupDescription: "Environment:"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "startmenuicon"; Description: "Create a Start &Menu shortcut"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#StageDir}\taptishka.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\conpty.dll"; DestDir: "{app}"; Flags: ignoreversion
; conpty.dll looks for its console host in a folder named after the machine.
Source: "{#StageDir}\x64\OpenConsole.exe"; DestDir: "{app}\x64"; Flags: ignoreversion
Source: "{#StageDir}\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\LICENSE-ConPTY.txt"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
; A shortcut unticked on reinstall must not survive from the previous run.
Type: files; Name: "{autodesktop}\{#AppName}.lnk"; Tasks: not desktopicon
Type: files; Name: "{autoprograms}\{#AppName}.lnk"; Tasks: not startmenuicon

[Icons]
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{%USERPROFILE}"; Tasks: desktopicon
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{%USERPROFILE}"; Tasks: startmenuicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; WorkingDir: "{%USERPROFILE}"; Flags: nowait postinstall skipifsilent

[Code]
const
  EnvKey = 'Environment';
  StateKey = 'Software\Taptishka\Installer';
  MarkerKey = 'Software\Taptishka';
  MarkerValue = 'SetupMarker';

var
  ProgressTrack, ProgressFill: TBitmapImage;

{ A TBitmapImage without a bitmap is a plain rectangle of BackColor. }
function NewBar(Color: TColor): TBitmapImage;
begin
  Result := TBitmapImage.Create(WizardForm);
  Result.Parent := WizardForm.ProgressGauge.Parent;
  Result.Left := WizardForm.ProgressGauge.Left;
  Result.Top := WizardForm.ProgressGauge.Top;
  Result.Width := WizardForm.ProgressGauge.Width;
  Result.Height := WizardForm.ProgressGauge.Height;
  Result.Anchors := WizardForm.ProgressGauge.Anchors;
  Result.BackColor := Color;
end;

procedure InitializeWizard;
begin
  { The reference layout has no logo in the top right corner. }
  WizardForm.WizardSmallBitmapImage.Visible := False;

  { The built-in dark style draws its progress bar blue, so show a white one
    instead. High contrast keeps the system control. Colors are $BBGGRR. }
  if not HighContrastActive then
  begin
    ProgressTrack := NewBar($3A3A3A);
    ProgressFill := NewBar($F2F2F2);
    ProgressFill.Width := 0;
    ProgressFill.Anchors := [akLeft, akTop];
    WizardForm.ProgressGauge.Visible := False;
  end;
end;

procedure CurInstallProgressChanged(CurProgress, MaxProgress: Integer);
var
  Permille: Integer;
begin
  if (ProgressFill = nil) or (MaxProgress <= 0) then
    exit;
  { Through permille, so that width times bytes cannot overflow. }
  if MaxProgress >= 1000 then
    Permille := CurProgress div (MaxProgress div 1000)
  else
    Permille := CurProgress * 1000 div MaxProgress;
  if Permille > 1000 then
    Permille := 1000;
  ProgressFill.Width := ProgressTrack.Width * Permille div 1000;
end;

{ Setup runs elevated, possibly under another administrator's account, so
  HKCU may not be the person who started it. Let that person's own process
  leave a marker, then find the loaded hive that holds it. }
function FindOriginalUserSid: String;
var
  Marker, Found: String;
  Hives: TArrayOfString;
  I, ResultCode: Integer;
begin
  Result := '';
  Marker := GetDateTimeString('yyyymmddhhnnss', #0, #0) + '-' + IntToStr(Random(1000000));
  if not ExecAsOriginalUser(ExpandConstant('{sys}\reg.exe'),
    'add "HKCU\' + MarkerKey + '" /v ' + MarkerValue + ' /t REG_SZ /d ' + Marker + ' /f',
    '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
    exit;
  if not RegGetSubkeyNames(HKEY_USERS, '', Hives) then
    exit;
  for I := 0 to GetArrayLength(Hives) - 1 do
    if RegQueryStringValue(HKEY_USERS, Hives[I] + '\' + MarkerKey, MarkerValue, Found) and
      (Found = Marker) then
    begin
      Result := Hives[I];
      RegDeleteValue(HKEY_USERS, Result + '\' + MarkerKey, MarkerValue);
      RegDeleteKeyIfEmpty(HKEY_USERS, Result + '\' + MarkerKey);
      exit;
    end;
end;

function NormalizeEntry(Entry: String): String;
begin
  Entry := Trim(Entry);
  StringChangeEx(Entry, '"', '', True);
  Result := Lowercase(RemoveBackslashUnlessRoot(Entry));
end;

{ Returns Paths without the entries that name Dir; every other entry is kept
  exactly as it was. Found tells whether there was one. }
function WithoutEntry(Paths, Dir: String; var Found: Boolean): String;
var
  Entry: String;
  P: Integer;
  First, Last: Boolean;
begin
  Result := '';
  Found := False;
  First := True;
  repeat
    P := Pos(';', Paths);
    Last := P = 0;
    if Last then
      Entry := Paths
    else
    begin
      Entry := Copy(Paths, 1, P - 1);
      Delete(Paths, 1, P);
    end;
    if (Trim(Entry) <> '') and (NormalizeEntry(Entry) = NormalizeEntry(Dir)) then
      Found := True
    else
    begin
      if not First then
        Result := Result + ';';
      Result := Result + Entry;
      First := False;
    end;
  until Last;
end;

{ False when PATH exists but cannot be read as text: it is then left alone. }
function ReadUserPath(Sid: String; var Paths: String): Boolean;
begin
  Paths := '';
  if RegValueExists(HKEY_USERS, Sid + '\' + EnvKey, 'Path') then
    Result := RegQueryStringValue(HKEY_USERS, Sid + '\' + EnvKey, 'Path', Paths)
  else
    Result := RegKeyExists(HKEY_USERS, Sid);
end;

{ Removes only an entry that an earlier run of this installer added. }
procedure RemoveAddedPath;
var
  Sid, Dir, Paths, NewPaths: String;
  Found: Boolean;
begin
  if not RegQueryStringValue(HKLM, StateKey, 'PathSid', Sid) or
    not RegQueryStringValue(HKLM, StateKey, 'PathDir', Dir) then
    exit;
  if not ReadUserPath(Sid, Paths) then
  begin
    Log('User PATH is not accessible (is that user signed in?); entry left: ' + Dir);
    exit;
  end;
  NewPaths := WithoutEntry(Paths, Dir, Found);
  if Found then
  begin
    if NewPaths = '' then
      RegDeleteValue(HKEY_USERS, Sid + '\' + EnvKey, 'Path')
    else if not RegWriteExpandStringValue(HKEY_USERS, Sid + '\' + EnvKey, 'Path', NewPaths) then
    begin
      Log('Could not write the user PATH; entry left: ' + Dir);
      exit;
    end;
  end;
  RegDeleteValue(HKLM, StateKey, 'PathSid');
  RegDeleteValue(HKLM, StateKey, 'PathDir');
end;

procedure AddToUserPath;
var
  Sid, Dir, Paths: String;
  Found: Boolean;
begin
  Dir := ExpandConstant('{app}');
  Sid := FindOriginalUserSid;
  if (Sid <> '') and ReadUserPath(Sid, Paths) then
  begin
    WithoutEntry(Paths, Dir, Found);
    { An entry the user made is theirs: do not record it, so it stays. }
    if Found then
      exit;
    if (Paths <> '') and (Paths[Length(Paths)] <> ';') then
      Paths := Paths + ';';
    if RegWriteExpandStringValue(HKEY_USERS, Sid + '\' + EnvKey, 'Path', Paths + Dir) then
    begin
      RegWriteStringValue(HKLM, StateKey, 'PathSid', Sid);
      RegWriteStringValue(HKLM, StateKey, 'PathDir', Dir);
      exit;
    end;
  end;
  Log('Could not add to the user PATH: ' + Dir);
  SuppressibleMsgBox('Taptishka was installed, but it could not be added to your PATH.' + #13#10 +
    'You can add this folder manually: ' + Dir, mbInformation, MB_OK, IDOK);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    RemoveAddedPath;
    if WizardIsTaskSelected('addtopath') then
      AddToUserPath;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
  begin
    RemoveAddedPath;
    RegDeleteKeyIfEmpty(HKLM, StateKey);
    RegDeleteKeyIfEmpty(HKLM, 'Software\Taptishka');
  end;
end;
