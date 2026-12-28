!define APP_NAME "ChillNote"
!define VERSION "0.3.0"
!define EXE "chillnote.exe"
!define OUT "target/windows/${APP_NAME}-${VERSION}-Setup.exe"

Name "${APP_NAME} ${VERSION}"
OutFile "${OUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA/${APP_NAME}"

Section "Install"
  SetOutPath "$INSTDIR"
  File "target/release/${EXE}"
  CreateShortCut "$DESKTOP/${APP_NAME}.lnk" "$INSTDIR/${EXE}"
SectionEnd
