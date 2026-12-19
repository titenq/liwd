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
;
; This uninstaller is a 32-bit process, so System32 is redirected to
; SysWOW64, where wsl.exe does not exist: Microsoft installs it only
; in the native system directory. The Sysnative alias reaches the
; native wsl.exe from a 32-bit process. Calling plain wsl.exe (or a
; 32-bit PowerShell calling it) silently unregisters nothing.

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode == 1
    DetailPrint "Updating LiWD, keeping the Linux systems and application data."
    Goto liwd_uninstall_done
  ${EndIf}
  MessageBox MB_YESNO|MB_ICONEXCLAMATION "Remove the LiWD Linux systems and all files inside them?$\n$\nChoose No if you are reinstalling or updating LiWD and want to keep your Linux files." /SD IDNO IDYES liwd_remove_data IDNO liwd_keep_data

  liwd_remove_data:
    DetailPrint "Removing the LiWD Linux systems..."
    ; Native wsl.exe, reachable from this 32-bit uninstaller.
    StrCpy $5 "$WINDIR\Sysnative\wsl.exe"
    ${IfNot} ${FileExists} $5
      StrCpy $5 "$WINDIR\System32\wsl.exe"
    ${EndIf}
    ; First collect every LiWD distribution name by walking the WSL
    ; registry keys. Collecting before unregistering keeps the
    ; enumeration index stable while keys disappear.
    StrCpy $0 0
    StrCpy $6 0
    liwd_collect_loop:
      EnumRegKey $1 HKCU "Software\Microsoft\Windows\CurrentVersion\Lxss" $0
      StrCmp $1 "" liwd_collect_done
      ReadRegStr $2 HKCU "Software\Microsoft\Windows\CurrentVersion\Lxss\$1" "DistributionName"
      StrCpy $3 $2 5
      ${If} $2 == "LiWD"
      ${OrIf} $3 == "LiWD-"
        Push $2
        IntOp $6 $6 + 1
      ${EndIf}
      IntOp $0 $0 + 1
      Goto liwd_collect_loop
    liwd_collect_done:
    ; Then unregister each collected distribution. A failure is
    ; remembered and never retried in a loop.
    StrCpy $7 0
    liwd_unregister_loop:
      ${If} $6 == 0
        Goto liwd_unregister_done
      ${EndIf}
      Pop $2
      IntOp $6 $6 - 1
      DetailPrint "Removing $2..."
      nsExec::ExecToLog '"$5" --terminate "$2"'
      Pop $4
      nsExec::ExecToLog '"$5" --unregister "$2"'
      Pop $4
      ${If} $4 != 0
        DetailPrint "Could not remove $2 (exit code $4)."
        StrCpy $7 1
      ${EndIf}
      Goto liwd_unregister_loop
    liwd_unregister_done:
    ${If} $7 == 1
      ; Something is still registered. Deleting the data folders now
      ; would leave an orphan registration pointing at a missing
      ; disk, so keep everything and say so.
      DetailPrint "Some LiWD Linux systems could not be removed, so their files were kept."
      MessageBox MB_OK|MB_ICONEXCLAMATION "Some LiWD Linux systems could not be removed, so their files were kept.$\n$\nRun wsl --unregister <name> in PowerShell to remove them manually." /SD IDOK
      Goto liwd_uninstall_done
    ${EndIf}
    RMDir /r "$LOCALAPPDATA\LiWD"
    RMDir /r "$APPDATA\LiWD"
    DetailPrint "LiWD Linux systems and application data removed."
    Goto liwd_uninstall_done

  liwd_keep_data:
    DetailPrint "Keeping the LiWD Linux systems and application data."

  liwd_uninstall_done:
!macroend
