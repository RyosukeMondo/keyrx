; keyrx for Windows: installs for the signed-in user only, without
; administrator rights. Settings (in %APPDATA%) are never changed or deleted. The
; uninstaller deletes the files listed in remove-files.nsh, its shortcuts and
; nothing else.
;
; One double-click is enough: it installs, starts keyrx-tray.exe, which shows a
; sign beside the clock and asks what has to be asked, and starts it at every
; sign-in. With /NOSTART nothing is started. Without keyrx-tray.exe in the payload
; only the files are installed.
;
; -DPROFILE=FILE puts a settings file in, if the user has none yet.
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
!define SHORTCUT "$SMPROGRAMS\${APP}.lnk"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP}"

Name "${APP} ${VERSION}"
OutFile "${OUTFILE}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\${APP}"
SetCompressor /SOLID lzma
SetDateSave off
AutoCloseWindow true
ShowInstDetails nevershow
ShowUninstDetails nevershow
!ifdef SIGN_UNINSTALLER
  !uninstfinalize '${SIGN_UNINSTALLER} "%1"'
!endif

VIProductVersion "${NUMERIC}"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${APP} installer"
VIAddVersionKey "LegalCopyright" "keyrx contributors, AGPL-3.0-or-later"

!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Japanese"

LangString STAYS ${LANG_ENGLISH} "The installed keyrx could not be removed. Close keyrx and try again."
LangString STAYS ${LANG_JAPANESE} "前の keyrx を外せませんでした。keyrx を終了してから、もう一度実行してください。"
LangString IN_USE ${LANG_ENGLISH} "Some files are in use. Close keyrx and uninstall again."
LangString IN_USE ${LANG_JAPANESE} "使用中のファイルがあります。keyrx を終了してから、もう一度実行してください。"
LangString RAISED ${LANG_ENGLISH} "The copy of keyrx in Program Files could not be removed, because Windows did not get your permission. Uninstall again and allow it."
LangString RAISED ${LANG_JAPANESE} "許可がなかったので、Program Files の keyrx を外せませんでした。もう一度実行して、許可してください。"

Var Update

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "keyrx needs 64-bit Windows." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Section "keyrx"
  ; An older version removes itself first, so none of its files stay behind.
  StrCpy $Update ""
  IfFileExists "$INSTDIR\uninstall.exe" 0 fresh
    StrCpy $Update "yes"
    ExecWait '"$INSTDIR\uninstall.exe" /S /UPDATE _?=$INSTDIR' $0
    StrCmp $0 0 fresh
    MessageBox MB_ICONSTOP "$(STAYS)" /SD IDOK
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
  !ifdef PROFILE
    IfFileExists "$APPDATA\keyrx-next\profiles\*.toml" settled
    IfFileExists "$APPDATA\keyrx-next\profiles\*.rhai" settled
      SetOutPath "$APPDATA\keyrx-next\profiles"
      File "${PROFILE}"
      SetOutPath "$INSTDIR"
    settled:
  !endif
  IfFileExists "$INSTDIR\keyrx-tray.exe" 0 done
    CreateShortcut "${SHORTCUT}" "$INSTDIR\keyrx-tray.exe"
    ; An update leaves it as the user wants it.
    StrCmp $Update "" 0 begin
      nsExec::Exec '"$INSTDIR\keyrx.exe" autostart on'
      Pop $0
    begin:
    ${GetParameters} $1
    ClearErrors
    ${GetOptions} $1 "/NOSTART" $0
    IfErrors 0 done
      Exec '"$INSTDIR\keyrx-tray.exe"'
  done:
SectionEnd

Section "Uninstall"
  ; The service gives the plain keyboard back and ends. Neither the start at
  ; sign-in nor what the service remembers is a setting of the user: both go.
  ; An update keeps them.
  IfFileExists "$INSTDIR\keyrx-tray.exe" 0 no_sign
    ExecWait '"$INSTDIR\keyrx-tray.exe" --quit' $0
  no_sign:
  IfFileExists "$INSTDIR\keyrx.exe" 0 stopped
    nsExec::Exec '"$INSTDIR\keyrx.exe" stop'
    Pop $0
    ; Crashes of this version say nothing about the next one.
    Delete "$LOCALAPPDATA\keyrx-next\crashes"
    ${GetParameters} $1
    ClearErrors
    ${GetOptions} $1 "/UPDATE" $0
    IfErrors 0 stopped
      nsExec::Exec '"$INSTDIR\keyrx.exe" autostart off'
      Pop $0
      ; A copy with the rights of an administrator goes, too: Windows asks.
      IfFileExists "$INSTDIR\keyrx-tray.exe" 0 lowered
        ExecWait '"$INSTDIR\keyrx-tray.exe" --lower' $0
        StrCmp $0 0 lowered
        MessageBox MB_ICONSTOP "$(RAISED)" /SD IDOK
        SetErrorLevel 2
        Abort
      lowered:
      Delete "${SHORTCUT}"
      RMDir /r "$LOCALAPPDATA\keyrx-next"
  stopped:
  ClearErrors
  !include "remove-files.nsh"
  IfErrors 0 removed
    MessageBox MB_ICONSTOP "$(IN_USE)" /SD IDOK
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
