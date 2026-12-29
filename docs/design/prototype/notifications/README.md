# 通知、系統匣與靜音的定案畫面

擁有者於 2026-12-28 確認定案。規格是 #56,原型的票是 #58。24–32、44–46 於 2026-12-29 換成目前定案的版本,379 於同一天定案;其中 #164、#165、#167 的部分還沒實作。

macOS 的圖已換成 macOS 27 的樣式,見 `DESIGN.md` 的「macOS 27 風格」。圓角與高度是估的,沒有在 macOS 27 實機比對過。Windows、Linux 只改了通知文字(「Claude Code 需要你」)。

- 來自拋棄式原型 [Purrdr 桌面版畫面原型](https://claude.ai/artifact/FmEmAzCKd8DYuzRJUFUk1a)(只有擁有者能打開)。編號和原型裡的相同。
- 圖和 [`DESIGN.md`](../../../../DESIGN.md) 衝突時,以 `DESIGN.md` 為準;行為以 #56 為準。
- 檔名 `Dark…` 是深色,`English…` 是英文。圖壓成 256 色,取色請用色票,不要從圖上取。
- 名稱、主機與對話都是假資料。

## 畫面與票

### 詢問要不要開啟通知

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 21 | 加入第一台主機後（macOS） | [看](AskMac.png) | [看](DarkAskMac.png) | [看](EnglishAskMac.png) | #61、#69 |
| 22 | 加入第一台主機後（Windows、Linux） | [看](AskOther.png) | [看](DarkAskOther.png) | [看](EnglishAskOther.png) | #61、#69 |
| 23 | 更新前已有主機，更新後第一次打開 | [看](AskUpdated.png) | [看](DarkAskUpdated.png) | [看](EnglishAskUpdated.png) | #61、#69 |

### 設定的「通知」分頁

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 24 | 總開關關閉（預設） | [看](NotifOff.png) | [看](DarkNotifOff.png) | [看](EnglishNotifOff.png) | #59、#164、#167 |
| 25 | 開啟後，實際視窗大小，內容往下捲 | [看](NotifOn.png) | [看](DarkNotifOn.png) | [看](EnglishNotifOn.png) | #59、#62、#65、#66、#164、#165、#167 |
| 26 | 通知被系統擋掉（macOS） | [看](NotifBlockedMac.png) | [看](DarkNotifBlockedMac.png) | [看](EnglishNotifBlockedMac.png) | #61、#164、#167 |
| 27 | 通知被系統擋掉（Windows） | [看](NotifBlockedWin.png) | [看](DarkNotifBlockedWin.png) | [看](EnglishNotifBlockedWin.png) | #61、#164、#167 |
| 28 | 查不到有沒有被擋，固定顯示說明（Linux） | [看](NotifUnknown.png) | [看](DarkNotifUnknown.png) | [看](EnglishNotifUnknown.png) | #61、#164、#167 |
| 29 | 沒有系統匣（Linux） | [看](NotifNoTray.png) | [看](DarkNotifNoTray.png) | [看](EnglishNotifNoTray.png) | #61、#66、#68、#69、#167 |
| 30 | 整頁內容（macOS） | [看](NotifFullMac.png) | [看](DarkNotifFullMac.png) | [看](EnglishNotifFullMac.png) | #59、#62、#65、#66、#67、#69、#164、#165、#167 |
| 31 | 整頁內容（Windows） | [看](NotifFullWin.png) | [看](DarkNotifFullWin.png) | [看](EnglishNotifFullWin.png) | #59、#62、#65、#66、#69、#164、#165、#167 |
| 32 | 整頁內容（Linux，沒有系統匣、通知不支援聲音） | [看](NotifFullLinux.png) | [看](DarkNotifFullLinux.png) | [看](EnglishNotifFullLinux.png) | #59、#61、#62、#65、#66、#68、#69、#164、#165、#167 |

### 系統匣

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 33 | 圖示：沒有點、有點 | [看](TrayIcons.png) | [看](DarkTrayIcons.png) | [看](EnglishTrayIcons.png) | #67 |
| 34 | 選單列的選單（macOS） | [看](TrayMac.png) | [看](DarkTrayMac.png) | [看](EnglishTrayMac.png) | #67 |
| 35 | 系統匣的選單（Windows） | [看](TrayWin.png) | [看](DarkTrayWin.png) | [看](EnglishTrayWin.png) | #67 |
| 36 | 系統匣的選單（Linux） | [看](TrayLinux.png) | [看](DarkTrayLinux.png) | [看](EnglishTrayLinux.png) | #67 |

### 第一次關閉主視窗

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 37 | 關閉前的提示（Windows） | [看](CloseWin.png) | [看](DarkCloseWin.png) | [看](EnglishCloseWin.png) | #68 |
| 38 | 關閉前的提示（Linux） | [看](CloseLinux.png) | [看](DarkCloseLinux.png) | [看](EnglishCloseLinux.png) | #68 |

### 靜音

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 39 | 已靜音的聊天：列表與釘選 | [看](MutedList.png) | [看](DarkMutedList.png) | [看](EnglishMutedList.png) | #64 |
| 40 | 右鍵選單：靜音 | [看](MutedCtxOn.png) | [看](DarkMutedCtxOn.png) | [看](EnglishMutedCtxOn.png) | #64 |
| 41 | 右鍵選單：取消靜音 | [看](MutedCtxOff.png) | [看](DarkMutedCtxOff.png) | [看](EnglishMutedCtxOff.png) | #64 |
| 42 | 「聊天」選單（macOS） | [看](MutedMenuMac.png) | [看](DarkMutedMenuMac.png) | [看](EnglishMutedMenuMac.png) | #64 |
| 43 | 選單鈕（Windows、Linux） | [看](MutedMenuWin.png) | [看](DarkMutedMenuWin.png) | [看](EnglishMutedMenuWin.png) | #64 |

### 系統通知的文字

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 44 | macOS | [看](ToastMac.png) | [看](DarkToastMac.png) | [看](EnglishToastMac.png) | #59、#62、#65；離線與恢復 #63；仍在等你與測試 #164、主機服務有新版 #165、方案用量 #167 |
| 45 | Windows | [看](ToastWin.png) | [看](DarkToastWin.png) | [看](EnglishToastWin.png) | #59、#62、#65；離線與恢復 #63；仍在等你與測試 #164、主機服務有新版 #165、方案用量 #167 |
| 46 | Linux | [看](ToastLinux.png) | [看](DarkToastLinux.png) | [看](EnglishToastLinux.png) | #59、#62、#65；離線與恢復 #63；仍在等你與測試 #164、主機服務有新版 #165、方案用量 #167 |

### 更新失敗、方案用量與主機太舊

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 379 | 通知補充：更新失敗、95% 與主機太舊 | [看](NotifMore.png) | [看](DarkNotifMore.png) | [看](EnglishNotifMore.png) | #164、#165、#167 |

- 「通知」分頁裡的「主機離線與恢復」屬於 #63。
- #60(通知不重複、不過時)沒有自己的畫面。
- 24–32、44–46 裡的「仍在等你」與「傳送測試通知」是 #164,「主機服務有新版」是 #165,「方案用量快用完」是 #167。
- 24–32 沒有「Cloudflare 權杖快到期」(#146),這個開關畫在[中繼](../offline-and-relay/README.md)的 378。

## 三個系統的差異

### 用語

| 用途 | macOS | Windows | Linux |
|---|---|---|---|
| 圖示在哪裡 | 選單列 | 系統匣 | 系統匣 |
| 打開主視窗 | 打開 Purrdr | 開啟 Purrdr(粗體) | 開啟 Purrdr |
| 設定(圖示的選單) | 設定⋯ | 設定 | 設定 |
| 登入時啟動 | 在登入時打開 | 登入時自動啟動 | 登入時自動啟動 |
| 顯示或隱藏圖示 | 在選單列中顯示 | — | — |
| 打開系統的通知設定 | 打開「系統設定」⋯ | 開啟 Windows 設定 | 開啟系統設定 |

英文不分系統的有 Open Purrdr、Open at login;設定在 macOS 是 Settings…,Windows、Linux 是 Settings。打開系統設定依序是 Open System Settings…、Open Windows Settings、Open System Settings。

### 行為與版面

| 項目 | macOS | Windows | Linux |
|---|---|---|---|
| 通知權限的說明 | 被擋時才顯示 | 被擋時才顯示 | 查不到,固定顯示 |
| 提示音 | 系統預設音 | 系統預設音 | 通知服務不支援時停用開關,並說明原因 |
| 圖示的點 | 和圖示同色 | 橘色 | 橘色 |
| 第一次關閉主視窗 | 不提示 | 提示仍在執行、怎麼結束,以及怎麼把圖示從「^」拉出來 | 提示仍在執行、怎麼結束 |
| 沒有系統匣 | 不會發生 | 不會發生 | 關閉主視窗就結束,並說明原因 |
| 設定視窗的按鈕 | 黃、綠變灰 | 只有關閉 | 只有圓形的關閉 |

## 還沒有畫面的狀態

實作時照規格的文字處理,需要新版面時先更新原型:

- 登入項目登記失敗(#69)
- Linux 找不到系統的通知設定可以打開時,只顯示文字(#61)
- 系統匣圖示建立失敗(#67)
