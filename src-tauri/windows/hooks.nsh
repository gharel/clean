; Désinstallation de Clean (spec 004) : rien ne reste hors de %LOCALAPPDATA%\Clean, et ce dossier
; (journal, dernière mesure, réglages) est gardé, sauf si la case « supprimer les données » est cochée.
; Rien ne se passe pendant une mise à jour par-dessus une version précédente.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    SetShellVarContext current
    ; Cache de WebView2 (affichage de la fenêtre) : jamais de données de l'utilisateur.
    RmDir /r "$LOCALAPPDATA\${BUNDLEID}"
    ${If} $DeleteAppDataCheckboxState = 1
      RmDir /r "$LOCALAPPDATA\Clean"
    ${EndIf}
  ${EndIf}
!macroend
