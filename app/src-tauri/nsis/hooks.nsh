; A Chrome a bővítmény kapcsolódásakor elindítja a hidat, és amíg fut, a fájlja zárolva van.
; Telepítés/frissítés és eltávolítás előtt leállítjuk; a bővítmény magától újrakapcsolódik.
!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec 'taskkill /F /T /IM george-safe-bridge.exe'
  Pop $0
  Sleep 300
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'taskkill /F /T /IM george-safe-bridge.exe'
  Pop $0
  Sleep 300
!macroend
