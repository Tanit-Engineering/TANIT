; Inno Setup script for the TANIT .exe installer (Inno Setup 6.3+, which can target Arm64).
; Built by packaging/windows/installer-exe.ps1:
;   ISCC.exe /DARCH_X64 | /DARCH_X86 | /DARCH_ARM64  tanit.iss
; Everything else comes from the environment (ISPP cannot take a path or a string on its command
; line reliably): TANIT_VERSION (display), TANIT_NUMERIC_VERSION (file version), TANIT_STAGE (the
; staged exes), TANIT_OUT_DIR, TANIT_OUT_NAME (installer file stem).
#if !defined(ARCH_X64) && !defined(ARCH_X86) && !defined(ARCH_ARM64)
  #error define ARCH_X64, ARCH_X86 or ARCH_ARM64 on the command line
#endif
#define Stage GetEnv("TANIT_STAGE")
#define OutDir GetEnv("TANIT_OUT_DIR")
#define OutName GetEnv("TANIT_OUT_NAME")
#define Version GetEnv("TANIT_VERSION")
#define Numeric GetEnv("TANIT_NUMERIC_VERSION")
#if Version == ""
  #error TANIT_VERSION is not set
#endif
#if Numeric == ""
  #error TANIT_NUMERIC_VERSION is not set
#endif

[Setup]
; Never change AppId: it is how a newer setup finds and replaces an earlier install.
AppId={{B6E1F0C2-5D7A-4C3E-9A41-7F2D8E6B0A19}
AppName=TANIT
AppVersion={#Version}
AppVerName=TANIT {#Version}
VersionInfoVersion={#Numeric}.0
AppPublisher=TANIT Engineering
AppPublisherURL=https://github.com/Tanit-Engineering/TANIT
AppSupportURL=https://github.com/Tanit-Engineering/TANIT/issues
AppUpdatesURL=https://github.com/Tanit-Engineering/TANIT/releases
DefaultDirName={autopf}\TANIT
DefaultGroupName=TANIT
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\tanit.exe
SetupIconFile=..\..\assets\icons\app\windows\exports\tanit.ico
LicenseFile=..\..\LICENSE-MIT
OutputDir={#OutDir}
OutputBaseFilename={#OutName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=commandline dialog
ChangesEnvironment=yes
ChangesAssociations=no
#ifdef ARCH_X64
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif
#ifdef ARCH_ARM64
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#endif

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; Flags: unchecked
Name: "addtopath"; Description: "Add &tanit-cli to PATH"; Flags: unchecked

[Files]
Source: "{#Stage}\tanit.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Stage}\tanit-cli.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Stage}\icons\*"; DestDir: "{app}\icons"; Flags: ignoreversion recursesubdirs
Source: "{#Stage}\LICENSE-MIT"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Stage}\LICENSE-APACHE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Stage}\NOTICE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Stage}\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\TANIT"; Filename: "{app}\tanit.exe"
Name: "{autodesktop}\TANIT"; Filename: "{app}\tanit.exe"; Tasks: desktopicon

[Registry]
; The machine-wide PATH when installed for everyone, the user's own when installed "just for me".
Root: HKA; Subkey: "{code:EnvKey}"; ValueType: expandsz; ValueName: "Path"; ValueData: "{olddata};{app}"; Tasks: addtopath; Check: NeedsAddPath(ExpandConstant('{app}'))

[Run]
Filename: "{app}\tanit.exe"; Description: "Launch TANIT"; Flags: nowait postinstall skipifsilent

[Code]
function EnvKey(Param: String): String;
begin
  if IsAdminInstallMode then Result := 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
  else Result := 'Environment';
end;

function NeedsAddPath(Dir: String): Boolean;
var
  Paths: String;
begin
  if not RegQueryStringValue(HKA, EnvKey(''), 'Path', Paths) then Paths := '';
  Result := Pos(';' + Lowercase(Dir) + ';', ';' + Lowercase(Paths) + ';') = 0;
end;
