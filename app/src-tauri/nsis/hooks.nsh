; A Chrome a bővítmény kapcsolódásakor elindítja a hidat, és amíg fut, a fájlja zárolva van.
; Leállítani nem elég, mert a Chrome a következő kérésnél azonnal újraindítja. A futó program
; fájlját viszont a Windows engedi átnevezni: félretesszük, így az új a helyére írható.
; A félretett példányokat az app a következő indításkor törli.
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
  !insertmacro GS_MOVE_BRIDGE_ASIDE
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'taskkill /F /T /IM george-safe-bridge.exe'
  Pop $0
  Sleep 300
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$INSTDIR\george-safe-bridge.old*.exe"
!macroend
