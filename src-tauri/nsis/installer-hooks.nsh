; 安装后把 dhlr 命令所在目录加入当前用户 PATH；卸载时移除。

!macro NSIS_HOOK_POSTINSTALL
  ExecWait '"$INSTDIR\dhlr.exe" add-path'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ExecWait '"$INSTDIR\dhlr.exe" remove-path'
!macroend
