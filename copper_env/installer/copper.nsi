Unicode True
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!ifndef OUTFILE
  !define OUTFILE "Copper-Env-1.9.2-Setup.exe"
!endif

!define APP_NAME "Copper 环境"
!define APP_VER "1.9.2"
!define APP_PUB "小方工作室"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\CopperEnv"
!define ICON_FILE "..\..\scaffold\src-tauri\icons\copper.ico"

Name "${APP_NAME} ${APP_VER}"
OutFile "${OUTFILE}"
InstallDir "$APPDATA\Float\copper"
RequestExecutionLevel user
BrandingText "${APP_PUB}"
ShowInstDetails show
ShowUninstDetails show

VIProductVersion "1.9.2.0"
VIAddVersionKey /LANG=2052 "ProductName" "${APP_NAME}"
VIAddVersionKey /LANG=2052 "ProductVersion" "${APP_VER}"
VIAddVersionKey /LANG=2052 "FileVersion" "${APP_VER}.0"
VIAddVersionKey /LANG=2052 "CompanyName" "${APP_PUB}"
VIAddVersionKey /LANG=2052 "FileDescription" "Copper 编程语言环境安装程序"
VIAddVersionKey /LANG=2052 "LegalCopyright" "© 小方工作室"

!define MUI_ICON "${ICON_FILE}"
!define MUI_UNICON "${ICON_FILE}"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "安装 ${APP_NAME} ${APP_VER}"
!define MUI_WELCOMEPAGE_TEXT "Copper 是「${APP_PUB}」的编程语言环境，装完就能在任意命令提示符或 PowerShell 里直接用。$\r$\n$\r$\n    co                  进交互模式（像 python 一样）$\r$\n    co script.co        运行脚本$\r$\n    co build script.co  编成独立 exe$\r$\n$\r$\n安装位置在用户目录，不需要管理员权限，也不会改动系统目录。"
!define MUI_FINISHPAGE_TITLE "Copper 环境装好了"
!define MUI_FINISHPAGE_TEXT "在命令提示符（cmd）或 PowerShell 里敲：$\r$\n$\r$\n    co$\r$\n$\r$\n就能进交互模式。$\r$\n$\r$\n注意：已经开着的窗口读不到新的 PATH，请关掉重开一个。"
!define MUI_FINISHPAGE_RUN "$INSTDIR\bin\co.cmd"
!define MUI_FINISHPAGE_RUN_TEXT "现在打开 Copper 命令行"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"

LangString DESC_CORE ${LANG_SIMPCHINESE} "解释器、编译器、运行时与文档。这一项必须装。"
LangString DESC_PATH ${LANG_SIMPCHINESE} "把 co 写进用户 PATH，并设置 COPPER_HOME，让命令行和 Float IDE 都能找到环境。"
LangString DESC_SHORTCUT ${LANG_SIMPCHINESE} "在开始菜单放「Copper 命令行」「文档」「卸载」。"
LangString DESC_DESKTOP ${LANG_SIMPCHINESE} "在桌面放一个 Copper 命令行快捷方式。"

Function .onInit
  ; 旧版安装器把 Home 写在 HKCU\Software\Copper；如果那个目录已经被删掉，
  ; 新装时不能再跟着一条死路径走（会装进临时目录，用户以为装好了其实哪儿都没有）。
  ClearErrors
  ReadRegStr $0 HKCU "Software\Copper" "Home"
  ${If} $0 != ""
    ${IfNot} ${FileExists} "$0\copper.json"
      DeleteRegValue HKCU "Software\Copper" "Home"
      DeleteRegKey /ifempty HKCU "Software\Copper"
    ${EndIf}
  ${EndIf}
FunctionEnd

Section "Copper 环境（必需）" SEC_CORE
  SectionIn RO
  SetOutPath "$INSTDIR"
  ; 环境文件（脚本相对路径：installer 的上一级；跳过 installer 源码目录）
  File /r /x installer "..\*"
  ; 快捷方式用自家图标，不要拿 cmd 的齿轮
  File /oname=copper.ico "${ICON_FILE}"

  WriteRegStr HKCU "Software\Copper" "Home" "$INSTDIR"
  WriteRegStr HKCU "Software\Copper" "Version" "${APP_VER}"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; 卸载项放在这里而不是 .onInstSuccess：静默安装 /S 不会走 onInstSuccess，
  ; 那样「应用和功能」里就看不到 Copper，卸载只能靠手动删目录。
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APP_NAME} ${APP_VER}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${APP_VER}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "${APP_PUB}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINST_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINST_KEY}" "EstimatedSize" "$0"
SectionEnd

Section "写入 PATH 与 COPPER_HOME" SEC_PATH
  DetailPrint "写入 PATH 与 COPPER_HOME..."
  ; install.ps1 会：复制（已在目标目录则跳过）、清理旧 Copper 路径、
  ; 把自己放到 PATH 最前、设置 COPPER_HOME、广播环境变量变更。
  ExecWait 'powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$INSTDIR\install.ps1" -Dest "$INSTDIR" -Quiet' $0
  ${If} $0 != 0
    DetailPrint "PATH 写入返回 $0，稍后可在环境里手动执行 install.ps1。"
  ${EndIf}
SectionEnd

Section "开始菜单快捷方式" SEC_SHORTCUT
  CreateDirectory "$SMPROGRAMS\Copper"
  CreateShortCut "$SMPROGRAMS\Copper\Copper 命令行.lnk" "$INSTDIR\bin\co.cmd" "" "$INSTDIR\copper.ico" 0
  CreateShortCut "$SMPROGRAMS\Copper\Copper 文档.lnk" "$INSTDIR\README.md" "" "$INSTDIR\README.md" 0
  CreateShortCut "$SMPROGRAMS\Copper\卸载 Copper 环境.lnk" "$INSTDIR\uninstall.exe"
SectionEnd

Section "桌面快捷方式" SEC_DESKTOP
  CreateShortCut "$DESKTOP\Copper.lnk" "$INSTDIR\bin\co.cmd" "" "$INSTDIR\copper.ico" 0
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_CORE} $(DESC_CORE)
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_PATH} $(DESC_PATH)
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_SHORTCUT} $(DESC_SHORTCUT)
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_DESKTOP} $(DESC_DESKTOP)
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  ; 先清 PATH / COPPER_HOME，再删文件（清理脚本就在安装目录里）
  IfFileExists "$INSTDIR\install.ps1" 0 uninst_nopath
    ExecWait 'powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$INSTDIR\install.ps1" -Uninstall -Quiet'
    Goto uninst_files
  uninst_nopath:
  DetailPrint "没找到 install.ps1，跳过 PATH 清理。"

  uninst_files:
  Delete "$DESKTOP\Copper.lnk"
  Delete "$SMPROGRAMS\Copper\Copper 命令行.lnk"
  Delete "$SMPROGRAMS\Copper\Copper 文档.lnk"
  Delete "$SMPROGRAMS\Copper\卸载 Copper 环境.lnk"
  RMDir "$SMPROGRAMS\Copper"

  Delete "$INSTDIR\uninstall.exe"
  RMDir /r "$INSTDIR"
  DeleteRegKey HKCU "Software\Copper"
  DeleteRegKey HKCU "${UNINST_KEY}"
SectionEnd
