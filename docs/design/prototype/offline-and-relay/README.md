# 離線閱讀、診斷與部署中繼的定案畫面

擁有者於 2026-12-29 確認定案。規格是 #78,原型的票是 #142。**#143–#145 已實作,其他都還沒。**

- 來自拋棄式原型 [Purrdr 桌面版畫面原型](https://claude.ai/artifact/FmEmAzCKd8DYuzRJUFUk1a)(只有擁有者能打開)。編號和原型裡的相同。
- 圖和 [`DESIGN.md`](../../../../DESIGN.md) 衝突時,以 `DESIGN.md` 為準;行為以 #78 為準。
- macOS 的樣式見 `DESIGN.md` 的「macOS 27 風格」。圓角與高度是估的,沒有在 macOS 27 實機比對過。
- 檔名 `Dark…` 是深色,`English…` 是英文;沒有的寫「—」。圖壓成 256 色,取色請用色票,不要從圖上取。
- 名稱、主機與對話都是假資料。
- 沒有註明系統的畫面以 macOS 為例;Windows、Linux 內容相同,外觀照各自的系統,不套玻璃。

## 選定的做法

| 項目 | 選定 | 沒選 |
|---|---|---|
| ⑪ 中繼服務放哪裡 | 設定「主機」裡 | 自己一個分頁 |
| 沒送出的訊息 | 「再送一次」「刪除」,「放回輸入框」在右鍵選單 | 「放回輸入框」「刪除」 |
| 權杖快到期 | 中繼服務那一區最上面說明,30、7、1 天各通知一次 | 每次打開都跳視窗 |

## 畫面與票

### 離線看對話

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 240 | 主機離線：看讀過的對話 | [看](OfflineChat.png) | [看](DarkOfflineChat.png) | [看](EnglishOfflineChat.png) | #143 |
| 241 | 重新打開：先顯示上次的對話 | [看](OfflineRestart.png) | [看](DarkOfflineRestart.png) | [看](EnglishOfflineRestart.png) | #143 |
| 242 | 離線內容：更新、沒存的部分與沒有內容 | [看](OfflineStates.png) | [看](DarkOfflineStates.png) | [看](EnglishOfflineStates.png) | #143 |

### 離線內容的設定

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 243 | 設定「一般」：離線內容 | [看](OfflineSettings.png) | [看](DarkOfflineSettings.png) | [看](EnglishOfflineSettings.png) | #143 |
| 244 | 清除離線內容前先確認 | [看](OfflineClear.png) | [看](DarkOfflineClear.png) | [看](EnglishOfflineClear.png) | #143 |
| 245 | 關閉離線內容前先確認 | [看](OfflineTurnOff.png) | [看](DarkOfflineTurnOff.png) | [看](EnglishOfflineTurnOff.png) | #143 |
| 246 | 離線內容的設定：關閉、空白與失敗 | [看](OfflineSettingsStates.png) | [看](DarkOfflineSettingsStates.png) | [看](EnglishOfflineSettingsStates.png) | #143 |

### 離線排隊

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 247 | 離線時送出：訊息排隊中 | [看](QueuedMessages.png) | [看](DarkQueuedMessages.png) | [看](EnglishQueuedMessages.png) | #144 |
| 248 | 連上後：排太久的訊息沒有送出 | [看](QueuedNotSent.png) | [看](DarkQueuedNotSent.png) | [看](EnglishQueuedNotSent.png) | #144 |
| 249 | 排隊的訊息：沒送出的原因與不能排隊的時候 | [看](QueuedStates.png) | [看](DarkQueuedStates.png) | [看](EnglishQueuedStates.png) | #144 |

### 意外關閉與診斷記錄

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 250 | 意外關閉後的提示 | [看](CrashNotice.png) | [看](DarkCrashNotice.png) | [看](EnglishCrashNotice.png) | #145 |
| 251 | 「輔助說明」選單的匯出診斷記錄（macOS） | [看](HelpExport.png) | [看](DarkHelpExport.png) | [看](EnglishHelpExport.png) | #145 |
| 252 | 匯出診斷記錄前：包含與不包含什麼 | [看](DiagnosticExport.png) | [看](DarkDiagnosticExport.png) | [看](EnglishDiagnosticExport.png) | #145 |
| 253 | 診斷記錄：儲存、結果與提示規則 | [看](DiagnosticStates.png) | [看](DarkDiagnosticStates.png) | [看](EnglishDiagnosticStates.png) | #145 |

### 設定中繼

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 254 | 設定「主機」：中繼服務 | [看](RelayInHosts.png) | [看](DarkRelayInHosts.png) | [看](EnglishRelayInHosts.png) | #146 |
| 255 | 設定中繼：建立與貼上權杖 | [看](RelaySetup.png) | [看](DarkRelaySetup.png) | [看](EnglishRelaySetup.png) | #146 |
| 256 | 設定中繼：進度 | [看](RelayDeploying.png) | [看](DarkRelayDeploying.png) | [看](EnglishRelayDeploying.png) | #146 |
| 257 | 設定中繼：選帳號、失敗原因與中斷 | [看](RelayDeployStates.png) | [看](DarkRelayDeployStates.png) | [看](EnglishRelayDeployStates.png) | #146 |

### 讓主機使用中繼

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 258 | 中繼準備好了：接著讓主機使用 | [看](RelayReady.png) | [看](DarkRelayReady.png) | [看](EnglishRelayReady.png) | #146 |
| 259 | 在主機執行的指令與設定碼 | [看](RelayHostCode.png) | [看](DarkRelayHostCode.png) | [看](EnglishRelayHostCode.png) | #146 |
| 260 | 在主機設定中繼：結果與其他情況 | [看](RelayHostCodeStates.png) | [看](DarkRelayHostCodeStates.png) | [看](EnglishRelayHostCodeStates.png) | #146 |

### 中繼服務與用量

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 261 | 中繼服務的頁面（整頁內容） | [看](RelayService.png) | [看](DarkRelayService.png) | [看](EnglishRelayService.png) | #147 |
| 262 | 更新中繼前：會不會中斷 | [看](RelayUpdate.png) | [看](DarkRelayUpdate.png) | [看](EnglishRelayUpdate.png) | #147 |
| 263 | 更新中繼：結果、手機設定的中繼與權杖到期 | [看](RelayUpdateStates.png) | [看](DarkRelayUpdateStates.png) | [看](EnglishRelayUpdateStates.png) | #147 |
| 264 | 刪除中繼前：列出受影響的主機 | [看](RelayDelete.png) | [看](DarkRelayDelete.png) | [看](EnglishRelayDelete.png) | #147 |
| 265 | 移除與刪除中繼：確認與結果 | [看](RelayRemoveStates.png) | [看](DarkRelayRemoveStates.png) | [看](EnglishRelayRemoveStates.png) | #147 |
| 266 | 中繼用量：讀取時間與多個帳號 | [看](RelayUsageStates.png) | [看](DarkRelayUsageStates.png) | [看](EnglishRelayUsageStates.png) | #148 |

### Windows、Linux 不同的地方

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 267 | 「輔助說明」的匯出診斷記錄（Windows、Linux） | [看](HelpExportWin.png) | [看](DarkHelpExportWin.png) | [看](EnglishHelpExportWin.png) | #145 |
| 268 | 匯出診斷記錄（Windows、Linux） | [看](DiagnosticExportWin.png) | [看](DarkDiagnosticExportWin.png) | [看](EnglishDiagnosticExportWin.png) | #145 |
| 269 | 設定中繼：權杖存放的地方（Windows） | [看](RelaySetupWin.png) | [看](DarkRelaySetupWin.png) | [看](EnglishRelaySetupWin.png) | #146 |
| 270 | 設定中繼：權杖存放的地方（Linux） | [看](RelaySetupLinux.png) | [看](DarkRelaySetupLinux.png) | [看](EnglishRelaySetupLinux.png) | #146 |

### 權杖快到期

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 377 | 設定「主機」：權杖快到期 | [看](TokenExpiring.png) | [看](DarkTokenExpiring.png) | [看](EnglishTokenExpiring.png) | #146 |
| 378 | 權杖到期：通知與說明 | [看](TokenExpiringStates.png) | [看](DarkTokenExpiringStates.png) | [看](EnglishTokenExpiringStates.png) | #146 |

## 看圖時要注意

- 242:「圖片沒有存」的卡片,Agent 給的圖片與檔案也用;有說明文字或檔名時,標題寫那些。
- 247–249 是離線時的排隊,和已決定不做的「做完再送」是兩件事。
- 249:「可能已經送到」的訊息用「收起」「再送一次」,不自動重送。
- 378:通知設定的「Cloudflare 權杖快到期」預設開;[設定的「通知」分頁](../notifications/README.md)的圖沒有這一項。
