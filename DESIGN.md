# 畫面設計

主色系和 Purrdr iOS App 相同;版面依 macOS 慣例,並參考開源的 herdr 桌面版 [Sheprd](https://github.com/sheprd-labs/sheprd)(只參考版面,沒有沿用程式碼)。

## 顏色

- 唯一來源是 iOS App 匯出的色票 `crates/purrdr-desktop-core/design/tokens.json`,**不要手改**。目前的內容來自 purrdr.ios commit `2a2c1980a0488570345f25eaad71b2b24266b520` 的 `docs/design/tokens.json`。更新時在 purrdr.ios 執行 `git show <commit>:docs/design/tokens.json`,整個檔案換掉,並改這裡的 commit。
- 畫面以用途取色,不寫色碼。需要新的用途時,在核心的 `palette.rs` 加一個 `Token`。
- 元件庫的顏色全部由 `theme.rs` 換成色票,測試會擋下漏掉的顏色。

| 用途 | 色票 |
|---|---|
| 主要按鈕、開關、選取的圓點 | `accent` 配 `on-accent` |
| 綠色文字、連結、鍵盤焦點 | `accent-text` |
| 內容區底 | `surface-chat` |
| 側欄底、選取列底 | `surface-list`、`surface-selected`(不用整片主色) |
| 設定頁底、卡片底 | `page`、`surface-card` |
| 主要文字、次要文字 | `ink`、`ink-secondary` |
| 停用的按鈕 | `disabled-fill` 配 `ink-secondary` |
| 滑過與按下 | `pressed-wash` |
| 需要你、工作中、完成與閒置 | `status-needs-you`、`status-working`、`status-idle` |
| 錯誤與破壞性動作 | `destructive` |

- 外觀可跟隨系統、淺色或深色,立即生效。
- 增加對比:macOS 開啟「增加對比」時用色票的高對比值,從系統設定切回 Purrdr 時更新。Windows、Linux 還讀不到這個設定。

## 尺寸

字級、間距、圓角、標題列高度與視窗大小集中在 `crates/purrdr-desktop/src/layout.rs`;側欄、側欄列、標題列、卡片與文字樣式集中在 `parts.rs`。畫面不自己寫數字。視窗與側欄寬度的規則(多寬算兩欄、可調範圍)在核心。

- 桌面密度:內文 13 點、小標 11 點、標題 15 點。
- 用系統字型;程式碼與終端機用等寬字型。

## 主視窗

- 左側欄、右內容兩欄。側欄預設 260 點,可拖曳到 200–400,可收合;寬度與收合狀態會記住。
- 視窗窄於 720 點時一次只顯示一欄,標題列左邊有返回。這時切換欄位不影響記住的收合狀態。
- 標題列透明,和下方的側欄與內容連成一體;空白處可拖動視窗,點兩下照系統設定動作。macOS 用系統的紅黃綠按鈕,Windows、Linux 的按鈕照各自的位置。
- 側欄上方是聊天,最下方是新增主機;Windows、Linux 另有選單鈕。
- 沒有主機或沒選聊天時,內容區置中顯示標題、一句說明與一個主要按鈕。
- 不做左側圖示列、分頁、分割窗與狀態列。

## 設定

- 獨立視窗,同時只有一個。左側分類、右側內容;改了立即生效,沒有儲存鈕。
- 分類:一般(語言)、外觀、關於(版本與第三方授權)。
- 存不起來時照樣生效,並在頁面說明下次開啟會恢復。

## 選單與鍵盤

macOS 用系統選單列;Windows、Linux 從側欄底部的選單鈕進入。只列出能用的項目。

| 動作 | macOS | Windows、Linux |
|---|---|---|
| 設定 | Cmd+, | Ctrl+, |
| 顯示或隱藏側邊欄 | Ctrl+Cmd+S | Ctrl+Shift+B |
| 關閉視窗 | Cmd+W | Ctrl+Shift+W |
| 結束 | Cmd+Q | Ctrl+Shift+Q |

保留給之後的功能,做好才加:新增主機(Cmd+N、Ctrl+Shift+N)、搜尋聊天(Cmd+F、Ctrl+Shift+F)。

- macOS 關閉主視窗後程式繼續執行,點 Dock 圖示再打開;Windows、Linux 關閉主視窗就結束。

## 文字

- 寫給不熟悉技術的人看:說能做什麼,不解釋原理。
- 還不能用的功能,按鈕停用並直接說明。
- 英文是開發語言,另有繁體中文(台灣用語)。文字都在核心的 `text.rs`,兩種語言寫在一起。
