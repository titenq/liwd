; LiWD NSIS installer hooks.
;
; The Windows uninstaller must offer full cleanup: unregister every
; LiWD WSL distribution and remove LiWD application data. The prompt
; also protects reinstalls and updates, where the old version may be
; uninstalled first and the user wants to keep the Linux systems.
;
; An update or reinstall runs this uninstaller with /UPDATE and must
; never remove the Linux systems. A silent uninstall also keeps them:
; deleting user systems requires an explicit Yes on the prompt.

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode == 1
    DetailPrint "Updating LiWD, keeping the Linux systems and application data."
    Goto liwd_uninstall_done
  ${EndIf}
  MessageBox MB_YESNO|MB_ICONEXCLAMATION "Remove the LiWD Linux systems and all files inside them?$\n$\nChoose No if you are reinstalling or updating LiWD and want to keep your Linux files." /SD IDNO IDYES liwd_remove_data IDNO liwd_keep_data

  liwd_remove_data:
    DetailPrint "Removing the LiWD Linux systems..."
    nsExec::ExecToLog 'powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "Get-ChildItem HKCU:\Software\Microsoft\Windows\CurrentVersion\Lxss | ForEach-Object { (Get-ItemProperty $_.PSPath).DistributionName } | Where-Object { $_ -eq ''LiWD'' -or $_ -like ''LiWD-*'' } | ForEach-Object { wsl.exe --terminate $_; wsl.exe --unregister $_ }"'
    Pop $0
    RMDir /r "$LOCALAPPDATA\LiWD"
    RMDir /r "$APPDATA\LiWD"
    DetailPrint "LiWD Linux systems and application data removed."
    Goto liwd_uninstall_done

  liwd_keep_data:
    DetailPrint "Keeping the LiWD Linux systems and application data."

  liwd_uninstall_done:
!macroend
