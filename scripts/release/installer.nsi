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
!include "LogicLib.nsh"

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
LangString OPEN_MENU ${LANG_ENGLISH} "Close the keyrx menu, then choose Retry. If the menu stays open, choose Quit keyrx from it."
LangString OPEN_MENU ${LANG_JAPANESE} "「K」のメニューを閉じてから「再試行」を選んでください。閉じないときは、メニューの「keyrx を終了」を選んでください。"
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

; An older uninstaller may delete files even if the tray failed to exit.
; Ask Windows to dismiss its open menu first (WM_CANCELMODE), then check
; the result of --quit before letting either uninstaller remove any files.
!macro StopTray
  IfFileExists "$INSTDIR\keyrx-tray.exe" 0 no_sign
    check_menu:
    FindWindow $0 "keyrx-tray"
    StrCmp $0 0 closed_menu
      SendMessage $0 0x001F 0 0 /TIMEOUT=1500
      ; The older raised tray can receive --quit but not WM_CANCELMODE.
      ; Its open menu can swallow the exit and leave just a dead icon.
      ; Read its GUI thread flags before asking it to stop the service.
      System::Call 'user32::GetWindowThreadProcessId(p r0, p 0) i.r1'
      StrCmp $1 0 closed_menu
      ; GUITHREADINFO is two DWORDs, six handles and a RECT.
      IntOp $2 ${NSIS_PTR_SIZE} * 6
      IntOp $2 $2 + 24
      System::Alloc $2
      Pop $3
      StrCmp $3 0 still_running
      System::Call '*$3(i r2)'
      System::Call 'user32::GetGUIThreadInfo(i r1, p r3) i.r4'
      System::Call '*$3(i, i .r5)'
      System::Free $3
      StrCmp $4 0 still_running
      IntOp $5 $5 & 0x14 ; GUI_INMENUMODE or GUI_POPUPMENUMODE
      StrCmp $5 0 closed_menu
      MessageBox MB_ICONEXCLAMATION|MB_RETRYCANCEL "$(OPEN_MENU)" /SD IDCANCEL IDRETRY check_menu
      SetErrorLevel 2
      Abort
    closed_menu:
    ClearErrors
    ExecWait '"$INSTDIR\keyrx-tray.exe" --quit' $0
    IfErrors still_running
    StrCmp $0 0 no_sign
    still_running:
      MessageBox MB_ICONSTOP "$(STAYS)" /SD IDOK
      SetErrorLevel 2
      Abort
  no_sign:
!macroend

; Do not begin removal while one of the installed programs is still in
; use. OPEN_EXISTING with write access and no sharing neither creates nor
; truncates the file. The reader and the watchdog use the same programs.
!macro CheckProgram name
  ${If} ${FileExists} "$INSTDIR\${name}"
    System::Call 'kernel32::CreateFileW(w "$INSTDIR\${name}", i 0x40000000, i 0, p 0, i 3, i 0, p 0) p.r1'
    StrCmp $1 -1 waiting
    System::Call 'kernel32::CloseHandle(p r1)'
  ${EndIf}
!macroend

!macro WaitForPrograms
  StrCpy $2 10
  check_again:
    !insertmacro CheckProgram "keyrx-tray.exe"
    !insertmacro CheckProgram "keyrx-background.exe"
    !insertmacro CheckProgram "keyrx.exe"
    !insertmacro CheckProgram "keyrx-lab.exe"
    Goto ready
  waiting:
    IntOp $2 $2 - 1
    IntCmp $2 0 cannot_stop
    ; During startup --quit can precede creation of the service's pipe.
    Sleep 300
    IfFileExists "$INSTDIR\keyrx.exe" 0 check_again
    nsExec::Exec /TIMEOUT=1500 '"$INSTDIR\keyrx.exe" stop'
    Pop $0
    Goto check_again
  cannot_stop:
    MessageBox MB_ICONSTOP "$(STAYS)" /SD IDOK
    SetErrorLevel 2
    Abort
  ready:
    ClearErrors
!macroend

Section "keyrx"
  ; An older version removes itself first, so none of its files stay behind.
  StrCpy $Update ""
  IfFileExists "$INSTDIR\uninstall.exe" 0 fresh
    StrCpy $Update "yes"
    !insertmacro StopTray
    !insertmacro WaitForPrograms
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
  !insertmacro StopTray
  !insertmacro WaitForPrograms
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
