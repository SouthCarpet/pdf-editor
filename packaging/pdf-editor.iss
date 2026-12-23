; PDF Editor per-user Windows setup (Inno Setup 6), plan 119.
; Build with packaging\build-installer.ps1: it checks the payload and the
; version, then writes output\payload-files.iss and passes the defines below.
; Contract (paths, registry keys, MSI detection): docs\install-contract.md.

#ifndef ExeSha256
  #error Build with packaging\build-installer.ps1: missing checked EXE identity
#endif
#if GetSHA256OfFile('..\src-tauri\target\release\pdf-editor.exe') != ExeSha256
  #error pdf-editor.exe changed after the payload check
#endif

#ifndef AppVersion
  #error Build with packaging\build-installer.ps1: missing AppVersion
#endif

; The folder of the generated payload-files.iss. build-installer.ps1 passes
; another one for a test build.
#ifndef PayloadDir
  #define PayloadDir "output"
#endif

; Developer-only test build: /DWebView2Check=skip skips the registry check
; and the download, and keeps the launch offer off.
#ifndef WebView2Check
  #define WebView2Check "run"
#endif

; Fixed AppId. src-tauri\src\util\install_detect.rs INNO_APP_ID holds the
; same value; tests\install_contract_test.rs fails when they differ.
; /DAppIdGuid=<guid> swaps in a throwaway id for acceptance tests only.
#ifndef AppIdGuid
  #define AppIdGuid "77A403B7-BE43-4976-BB7B-4C0CE4E8D7CA"
#endif

