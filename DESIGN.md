# 畫面設計

主色系和 Purrdr iOS App 相同。版面是訊息式的兩欄,依 macOS 慣例([研究](docs/research/macos27-hig-messages.md)),並參考開源的 herdr 桌面版 [Sheprd](https://github.com/sheprd-labs/sheprd)(只參考版面,沒有沿用程式碼)。

逐頁的樣子以[畫面原型](docs/design/prototype/)的截圖為準。它們來自拋棄式原型,不是這個程式的畫面;數字與這份文件衝突時,以這份文件為準。

標「之後」的規則已經定案,功能還沒做。

## 顏色

- 唯一來源是 iOS App 匯出的色票 `crates/purrdr-desktop-core/design/tokens.json`,**不要手改**。目前的內容來自 purrdr.ios commit `2a2c1980a0488570345f25eaad71b2b24266b520` 的 `docs/design/tokens.json`。更新時在 purrdr.ios 執行 `git show <commit>:docs/design/tokens.json`,整個檔案換掉,並改這裡的 commit。
- 畫面以用途取色,不寫色碼。需要新的用途時,在核心的 `palette.rs` 加一個 `Token`。
- 元件庫的顏色全部由 `theme.rs` 換成色票,測試會擋下漏掉的顏色。

| 用途 | 色票 |
|---|---|
| 主要按鈕、開關、選取的圓點 | `accent` 配 `on-accent` |
| 綠色文字、連結、鍵盤焦點 | `accent-text` |
| 內容區底 | `surface-chat` |
| 側欄底 | `surface-list` |
| 選取的聊天與設定分類 | `avatar-3` 配 `on-fill`,半粗體 |
| 同上,清單沒有鍵盤焦點或視窗在背景 | `surface-selected` 配 `ink`,半粗體 |
| 設定頁底、卡片底 | `page`、`surface-card` |
| 主要文字、次要文字 | `ink`、`ink-secondary` |
| 停用的按鈕 | `disabled-fill` 配 `ink-secondary` |
| 滑過與按下 | `pressed-wash` |
| 需要你、工作中、完成與閒置 | `status-needs-you`、`status-working`、`status-idle` |
| 錯誤與破壞性動作 | `destructive` |
| 你的泡泡、Agent 的泡泡 | `bubble-user` 配 `on-bubble-user`、`bubble-agent` 配 `on-bubble-agent` |
| 程式碼與工具步驟的底 | `surface-raised` |
| 程式碼上色 | `syntax-*` |

- 外觀可跟隨系統、淺色或深色,立即生效。
- 增加對比:macOS 開啟「增加對比」時用色票的高對比值,從系統設定切回 Purrdr 時更新。Windows、Linux 還讀不到這個設定。

## 尺寸

字級、間距、圓角、標題列高度與視窗大小集中在 `crates/purrdr-desktop/src/layout.rs`;側欄、側欄列、標題列、卡片與文字樣式集中在 `parts.rs`。畫面不自己寫數字。視窗與側欄寬度的規則(多寬算兩欄、可調範圍)在核心。

- 內文 13 點、最小 10 點;沒有主機時的標題 20 點。
- 控制項預設 28×28 點、最小 20×20 點。
- 用系統字型;程式碼與終端機用等寬字型。

## 主視窗

原型:[沒有主機](docs/design/prototype/Empty.png)、[聊天](docs/design/prototype/Chat.png)、[深色](docs/design/prototype/DarkMain.png)、[Windows](docs/design/prototype/WindowsMain.png)、[窄視窗的列表](docs/design/prototype/NarrowList.png)、[窄視窗的聊天](docs/design/prototype/NarrowChat.png)

- 側欄加內容兩欄。側欄預設 290 點,可拖曳到 240–400,可收合;寬度與收合狀態會記住。
- 視窗窄於 720 點時一次只顯示一欄,標題列左邊有返回。這時切換欄位不影響記住的收合狀態。
- 側欄上方右側是主機(開設定的主機頁)、新增主機與收合;Windows、Linux 的選單鈕在最左邊。側欄收合時,收合鈕(與選單鈕)移到內容區左上。下面是搜尋框,再下面是主機連線提示與聊天列表。側欄底部不放任何東西。
- 標題列透明,和下方的側欄與內容連成一體;空白處可拖動視窗,點兩下照系統設定動作。macOS 用系統的紅黃綠按鈕,Windows、Linux 的按鈕照各自的位置。
- 還沒有主機:置中顯示貓掌、標題、一句說明與「新增主機」。貓掌是 App 圖示的圖形 `crates/purrdr-desktop/assets/paw.svg`,顏色用 `accent`。
- 有主機但沒選聊天:內容區只顯示一句提示。
- 選了聊天:標題是聊天名稱,副標題是主機、Workspace、Agent,太長就截斷。右側的按鈕在對話與終端機之間切換,預設看對話。
- 重開後還原視窗位置、打開的聊天與捲動位置;停在最底的聊天重開後仍在最底。

### 聊天列表

原型:[沒選聊天](docs/design/prototype/NoSelection.png)、[搜尋](docs/design/prototype/Search.png)

- 所有主機的聊天合在一起。最上面是釘選的聊天(頭像加名稱,一列最多三個),不在下面重複;釘選只存在這台電腦,用右鍵選單或「聊天」選單切換。
- 每列是頭像、名稱、最後一句、主機與 Workspace,右側是「需要你」「工作中」或時間。「需要你」排最前面,其餘依最後活動時間。
- 狀態不能只靠顏色,頭像右下角用不同形狀的圖示:需要你是驚嘆號圓點、工作中是缺口圓弧、完成是打勾、閒置是空心圓。主機連不上時不知道狀態,不顯示圖示,右側改顯示時間。
- 頭像的底色由聊天決定,重開後不變。
- 搜尋名稱、Workspace、主機與最後一句。搜尋時只列符合的聊天,上面顯示幾個結果,名稱中符合的字加底色。Return 打開選取的結果,Esc 清除。
- 主機連不上時,搜尋框下面多一列紅色提示與「再試一次」,滑過顯示原因與下一步;重新連線中只有提示。之前讀到的聊天留著。每台主機各自連線與重試,互不影響。
- 列表是空的時候說明原因:還沒有主機、正在讀取、主機上沒有聊天,或主機連不上的原因(例如沒有安裝 herdr)。

### 對話

原型:[聊天](docs/design/prototype/Chat.png)、[深色](docs/design/prototype/DarkMain.png)、[離線](docs/design/prototype/Offline.png)

- 你的訊息靠右、綠底泡泡;Agent 說的話靠左、灰底泡泡。程式碼、表格與工具步驟在泡泡外,靠左。
- 泡泡與卡片最寬約 76%,整欄最寬 840 點。隔一段時間在中間顯示時間。
- 工具步驟連在一起時合成一列,預設收合,寫出工具名稱與步驟數;點一下展開看內容與結果。
- 程式碼標出語言,右上角有「拷貝」;太長的行可左右捲動。Mermaid 等不支援的內容照原文顯示。
- 圖片與 HTML 不載入,圖片只顯示它的說明文字。連結只開 http、https 與 mailto,用系統瀏覽器,滑過顯示完整位址。
- 文字可以跨訊息選取並拷貝,但只限還在畫面附近的訊息,捲遠後選取的內容拷貝不到;滑過訊息時旁邊有「拷貝訊息」。
- 停在最底時跟著最新的訊息;往上讀時畫面不動,下方出現圓形按鈕可回到最新。捲到上面會自動載入更早的訊息。
- 主機離線時,標題列下面多一條橘色提示與「再試一次」,讀過的對話留著。主機服務太舊時,說明怎麼更新並附上指令。
- Agent 工作中時,輸入框上面顯示「工作中」,輸入框裡多一個停止鈕。停止的結果(包括背景還有幾件工作)寫在同一列,再送訊息或 Agent 又開始工作時消失。
- 輸入框最寬 840 點,跟著內容長高,最多 8 行,再多就在框內捲動。只能傳文字,不能附圖片或檔案。
- 送出的訊息立刻出現在最下面,下方小字是「傳送中」「已送達」或沒有送出的原因;對話裡出現同一則後就只留對話裡的。同一個聊天的訊息依序送出。
- 沒有送出的可以「編輯」(放回輸入框)或「再送一次」;不確定有沒有送到的不會自動重送,由使用者選「收起」或「再送一次」。
- 草稿每個聊天各一份,換聊天時留著,只放在記憶體,結束程式就消失。
- 不能傳的時候(離線、只能看、需要更新、herdr 沒有執行、聊天已關閉)輸入框不能打字,下面用一句話說明,打過的字留著。
- 組字中的 Enter、方向鍵與 Esc 都留給輸入法;切換到別的地方時,組到一半的字變成一般文字。
- 打開聊天或從終端機回來時,游標在輸入框;用上下鍵移動選取時留在列表。

之後:

- 核准與提問卡在泡泡外,靠左。

不做:仿 Liquid Glass、自畫系統視窗外框、左側圖示列、分頁、分割窗、狀態列、主題市集。

## 終端機

原型:[終端機](docs/design/prototype/Terminal.png)、[別的裝置接手](docs/design/prototype/TerminalEnded.png)

- 和對話用同一個內容區,不另開分頁。標題列右側的按鈕、「聊天」選單與快速鍵都能切換;在終端機時副標題的 Agent 換成「終端機」。換到別的聊天會先回到對話。切換後鍵盤跟著看得到的那一個;回到對話時,捲動位置與展開的步驟都和離開時一樣。
- 黑底淺灰字,深色與淺色外觀都一樣,16 色和 iOS App 的預設配色相同,定義在核心的 `terminal_colors.rs`。表格線與色塊自己畫,才接得起來;其他字交給等寬字型。
- 主機上的大小跟著視窗,停下來之後才送出。離開終端機、換聊天、關閉或收起視窗時放開,主機才能還原。
- 組字顯示在游標處,用「需要你」的顏色加底線;確認後才送出。切換到別的地方時,沒確認的字會取消。
- 結束、斷線或別的裝置接手時,上方多一條說明與下一步的按鈕,最後的畫面留著。不自動搶回,打過的字不重送。
- 只能看的裝置,上方固定說明「這台電腦只能看,不能操作」。
- 往上捲時,下方出現「回到最新」;打字也會回到最新。
- 按右鍵可以拷貝與貼上。主機送來的內容不能改剪貼簿或視窗標題,也不能開連結。

## 新增主機

原型:[貼上連結](docs/design/prototype/AddHost.png)、[驗證碼](docs/design/prototype/DarkCode.png)、[失敗](docs/design/prototype/AddHostFailed.png)、[完成](docs/design/prototype/HostReady.png)、[主機頁](docs/design/prototype/SettingsHosts.png)、[移除](docs/design/prototype/RemoveHost.png)

- 在主視窗的內容區一步一步進行,不開新視窗;最寬 460 點。窄視窗會換到內容欄。每一步都能取消,取消就作廢那次申請。
- 要在主機執行的指令用等寬字,右邊有「拷貝」。
- 失敗頁固定是:紅色三角形、發生什麼事、下一步、指令、「取消」與「貼上新的連結」。不自動重試。
- 加入已經有的主機時,只更新那一台的登入資料,名稱與釘選不變;新的能用之後才撤銷舊的。
- 登入資料只存在系統的密碼儲存區;存不進去就不加入主機。
- 移除或取消後主機仍可能留著這台電腦時,在主視窗與主機頁說明,並附上確認用的指令,直到按「知道了」。

## 設定

原型:[一般](docs/design/prototype/SettingsGeneral.png)、[外觀](docs/design/prototype/SettingsAppearance.png)、[關於](docs/design/prototype/SettingsAbout.png)、[深色](docs/design/prototype/DarkSettings.png)

- 獨立視窗,同時只有一個,不能最小化或放大。左側分類、右側內容。
- 視窗標題跟著分類變,下次開啟回到上次的分類。
- 改了立即生效,沒有儲存鈕。存不起來時照樣生效,並在頁面說明下次開啟會恢復。
- 分類:一般(語言)、外觀、主機、關於(版本與第三方授權)。
- 主機頁列出每台主機,可就地重新命名、移除(先確認),下面是「新增主機」。副標題是連線狀態;連不上、讀不到或沒有登入資料時,圖示換成紅色三角形,副標題說明原因與下一步,能重試的多一個「再試一次」。

## 選單與鍵盤

macOS 用系統選單列;Windows、Linux 從側欄上方的選單鈕進入。做好的功能暫時不能用時停用、不隱藏;還沒做的不列。

| 動作 | macOS | Windows、Linux | |
|---|---|---|---|
| 設定 | Cmd+, | Ctrl+, | |
| 收合側欄 | Ctrl+Cmd+S | Ctrl+Shift+B | |
| 關閉視窗 | Cmd+W | Ctrl+Shift+W、Alt+F4 | |
| 最小化 | Cmd+M | 用系統的 | |
| 隱藏、隱藏其他 | Cmd+H、Option-Cmd+H | — | |
| 全螢幕 | Control-Cmd+F | F11 | |
| 結束 | Cmd+Q | Ctrl+Shift+Q | |
| 新增主機 | Shift+Cmd+N | Ctrl+Shift+N | |
| 搜尋聊天 | Cmd+F | Ctrl+Shift+F | |
| 下一個、上一個聊天 | Control-Tab、Control-Shift-Tab | 相同 | |
| 切換對話與終端機 | Ctrl+Cmd+T | Ctrl+Shift+T | |
| 在終端機拷貝、貼上 | Cmd+C、Cmd+V | Ctrl+Shift+C、Ctrl+Shift+V | |
| 在終端機往上、往下看一頁 | Shift+Page Up、Shift+Page Down | 相同 | |
| 在列表或搜尋框移動選取 | 上、下 | 相同 | |
| 打開選取的聊天 | Return | Enter | |
| 對話往上、往下一頁 | Page Up、Page Down | 相同 | 在終端機時送到主機 |
| 回到最新的訊息 | End | 相同 | 在終端機時送到主機;輸入框有字時移到行尾 |
| 離開輸入框 | Tab、Shift-Tab | 相同 | |
| 送出、換行 | Return、Shift-Return 或 Option-Return | Enter、Shift+Enter 或 Alt+Enter | 在輸入框 |

- 「聊天」選單:搜尋、下一個、上一個、顯示終端機或對話、釘選或取消釘選。
- 在終端機時,其餘的 Ctrl、Alt 組合鍵、Tab 與功能鍵(包括 F11)都送到主機;上表的快速鍵仍由 Purrdr 處理。
- Cmd+N 留給日後的「新增聊天」,不拿來做別的事。
- macOS 關閉主視窗後程式繼續執行,點 Dock 圖示再打開;Windows、Linux 關閉主視窗就結束。

## 輔助使用

- 全部能用鍵盤操作,遵守減少動態效果與增加對比。
- GPUI 的 VoiceOver 支援程度還沒確認。

## 文字

- 寫給不熟悉技術的人看:說能做什麼,不解釋原理。
- 還不能用的功能,按鈕停用並直接說明。
- 英文是開發語言,另有繁體中文(台灣用語)。文字都在核心的 `text.rs`,兩種語言寫在一起。
