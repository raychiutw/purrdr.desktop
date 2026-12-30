# 輸入與對話內容的定案畫面

擁有者於 2026-12-29 確認定案。規格是 #74,原型的票是 #98。**#99–#103、#105、#106、#110、#111、#163、#170、#174 已實作,其他都還沒。** 381–384 於 2026-12-30 加入,規格是 #150 與 #181。

- 來自拋棄式原型 [Purrdr 桌面版畫面原型](https://claude.ai/artifact/FmEmAzCKd8DYuzRJUFUk1a)(只有擁有者能打開)。編號和原型裡的相同。
- 圖和 [`DESIGN.md`](../../../../DESIGN.md) 衝突時,以 `DESIGN.md` 為準;行為以 #74 為準。
- macOS 的樣式見 `DESIGN.md` 的「macOS 27 風格」。圓角與高度是估的,沒有在 macOS 27 實機比對過。
- 檔名 `Dark…` 是深色,`English…` 是英文;沒有的寫「—」。圖壓成 256 色,取色請用色票,不要從圖上取。
- 名稱、主機與對話都是假資料。
- 沒有註明系統的畫面以 macOS 為例;Windows、Linux 內容相同,外觀照各自的系統,不套玻璃。

## 選定的做法

| 項目 | 選定 | 沒選 |
|---|---|---|
| ⑧ 模型、推理強度與權限的位置 | 放在輸入框裡 | 輸入框下方一列 |
| 大於 8 MB 的圖片 | 一律自動載入 | 按了才載入 |
| 搜尋標示 | 現有的綠色 | 新增顏色 |
| 核准內容不完整 | 拿掉「允許」,主要按鈕換成「打開終端機」,原因寫在按鈕上方 | 停用的「允許」 |
| 強制結束 | 停止沒有效果時才在輸入框上方出現 | 一直放在選單 |
| You Should Know 註記 | 輸入框上方一張卡,放不下時收成一行 | 側欄、通知 |
| Ultracode | 推理強度選單最下面的打勾項目 | 滑動開關、另一顆按鈕 |
| 文中的 `/`、`$` | 和訊息開頭同一種選單 | 另一種外觀 |
| 拷貝主機檔案 | 檔案右鍵選單的「拷貝路徑」「拷貝內容」 | 卡片上多放兩顆按鈕 |
| Agent 之間的訊息:看全文 | 在卡片下方原地展開 | 彈出視窗 |
| Agent 之間的訊息:寄出的位置 | 和收到的一樣靠左,用「交給」分辨 | 靠右 |

不做「做完再送」:送出按鈕只負責送出,Agent 忙碌時也能直接送出。

## 畫面與票

### 對話

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 7 | 對話 | [看](Chat.png) | [看](DarkChat.png) | [看](EnglishChat.png) | #101 |

### 附件

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 99 | 附件：加入圖片與檔案 | [看](Attach.png) | [看](DarkAttach.png) | [看](EnglishAttach.png) | #99 |
| 100 | 附件：拖放到對話 | [看](AttachDrop.png) | [看](DarkAttachDrop.png) | [看](EnglishAttachDrop.png) | #99 |
| 101 | 附件：經中繼傳大檔前先說明額度 | [看](AttachRelay.png) | [看](DarkAttachRelay.png) | [看](EnglishAttachRelay.png) | #99 |
| 102 | 附件：各種狀態 | [看](AttachStates.png) | [看](DarkAttachStates.png) | [看](EnglishAttachStates.png) | #99 |

### 模型與權限

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 103 | 切換模型 | [看](ModelMenu.png) | [看](DarkModelMenu.png) | [看](EnglishModelMenu.png) | #101 |
| 104 | 切換權限模式 | [看](PermissionMenu.png) | [看](DarkPermissionMenu.png) | [看](EnglishPermissionMenu.png) | #101 |
| 105 | 模型、推理強度與權限：各種狀態 | [看](ControlStates.png) | [看](DarkControlStates.png) | [看](EnglishControlStates.png) | #101 |

### 指令與建議

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 106 | / 指令選單 | [看](SlashMenu.png) | [看](DarkSlashMenu.png) | [看](EnglishSlashMenu.png) | #102 |
| 107 | ! 主機指令與結果 | [看](HostCommand.png) | [看](DarkHostCommand.png) | [看](EnglishHostCommand.png) | #102 |
| 108 | 指令：各種狀態 | [看](SlashStates.png) | [看](DarkSlashStates.png) | [看](EnglishSlashStates.png) | #102 |
| 109 | 建議的下一句 | [看](Suggestion.png) | [看](DarkSuggestion.png) | [看](EnglishSuggestion.png) | #103 |

### 引用與機密提醒

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 110 | 引用：選取文字後的右鍵選單 | [看](QuoteMenu.png) | [看](DarkQuoteMenu.png) | [看](EnglishQuoteMenu.png) | #103 |
| 111 | 引用：送出前看得到 | [看](Quote.png) | [看](DarkQuote.png) | [看](EnglishQuote.png) | #103 |
| 112 | 送出前提醒密碼與金鑰 | [看](SecretCheck.png) | [看](DarkSecretCheck.png) | [看](EnglishSecretCheck.png) | #100 |

### 圖片

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 115 | 對話裡的圖片 | [看](Images.png) | [看](DarkImages.png) | [看](EnglishImages.png) | #105 |
| 116 | 放大圖片 | [看](ImageViewer.png) | [看](DarkImageViewer.png) | [看](EnglishImageViewer.png) | #105 |
| 117 | 圖片：各種狀態 | [看](ImageStates.png) | [看](DarkImageStates.png) | [看](EnglishImageStates.png) | #105 |

### 檔案

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 118 | 打開與儲存主機檔案 | [看](ChatFiles.png) | [看](DarkChatFiles.png) | [看](EnglishChatFiles.png) | #106 |
| 119 | 空白鍵快速查看（macOS） | [看](QuickLook.png) | [看](DarkQuickLook.png) | [看](EnglishQuickLook.png) | #106 |
| 120 | 開啟與儲存主機檔案（Windows、Linux） | [看](ChatFilesWin.png) | [看](DarkChatFilesWin.png) | [看](EnglishChatFilesWin.png) | #106 |
| 121 | 打開 HTML 前的提醒 | [看](OpenHtml.png) | [看](DarkOpenHtml.png) | [看](EnglishOpenHtml.png) | #106 |
| 122 | 檔案：各種狀態 | [看](ChatFileStates.png) | [看](DarkChatFileStates.png) | [看](EnglishChatFileStates.png) | #106 |

### 圖表與搜尋

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 123 | 圖表與數學式 | [看](Diagram.png) | [看](DarkDiagram.png) | [看](EnglishDiagram.png) | #108 |
| 124 | 放大圖表 | [看](DiagramViewer.png) | [看](DarkDiagramViewer.png) | [看](EnglishDiagramViewer.png) | #108 |
| 125 | 圖表與數學式：畫不出來時 | [看](DiagramStates.png) | [看](DarkDiagramStates.png) | [看](EnglishDiagramStates.png) | #109 |
| 126 | 在對話裡搜尋 | [看](Find.png) | [看](DarkFind.png) | [看](EnglishFind.png) | #110 |
| 127 | 對話搜尋：各種狀態 | [看](FindStates.png) | [看](DarkFindStates.png) | [看](EnglishFindStates.png) | #110 |

### 選單、文字大小、鍵盤與其他

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 128 | 尋找、文字大小與聊天選單（macOS） | [看](InputMenusMac.png) | [看](DarkInputMenusMac.png) | [看](EnglishInputMenusMac.png) | #110 |
| 129 | 尋找與文字大小（Windows） | [看](InputMenuWin.png) | [看](DarkInputMenuWin.png) | [看](EnglishInputMenuWin.png) | #110 |
| 130 | 尋找與文字大小（Linux） | [看](InputMenuLinux.png) | [看](DarkInputMenuLinux.png) | [看](EnglishInputMenuLinux.png) | #110 |
| 131 | 放大對話文字 | [看](TextSize.png) | [看](DarkTextSize.png) | [看](EnglishTextSize.png) | #111 |
| 132 | 只用鍵盤：焦點 | [看](InputFocus.png) | [看](DarkInputFocus.png) | [看](EnglishInputFocus.png) | #98 |
| 133 | 唯讀裝置 | [看](InputReadOnly.png) | [看](DarkInputReadOnly.png) | [看](EnglishInputReadOnly.png) | #98 |
| 134 | 窄視窗 | [看](InputNarrow.png) | [看](DarkInputNarrow.png) | [看](EnglishInputNarrow.png) | #98 |
| 135 | 輸入列（Windows、Linux） | [看](AttachWin.png) | [看](DarkAttachWin.png) | [看](EnglishAttachWin.png) | #98 |

### 核准內容不完整、強制結束與註記

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 340 | 核准內容不完整：收起「允許」 | [看](ApprovalPartial.png) | [看](DarkApprovalPartial.png) | [看](EnglishApprovalPartial.png) | #163 |
| 341 | 核准內容不完整：每一種原因 | [看](ApprovalPartialReasons.png) | [看](DarkApprovalPartialReasons.png) | [看](EnglishApprovalPartialReasons.png) | #163 |
| 342 | 停不下來：出現「強制結束⋯」 | [看](ForceQuit.png) | [看](DarkForceQuit.png) | [看](EnglishForceQuit.png) | #170 |
| 343 | 強制結束前先確認 | [看](ForceQuitAsk.png) | [看](DarkForceQuitAsk.png) | [看](EnglishForceQuitAsk.png) | #170 |
| 344 | 強制結束：結果與不能用的情況 | [看](ForceQuitStates.png) | [看](DarkForceQuitStates.png) | [看](EnglishForceQuitStates.png) | #170 |
| 352 | You Should Know 註記 | [看](Note.png) | [看](DarkNote.png) | [看](EnglishNote.png) | #174 |
| 353 | You Should Know：同意、討論與各種狀態 | [看](NoteStates.png) | [看](DarkNoteStates.png) | [看](EnglishNoteStates.png) | #174 |

### Ultracode、文中的選單與拷貝檔案

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 358 | 推理強度下方的 Ultracode | [看](Ultracode.png) | [看](DarkUltracode.png) | [看](EnglishUltracode.png) | #101 |
| 359 | Ultracode：各種狀態 | [看](UltracodeStates.png) | [看](DarkUltracodeStates.png) | [看](EnglishUltracodeStates.png) | #101 |
| 360 | 文中的 / 選單 | [看](InlineMenu.png) | [看](DarkInlineMenu.png) | [看](EnglishInlineMenu.png) | #102 |
| 361 | 文中的 $、參數與不能用的情況 | [看](InlineMenuStates.png) | [看](DarkInlineMenuStates.png) | [看](EnglishInlineMenuStates.png) | #102 |
| 362 | 拷貝主機檔案的路徑與內容 | [看](FileCopy.png) | [看](DarkFileCopy.png) | [看](EnglishFileCopy.png) | #106 |
| 363 | 不能拷貝內容的情況 | [看](FileCopyStates.png) | [看](DarkFileCopyStates.png) | [看](EnglishFileCopyStates.png) | #106 |

### Agent 之間的訊息

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 381 | Agent 之間的訊息：收到、寄出與合併 | [看](AgentMessages.png) | [看](DarkAgentMessages.png) | [看](EnglishAgentMessages.png) | #181 |
| 382 | 看全文：在對話裡展開 | [看](AgentMessagesOpen.png) | [看](DarkAgentMessagesOpen.png) | [看](EnglishAgentMessagesOpen.png) | #181 |
| 383 | Agent 之間的訊息：各種狀態 | [看](AgentMessageStates.png) | [看](DarkAgentMessageStates.png) | [看](EnglishAgentMessageStates.png) | #181 |
| 384 | Agent 之間的訊息（Windows、Linux） | [看](AgentMessagesWin.png) | [看](DarkAgentMessagesWin.png) | [看](EnglishAgentMessagesWin.png) | #181 |

## 看圖時要注意

- 113、114 不存在:「做完再送」已決定不做,編號不重用。
- 128:終端機裡的文字大小項目畫成停用;以[檔案與終端機](../files-and-terminal/README.md)的 302 為準,在終端機時調整的是終端機的文字。
- 103:推理強度選單少了 Ultracode,以 358、359 為準。
- 344:不能用的情況裡,只有終端機的 Tab 與不支援的來源完全不顯示。
- 128–130:「顯示方式」與選單鈕的「重新載入」屬於[重新載入](../updates-and-chats/README.md#重新載入)(#183)。
- 352、353:卡片標題在中文介面也寫 You should know,和手機 App 相同。
- 381–384:通知、搜尋與引用沒有另外畫,規則照 #181。
