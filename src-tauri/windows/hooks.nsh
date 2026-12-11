!macro NSIS_HOOK_POSTINSTALL
  ExecWait '"$INSTDIR\toolniblet.exe" --install-explorer-menu' $0
  ${If} $0 != 0
    DetailPrint "Toolniblet could not register the Explorer menu. Enable it from NameDecodex settings."
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ExecWait '"$INSTDIR\toolniblet.exe" --remove-explorer-menu' $0
  ${If} $0 != 0
    DetailPrint "Toolniblet could not remove the Explorer menu."
  ${EndIf}
!macroend
