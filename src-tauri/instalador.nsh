; Al quitar la app, Discord sigue apuntando al cable y nadie oiría al usuario.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    MessageBox MB_OK|MB_ICONINFORMATION "Quipboard se desinstaló.$\n$\nVuelve a elegir tu micrófono de siempre en Discord y en tus juegos: con «CABLE Output» ya no te oirían.$\n$\nVB-CABLE sigue instalado; si no lo usas, quítalo con su propio desinstalador." /SD IDOK
  ${EndIf}
!macroend
