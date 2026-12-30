# 聊天面板與 Git 變更的定案畫面

擁有者於 2026-12-29 確認定案。規格是 #75,原型的票是 #113。#114、#116、#117、#118 已實作,和圖不同的地方以 `DESIGN.md` 為準;#115、#119 還沒。

- 來自拋棄式原型 [Purrdr 桌面版畫面原型](https://claude.ai/artifact/FmEmAzCKd8DYuzRJUFUk1a)(只有擁有者能打開)。編號和原型裡的相同。
- 圖和 [`DESIGN.md`](../../../../DESIGN.md) 衝突時,以 `DESIGN.md` 為準;行為以 #75 為準。
- macOS 的樣式見 `DESIGN.md` 的「macOS 27 風格」。圓角與高度是估的,沒有在 macOS 27 實機比對過。
- 檔名 `Dark…` 是深色,`English…` 是英文;沒有的寫「—」。圖壓成 256 色,取色請用色票,不要從圖上取。
- 名稱、主機與對話都是假資料。
- 沒有註明系統的畫面以 macOS 為例;Windows、Linux 內容相同,外觀照各自的系統,不套玻璃。

## 選定的做法

| 項目 | 選定 | 沒選 |
|---|---|---|
| ⑨ 用量的樣子 | 三個圓環並排 | 橫條 |
| 工作多久 | 接在「工作中」後面,中文寫「12 分 8 秒」,英文寫 12m 8s | 另放一個計時器 |

## 畫面與票

### 聊天面板

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 170 | 聊天面板：三欄 | [看](Panel.png) | [看](DarkPanel.png) | [看](EnglishPanel.png) | #114、#115、#116、#118 |
| 171 | 聊天面板收起（預設） | [看](PanelClosed.png) | [看](DarkPanelClosed.png) | [看](EnglishPanelClosed.png) | #114 |
| 172 | 視窗放不下三欄：蓋在對話上 | [看](PanelOver.png) | [看](DarkPanelOver.png) | [看](EnglishPanelOver.png) | #114 |
| 173 | 窄視窗：蓋在對話上 | [看](PanelNarrow.png) | [看](DarkPanelNarrow.png) | [看](EnglishPanelNarrow.png) | #114 |
| 174 | 只有終端機：不顯示對話的區塊 | [看](PanelTerminal.png) | [看](DarkPanelTerminal.png) | [看](EnglishPanelTerminal.png) | #114 |
| 175 | 聊天面板與變更的選單（macOS） | [看](PanelMenus.png) | [看](DarkPanelMenus.png) | [看](EnglishPanelMenus.png) | #114、#118、#119 |

### 用量、待辦與子 Agent 的狀態

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 176 | 用量與 Context：各種狀態 | [看](UsageStates.png) | [看](DarkUsageStates.png) | [看](EnglishUsageStates.png) | #115 |
| 177 | 開啟用量讀取前的說明 | [看](UsageTurnOn.png) | [看](DarkUsageTurnOn.png) | [看](EnglishUsageTurnOn.png) | #115 |
| 178 | 背景子 Agent 與待辦：各種狀態 | [看](PanelStates.png) | [看](DarkPanelStates.png) | [看](EnglishPanelStates.png) | #114、#116 |

### 子 Agent 與完整輸出

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 179 | 停止一個背景子 Agent | [看](AgentStop.png) | [看](DarkAgentStop.png) | [看](EnglishAgentStop.png) | #116 |
| 180 | 子 Agent 的內容 | [看](Subagent.png) | [看](DarkSubagent.png) | [看](EnglishSubagent.png) | #117 |
| 181 | Workflow 的內容 | [看](WorkflowPage.png) | [看](DarkWorkflowPage.png) | [看](EnglishWorkflowPage.png) | #117 |
| 182 | 完整工具輸出 | [看](FullOutput.png) | [看](DarkFullOutput.png) | [看](EnglishFullOutput.png) | #117 |
| 183 | 子 Agent 與完整輸出：各種狀態 | [看](OutputStates.png) | [看](DarkOutputStates.png) | [看](EnglishOutputStates.png) | #117 |

### 差異與評論

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 184 | 改過的檔案與差異 | [看](Diff.png) | [看](DarkDiff.png) | [看](EnglishDiff.png) | #118 |
| 185 | 對一行寫評論 | [看](DiffComment.png) | [看](DarkDiffComment.png) | [看](EnglishDiffComment.png) | #119 |
| 186 | 評論留在那一行下面 | [看](DiffCommented.png) | [看](DarkDiffCommented.png) | [看](EnglishDiffCommented.png) | #119 |
| 187 | 送出前看所有評論 | [看](CommentReview.png) | [看](DarkCommentReview.png) | [看](EnglishCommentReview.png) | #119 |
| 188 | 送出前發現那一行變了 | [看](CommentStale.png) | [看](DarkCommentStale.png) | [看](EnglishCommentStale.png) | #119 |

### 變更狀態、鍵盤、唯讀與 Windows

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 189 | 變更與差異：各種狀態 | [看](ChangeStates.png) | [看](DarkChangeStates.png) | [看](EnglishChangeStates.png) | #118、#119 |
| 190 | 只用鍵盤：差異裡的焦點 | [看](PanelFocus.png) | [看](DarkPanelFocus.png) | [看](EnglishPanelFocus.png) | #114、#118、#119 |
| 191 | 唯讀裝置：只能看 | [看](PanelReadOnly.png) | [看](DarkPanelReadOnly.png) | [看](EnglishPanelReadOnly.png) | #116、#119 |
| 192 | 聊天面板（Windows） | [看](PanelWin.png) | [看](DarkPanelWin.png) | [看](EnglishPanelWin.png) | #114 |
| 193 | 聊天面板（Linux） | [看](PanelLinux.png) | [看](DarkPanelLinux.png) | [看](EnglishPanelLinux.png) | #114 |
| 194 | 改過的檔案與差異（Windows） | [看](DiffWin.png) | [看](DarkDiffWin.png) | [看](EnglishDiffWin.png) | #118 |

### 工作多久與停止的結果

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 345 | 工作多久、背景子 Agent 與停止的結果 | [看](WorkingTime.png) | [看](DarkWorkingTime.png) | [看](EnglishWorkingTime.png) | #116、#152 |

## 看圖時要注意

- 172:視窗放不下三欄的界線還沒定,圖上是 900 寬。
- 175:「重新整理變更」沒有快速鍵,Cmd+R 只留給[重新載入](../updates-and-chats/README.md#重新載入)(#183)。
- 184–190:差異的紅、綠底色還不在色票裡,要先從 purrdr.ios 的色票來源加入(#118)。
