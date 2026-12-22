; Barley's Windows setup (NSIS 3), made by tools/release-windows.sh:
;   makensis -DVERSION=1.1 -DVIVERSION=1.1.0.55 -DSRC=dir -DOUTFILE=setup.exe barley.nsi
; SRC holds barley.exe and licenses\.
;
; It installs for the current user only, with no administrator rights:
; %LOCALAPPDATA%\Programs\Barley, a Start menu entry, and an entry in
; Settings > Apps for uninstalling. The library and notes are in
; %LOCALAPPDATA%\Barley; uninstalling leaves them.
;
; Barley's own updater runs it with /UPDATE (update.rs): the welcome page is
; skipped, and it waits for Barley to close.

Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"

!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Barley"

Name "Barley"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\Barley"
InstallDirRegKey HKCU "Software\Barley" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "Barley ${VERSION}"
ManifestDPIAware true

VIProductVersion "${VIVERSION}"
VIFileVersion "${VIVERSION}"
VIAddVersionKey "ProductName" "Barley"
VIAddVersionKey "FileDescription" "Barley setup"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "CompanyName" "Barley project"
VIAddVersionKey "LegalCopyright" "MIT OR Apache-2.0"

!define MUI_ICON "barley.ico"
!define MUI_UNICON "barley.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TEXT "This installs Barley ${VERSION}, a free and open-source Bible study app, for you on this computer.$\r$\n$\r$\nIf Barley is open, close it first.$\r$\n$\r$\nYour library and notes are kept in your own folder and stay when Barley is updated or uninstalled."
!define MUI_FINISHPAGE_RUN "$INSTDIR\barley.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Start Barley"
!define MUI_UNCONFIRMPAGE_TEXT_TOP "Barley will be removed from this computer. Your library and notes in $LOCALAPPDATA\Barley stay; delete that folder yourself if you want them gone too."

!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipWhenUpdating
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function SkipWhenUpdating
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/UPDATE" $R1
  IfErrors +2
  Abort
FunctionEnd

; Barley can't be replaced while it runs: wait up to 15 seconds for it to
; close (the updater closes it), then ask.
Function WaitForBarley
  StrCpy $R2 0
  check:
    IfFileExists "$INSTDIR\barley.exe" 0 done
    ClearErrors
    FileOpen $R3 "$INSTDIR\barley.exe" a
    IfErrors busy
    FileClose $R3
    Goto done
  busy:
    IntOp $R2 $R2 + 1
    IntCmp $R2 30 ask
    Sleep 500
    Goto check
  ask:
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Barley is still open. Close it, then press Retry." IDRETRY retry
    Abort
  retry:
    StrCpy $R2 0
    Goto check
  done:
FunctionEnd

Section "Barley"
  Call WaitForBarley
  SetOutPath "$INSTDIR"
  File "${SRC}\barley.exe"
  SetOutPath "$INSTDIR\licenses"
  File /r "${SRC}\licenses\*.*"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Barley.lnk" "$INSTDIR\barley.exe"

  WriteRegStr HKCU "Software\Barley" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "Barley"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "Barley project"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\barley.exe"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "URLInfoAbout" "https://github.com/Barley-Bible/Barley"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINST_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINST_KEY}" "EstimatedSize" "$0"
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\barley.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir /r "$INSTDIR\licenses"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Barley.lnk"
  DeleteRegKey HKCU "${UNINST_KEY}"
  DeleteRegKey HKCU "Software\Barley"
SectionEnd
