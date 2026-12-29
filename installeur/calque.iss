; L'installeur de Calque : un seul fichier, pour une seule personne, sans droits d'administrateur.
;
;   ISCC.exe /DProgramme=<dossier de Calque.exe> /O<dossier où le poser> installeur\calque.iss
;
; Il pose le programme où l'on veut, puis écrit où il est : un agent le trouve ensuite sans chercher. Les
; livrables, les notes et les réglages sont ailleurs. Ni une nouvelle version, ni l'enlever n'y touchent.
; Fait avec Inno Setup 6.7, déjà là sur la machine de GitHub (.github/workflows/windows.yml).

#ifndef Programme
  #error Il faut dire où est Calque.exe : /DProgramme=<dossier>
#endif
; Le numéro que porte le programme, sans son dernier zéro.
#define Entier GetVersionNumbersString(Programme + "\Calque.exe")
#define Version Copy(Entier, 1, RPos(".", Entier) - 1)

[Setup]
; Ce numéro ne change jamais : c'est à lui qu'une nouvelle version reconnaît l'ancienne.
AppId={{BCDB0914-F7DB-4898-B896-7A91A52998FF}
AppName=Calque
AppVersion={#Version}
VersionInfoVersion={#Version}
VersionInfoDescription=Calque Setup
OutputBaseFilename=Calque-Setup-{#Version}
DefaultDirName={localappdata}\Programs\Calque
DirExistsWarning=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
; Le code, plus bas, ferme Calque lui-même : la note commencée est ainsi gardée.
CloseApplications=no
Compression=lzma2/ultra64
SolidCompression=yes
UninstallDisplayName=Calque
UninstallDisplayIcon={app}\Calque.exe
; Une page pour choisir le dossier, puis c'est fait. Une nouvelle version garde le dossier de l'ancienne.
DisableProgramGroupPage=yes
DisableReadyPage=yes
WizardStyle=modern dark hidebevels
WizardBackImageFile=images\paysage.png
WizardImageFile=images\fin.png
WizardSmallImageFile=images\icone.png
SetupIconFile=images\installeur.ico

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"

[Messages]
SetupWindowTitle=Install Calque
WizardSelectDir=Where should Calque go?
SelectDirDesc=Anywhere: your agent will find it.
SelectDirLabel3=It installs for you only, in this folder.
SelectDirBrowseLabel=For another folder, click Browse.
DiskSpaceMBLabel=It needs [mb] MB.
; Celle-ci ne se montre que pour une nouvelle version : il n'y a pas de dossier à choisir.
WizardReady=A new version of Calque
ReadyLabel1=It takes the place of the old one, in the same folder.
ReadyLabel2b=Your deliverables, your notes and your settings do not move. If Calque is open, it closes first.
WizardPreparing=One moment
PreparingDesc=If Calque is open, it closes.
WizardInstalling=One moment
InstallingLabel=Calque is being put in place.
FinishedHeadingLabel=Calque is installed
FinishedLabelNoIcons=Open it: it gives you a message to paste to your agent, in your project. The agent does the rest.
FinishedLabel=Open it: it gives you a message to paste to your agent, in your project. The agent does the rest.
ClickFinish=
ExitSetupTitle=Stop
ExitSetupMessage=Calque is not installed yet. Stop anyway?
UninstallAppTitle=Remove Calque
UninstallAppFullTitle=Remove Calque
UninstallStatusLabel=Calque is leaving this computer.
ConfirmUninstall=Remove Calque from this computer?%n%nYour deliverables, your notes and your settings stay where they are.
UninstalledAll=Calque is removed. Your deliverables, your notes and your settings stayed where they were.

[Files]
Source: "{#Programme}\Calque.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Programme}\README.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Programme}\LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion

; Leurs noms d'avant la 1.3.
[InstallDelete]
Type: files; Name: "{app}\LISEZ-MOI.txt"
Type: files; Name: "{app}\LICENCES.txt"

[Icons]
Name: "{userprograms}\Calque"; Filename: "{app}\Calque.exe"
Name: "{userdesktop}\Calque"; Filename: "{app}\Calque.exe"; Check: SurLeBureau

; Un lien vers Calque, suivi dans un navigateur, l'ouvre au bon endroit. Calque le récrit à chaque ouverture
; (`recevoir_les_liens`, dans systeme.rs).
[Registry]
Root: HKCU; Subkey: "Software\Classes\calque"; ValueType: string; ValueData: "URL:Calque"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\calque"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\calque\DefaultIcon"; ValueType: string; ValueData: """{app}\Calque.exe"",0"
Root: HKCU; Subkey: "Software\Classes\calque\shell\open\command"; ValueType: string; ValueData: """{app}\Calque.exe"" --ouvrir ""%1"""

[Run]
Filename: "{app}\Calque.exe"; Description: "Open Calque"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\Calque-avant.exe"
Type: files; Name: "{localappdata}\Calque\programme.txt"

[Code]
const
  WM_CLOSE = $0010;
  SYNCHRONIZE = $00100000;

var
  Raccourci: TNewCheckBox;
  { Le programme, et le nom que prend l'ancien le temps que le nouveau se pose. }
  Ici, Avant: String;

function GetWindowText(Fenetre: HWND; Texte: String; Taille: Integer): Integer;
external 'GetWindowTextW@user32.dll stdcall';
function GetWindowThreadProcessId(Fenetre: HWND; var Programme: DWORD): DWORD;
external 'GetWindowThreadProcessId@user32.dll stdcall';
function OpenProcess(Droits: DWORD; Herite: BOOL; Programme: DWORD): THandle;
external 'OpenProcess@kernel32.dll stdcall';
function WaitForSingleObject(Quoi: THandle; Patience: DWORD): DWORD;
external 'WaitForSingleObject@kernel32.dll stdcall';
function CloseHandle(Quoi: THandle): BOOL;
external 'CloseHandle@kernel32.dll stdcall';

{ Le dossier où Calque garde ses réglages, et où les agents lisent sa place. }
function Profil(): String;
begin
  Result := ExpandConstant('{localappdata}\Calque');
end;

{ La fenêtre du Calque ouvert, ou zéro. Il en écrit le numéro en s'ouvrant. }
function FenetreOuverte(): HWND;
var
  Numero: AnsiString;
  Titre: String;
begin
  Result := 0;
  if LoadStringFromFile(Profil() + '\fenetre.txt', Numero) then
  begin
    Result := StrToIntDef(Trim(String(Numero)), 0);
    SetLength(Titre, 32);
    SetLength(Titre, GetWindowText(Result, Titre, 32));
    if Titre <> 'Calque' then
      Result := 0;
  end;
end;

{ Ferme le Calque ouvert, comme le ferait sa croix : la note commencée est gardée. Lui laisse dix secondes. }
procedure Fermer();
var
  Fenetre: HWND;
  Numero: DWORD;
  Programme: THandle;
begin
  Fenetre := FenetreOuverte();
  if Fenetre = 0 then
    Exit;
  GetWindowThreadProcessId(Fenetre, Numero);
  Programme := OpenProcess(SYNCHRONIZE, False, Numero);
  PostMessage(Fenetre, WM_CLOSE, 0, 0);
  if Programme <> 0 then
  begin
    WaitForSingleObject(Programme, 10000);
    CloseHandle(Programme);
  end;
end;

{ L'ancien programme change de nom, et s'en va quand le nouveau est en place. S'il tourne encore malgré tout,
  Windows permet aussi ce changement de nom, et Calque effacera l'ancien à sa prochaine ouverture. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Fermer();
  Ici := ExpandConstant('{app}\Calque.exe');
  Avant := ExpandConstant('{app}\Calque-avant.exe');
  DeleteFile(Avant);
  RenameFile(Ici, Avant);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    DeleteFile(Avant);
    { Un agent lit ce fichier pour trouver Calque, avant même qu'on l'ait ouvert une fois. }
    ForceDirectories(Profil());
    SaveStringToFile(Profil() + '\programme.txt', Utf8Encode(Ici), False);
  end;
end;

{ Le nouveau n'a pas pu se poser : l'ancien reprend sa place. }
procedure DeinitializeSetup();
begin
  if (Ici <> '') and not FileExists(Ici) then
    RenameFile(Avant, Ici);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    Fermer();
end;

{ Le raccourci sur le Bureau se choisit sur la page du dossier : une page de moins. }
procedure InitializeWizard();
begin
  Raccourci := TNewCheckBox.Create(WizardForm);
  Raccourci.Parent := WizardForm.SelectDirPage;
  Raccourci.Caption := 'Also put a shortcut on the Desktop';
  Raccourci.Checked := True;
  Raccourci.Left := WizardForm.DirEdit.Left;
  Raccourci.Top := WizardForm.DirEdit.Top + WizardForm.DirEdit.Height + ScaleY(18);
  Raccourci.Width := WizardForm.SelectDirPage.Width - Raccourci.Left;
  Raccourci.Height := ScaleY(21);
end;

function NouvelleVersion(): Boolean;
begin
  Result := WizardForm.PrevAppDir <> '';
end;

procedure CurPageChanged(Page: Integer);
begin
  { Après cette page, il n'y a plus rien à choisir : son bouton le dit. }
  if Page = wpSelectDir then
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
  { Le message pour l'agent ne sert qu'une fois. }
  if (Page = wpFinished) and NouvelleVersion() then
  begin
    WizardForm.FinishedHeadingLabel.Caption := 'Calque is up to date';
    WizardForm.FinishedLabel.Caption := 'Your deliverables, your notes and your settings are where you left them.';
  end;
end;

{ Une nouvelle version ne montre pas cette page, et une installation sans fenêtre non plus : rien n'est
  alors ajouté au Bureau. Un raccourci déjà là mène toujours au bon endroit. }
function SurLeBureau(): Boolean;
begin
  Result := not NouvelleVersion() and not WizardSilent() and Raccourci.Checked;
end;
