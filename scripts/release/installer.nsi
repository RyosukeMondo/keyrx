; keyrx for Windows: installs for the signed-in user only, without
; administrator rights. Settings (in %APPDATA%) are never touched. The
; uninstaller deletes the files listed in remove-files.nsh and nothing else.
;
; The program for every day (next/os-windows) is not there yet: its line in
; ./products puts its file into the payload and so into this installer. How it
; is started and stopped (autostart, a running copy at upgrade) goes into the
; two places marked PROGRAM below. Nothing is assumed about it.
;
; A driver (rules per keyboard may need a signed one) cannot be installed from
; here, because this installer never has administrator rights. It would be its
; own elevated installer, offered as one more Section of this file.
;
; Built by package.sh: makensis -DVERSION= -DNUMERIC= -DOUTFILE= installer.nsi
Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!include "FileFunc.nsh"

!define APP "keyrx"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP}"

Name "${APP} ${VERSION}"
OutFile "${OUTFILE}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\${APP}"
SetCompressor /SOLID lzma
SetDateSave off
!ifdef SIGN_UNINSTALLER
  !uninstfinalize '${SIGN_UNINSTALLER} "%1"'
!endif

VIProductVersion "${NUMERIC}"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${APP} installer"
VIAddVersionKey "LegalCopyright" "keyrx contributors, AGPL-3.0-or-later"

!insertmacro MUI_PAGE_LICENSE "payload\LICENSE"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "keyrx needs 64-bit Windows." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Section "keyrx"
  ; An older version removes itself first, so none of its files stay behind.
  IfFileExists "$INSTDIR\uninstall.exe" 0 fresh
    ExecWait '"$INSTDIR\uninstall.exe" /S /UPDATE _?=$INSTDIR' $0
    StrCmp $0 0 fresh
    MessageBox MB_ICONSTOP "The installed keyrx could not be removed. Close keyrx and try again." /SD IDOK
    Abort
  fresh:
  !include "install-files.nsh"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "keyrx contributors"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  ; PROGRAM: what the everyday program needs after its files are there.
SectionEnd

Section "Uninstall"
  ; The service gives the plain keyboard back and ends. Neither the start at
  ; sign-in nor what the service remembers is a setting of the user: both go.
  ; An update keeps them.
  IfFileExists "$INSTDIR\keyrx.exe" 0 stopped
    nsExec::Exec '"$INSTDIR\keyrx.exe" stop'
    Pop $0
    ${GetParameters} $1
    ClearErrors
    ${GetOptions} $1 "/UPDATE" $0
    IfErrors 0 stopped
      nsExec::Exec '"$INSTDIR\keyrx.exe" autostart off'
      Pop $0
      RMDir /r "$LOCALAPPDATA\keyrx-next"
  stopped:
  ClearErrors
  !include "remove-files.nsh"
  IfErrors 0 removed
    MessageBox MB_ICONSTOP "Some files are in use. Close keyrx and uninstall again." /SD IDOK
    SetErrorLevel 2
    Abort
  removed:
  ; This is a copy of uninstall.exe, which may still be about to end, and Windows
  ; deletes no program that runs. An update runs in its place and replaces it.
  ${GetParameters} $1
  ClearErrors
  ${GetOptions} $1 "/UPDATE" $0
  IfErrors 0 gone
  StrCpy $2 100
  again:
    ClearErrors
    Delete "$INSTDIR\uninstall.exe"
    IfErrors 0 gone
    Sleep 100
    IntOp $2 $2 - 1
    IntCmp $2 0 gone gone again
  gone:
  ; Only if empty: what the user put there stays.
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
