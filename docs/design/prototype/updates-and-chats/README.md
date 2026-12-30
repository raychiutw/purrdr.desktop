# 新版提示、新增聊天與列表管理的定案畫面

擁有者於 2026-12-28 確認定案。規格是 #72 與 #73,原型的票是 #80。**#81–#93、#173、#175、#183 已實作,其他都還沒。** 聊天列表不寫 Workspace 也是 2026-12-29 決定的。347–351、354–357、364、365、380 於 2026-12-29 定案。385–395 於 2026-12-30 加入。

- 來自拋棄式原型 [Purrdr 桌面版畫面原型](https://claude.ai/artifact/FmEmAzCKd8DYuzRJUFUk1a)(只有擁有者能打開)。編號和原型裡的相同。
- 圖和 [`DESIGN.md`](../../../../DESIGN.md) 衝突時,以 `DESIGN.md` 為準;行為以 #72、#73 為準。
- macOS 的樣式見 `DESIGN.md` 的「macOS 27 風格」。圓角與高度是估的,沒有在 macOS 27 實機比對過。
- 檔名 `Dark…` 是深色,`English…` 是英文。圖壓成 256 色,取色請用色票,不要從圖上取。
- 名稱、主機與對話都是假資料。
- 沒有註明系統的畫面以 macOS 為例;Windows、Linux 內容相同,外觀照各自的系統,不套玻璃。

## 選定的做法

| 項目 | 選定 | 沒選 |
|---|---|---|
| ⑤ 新版提示 | 側欄搜尋框下方的卡片 | 對話上方一列 |
| ⑥ 新增聊天 | 彈出式選單,一頁看完 | 像手機一樣全部攤開 |
| ⑦ 未讀的點 | 頭像左側 | 右側、時間下方 |
| 新增聊天的權限模式 | 放在模型與推理強度下面,每項一行說明 | 收進「更多」 |
| Workspace 的操作 | 選單最下面自成一區,標題寫 Workspace 名稱 | 子選單、和 Tab 的項目混在一起 |
| 聊天視窗 | 「在新視窗中打開」與按兩下 | 分頁、浮在最上層 |
| Cmd+R | 只留給「重新載入」 | 「重新整理變更」也用 |

## 畫面與票

### 有新版時提示

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 47 | 有新版的提示 | [看](UpdateNotice.png) | [看](DarkUpdateNotice.png) | [看](EnglishUpdateNotice.png) | #81、#82 |
| 48 | 自己檢查：已是最新版本 | [看](UpdateLatest.png) | [看](DarkUpdateLatest.png) | [看](EnglishUpdateLatest.png) | #81 |
| 49 | 自己檢查：檢查失敗 | [看](UpdateFailed.png) | [看](DarkUpdateFailed.png) | [看](EnglishUpdateFailed.png) | #81 |
| 50 | 「檢查更新」在 Purrdr 選單（macOS） | [看](UpdateMenuMac.png) | [看](DarkUpdateMenuMac.png) | [看](EnglishUpdateMenuMac.png) | #81 |
| 51 | 「檢查更新」在輔助說明（Windows） | [看](UpdateMenuWin.png) | [看](DarkUpdateMenuWin.png) | [看](EnglishUpdateMenuWin.png) | #81 |
| 52 | 「檢查更新」在輔助說明（Linux） | [看](UpdateMenuLinux.png) | [看](DarkUpdateMenuLinux.png) | [看](EnglishUpdateMenuLinux.png) | #81 |
| 53 | 設定「一般」：自動檢查更新 | [看](SettingsUpdate.png) | [看](DarkSettingsUpdate.png) | [看](EnglishSettingsUpdate.png) | #82 |

### 列表排序與篩選

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 54 | 排序與篩選按鈕 | [看](SortFilter.png) | [看](DarkSortFilter.png) | [看](EnglishSortFilter.png) | #83 |
| 55 | 只看一台主機 | [看](Filtered.png) | [看](DarkFiltered.png) | [看](EnglishFiltered.png) | #83 |
| 56 | 「顯示方式」選單的排序與主機（macOS） | [看](ViewMenuMac.png) | [看](DarkViewMenuMac.png) | [看](EnglishViewMenuMac.png) | #83 |

### 未讀、離開期間與 Dock 數字

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 57 | 未讀的聊天 | [看](Unread.png) | [看](DarkUnread.png) | [看](EnglishUnread.png) | #84 |
| 58 | 離開期間：展開 | [看](AwayOpen.png) | [看](DarkAwayOpen.png) | [看](EnglishAwayOpen.png) | #85 |
| 59 | 離開期間：收合 | [看](AwayClosed.png) | [看](DarkAwayClosed.png) | [看](EnglishAwayClosed.png) | #85 |
| 60 | 離開期間：還沒讀完，不寫數字 | [看](AwayLoading.png) | [看](DarkAwayLoading.png) | [看](EnglishAwayLoading.png) | #85 |
| 61 | Dock 數字（macOS） | [看](DockNumber.png) | [看](DarkDockNumber.png) | [看](EnglishDockNumber.png) | #86 |
| 62 | 設定「通知」整頁：Dock 數字的開關（macOS） | [看](SettingsDock.png) | [看](DarkSettingsDock.png) | [看](EnglishSettingsDock.png) | #86 |

### 新增聊天

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 63 | 新增聊天 | [看](NewChat.png) | [看](DarkNewChat.png) | [看](EnglishNewChat.png) | #87 |
| 64 | 新增聊天：選主機 | [看](NewChatHost.png) | [看](DarkNewChatHost.png) | [看](EnglishNewChatHost.png) | #87 |
| 65 | 新增聊天：選 Agent | [看](NewChatAgent.png) | [看](DarkNewChatAgent.png) | [看](EnglishNewChatAgent.png) | #87 |
| 66 | 新增聊天：選 Workspace | [看](NewChatWorkspace.png) | [看](DarkNewChatWorkspace.png) | [看](EnglishNewChatWorkspace.png) | #87 |
| 67 | 新增聊天：正在開始 | [看](NewChatStarting.png) | [看](DarkNewChatStarting.png) | [看](EnglishNewChatStarting.png) | #87 |
| 68 | 新增聊天：開始失敗，內容還在 | [看](NewChatFailed.png) | [看](DarkNewChatFailed.png) | [看](EnglishNewChatFailed.png) | #87 |
| 69 | 新增聊天：不確定有沒有開始 | [看](NewChatUnknown.png) | [看](DarkNewChatUnknown.png) | [看](EnglishNewChatUnknown.png) | #87 |
| 70 | 新增聊天：離開前詢問 | [看](NewChatLeave.png) | [看](DarkNewChatLeave.png) | [看](EnglishNewChatLeave.png) | #87 |
| 71 | 新增聊天：唯讀裝置 | [看](NewChatReadOnly.png) | [看](DarkNewChatReadOnly.png) | [看](EnglishNewChatReadOnly.png) | #87 |
| 72 | 新增聊天：主機服務太舊 | [看](NewChatOldHost.png) | [看](DarkNewChatOldHost.png) | [看](EnglishNewChatOldHost.png) | #87 |
| 73 | 「檔案」選單的新增聊天（macOS） | [看](FileMenuMac.png) | [看](DarkFileMenuMac.png) | [看](EnglishFileMenuMac.png) | #87 |
| 74 | 新增聊天：選擇資料夾 | [看](NewChatFolder.png) | [看](DarkNewChatFolder.png) | [看](EnglishNewChatFolder.png) | #88 |
| 75 | 新增聊天：讀不到資料夾 | [看](NewChatFolderFailed.png) | [看](DarkNewChatFolderFailed.png) | [看](EnglishNewChatFolderFailed.png) | #88 |
| 76 | 新增聊天：選模型 | [看](NewChatModel.png) | [看](DarkNewChatModel.png) | [看](EnglishNewChatModel.png) | #88 |
| 77 | 新增聊天：選推理強度 | [看](NewChatEffort.png) | [看](DarkNewChatEffort.png) | [看](EnglishNewChatEffort.png) | #88 |
| 78 | 新增聊天：只有終端機 | [看](NewChatTerminal.png) | [看](DarkNewChatTerminal.png) | [看](EnglishNewChatTerminal.png) | #88 |

### 接續舊的 session

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 79 | 舊的 session | [看](OldSession.png) | [看](DarkOldSession.png) | [看](EnglishOldSession.png) | #89 |
| 80 | 舊的 session：無法確認是否開著 | [看](OldSessionOpen.png) | [看](DarkOldSessionOpen.png) | [看](EnglishOldSessionOpen.png) | #89 |
| 81 | 舊的 session：載入中、空白、沒有結果、失敗、唯讀、主機服務太舊 | [看](OldSessionStates.png) | [看](DarkOldSessionStates.png) | [看](EnglishOldSessionStates.png) | #89 |

### 右鍵選單、「聊天」選單、改名與關閉

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 82 | 右鍵選單：未讀、改名、版面、worktree、關閉 | [看](TabContextMenu.png) | [看](DarkTabContextMenu.png) | [看](EnglishTabContextMenu.png) | #90;標成未讀 #84、版面 #92、worktree #91、靜音 #64 |
| 83 | 「聊天」選單（macOS） | [看](ChatMenuMac.png) | [看](DarkChatMenuMac.png) | [看](EnglishChatMenuMac.png) | #90;標成未讀 #84、版面 #92、worktree #91、下一個需要你 #93、靜音 #64 |
| 84 | 選單鈕的「聊天」（Windows） | [看](ChatMenuWin.png) | [看](DarkChatMenuWin.png) | [看](EnglishChatMenuWin.png) | #90;標成未讀 #84、版面 #92、worktree #91、下一個需要你 #93、靜音 #64 |
| 85 | 選單鈕的「聊天」（Linux） | [看](ChatMenuLinux.png) | [看](DarkChatMenuLinux.png) | [看](EnglishChatMenuLinux.png) | #90;標成未讀 #84、版面 #92、worktree #91、下一個需要你 #93、靜音 #64 |
| 86 | 「聊天」選單：不能用的原因（唯讀、不是 Git 專案） | [看](ChatMenuDisabled.png) | [看](DarkChatMenuDisabled.png) | [看](EnglishChatMenuDisabled.png) | #90、#91 |
| 87 | 重新命名 Tab | [看](RenameTab.png) | [看](DarkRenameTab.png) | [看](EnglishRenameTab.png) | #90 |
| 88 | 關閉 Tab：Agent 正在工作 | [看](CloseTabWorking.png) | [看](DarkCloseTabWorking.png) | [看](EnglishCloseTabWorking.png) | #90 |
| 89 | 關閉 Tab：最後一個 Tab | [看](CloseTabLast.png) | [看](DarkCloseTabLast.png) | [看](EnglishCloseTabLast.png) | #90 |
| 90 | 關閉 Tab：結果不明 | [看](CloseTabUnknown.png) | [看](DarkCloseTabUnknown.png) | [看](EnglishCloseTabUnknown.png) | #90 |
| 97 | 「下一個需要你的聊天」：可以用、沒有時停用（macOS） | [看](NextNeedsYou.png) | [看](DarkNextNeedsYou.png) | [看](EnglishNextNeedsYou.png) | #93 |

### 新增 worktree

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 91 | 新增 Worktree | [看](NewWorktree.png) | [看](DarkNewWorktree.png) | [看](EnglishNewWorktree.png) | #91 |
| 92 | 新增 Worktree：失敗 | [看](NewWorktreeFailed.png) | [看](DarkNewWorktreeFailed.png) | [看](EnglishNewWorktreeFailed.png) | #91 |
| 93 | 新增 Worktree：結果不明 | [看](NewWorktreeUnknown.png) | [看](DarkNewWorktreeUnknown.png) | [看](EnglishNewWorktreeUnknown.png) | #91 |
| 94 | 新增 Worktree 之後：Workspace 已選好 | [看](NewWorktreeChat.png) | [看](DarkNewWorktreeChat.png) | [看](EnglishNewWorktreeChat.png) | #91、#87 |
| 98 | 新增 Worktree：送出後才知道不是 Git 專案 | [看](NewWorktreeNotGit.png) | [看](DarkNewWorktreeNotGit.png) | [看](EnglishNewWorktreeNotGit.png) | #91 |

### 多 Pane 的版面圖

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 95 | 多 Pane 的 Tab 版面圖 | [看](PaneLayout.png) | [看](DarkPaneLayout.png) | [看](EnglishPaneLayout.png) | #92 |
| 96 | 版面圖：讀取失敗、主機服務太舊 | [看](PaneLayoutStates.png) | [看](DarkPaneLayoutStates.png) | [看](EnglishPaneLayoutStates.png) | #92 |

### 新增聊天的權限模式

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 364 | 新增聊天：選權限模式 | [看](NewChatMode.png) | [看](DarkNewChatMode.png) | [看](EnglishNewChatMode.png) | #88 |
| 365 | 新增聊天的權限模式：各種狀態 | [看](NewChatModeStates.png) | [看](DarkNewChatModeStates.png) | [看](EnglishNewChatModeStates.png) | #88 |

### Workspace 改名與關閉

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 347 | 右鍵選單：Workspace 自成一區 | [看](WorkspaceContextMenu.png) | [看](DarkWorkspaceContextMenu.png) | [看](EnglishWorkspaceContextMenu.png) | #173 |
| 348 | 「聊天」選單：Workspace 與在新視窗中打開 | [看](WorkspaceChatMenu.png) | [看](DarkWorkspaceChatMenu.png) | [看](EnglishWorkspaceChatMenu.png) | #173、#175 |
| 349 | 重新命名 Workspace | [看](WorkspaceRename.png) | [看](DarkWorkspaceRename.png) | [看](EnglishWorkspaceRename.png) | #173 |
| 350 | 關閉 Workspace 前先確認 | [看](WorkspaceClose.png) | [看](DarkWorkspaceClose.png) | [看](EnglishWorkspaceClose.png) | #173 |
| 351 | 關閉 Workspace：各種狀態 | [看](WorkspaceCloseStates.png) | [看](DarkWorkspaceCloseStates.png) | [看](EnglishWorkspaceCloseStates.png) | #173 |

### 聊天視窗

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 354 | 每個聊天各開一個視窗：同一個聊天兩邊一致 | [看](ChatWindow.png) | [看](DarkChatWindow.png) | [看](EnglishChatWindow.png) | #175 |
| 355 | 從右鍵選單在新視窗中打開（也可以按兩下） | [看](ChatWindowOpen.png) | [看](DarkChatWindowOpen.png) | [看](EnglishChatWindowOpen.png) | #175 |
| 356 | 「視窗」選單列出聊天視窗 | [看](ChatWindowMenu.png) | [看](DarkChatWindowMenu.png) | [看](EnglishChatWindowMenu.png) | #175 |
| 357 | 聊天視窗：關閉後、離線與通知 | [看](ChatWindowStates.png) | [看](DarkChatWindowStates.png) | [看](EnglishChatWindowStates.png) | #175 |
| 380 | Windows、Linux 不同的地方 | [看](GapsWin.png) | [看](DarkGapsWin.png) | [看](EnglishGapsWin.png) | #106、#173、#175 |

### 重新載入

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 385 | 「顯示方式」選單的「重新載入」（macOS） | [看](ReloadMenuMac.png) | [看](DarkReloadMenuMac.png) | [看](EnglishReloadMenuMac.png) | #183 |
| 386 | 重新載入中：聊天列表與目前的對話 | [看](Reloading.png) | [看](DarkReloading.png) | [看](EnglishReloading.png) | #183 |
| 387 | 重新載入失敗：聊天列表與目前的對話 | [看](ReloadFailed.png) | [看](DarkReloadFailed.png) | [看](EnglishReloadFailed.png) | #183 |
| 388 | 設定「主機」：重新載入中 | [看](ReloadHosts.png) | [看](DarkReloadHosts.png) | [看](EnglishReloadHosts.png) | #183 |
| 389 | 設定「主機」：重新載入失敗 | [看](ReloadHostsFailed.png) | [看](DarkReloadHostsFailed.png) | [看](EnglishReloadHostsFailed.png) | #183 |
| 390 | 連線方式頁：重新載入中 | [看](ReloadConnections.png) | [看](DarkReloadConnections.png) | [看](EnglishReloadConnections.png) | #183 |
| 391 | 連線方式頁：重新載入失敗 | [看](ReloadConnectionsFailed.png) | [看](DarkReloadConnectionsFailed.png) | [看](EnglishReloadConnectionsFailed.png) | #183 |
| 392 | 重新載入：各種狀態 | [看](ReloadStates.png) | [看](DarkReloadStates.png) | [看](EnglishReloadStates.png) | #183 |
| 393 | 選單的「重新載入」（Windows） | [看](ReloadMenuWin.png) | [看](DarkReloadMenuWin.png) | [看](EnglishReloadMenuWin.png) | #183 |
| 394 | 選單的「重新載入」（Linux） | [看](ReloadMenuLinux.png) | [看](DarkReloadMenuLinux.png) | [看](EnglishReloadMenuLinux.png) | #183 |
| 395 | 重新載入（Windows、Linux 不同的地方） | [看](ReloadWin.png) | [看](DarkReloadWin.png) | [看](EnglishReloadWin.png) | #183 |

## 看圖時要注意

- 80:平常不會出現。主機當下查不到哪些 session 開著時才顯示(#89)。
- 86:選單列的項目不能有第二行說明,所以用一個停用的項目寫原因。
- 92:顯示主機回報的原因,圖上只是一個例子。
- 98:事先判斷不了是不是 Git 專案時,送出後才說明,只有「知道了」(#91)。
- 54:列表上的來源標籤屬於 #151。
- 62:沒有「Cloudflare 權杖快到期」(#146),這個開關畫在[中繼](../offline-and-relay/README.md)的 378。
- 73:「在專案中新增」「新增 Bot」「新增 Bot 群組」屬於 [Orca 與 ADE](../orca-and-ade/README.md)。
- 61、62:只有 macOS 有。
- 63–72:「新的聊天」「舊的 session」的切換屬於 #89。
- 74、75:沒有「新增資料夾⋯」,主機還不能替裝置新增資料夾。
- 365:「可以在輸入框裡再換一次」的切換屬於 #101,在那之前寫「可以在終端機裡再換一次」。
- 63:少了權限模式,以 364、365 為準。
- 82、83、86:選單少了 Workspace 與「在新視窗中打開」,以 347、348 為準。84、85 也一樣,以 380 為準。
- 87、88:只有 Tab;Workspace 的改名與關閉以 349–351 為準。
- 380:也包含[檔案](../input/README.md)右鍵選單的「複製路徑」「複製內容」(#106)。
- 51、52、56、84、85:選單裡的「重新載入」屬於 #183,以 385、393、394 為準。
- 385–395:其他畫面的選單也已補上「重新載入」,編號是 43、128–130、175、267、302。
- 393、394:深色選取列的文字對比是 4.07,來自既有的色票,已決定不改。

## 三個系統的差異

| 項目 | macOS | Windows、Linux |
|---|---|---|
| 檢查更新 | Purrdr 選單的「檢查更新⋯」 | 選單鈕 >「輔助說明」>「檢查更新」 |
| 新增聊天 | 「檔案」選單,Cmd+N | 選單鈕,Ctrl+N |
| 排序與主機篩選 | 「顯示方式」選單與篩選按鈕 | 選單鈕與篩選按鈕 |
| 下一個需要你的聊天 | Shift+Cmd+J | Ctrl+Shift+J |
| 重新載入 | 「顯示方式」選單,Cmd+R | 選單鈕,F5;Ctrl+R 也能用 |
| 刪節號 | ⋯ | … |
| Dock 數字 | 有,可以在設定關閉 | 沒有,也沒有開關 |
