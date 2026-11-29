; Pasos extra del instalador NSIS (bundle.windows.nsis.installerHooks en tauri.conf.json).

; Hasta la 0.16.0, Mado llevaba libmpv-wrapper.dll junto a libmpv-2.dll. Ya no la usa, y el instalador no borra
; archivos que la versión nueva no trae: sin esto, quien actualiza la conservaría en lib\ sin que nada la cargue.
!macro NSIS_HOOK_POSTINSTALL
  Delete "$INSTDIR\lib\libmpv-wrapper.dll"
!macroend
