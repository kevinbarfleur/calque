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
VersionInfoDescription=Installer Calque
OutputBaseFilename=Installer-Calque-{#Version}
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
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"

[Messages]
SetupWindowTitle=Installer Calque
WizardSelectDir=Où installer Calque ?
SelectDirDesc=N'importe où : ton agent saura le retrouver.
SelectDirLabel3=Il s'installe pour toi seulement, dans ce dossier.
SelectDirBrowseLabel=Pour un autre dossier, clique sur Parcourir.
DiskSpaceMBLabel=Il lui faut [mb] Mo.
; Celle-ci ne se montre que pour une nouvelle version : il n'y a pas de dossier à choisir.
WizardReady=Une nouvelle version de Calque
ReadyLabel1=Elle prend la place de l'ancienne, dans le même dossier.
ReadyLabel2b=Tes livrables, tes notes et tes réglages ne bougent pas. Si Calque est ouvert, il se ferme d'abord.
WizardPreparing=Un instant
PreparingDesc=Si Calque est ouvert, il se ferme.
WizardInstalling=Un instant
InstallingLabel=Calque se met en place.
FinishedHeadingLabel=Calque est installé
FinishedLabelNoIcons=Ouvre-le : il te donne un message à coller à ton agent, dans ton projet. L'agent fait le reste.
FinishedLabel=Ouvre-le : il te donne un message à coller à ton agent, dans ton projet. L'agent fait le reste.
ClickFinish=
ExitSetupTitle=Arrêter
ExitSetupMessage=Calque n'est pas encore installé. Arrêter quand même ?
UninstallAppTitle=Enlever Calque
UninstallAppFullTitle=Enlever Calque
UninstallStatusLabel=Calque s'en va de cet ordinateur.
ConfirmUninstall=Enlever Calque de cet ordinateur ?%n%nTes livrables, tes notes et tes réglages restent où ils sont.
UninstalledAll=Calque est enlevé. Tes livrables, tes notes et tes réglages sont restés où ils étaient.

[Files]
Source: "{#Programme}\Calque.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Programme}\LISEZ-MOI.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Programme}\LICENCES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Calque"; Filename: "{app}\Calque.exe"
Name: "{userdesktop}\Calque"; Filename: "{app}\Calque.exe"; Check: SurLeBureau

[Run]
Filename: "{app}\Calque.exe"; Description: "Ouvrir Calque"; Flags: nowait postinstall skipifsilent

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
  Raccourci.Caption := 'Mettre aussi un raccourci sur le Bureau';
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
    WizardForm.FinishedHeadingLabel.Caption := 'Calque est à jour';
    WizardForm.FinishedLabel.Caption := 'Tes livrables, tes notes et tes réglages sont là où tu les as laissés.';
  end;
end;

{ Une nouvelle version ne montre pas cette page, et une installation sans fenêtre non plus : rien n'est
  alors ajouté au Bureau. Un raccourci déjà là mène toujours au bon endroit. }
function SurLeBureau(): Boolean;
begin
  Result := not NouvelleVersion() and not WizardSilent() and Raccourci.Checked;
end;
