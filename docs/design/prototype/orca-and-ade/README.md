# Orca、ADE 與新增的定案畫面

擁有者於 2026-12-29 確認定案。規格是 #150。票欄寫「—」的,到 #150 底下的票找。編輯連線方式(326、330、336)已由 #168 實作,其他還沒實作。

- 來自拋棄式原型 [Purrdr 桌面版畫面原型](https://claude.ai/artifact/FmEmAzCKd8DYuzRJUFUk1a)(只有擁有者能打開)。編號和原型裡的相同。
- 圖和 [`DESIGN.md`](../../../../DESIGN.md) 衝突時,以 `DESIGN.md` 為準。
- macOS 的樣式見 `DESIGN.md` 的「macOS 27 風格」。圓角與高度是估的,沒有在 macOS 27 實機比對過。
- 檔名 `Dark…` 是深色,`English…` 是英文;沒有的寫「—」。圖壓成 256 色,取色請用色票,不要從圖上取。
- 名稱、主機與對話都是假資料。
- 沒有註明系統的畫面以 macOS 為例;Windows、Linux 內容相同,外觀照各自的系統,不套玻璃。

## 選定的做法

| 項目 | 選定 | 沒選 |
|---|---|---|
| 聊天列表第二行 | 主機與來源標籤;只有一種來源時只寫主機 | 主機與 Workspace |
| ADE 列右側 | 版本;沒配對寫「未配對」,沒安裝寫「未安裝」 | 「已連接」「還沒連接」 |
| 停止其他來源的聊天 | 有背景工作,或主機說不出有沒有時先問 | 每次都問 |

## 畫面與票

### 聊天列表

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 6 | 聊天列表：有主機離線、還沒選聊天 | [看](NoSelection.png) | — | — | — |

### Orca 頁與主機頁的 ADE

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 311 | Orca：已配對 | [看](Orca.png) | [看](DarkOrca.png) | [看](EnglishOrca.png) | — |
| 312 | 配對 Orca 的步驟 | [看](OrcaConnect.png) | [看](DarkOrcaConnect.png) | [看](EnglishOrcaConnect.png) | — |
| 313 | Orca：未安裝、沒在執行、要重新配對、要更新與不明 | [看](OrcaStates.png) | [看](DarkOrcaStates.png) | [看](EnglishOrcaStates.png) | — |
| 314 | 單台主機的「ADE」區 | [看](HostAdeStates.png) | [看](DarkHostAdeStates.png) | [看](EnglishHostAdeStates.png) | — |

### 選工具、來源標籤、空列表與「＋」選單

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 315 | 選一個工具 | [看](ChooseTool.png) | [看](DarkChooseTool.png) | [看](EnglishChooseTool.png) | — |
| 316 | 聊天列表的來源標籤 | [看](ListTags.png) | [看](DarkListTags.png) | [看](EnglishListTags.png) | — |
| 317 | 空列表與提示 | [看](EmptyLists.png) | [看](DarkEmptyLists.png) | [看](EnglishEmptyLists.png) | — |
| 318 | 「＋」選單：依主機能新增的種類 | [看](PlusMenu.png) | [看](DarkPlusMenu.png) | [看](EnglishPlusMenu.png) | — |

### 在專案中新增、新增 Bot 與 Bot 群組

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 319 | 在專案中新增 | [看](NewInProject.png) | [看](DarkNewInProject.png) | [看](EnglishNewInProject.png) | — |
| 320 | 新增 Bot | [看](NewBot.png) | [看](DarkNewBot.png) | [看](EnglishNewBot.png) | — |
| 321 | 新增 Bot 群組 | [看](NewBotGroup.png) | [看](DarkNewBotGroup.png) | [看](EnglishNewBotGroup.png) | — |
| 322 | 新增：失敗、結果不明與不能新增 | [看](NewItemStates.png) | [看](DarkNewItemStates.png) | [看](EnglishNewItemStates.png) | — |

### 已加入主機、Bot 群組對話與依能力顯示

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 323 | 加入主機後：還沒有能用的工具 | [看](HostReadyNoTool.png) | [看](DarkHostReadyNoTool.png) | [看](EnglishHostReadyNoTool.png) | — |
| 324 | 對 Bot 群組發言 | [看](GroupChat.png) | [看](DarkGroupChat.png) | [看](EnglishGroupChat.png) | — |
| 325 | 其他來源的聊天：依能力顯示的選單、用量與終端機 | [看](OtherSource.png) | [看](DarkOtherSource.png) | [看](EnglishOtherSource.png) | — |

### 編輯連線方式、選單與新增資料夾

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 326 | 編輯連線方式 | [看](EditConnection.png) | [看](DarkEditConnection.png) | [看](EnglishEditConnection.png) | — |
| 327 | 加入主機後：Orca 還沒配對 | [看](HostReadyConnect.png) | [看](DarkHostReadyConnect.png) | [看](EnglishHostReadyConnect.png) | — |
| 328 | 新增的選單：專案、工作區與打開方式 | [看](NewItemMenus.png) | [看](DarkNewItemMenus.png) | [看](EnglishNewItemMenus.png) | — |
| 329 | 新增資料夾，再加入成專案 | [看](NewFolder.png) | [看](DarkNewFolder.png) | [看](EnglishNewFolder.png) | — |
| 330 | 編輯連線方式：SSH、中繼、測試與失敗 | [看](EditConnectionStates.png) | [看](DarkEditConnectionStates.png) | [看](EnglishEditConnectionStates.png) | — |

### Windows、Linux 不同的地方

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 331 | 配對 Orca 的步驟（Windows） | [看](OrcaConnectWin.png) | [看](DarkOrcaConnectWin.png) | — | — |
| 332 | 配對 Orca 的步驟（主機是 Linux） | [看](OrcaConnectLinux.png) | [看](DarkOrcaConnectLinux.png) | — | — |
| 333 | 「＋」選單與來源標籤（Windows、Linux） | [看](PlusMenuWin.png) | [看](DarkPlusMenuWin.png) | — | — |
| 334 | 選一個工具（Windows、Linux） | [看](ChooseToolWin.png) | [看](DarkChooseToolWin.png) | — | — |
| 335 | 在專案中新增（Windows、Linux） | [看](NewInProjectWin.png) | [看](DarkNewInProjectWin.png) | — | — |
| 336 | 編輯連線方式（Windows、Linux） | [看](EditConnectionWin.png) | [看](DarkEditConnectionWin.png) | — | — |
| 337 | 設定「關於」（Windows、Linux） | [看](AboutWin.png) | [看](DarkAboutWin.png) | — | #130 |

### 檔案視窗的主選單

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 338 | 檔案視窗的「檔案」選單（macOS） | [看](FilesMenuBar.png) | [看](DarkFilesMenuBar.png) | [看](EnglishFilesMenuBar.png) | #135 |
| 339 | 檔案視窗的「編輯」選單，與不能用的項目（macOS） | [看](FilesMenuBarStates.png) | [看](DarkFilesMenuBarStates.png) | [看](EnglishFilesMenuBarStates.png) | #135 |

### 停止其他來源的聊天

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 346 | 停止 Orca 的聊天：背景工作會一起停 | [看](OrcaStop.png) | [看](DarkOrcaStop.png) | [看](EnglishOrcaStop.png) | #152 |

## 看圖時要注意

- 6:所有出現聊天列表的畫面都照這裡,不顯示 Workspace;Workspace 仍在聊天的標題列。
- 311:已配對的頁面不顯示「重新配對」;說明只寫聊天,因為不是每個工具都有 Bot。
- 313:未安裝時沒有「安裝步驟」按鈕,主機沒有提供各工具的安裝網址。
- 311–325:多數要等主機或連線套件補上能力才做得出來,開規格時再確認。
- 315、323:「之後也能加另一個」改成「之後也能再加其他工具」,工具可能不只兩個。315 另外有「返回」。
- 346:停止的各種結果見[聊天面板](../chat-panel/README.md)的 345。
- 338、339:macOS 的選單列少了「前往」選單,以[檔案與終端機](../files-and-terminal/README.md)的 376 為準。
