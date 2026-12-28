; Per-user installer for angru (Inno Setup 6). No administrator rights.
; Build: ISCC.exe /DAppVersion=1.2.3 /DExePath=C:\path\to\angru.exe installer\angru.iss

#ifndef AppVersion
  #error Pass the version with /DAppVersion=x.y.z
#endif
#ifndef ExePath
  #define ExePath "..\target\release\angru.exe"
#endif

[Setup]
; The in-app updater uses this id too: keep UNINSTALL_KEY in src/update/install.rs in sync.
AppId={{6E0B6B0F-6C1B-4B0B-9C59-3F0D0B7A5E21}
AppName=angru
AppVersion={#AppVersion}
AppPublisher=aliyamakali
AppPublisherURL=https://github.com/aliyamakali/angru
AppSupportURL=https://github.com/aliyamakali/angru/issues
AppUpdatesURL=https://github.com/aliyamakali/angru/releases
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\angru
DisableDirPage=yes
DisableProgramGroupPage=yes
; Windows 10 21H2 and 22H2, and Windows 11.
MinVersion=10.0.19044
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
RestartApplications=no
LicenseFile=..\LICENSE
UninstallDisplayName=angru
UninstallDisplayIcon={app}\angru.exe
OutputDir=..\dist
OutputBaseFilename=angru-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "tr"; MessagesFile: "compiler:Languages\Turkish.isl"

[CustomMessages]
en.PinToTaskbar=angru is installed. One step is left: pin it to the taskbar.%n%n1. Open Start and type angru.%n2. Right-click angru and choose "Pin to taskbar".
tr.PinToTaskbar=angru kuruldu. Son bir adım kaldı: görev çubuğuna sabitleyin.%n%n1. Başlat'ı açıp angru yazın.%n2. angru'ya sağ tıklayıp "Görev çubuğuna sabitle" seçeneğini seçin.
en.DeleteData=Do you also want to delete your angru shortcuts and settings?%n%nChoose No to keep them for a later installation.
tr.DeleteData=angru kısayollarınız ve ayarlarınız da silinsin mi?%n%nDaha sonra yeniden kurarsanız kullanmak için Hayır'ı seçin.

[Files]
; data\ is created by angru itself next to the exe and is never part of the installer.
Source: "{#ExePath}"; DestDir: "{app}"; DestName: "angru.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

; Pictures for the last page, one per language in [Languages]. Drawn at 100% and 200% scaling.
Source: "pin-*.png"; Flags: dontcopy

[Icons]
Name: "{userprograms}\angru"; Filename: "{app}\angru.exe"; WorkingDir: "{app}"; AppUserModelID: "angru.group.main"

[Run]
Filename: "{app}\angru.exe"; Description: "{cm:LaunchProgram,angru}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Files the in-app updater may leave behind.
Type: files; Name: "{app}\angru-update-*.tmp"
Type: files; Name: "{app}\angru-old-*.tmp"

[Code]
var
  PinImage: TBitmapImage;

{ Windows does not let a program pin itself to the taskbar, so the last page shows how to do it. }
procedure InitializeWizard;
var
  FileName: String;
begin
  FileName := 'pin-' + ActiveLanguage + '-100.png';
  if ScaleX(100) > 100 then
    FileName := 'pin-' + ActiveLanguage + '-200.png';
  ExtractTemporaryFile(FileName);

  PinImage := TBitmapImage.Create(WizardForm);
  PinImage.Parent := WizardForm.FinishedPage;
  PinImage.SetBounds(ScaleX(40), ScaleY(136), ScaleX(417), ScaleY(140));
  PinImage.Stretch := True;
  PinImage.PngImage.LoadFromFile(ExpandConstant('{tmp}\') + FileName);
  WizardForm.WizardBitmapImage2.Visible := False;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID <> wpFinished then
    Exit;
  WizardForm.FinishedHeadingLabel.SetBounds(ScaleX(40), ScaleY(12), ScaleX(417), ScaleY(28));
  WizardForm.FinishedLabel.SetBounds(ScaleX(40), ScaleY(44), ScaleX(417), ScaleY(88));
  WizardForm.FinishedLabel.Caption := CustomMessage('PinToTaskbar');
  WizardForm.RunList.SetBounds(ScaleX(40), ScaleY(284), ScaleX(417), ScaleY(26));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  DataDir: String;
begin
  if CurUninstallStep <> usPostUninstall then
    Exit;
  DataDir := ExpandConstant('{app}\data');
  { A silent uninstall and the default button both keep the user's data. }
  if DirExists(DataDir) and not UninstallSilent then
    if MsgBox(CustomMessage('DeleteData'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
    begin
      DelTree(DataDir, True, True, True);
      RemoveDir(ExpandConstant('{app}'));
    end;
end;
