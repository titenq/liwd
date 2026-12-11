; LiWD NSIS installer hooks.
;
; The Windows uninstaller must offer the same full cleanup as the
; in-app uninstall: unregister the LiWD WSL distribution and remove
; LiWD application data. The prompt also protects reinstalls and
; updates, where the old version may be uninstalled first and the
; user wants to keep the Linux system and its files.
;
; In a silent uninstall there is nobody to answer the prompt, so the
; default is to remove everything.

!macro NSIS_HOOK_POSTUNINSTALL
  MessageBox MB_YESNO|MB_ICONEXCLAMATION "Remove the LiWD Linux system and all files inside it?$\n$\nChoose No if you are reinstalling or updating LiWD and want to keep your Linux files." /SD IDYES IDYES liwd_remove_data IDNO liwd_keep_data

  liwd_remove_data:
    DetailPrint "Removing the LiWD Linux system..."
    nsExec::ExecToLog '"wsl.exe" --terminate LiWD'
    Pop $0
    nsExec::ExecToLog '"wsl.exe" --unregister LiWD'
    Pop $0
    RMDir /r "$LOCALAPPDATA\LiWD"
    RMDir /r "$APPDATA\LiWD"
    DetailPrint "LiWD Linux system and application data removed."
    Goto liwd_uninstall_done

  liwd_keep_data:
    DetailPrint "Keeping the LiWD Linux system and application data."

  liwd_uninstall_done:
!macroend
