!define PRODUCT_NAME "TANIT"
!define PRODUCT_PUBLISHER "TANIT contributors"
!define PRODUCT_WEB_SITE "https://github.com/Tanit-Engineering/TANIT"

OutFile "${OUTPUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\TANIT"
Name "${PRODUCT_NAME} ${VERSION}"

Section "MainSection" SEC01
  SetOutPath "$INSTDIR"
  File /r "${STAGE_DIR}\*.*"
  CreateDirectory "$SMPROGRAMS\TANIT"
  CreateShortCut "$SMPROGRAMS\TANIT\TANIT.lnk" "$INSTDIR\tanit.exe"
  CreateShortCut "$DESKTOP\TANIT.lnk" "$INSTDIR\tanit.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\TANIT.lnk"
  RMDir /r "$SMPROGRAMS\TANIT"
  RMDir /r "$INSTDIR"
SectionEnd
