; A program 0.7.0 előtt George Safe néven futott. Ahol már telepítve van, ott az új nevű
; telepítő a meglévő mappába települ (különben a régi mellé kerülne egy második példány, és a
; régi indulna el a géppel), majd a régi név bejegyzéseit és parancsikonjait átveszi.
; A programfájlok neve (george-safe.exe, george-safe-bridge.exe) és az adatmappa nem változik.
!define GS_OLD_NAME "George Safe"
!define GS_OLD_UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${GS_OLD_NAME}"
!define GS_OLD_PRODUCTKEY "Software\${GS_OLD_NAME}\${GS_OLD_NAME}"

!macro GS_USE_OLD_INSTDIR
  Push $R8
  ReadRegStr $R8 HKCU "${GS_OLD_UNINSTKEY}" "InstallLocation"
  ${If} $R8 != ""
    StrCpy $R8 $R8 -1 1 ; az idézőjelek nélkül
    ${If} $R8 != $INSTDIR
    ${AndIf} ${FileExists} "$R8\${MAINBINARYNAME}.exe"
      Push $INSTDIR
      StrCpy $INSTDIR $R8
      SetOutPath $INSTDIR
      Pop $R8
      RMDir "$R8" ; a telepítő által az imént létrehozott mappa, csak ha üres
    ${EndIf}
  ${EndIf}
  Pop $R8
!macroend

; A régi nevű parancsikon átnevezése, ha valóban erre a programra mutat.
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
  !insertmacro GS_USE_OLD_INSTDIR
  !insertmacro GS_MOVE_BRIDGE_ASIDE
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro GS_RENAME_SHORTCUT "$SMPROGRAMS"
  !insertmacro GS_RENAME_SHORTCUT "$DESKTOP"
  DeleteRegKey HKCU "${GS_OLD_UNINSTKEY}"
  DeleteRegKey HKCU "${GS_OLD_PRODUCTKEY}"
  DeleteRegKey /ifempty HKCU "Software\${GS_OLD_NAME}"
  ; A program útvonala nem változik, ezért a futó Intéző a régi ikont mutatná tovább:
  ; SHCNE_ASSOCCHANGED, SHCNF_FLUSH – minden ikont újratölt.
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0x1000, p 0, p 0)'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'taskkill /F /T /IM george-safe-bridge.exe'
  Pop $0
  Sleep 300
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$INSTDIR\george-safe-bridge.old*.exe"
  ; Az automatikus indítás bejegyzése a régi nevén maradt (lásd lib.rs: autostart).
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${GS_OLD_NAME}"
  ${EndIf}
!macroend
