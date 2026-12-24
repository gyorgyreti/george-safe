; Before 0.7.0 the app was called George Safe. Where it is already installed, the installer with the
; new name goes into the existing folder (otherwise a second copy would land next to the old one, and
; the old one would start with the computer), then takes over the entries and shortcuts of the old name.
; The names of the program files (george-safe.exe, george-safe-bridge.exe) and the data folder do not change.
!define GS_OLD_NAME "George Safe"
!define GS_OLD_UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${GS_OLD_NAME}"
!define GS_OLD_PRODUCTKEY "Software\${GS_OLD_NAME}\${GS_OLD_NAME}"

!macro GS_USE_OLD_INSTDIR
  Push $R8
  ReadRegStr $R8 HKCU "${GS_OLD_UNINSTKEY}" "InstallLocation"
  ${If} $R8 != ""
    StrCpy $R8 $R8 -1 1 ; without the quotation marks
    ${If} $R8 != $INSTDIR
    ${AndIf} ${FileExists} "$R8\${MAINBINARYNAME}.exe"
      Push $INSTDIR
      StrCpy $INSTDIR $R8
      SetOutPath $INSTDIR
      Pop $R8
      RMDir "$R8" ; the folder the installer has just created, only if it is empty
    ${EndIf}
  ${EndIf}
  Pop $R8
!macroend

; Renames the shortcut with the old name, if it really points to this program.
!macro GS_RENAME_SHORTCUT folder
  ${If} ${FileExists} "${folder}\${GS_OLD_NAME}.lnk"
    !insertmacro IsShortcutTarget "${folder}\${GS_OLD_NAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    Pop $0
    ${If} $0 = 1
      ${If} ${FileExists} "${folder}\${PRODUCTNAME}.lnk"
        Delete "${folder}\${GS_OLD_NAME}.lnk"
      ${Else}
        Rename "${folder}\${GS_OLD_NAME}.lnk" "${folder}\${PRODUCTNAME}.lnk"
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend

; Chrome starts the bridge when the extension connects, and its file is locked while it runs.
; Stopping it is not enough, because Chrome restarts it at once at the next request. Windows does
; allow renaming the file of a running program: we put it aside, so the new one can take its place.
; The app deletes the copies put aside at its next start.
!macro GS_MOVE_BRIDGE_ASIDE
  nsExec::Exec 'taskkill /F /T /IM george-safe-bridge.exe'
  Pop $0
  Delete "$INSTDIR\george-safe-bridge.old*.exe"
  Push $R9
  IfFileExists "$INSTDIR\george-safe-bridge.exe" 0 gs_bridge_done
    StrCpy $R9 0
    gs_bridge_try:
      IntOp $R9 $R9 + 1
      IfFileExists "$INSTDIR\george-safe-bridge.old$R9.exe" gs_bridge_try 0
      Rename "$INSTDIR\george-safe-bridge.exe" "$INSTDIR\george-safe-bridge.old$R9.exe"
  gs_bridge_done:
  Pop $R9
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro GS_USE_OLD_INSTDIR
  !insertmacro GS_MOVE_BRIDGE_ASIDE
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro GS_RENAME_SHORTCUT "$SMPROGRAMS"
  !insertmacro GS_RENAME_SHORTCUT "$DESKTOP"
  DeleteRegKey HKCU "${GS_OLD_UNINSTKEY}"
  DeleteRegKey HKCU "${GS_OLD_PRODUCTKEY}"
  DeleteRegKey /ifempty HKCU "Software\${GS_OLD_NAME}"
  ; The app's path does not change, so the running Explorer would go on showing the old icon:
  ; SHCNE_ASSOCCHANGED, SHCNF_FLUSH reloads every icon.
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0x1000, p 0, p 0)'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'taskkill /F /T /IM george-safe-bridge.exe'
  Pop $0
  Sleep 300
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$INSTDIR\george-safe-bridge.old*.exe"
  ; The entry of the automatic start has kept its old name (see lib.rs: autostart).
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${GS_OLD_NAME}"
  ${EndIf}
!macroend
