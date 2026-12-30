; Issue 14: remove the browser connection only when it belongs to Paper Writer.
; The app writes HKCU\...\NativeMessagingHosts\io.github.edtechstack.paperwriter pointing at
; its own registration JSON under %LOCALAPPDATA%\io.github.edtechstack.paperwriter\browser.
; Mac and Linux registrations are files and stay harmless after uninstall; the user
; guide explains how to remove them. On Windows we clean up after ourselves.
; An update runs the old uninstaller with /UPDATE first: the connection must survive that.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
  SetRegView 64
  Push $0
  Push $1
  Push $2

  StrCpy $0 "$LOCALAPPDATA\io.github.edtechstack.paperwriter\"
  StrLen $1 $0

  ReadRegStr $2 HKCU "Software\Google\Chrome\NativeMessagingHosts\io.github.edtechstack.paperwriter" ""
  StrCpy $2 $2 $1
  StrCmp $2 $0 0 chrome_keep
    DeleteRegKey HKCU "Software\Google\Chrome\NativeMessagingHosts\io.github.edtechstack.paperwriter"
  chrome_keep:

  ReadRegStr $2 HKCU "Software\Microsoft\Edge\NativeMessagingHosts\io.github.edtechstack.paperwriter" ""
  StrCpy $2 $2 $1
  StrCmp $2 $0 0 edge_keep
    DeleteRegKey HKCU "Software\Microsoft\Edge\NativeMessagingHosts\io.github.edtechstack.paperwriter"
  edge_keep:

  ; The registration file and the copied extension are ours. Projects and settings stay.
  Delete "$LOCALAPPDATA\io.github.edtechstack.paperwriter\browser\io.github.edtechstack.paperwriter.json"
  RMDir /r "$LOCALAPPDATA\io.github.edtechstack.paperwriter\browser\extension"

  Pop $2
  Pop $1
  Pop $0
  ${EndIf}
!macroend