[Setup]
AppId={{{#AppIdGuid}}
AppName=PDF Editor
AppVersion={#AppVersion}
AppPublisher=SouthCarpet
AppPublisherURL=https://github.com/SouthCarpet/pdf-editor
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\PDF Editor
DisableDirPage=yes
DefaultGroupName=PDF Editor
DisableProgramGroupPage=yes
OutputBaseFilename=pdf-editor-setup-{#AppVersion}
OutputDir=output
SetupIconFile=..\src-tauri\icons\icon.ico
UninstallDisplayIcon={app}\pdf-editor.exe
UninstallDisplayName=PDF Editor
CloseApplications=yes
ChangesAssociations=yes
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ShowLanguageDialog=no
; An update keeps the tasks of the earlier setup. A task that the earlier
; setup did not know keeps its default here (ticked).
UsePreviousTasks=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupLogging=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
OldMsiFound=PDF Editor is already installed with the old MSI installer:%n%1%nUninstall it first: Settings > Apps > Installed apps > PDF Editor > Uninstall. Windows asks for administrator rights.%n%nYour settings, projects, presets, logs and signatures stay: the MSI uninstall does not remove them. Then run this setup again.
; The Ready page does not wrap its text: keep these lines short.
UpdateInstall=PDF Editor is already installed. Setup updates it.%n%nInstalled version: %1%nNew version: %3%nFolder: %2%n%nYour data stay.
SameInstall=PDF Editor %1 is already installed. Setup installs it again.%n%nFolder: %2%n%nYour data stay.
DowngradeInstall=The installed version is newer than this setup.%nSetup replaces it with the older version.%n%nInstalled version: %1%nVersion of this setup: %3%nFolder: %2%n%nTo keep the installed version, click Cancel.
Shortcuts=Shortcuts:
DesktopIcon=Add a desktop shortcut
StartMenuIcon=Add PDF Editor to the Start menu
OcrGroup=Text recognition (OCR) in scanned documents:
OcrLanguages=More languages. English is always installed. You can add other languages later in Settings.
OcrSlovak=Slovak
OcrCzech=Czech
OcrGerman=German
OcrPolish=Polish
OtherPrograms=Programs that PDF Editor uses:
LibreOfficeTask=LibreOffice, to convert Office files. About 350 MB from the internet. Windows asks for administrator rights.
WebView2Task=Microsoft Edge WebView2 Runtime, from the internet. It is missing, and PDF Editor cannot start without it.
StartLanguage=&Language of PDF Editor:
StartLanguageMemo=Language of PDF Editor:
LaunchApp=Start PDF Editor
PdfDescription=PDF document
WebView2Progress=Installing the Microsoft Edge WebView2 Runtime...
WebView2DownloadFailed=The WebView2 Runtime download failed: %1
WebView2StartFailed=The WebView2 Runtime installer did not start.
WebView2ExitCode=The WebView2 Runtime installer reported an error. Code: %1
WebView2StillMissing=The WebView2 Runtime has no valid registry entry after the installation.
WebView2Missing=PDF Editor cannot start yet: the Microsoft Edge WebView2 Runtime is missing. Install it from %1
LibreOfficeProgress=Installing LibreOffice. This can take several minutes...
LibreOfficeNoWinget=LibreOffice was not installed: Windows has no winget.
LibreOfficeStartFailed=LibreOffice was not installed: winget did not start (%1).
LibreOfficeExitCode=LibreOffice was not installed: winget reported code %1.
LibreOfficeLater=PDF Editor works without it, except for the conversion of Office files. You can install it from %1
RemoveAppData=Remove your PDF Editor data too?%n%nThis removes the settings, the database (recent files, projects, pipeline presets, autosaved work, last session), your OCR languages, thumbnails, logs, downloaded update setups, the app's own copies of documents (automatic save) and the app's WebView data.%n%nYour PDF files and files that PDF Editor did not create stay. Only the WebView data folder goes as a whole (its PDF files stay). Choose No to keep the data for a later install.
RemoveSignatures=Remove your saved signatures too?%n%nThis removes the signature images in%n%1%n%nChoose No to keep them.
RemoveDataFailed=Some PDF Editor data could not be removed (exit code %1). Remove what is left yourself: %2
RemoveDataRefused=Some PDF Editor data was not removed (exit code %1). A data folder is a link (junction or symbolic link) to another place, or Windows did not open it, so nothing in that part was deleted. Check the folders yourself: %2

; Every task is ticked. English OCR is not a task: its file has no Tasks
; parameter in payload-files.iss (packaging\payload.json, key "task").
[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopIcon}"; GroupDescription: "{cm:Shortcuts}"
Name: "startmenu"; Description: "{cm:StartMenuIcon}"; GroupDescription: "{cm:Shortcuts}"
Name: "ocr"; Description: "{cm:OcrLanguages}"; GroupDescription: "{cm:OcrGroup}"
Name: "ocr\slk"; Description: "{cm:OcrSlovak}"
Name: "ocr\ces"; Description: "{cm:OcrCzech}"
Name: "ocr\deu"; Description: "{cm:OcrGerman}"
Name: "ocr\pol"; Description: "{cm:OcrPolish}"
Name: "libreoffice"; Description: "{cm:LibreOfficeTask}"; GroupDescription: "{cm:OtherPrograms}"; Check: OffersLibreOffice
Name: "webview2"; Description: "{cm:WebView2Task}"; GroupDescription: "{cm:OtherPrograms}"; Check: OffersWebView2

#include PayloadDir + "\payload-files.iss"

[Icons]
Name: "{autoprograms}\PDF Editor"; Filename: "{app}\pdf-editor.exe"; AppUserModelID: "com.pdfeditor.app"; Tasks: startmenu
Name: "{autodesktop}\PDF Editor"; Filename: "{app}\pdf-editor.exe"; Tasks: desktopicon

; Per-user file associations, the same keys the MSI wrote (main.wxs DELTA 3):
; .pdf only in "Open with", .pdf-pipeline and .pdf-project owned.
[Registry]
Root: HKCU; Subkey: "Software\Classes\.pdf\OpenWithProgids"; ValueType: string; ValueName: "PdfEditor.pdf.1"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\PdfEditor.pdf.1"; ValueType: string; ValueName: ""; ValueData: "{cm:PdfDescription}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\PdfEditor.pdf.1\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\pdf-editor.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\.pdf-pipeline"; ValueType: string; ValueName: ""; ValueData: "PdfEditor.pipeline.1"; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\PdfEditor.pipeline.1\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\pdf-editor.exe"" ""%1"""; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\.pdf-project"; ValueType: string; ValueName: ""; ValueData: "PdfEditor.project.1"; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\PdfEditor.project.1\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\pdf-editor.exe"" ""%1"""; Flags: uninsdeletekey

; The app starts once. First entry: the checkbox on the Finished page. Second
; entry: the silent update of the app itself, which has no Finished page. The
; Restart Manager does not start the app a second time (RestartApplications):
; the app does not call RegisterApplicationRestart.
[Run]
Filename: "{app}\pdf-editor.exe"; Description: "{cm:LaunchApp}"; Flags: postinstall nowait skipifsilent; Check: CanLaunch
Filename: "{app}\pdf-editor.exe"; Flags: nowait; Check: SilentUpdateLaunch

[Code]
const
  // MSI_UPGRADE_CODE {7C8D4E2A-9B1F-4D3A-8A6B-1E2F3C4D5E6F} in packed form
  // (install_detect.rs packed_guid). The test checks this line.
  MsiUpgradeCodePacked = 'A2E4D8C7F1B9A3D4A8B6E1F2C3D4E5F6';
  UninstallRoot = 'Software\Microsoft\Windows\CurrentVersion\Uninstall';
  InnoUninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{{#AppIdGuid}}_is1';
  WebView2SubKey = 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  WebView2BootstrapperUrl = 'https://go.microsoft.com/fwlink/p/?LinkId=2124703';
  WebView2DownloadUrl = 'https://developer.microsoft.com/microsoft-edge/webview2/';
  // LibreOffice detection and install (install_detect.rs LIBREOFFICE_KEYS,
  // SOFFICE_EXE, LIBREOFFICE_DOWNLOAD_URL, LIBREOFFICE_WINGET_ID). The test
  // install_contract_test.rs checks these lines.
  SofficeExe = 'soffice.exe';
  LibreOfficeDownloadUrl = 'https://www.libreoffice.org/download/download-libreoffice/';
  // No --silent: winget then runs "msiexec /quiet", which also hides the
  // administrator prompt, and the install fails for a normal user.
  LibreOfficeWingetArgs = 'install --id TheDocumentFoundation.LibreOffice -e --disable-interactivity --accept-package-agreements --accept-source-agreements';
  // The settings file of the app (util\paths.rs settings_file) and the text
  // of a new one.
  SettingsFile = '{userappdata}\PdfEditor\PdfEditor\data\settings.json';
  SettingsText = '{"start_language":"%1"}';
  // Uninstall: uninstall_data.rs FLAG, PART_APP_DATA, PART_SIGNATURES,
  // EXIT_REFUSED.
  RemoveDataFlag = '--remove-user-data';
  RemoveDataRefusedCode = 3;
  RemoveAppDataPart = ' app-data';
  RemoveSignaturesPart = ' signatures';

var
  DependenciesReady: Boolean;
  ExistingInstallFound: Boolean;
  ExistingInstallNotice: String;
  FinishedNotes: String;
  StartLanguageBox: TNewComboBox;
  StartLanguageCodes: TStringList;

// ---- Notes for the Finished page (the install flow has no message box) ----

procedure AddFinishedNote(const Text: String);
begin
  Log('Finished page: ' + Text);
  FinishedNotes := FinishedNotes + #13#10 + Text + #13#10;
end;

procedure ShowInstallStep(const Text: String);
begin
  WizardForm.StatusLabel.Caption := Text;
  WizardForm.FilenameLabel.Caption := '';
  WizardForm.ProgressGauge.Style := npbstMarquee;
  WizardForm.Refresh;
end;

// ---- Old MSI detection (same lookup as install_detect.rs) ----

function ReverseText(const S: String): String;
var
  I: Integer;
begin
  Result := '';
  for I := Length(S) downto 1 do
    Result := Result + S[I];
end;

function SwapPairs(const S: String): String;
var
  I: Integer;
begin
  Result := '';
  I := 1;
  while I < Length(S) do
  begin
    Result := Result + S[I + 1] + S[I];
    I := I + 2;
  end;
end;

function UnpackGuid(const Packed: String): String;
begin
  Result := '{' + ReverseText(Copy(Packed, 1, 8)) + '-' + ReverseText(Copy(Packed, 9, 4)) + '-' +
    ReverseText(Copy(Packed, 13, 4)) + '-' + SwapPairs(Copy(Packed, 17, 4)) + '-' +
    SwapPairs(Copy(Packed, 21, 12)) + '}';
end;

function DescribeMsi(const RootKey: Integer; const ProductCode: String): String;
var
  Version, Location: String;
begin
  if not RegQueryStringValue(RootKey, UninstallRoot + '\' + ProductCode, 'DisplayVersion', Version) then
    Version := '?';
  if not RegQueryStringValue(RootKey, UninstallRoot + '\' + ProductCode, 'InstallLocation', Location) then
    Location := '?';
  Result := '  ' + Version + ', ' + Location + ', ' + ProductCode + #13#10;
end;

function FindMsiUnder(const RootKey: Integer; const UpgradeRoot: String; var Detail: String): Boolean;
var
  Names: TArrayOfString;
  I: Integer;
begin
  Result := False;
  if not RegGetValueNames(RootKey, UpgradeRoot + '\' + MsiUpgradeCodePacked, Names) then Exit;
  for I := 0 to GetArrayLength(Names) - 1 do
  begin
    if Length(Names[I]) <> 32 then Continue;
    Detail := Detail + DescribeMsi(RootKey, UnpackGuid(Names[I]));
    Result := True;
  end;
end;

function FindOldMsi(var Detail: String): Boolean;
var
  MachineWide, PerUser: Boolean;
begin
  Detail := '';
  MachineWide := FindMsiUnder(HKLM64, 'SOFTWARE\Classes\Installer\UpgradeCodes', Detail);
  PerUser := FindMsiUnder(HKCU, 'Software\Microsoft\Installer\UpgradeCodes', Detail);
  Result := MachineWide or PerUser;
  if Result then
    Log('Old MSI check: found' + #13#10 + Detail)
  else
    Log('Old MSI check: none found for packed UpgradeCode ' + MsiUpgradeCodePacked);
end;

function RefuseOldMsi(): Boolean;
var
  Detail: String;
begin
  Result := FindOldMsi(Detail);
  if Result and (not WizardSilent) then
    SuppressibleMsgBox(FmtMessage(CustomMessage('OldMsiFound'), [Detail]), mbCriticalError, MB_OK, IDOK);
end;

// ---- Update, reinstall and downgrade ----

function CompareWithInstalled(const OldVersion: String; var Cmp: Integer): Boolean;
var
  OldPacked, NewPacked: Int64;
begin
  Result := StrToVersion(OldVersion, OldPacked) and StrToVersion('{#AppVersion}', NewPacked);
  if Result then
    Cmp := ComparePackedVersion(OldPacked, NewPacked)
  else
    Log('Existing install check: cannot compare "' + OldVersion + '" with {#AppVersion}');
end;

// Keeps the text for the Ready page; Cancel there is the "no". A silent run
// has no pages, so it refuses a downgrade itself.
function AcceptExistingInstall(): Boolean;
var
  OldVersion, OldDir, Message: String;
  Cmp: Integer;
begin
  Result := True;
  ExistingInstallFound := RegQueryStringValue(HKCU, InnoUninstallKey, 'DisplayVersion', OldVersion);
  if not ExistingInstallFound then Exit;
  if not RegQueryStringValue(HKCU, InnoUninstallKey, 'InstallLocation', OldDir) then OldDir := '?';
  Log('Existing install check: ' + OldVersion + ' at ' + OldDir);
  if not CompareWithInstalled(OldVersion, Cmp) then Cmp := -1;
  if Cmp < 0 then Message := 'UpdateInstall'
  else if Cmp = 0 then Message := 'SameInstall'
  else Message := 'DowngradeInstall';
  ExistingInstallNotice := FmtMessage(CustomMessage(Message), [OldVersion, OldDir, '{#AppVersion}']);
  Result := (Cmp <= 0) or (not WizardSilent);
  if not Result then
    Log('Existing install check: a silent setup does not install an older version');
end;

// ---- WebView2 ----

function RegisteredWebView2(const RootKey: Integer): Boolean;
var
  Version: String;
  Packed: Int64;
begin
  Result := RegQueryStringValue(RootKey, WebView2SubKey, 'pv', Version) and
    StrToVersion(Version, Packed) and (ComparePackedVersion(Packed, 0) > 0);
  if Result then
    Log('WebView2: registered version ' + Version);
end;

function WebView2Installed(): Boolean;
begin
  Result := RegisteredWebView2(HKLM32) or RegisteredWebView2(HKLM64) or
    RegisteredWebView2(HKCU32) or RegisteredWebView2(HKCU64);
end;

function WebView2Failed(const Reason: String): Boolean;
begin
  AddFinishedNote(Reason);
  Result := False;
end;

function RunWebView2Bootstrapper(): Boolean;
var
  ResultCode: Integer;
begin
  ShowInstallStep(CustomMessage('WebView2Progress'));
  try
    DownloadTemporaryFile(WebView2BootstrapperUrl, 'MicrosoftEdgeWebview2Setup.exe', '', nil);
  except
    Result := WebView2Failed(FmtMessage(CustomMessage('WebView2DownloadFailed'), [GetExceptionMessage]));
    Exit;
  end;
  if not Exec(ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe'), '/silent /install', '', SW_HIDE,
    ewWaitUntilTerminated, ResultCode) then
    Result := WebView2Failed(CustomMessage('WebView2StartFailed'))
  else if ResultCode <> 0 then
    Result := WebView2Failed(FmtMessage(CustomMessage('WebView2ExitCode'), [IntToStr(ResultCode)]))
  else if not WebView2Installed() then
    Result := WebView2Failed(CustomMessage('WebView2StillMissing'))
  else
    Result := True;
end;

function CheckWebView2(): Boolean;
begin
  Result := ('{#WebView2Check}' <> 'skip') and WebView2Installed();
  if '{#WebView2Check}' = 'skip' then
    Log('WebView2: check skipped in test build; launch disabled');
end;

// The task, and the install behind it, exist only in an interactive first
// install where WebView2 is missing.
function OffersWebView2(): Boolean;
begin
  Result := (not ExistingInstallFound) and (not WizardSilent) and (not DependenciesReady) and
    ('{#WebView2Check}' <> 'skip');
end;

procedure InstallWebView2();
begin
  if OffersWebView2() and WizardIsTaskSelected('webview2') then
    DependenciesReady := RunWebView2Bootstrapper();
  if not DependenciesReady then
    AddFinishedNote(FmtMessage(CustomMessage('WebView2Missing'), [WebView2DownloadUrl]));
end;

// ---- LibreOffice (not bundled; same rule as install_detect.rs) ----

function LibreOfficeUnder(const RootKey: Integer; const SubKey: String): Boolean;
var
  ProgramDir: String;
begin
  Result := RegQueryStringValue(RootKey, SubKey, '', ProgramDir) and
    FileExists(AddBackslash(Trim(ProgramDir)) + SofficeExe);
  if Result then
    Log('LibreOffice: found in ' + ProgramDir);
end;

function LibreOfficeInstalled(): Boolean;
begin
  Result := LibreOfficeUnder(HKLM64, 'SOFTWARE\LibreOffice\UNO\InstallPath') or
    LibreOfficeUnder(HKLM64, 'SOFTWARE\WOW6432Node\LibreOffice\UNO\InstallPath') or
    LibreOfficeUnder(HKCU, 'SOFTWARE\LibreOffice\UNO\InstallPath');
end;

// The task, and the install behind it, exist only in an interactive first
// install where LibreOffice is missing.
function OffersLibreOffice(): Boolean;
begin
  Result := (not ExistingInstallFound) and (not WizardSilent) and (not LibreOfficeInstalled());
end;

// After the files are installed: a failure here never stops the install.
procedure InstallLibreOffice();
var
  Winget, Reason: String;
  ResultCode: Integer;
begin
  if not (OffersLibreOffice() and WizardIsTaskSelected('libreoffice')) then Exit;
  ShowInstallStep(CustomMessage('LibreOfficeProgress'));
  Reason := '';
  Winget := ExpandConstant('{localappdata}\Microsoft\WindowsApps\winget.exe');
  if not FileExists(Winget) then
    Reason := CustomMessage('LibreOfficeNoWinget')
  else if not Exec(Winget, LibreOfficeWingetArgs, '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
    Reason := FmtMessage(CustomMessage('LibreOfficeStartFailed'), [SysErrorMessage(ResultCode)])
  else
  begin
    Log('LibreOffice: winget exit code ' + IntToStr(ResultCode));
    if ResultCode <> 0 then
      Reason := FmtMessage(CustomMessage('LibreOfficeExitCode'), [IntToStr(ResultCode)]);
  end;
  if Reason <> '' then
    AddFinishedNote(Reason + ' ' + FmtMessage(CustomMessage('LibreOfficeLater'), [LibreOfficeDownloadUrl]));
end;

// ---- Start language: a list on the tasks page, a key in settings.json ----

// The primary language of Windows (MS-LCID) when the app has it, else
// English. $0409 is English (United States).
function WindowsLanguageCode(): String;
begin
  Result := 'en-GB';
  case GetUILanguage and $3FF of
    $05: Result := 'cs';
    $07: Result := 'de';
    $09: if GetUILanguage = $0409 then Result := 'en-US';
    $0A: Result := 'es';
    $0C: Result := 'fr';
    $10: Result := 'it';
    $15: Result := 'pl';
    $16: Result := 'pt';
    $1B: Result := 'sk';
  end;
end;

procedure AddStartLanguage(const Code, Name: String);
begin
  StartLanguageCodes.Add(Code);
  StartLanguageBox.Items.Add(Name);
end;

function StartLanguageCode(): String;
begin
  Result := StartLanguageCodes[StartLanguageBox.ItemIndex];
end;

// The codes and their order: persistence\settings.rs START_LANGUAGES.
procedure AddStartLanguageBox();
var
  Caption: TNewStaticText;
begin
  StartLanguageCodes := TStringList.Create;
  StartLanguageBox := TNewComboBox.Create(WizardForm);
  StartLanguageBox.Parent := WizardForm.SelectTasksPage;
  StartLanguageBox.Style := csDropDownList;
  StartLanguageBox.DropDownCount := 10;
  AddStartLanguage('en-GB', 'English (United Kingdom)');
  AddStartLanguage('en-US', 'English (United States)');
  AddStartLanguage('sk', 'Slovenčina');
  AddStartLanguage('cs', 'Čeština');
  AddStartLanguage('fr', 'Français');
  AddStartLanguage('de', 'Deutsch');
  AddStartLanguage('it', 'Italiano');
  AddStartLanguage('pl', 'Polski');
  AddStartLanguage('es', 'Español');
  AddStartLanguage('pt', 'Português');
  StartLanguageBox.ItemIndex := StartLanguageCodes.IndexOf(WindowsLanguageCode());

  Caption := TNewStaticText.Create(WizardForm);
  Caption.Parent := WizardForm.SelectTasksPage;
  Caption.Caption := CustomMessage('StartLanguage');
  Caption.FocusControl := StartLanguageBox;

  // One row below the task list. The list gives up the height of that row.
  WizardForm.TasksList.Height := WizardForm.TasksList.Height - StartLanguageBox.Height - ScaleY(8);
  StartLanguageBox.Top := WizardForm.TasksList.Top + WizardForm.TasksList.Height + ScaleY(8);
  StartLanguageBox.Left := Caption.Width + ScaleX(8);
  StartLanguageBox.Width := ScaleX(200);
  StartLanguageBox.Anchors := [akLeft, akBottom];
  Caption.Top := StartLanguageBox.Top + (StartLanguageBox.Height - Caption.Height) div 2;
  Caption.Anchors := [akLeft, akBottom];
end;

// Only on a first install, and never over an existing file. The text goes to
// a second name first: RenameFile does not replace a file, and a write that
// breaks off leaves no half settings.json (the app turns the update check
// off for a damaged file). SaveStringToFile writes no byte order mark.
procedure WriteStartLanguage();
var
  Target, Draft: String;
begin
  if ExistingInstallFound then Exit;
  Target := ExpandConstant(SettingsFile);
  if FileExists(Target) then
  begin
    Log('Start language: the settings file exists; it stays as it is');
    Exit;
  end;
  Draft := Target + '.setup';
  if ForceDirectories(ExtractFileDir(Target)) and
    SaveStringToFile(Draft, FmtMessage(SettingsText, [StartLanguageCode()]), False) and
    RenameFile(Draft, Target) then
    Log('Start language: stored ' + StartLanguageCode())
  else
  begin
    Log('Start language: not stored; the app uses its own default');
    DeleteFile(Draft);
  end;
end;

// ---- Uninstall: user data (uninstall_data.rs does the removal) ----

function UninstallDataParts(): String;
begin
  Result := '';
  if MsgBox(CustomMessage('RemoveAppData'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
    Result := Result + RemoveAppDataPart;
  if MsgBox(FmtMessage(CustomMessage('RemoveSignatures'), [ExpandConstant('{userappdata}\com.pdfeditor.app\signatures')]),
    mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
    Result := Result + RemoveSignaturesPart;
end;

procedure RemoveUserData(const Parts: String);
var
  ResultCode: Integer;
begin
  if not Exec(ExpandConstant('{app}\pdf-editor.exe'), RemoveDataFlag + Parts, '', SW_HIDE,
    ewWaitUntilTerminated, ResultCode) then
    ResultCode := -1;
  Log('Uninstall: removed user data' + Parts + ', exit code ' + IntToStr(ResultCode));
  if ResultCode = RemoveDataRefusedCode then
    MsgBox(FmtMessage(CustomMessage('RemoveDataRefused'), [IntToStr(ResultCode),
      ExpandConstant('{userappdata}\PdfEditor')]), mbError, MB_OK)
  else if ResultCode <> 0 then
    MsgBox(FmtMessage(CustomMessage('RemoveDataFailed'), [IntToStr(ResultCode),
      ExpandConstant('{userappdata}\PdfEditor')]), mbError, MB_OK);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Parts: String;
begin
  if CurUninstallStep <> usUninstall then Exit;
  // A silent uninstall asks nothing and keeps all user data.
  if UninstallSilent then
  begin
    Log('Uninstall: silent; user data kept');
    Exit;
  end;
  Parts := UninstallDataParts();
  if Parts = '' then
    Log('Uninstall: user data kept')
  else
    RemoveUserData(Parts);
end;

// ---- Setup flow ----

function InitializeSetup(): Boolean;
begin
  Result := False;
  if RefuseOldMsi() then Exit;
  if not AcceptExistingInstall() then Exit;
  DependenciesReady := CheckWebView2();
  // A silent run without WebView2 stops before any file copy.
  Result := DependenciesReady or (not WizardSilent) or ('{#WebView2Check}' = 'skip');
end;

procedure InitializeWizard();
begin
  AddStartLanguageBox();
end;

function CanLaunch(): Boolean;
begin
  Result := DependenciesReady;
end;

// The app started this setup, so the app starts again.
function SilentUpdateLaunch(): Boolean;
begin
  Result := WizardSilent and ExistingInstallFound and CanLaunch();
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep <> ssPostInstall then Exit;
  WriteStartLanguage();
  InstallWebView2();
  InstallLibreOffice();
end;

// An update or reinstall keeps the earlier task choice; do not ask again.
function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := ExistingInstallFound and (PageID = wpSelectTasks);
end;

// The text of the Ready page.
function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo, MemoTypeInfo, MemoComponentsInfo,
  MemoGroupInfo, MemoTasksInfo: String): String;
begin
  if ExistingInstallFound then
    Result := ExistingInstallNotice
  else
    Result := CustomMessage('StartLanguageMemo') + NewLine + Space + StartLanguageBox.Text + NewLine + NewLine +
      MemoTasksInfo;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = wpFinished) and (FinishedNotes <> '') then
  begin
    WizardForm.FinishedLabel.Caption := WizardForm.FinishedLabel.Caption + FinishedNotes;
    WizardForm.IncTopDecHeight(WizardForm.RunList, WizardForm.AdjustLabelHeight(WizardForm.FinishedLabel));
  end;
end;
