; The Windows installer. Build it from the root of the repository, after the app:
;   makensis -DVERSION=0.1.0 packaging/windows/castiel.nsi
; It installs for the current user only, so neither installing nor updating needs an
; administrator. `/S` installs without any windows, and `/RELAUNCH` starts the app after
; that. The updater uses both.

Unicode true
!include MUI2.nsh
!include LogicLib.nsh
!include WinVer.nsh
!include FileFunc.nsh

!ifndef VERSION
  !error "Pass the version, for example -DVERSION=0.1.0"
!endif
; Paths are relative to the root of the repository.
!cd "../.."

!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Castiel"
; The first version of Windows 11.
!define MIN_BUILD 22000

Name "Castiel"
OutFile "target\castiel-${VERSION}-windows-x64-setup.exe"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Castiel"
InstallDirRegKey HKCU "${UNINSTALL_KEY}" "InstallLocation"
SetCompressor /SOLID lzma

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Castiel"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "Castiel installer"
VIAddVersionKey "LegalCopyright" "MIT License"

!define MUI_ICON "assets\icons\logo.ico"
!define MUI_UNICON "assets\icons\logo.ico"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\castiel.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; Windows locks a program that is running, so wait until Castiel is closed.
!macro WAIT_UNTIL_CLOSED
  StrCpy $1 0
  ${Do}
    ${IfNot} ${FileExists} "$INSTDIR\castiel.exe"
      ${ExitDo}
    ${EndIf}
    ClearErrors
    FileOpen $0 "$INSTDIR\castiel.exe" a
    ${IfNot} ${Errors}
      FileClose $0
      ${ExitDo}
    ${EndIf}
    ${If} ${Silent}
      ; An updater may still be closing the app. Give up after 30 seconds.
      IntOp $1 $1 + 1
      ${If} $1 > 60
        SetErrorLevel 2
        Quit
      ${EndIf}
      Sleep 500
    ${ElseIf} ${Cmd} `MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Castiel is running. Right-click its icon in the hidden icons of the taskbar and choose Quit, then try again." IDCANCEL`
      Quit
    ${EndIf}
  ${Loop}
!macroend

Function .onInit
  ${IfNot} ${AtLeastBuild} ${MIN_BUILD}
    MessageBox MB_OK|MB_ICONSTOP "Castiel needs Windows 11." /SD IDOK
    SetErrorLevel 3
    Quit
  ${EndIf}
FunctionEnd

Section
  !insertmacro WAIT_UNTIL_CLOSED
  SetOutPath $INSTDIR
  File "target\release\castiel.exe"
  File /oname=LICENSE.txt "LICENSE"
  File /oname=FONT-LICENSES.txt "assets\fonts\open\OFL.txt"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Castiel.lnk" "$INSTDIR\castiel.exe"

  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "Castiel"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\castiel.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "Arik Ahnaf"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "URLInfoAbout" "https://github.com/Arik-Ahnaf/Castiel"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" $0
SectionEnd

Function .onInstSuccess
  ${If} ${Silent}
    ${GetParameters} $0
    ClearErrors
    ${GetOptions} $0 "/RELAUNCH" $1
    ${IfNot} ${Errors}
      Exec '"$INSTDIR\castiel.exe"'
    ${EndIf}
  ${EndIf}
FunctionEnd

Section Uninstall
  !insertmacro WAIT_UNTIL_CLOSED
  Delete "$INSTDIR\castiel.exe"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\FONT-LICENSES.txt"
  Delete "$INSTDIR\uninstall.exe"
  ; The app saves its settings here. Updates never touch them, and silent uninstalls keep them.
  ${If} ${FileExists} "$INSTDIR\castiel-settings.json"
  ${AndIf} ${Cmd} `MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Delete your Castiel settings too?" /SD IDNO IDYES`
    Delete "$INSTDIR\castiel-settings.json"
  ${EndIf}
  ; Only removes the folder if it is empty.
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Castiel.lnk"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
