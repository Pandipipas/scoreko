!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec 'taskkill /F /IM Scoreko.exe /T'
  Sleep 500
!macroend

!macro NSIS_HOOK_POSTINSTALL
  CreateShortcut "$DESKTOP\Scoreko.lnk" "$INSTDIR\Scoreko.exe"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'taskkill /F /IM Scoreko.exe /T'
  Sleep 500
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$DESKTOP\Scoreko.lnk"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Scoreko"
  RMDir /r "$LOCALAPPDATA\com.scoreko.desktop"
  RMDir /r "$APPDATA\scoreko"
  ; only wipe ~/.scoreko if the user opted in to deleting app data
  ${If} $DeleteAppDataCheckboxState = 1
    RMDir /r "$PROFILE\.scoreko"
  ${EndIf}
!macroend
