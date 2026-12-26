[Setup]
AppId=SortCore
AppName=SortCore
AppVersion=0.1.0
DefaultDirName={localappdata}\Programs\SortCore
DefaultGroupName=SortCore
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=SortCore-Setup
Compression=lzma2
SolidCompression=yes
UninstallDisplayIcon={app}\SortCore.exe

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked
Name: "startup"; Description: "Start SortCore with Windows"; Flags: unchecked

[Files]
Source: "..\dist\SortCore.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\SortCore"; Filename: "{app}\SortCore.exe"
Name: "{userdesktop}\SortCore"; Filename: "{app}\SortCore.exe"; Tasks: desktopicon
Name: "{userstartup}\SortCore"; Filename: "{app}\SortCore.exe"; Tasks: startup

[Run]
Filename: "{app}\SortCore.exe"; Description: "Launch SortCore"; Flags: nowait postinstall skipifsilent
