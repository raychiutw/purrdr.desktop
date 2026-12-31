# 主機檔案、登入 Shell 與終端機外觀的定案畫面

擁有者於 2026-12-29 確認定案。規格是 #77,原型的票是 #134。#133、#135–#140 已實作。

- 來自拋棄式原型 [Purrdr 桌面版畫面原型](https://claude.ai/artifact/FmEmAzCKd8DYuzRJUFUk1a)(只有擁有者能打開)。編號和原型裡的相同。
- 圖和 [`DESIGN.md`](../../../../DESIGN.md) 衝突時,以 `DESIGN.md` 為準;行為以 #77 為準。
- macOS 的樣式見 `DESIGN.md` 的「macOS 27 風格」。圓角與高度是估的,沒有在 macOS 27 實機比對過。
- 檔名 `Dark…` 是深色,`English…` 是英文;沒有的寫「—」。圖壓成 256 色,取色請用色票,不要從圖上取。
- 名稱、主機與對話都是假資料。
- 沒有註明系統的畫面以 macOS 為例;Windows、Linux 內容相同,外觀照各自的系統,不套玻璃。

## 選定的做法

| 項目 | 選定 | 沒選 |
|---|---|---|
| ⑫ 把主機的檔案存到電腦 | 直接拖出去;做不到就用「下載⋯」 | 只有下載按鈕 |
| 傳輸進度 | 工具列的進度按鈕與彈出清單 | 視窗下方的長條 |
| 刪除資料夾 | 確認一次,寫出數量 | 確認兩次 |
| 同名的資料夾 | 「取代」整個換掉,不合併;預設是「保留兩者」 | 合併資料夾 |
| Claude Code 狀態列 | 「外觀」的開關「顯示 Claude Code 狀態列」,預設開 | 「隱藏⋯」 |
| 找不到資料夾 | 側欄的「找不到資料夾？」,macOS 另有「前往」選單 | 直接在視窗裡加資料夾 |

## 畫面與票

### 同意與打開檔案視窗

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 271 | 第一次打開檔案視窗：說明範圍並同意 | [看](FilesConsent.png) | [看](DarkFilesConsent.png) | [看](EnglishFilesConsent.png) | #135 |
| 272 | 主機的設定：檔案管理與允許的資料夾 | [看](FilesSettings.png) | [看](DarkFilesSettings.png) | [看](EnglishFilesSettings.png) | #135 |
| 273 | 檔案視窗 | [看](FilesWindow.png) | [看](DarkFilesWindow.png) | [看](EnglishFilesWindow.png) | #135 |

### 排序、搜尋與狀態

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 274 | 檔案視窗和聊天並排 | [看](FilesBeside.png) | [看](DarkFilesBeside.png) | [看](EnglishFilesBeside.png) | #135 |
| 275 | 排序：名稱、修改時間、大小 | [看](FilesSort.png) | [看](DarkFilesSort.png) | [看](EnglishFilesSort.png) | #135 |
| 276 | 搜尋目前的資料夾 | [看](FilesSearch.png) | [看](DarkFilesSearch.png) | [看](EnglishFilesSearch.png) | #135 |
| 277 | 空白鍵快速查看主機的檔案 | [看](FilesQuickLook.png) | [看](DarkFilesQuickLook.png) | [看](EnglishFilesQuickLook.png) | #135 |
| 278 | 檔案視窗：空白、離線、讀不到與唯讀 | [看](FilesStates.png) | [看](DarkFilesStates.png) | [看](EnglishFilesStates.png) | #135 |
| 279 | 「檔案」與「視窗」選單 | [看](FilesMenus.png) | [看](DarkFilesMenus.png) | [看](EnglishFilesMenus.png) | #135 |

### 整理檔案

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 280 | 選取多個檔案與右鍵選單 | [看](FilesContext.png) | [看](DarkFilesContext.png) | [看](EnglishFilesContext.png) | #136 |
| 281 | 重新命名 | [看](FilesRename.png) | [看](DarkFilesRename.png) | [看](EnglishFilesRename.png) | #136 |
| 282 | 移動到別的資料夾 | [看](FilesMove.png) | [看](DarkFilesMove.png) | [看](EnglishFilesMove.png) | #136 |
| 283 | 刪除檔案前先確認 | [看](FilesDelete.png) | [看](DarkFilesDelete.png) | [看](EnglishFilesDelete.png) | #136 |
| 284 | 刪除資料夾：確認一次，並寫出數量 | [看](FilesDeleteFolder.png) | [看](DarkFilesDeleteFolder.png) | [看](EnglishFilesDeleteFolder.png) | #136 |
| 285 | 同名：取代、保留兩者或略過 | [看](FilesConflict.png) | [看](DarkFilesConflict.png) | [看](EnglishFilesConflict.png) | #136 |
| 286 | 整理檔案：名稱錯誤、部分失敗與結果不明 | [看](FilesOpStates.png) | [看](DarkFilesOpStates.png) | [看](EnglishFilesOpStates.png) | #136 |

### 拖放與傳輸

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 287 | 從電腦拖進來上傳 | [看](FilesDropIn.png) | [看](DarkFilesDropIn.png) | [看](EnglishFilesDropIn.png) | #137 |
| 288 | 拖到電腦下載 | [看](FilesDragOut.png) | [看](DarkFilesDragOut.png) | [看](EnglishFilesDragOut.png) | #137 |
| 289 | 替代做法：用下載按鈕 | [看](FilesDownload.png) | [看](DarkFilesDownload.png) | [看](EnglishFilesDownload.png) | #137 |
| 290 | 傳輸進度與取消 | [看](FilesTransfers.png) | [看](DarkFilesTransfers.png) | [看](EnglishFilesTransfers.png) | #137 |
| 291 | 傳輸：中繼上限、關閉視窗、失敗與完成 | [看](FilesTransferStates.png) | [看](DarkFilesTransferStates.png) | [看](EnglishFilesTransferStates.png) | #137 |

### 編輯文字檔

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 292 | 編輯主機的文字檔 | [看](TextEditor.png) | [看](DarkTextEditor.png) | [看](EnglishTextEditor.png) | #138 |
| 293 | 主機上的檔案已經被改過 | [看](TextEditorConflict.png) | [看](DarkTextEditorConflict.png) | [看](EnglishTextEditorConflict.png) | #138 |
| 294 | 文字編輯：未儲存、太大、不是文字與失敗 | [看](TextEditorStates.png) | [看](DarkTextEditorStates.png) | [看](EnglishTextEditorStates.png) | #138 |

### 登入 Shell

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 295 | 登入 Shell 視窗 | [看](LoginShell.png) | [看](DarkLoginShell.png) | [看](EnglishLoginShell.png) | #139 |
| 296 | 開著的 Shell | [看](LoginShellList.png) | [看](DarkLoginShellList.png) | [看](EnglishLoginShellList.png) | #139 |
| 297 | 結束 Shell 前先確認 | [看](LoginShellEnd.png) | [看](DarkLoginShellEnd.png) | [看](EnglishLoginShellEnd.png) | #139 |
| 298 | 登入 Shell：不能使用、中斷與結束 | [看](LoginShellStates.png) | [看](DarkLoginShellStates.png) | [看](EnglishLoginShellStates.png) | #139 |

### 終端機外觀

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 299 | 設定「外觀」：終端機文字大小、配色與預覽 | [看](TerminalAppearance.png) | [看](DarkTerminalAppearance.png) | [看](EnglishTerminalAppearance.png) | #140 |
| 300 | 五種終端機配色 | [看](TerminalSchemes.png) | [看](DarkTerminalSchemes.png) | [看](EnglishTerminalSchemes.png) | #140 |
| 301 | 放大的終端機文字（Dracula） | [看](TerminalBigText.png) | [看](DarkTerminalBigText.png) | [看](EnglishTerminalBigText.png) | #140 |
| 302 | 「顯示方式」選單：終端機與對話分開調整 | [看](TerminalTextMenu.png) | [看](DarkTerminalTextMenu.png) | [看](EnglishTerminalTextMenu.png) | #140 |

### Windows、Linux 不同的地方

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 303 | 檔案視窗與右鍵選單（Windows） | [看](FilesWindowWin.png) | [看](DarkFilesWindowWin.png) | [看](EnglishFilesWindowWin.png) | #135 |
| 304 | 檔案視窗（Linux） | [看](FilesWindowLinux.png) | [看](DarkFilesWindowLinux.png) | [看](EnglishFilesWindowLinux.png) | #135 |
| 305 | 編輯文字檔：未儲存的標示（Windows、Linux） | [看](TextEditorWin.png) | [看](DarkTextEditorWin.png) | [看](EnglishTextEditorWin.png) | #138 |
| 306 | 終端機文字大小的快速鍵（Windows、Linux） | [看](TerminalTextWin.png) | [看](DarkTerminalTextWin.png) | [看](EnglishTerminalTextWin.png) | #140 |

### 同名的資料夾

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 366 | 同名資料夾：取代會整個換掉 | [看](FolderConflict.png) | [看](DarkFolderConflict.png) | [看](EnglishFolderConflict.png) | #136、#137 |
| 367 | 同名：主機不支援、結果與失敗 | [看](FolderConflictStates.png) | [看](DarkFolderConflictStates.png) | [看](EnglishFolderConflictStates.png) | #136、#137 |

### Claude Code 狀態列

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 373 | 設定「外觀」：顯示 Claude Code 狀態列 | [看](StatusBarSetting.png) | [看](DarkStatusBarSetting.png) | [看](EnglishStatusBarSetting.png) | #140 |
| 374 | 隱藏狀態列：前後與照原樣顯示的情況 | [看](StatusBarStates.png) | [看](DarkStatusBarStates.png) | [看](EnglishStatusBarStates.png) | #140 |

### 允許的資料夾

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 375 | 檔案視窗：找不到資料夾 | [看](AllowedFolders.png) | [看](DarkAllowedFolders.png) | [看](EnglishAllowedFolders.png) | #135 |
| 376 | 打開「允許的資料夾」 | [看](AllowedFoldersOpen.png) | [看](DarkAllowedFoldersOpen.png) | [看](EnglishAllowedFoldersOpen.png) | #135 |

## 看圖時要注意

- 288、289:能不能拖出去要先由 #133 確認。做得到用 288,做不到用 289;右鍵選單兩種都有「下載⋯」。
- 338、339(檔案視窗的主選單)放在 [Orca 與 ADE](../orca-and-ade/README.md),票是 #135。
- 273:側欄少了「找不到資料夾？」,以 375 為準。
- 279:macOS 的選單列少了「前往」選單,以 376 為準;「視窗」選單少了聊天視窗,以[列表管理](../updates-and-chats/README.md)的 356 為準。[338、339](../orca-and-ade/README.md) 也沒有「前往」選單。
- 299:少了狀態列的開關,以 373 為準。
- 373:手機 App 的開關是「隱藏 Claude Code 狀態列」,意思相反。
