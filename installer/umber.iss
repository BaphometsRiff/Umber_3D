; Inno Setup script for the Umber Windows installer.
; Build it with installer\build.ps1, which compiles Umber in release mode,
; prepares the wizard images and passes the version in.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceDir
  #define SourceDir "..\target\release"
#endif
#ifndef WizardImages
  #define WizardImages "..\target\installer\wizard-100.bmp"
#endif
#ifndef WizardSmallImages
  #define WizardSmallImages "..\target\installer\wizard-small-100.bmp"
#endif

[Setup]
; Never change AppId: Windows uses it to recognise upgrades of the same app.
AppId={{C6FD2965-8BC5-426B-B5C2-87ABFDB9803F}
AppName=Umber
AppVersion={#AppVersion}
AppVerName=Umber {#AppVersion}
AppPublisher=The Umber contributors
AppPublisherURL=https://github.com/BaphometsRiff/Umber_3D
AppSupportURL=https://github.com/BaphometsRiff/Umber_3D/issues
AppUpdatesURL=https://github.com/BaphometsRiff/Umber_3D/releases
; Installs for the current user (no admin rights needed); the user can choose
; "all users" in the wizard instead.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\Umber
DefaultGroupName=Umber
DisableProgramGroupPage=yes
LicenseFile=..\LICENSE
OutputDir=..\dist
OutputBaseFilename=Umber-Setup-{#AppVersion}
SetupIconFile=..\apps\umber\assets\icon.ico
UninstallDisplayIcon={app}\umber.exe
UninstallDisplayName=Umber
WizardStyle=modern
WizardImageFile={#WizardImages}
WizardSmallImageFile={#WizardSmallImages}
Compression=lzma2/max
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
ChangesAssociations=yes
CloseApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "associate"; Description: "Open .umber project files with Umber"; GroupDescription: "File types:"

[Files]
Source: "{#SourceDir}\umber.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Umber"; Filename: "{app}\umber.exe"; Comment: "Free, open-source 3D texturing"
Name: "{autodesktop}\Umber"; Filename: "{app}\umber.exe"; Tasks: desktopicon

[Registry]
; .umber project files (HKA = the current user, or all users for an all-users install).
Root: HKA; Subkey: "Software\Classes\.umber"; ValueType: string; ValueName: ""; ValueData: "Umber.Project"; Flags: uninsdeletevalue; Tasks: associate
Root: HKA; Subkey: "Software\Classes\Umber.Project"; ValueType: string; ValueName: ""; ValueData: "Umber Project"; Flags: uninsdeletekey; Tasks: associate
Root: HKA; Subkey: "Software\Classes\Umber.Project\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\umber.exe,0"; Tasks: associate
Root: HKA; Subkey: "Software\Classes\Umber.Project\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\umber.exe"" ""%1"""; Tasks: associate
; Lets Windows offer Umber in "Open with" for meshes and projects.
Root: HKA; Subkey: "Software\Classes\Applications\umber.exe\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\umber.exe"" ""%1"""; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\umber.exe\SupportedTypes"; ValueType: string; ValueName: ".umber"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\umber.exe\SupportedTypes"; ValueType: string; ValueName: ".glb"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\umber.exe\SupportedTypes"; ValueType: string; ValueName: ".gltf"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\umber.exe\SupportedTypes"; ValueType: string; ValueName: ".fbx"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\umber.exe\SupportedTypes"; ValueType: string; ValueName: ".obj"; ValueData: ""

[Run]
Filename: "{app}\umber.exe"; Description: "{cm:LaunchProgram,Umber}"; Flags: nowait postinstall skipifsilent

; Settings, the library list and thumbnails (in AppData) are kept on uninstall,
; so reinstalling or upgrading keeps them.
