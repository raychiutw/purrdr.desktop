# 主機管理、核准新裝置與用量的定案畫面

擁有者於 2026-12-29 確認定案。規格是 #76,原型的票是 #121。單台主機的頁面與圖示已由 #122 實作,連線測試已由 #128 實作,主機服務的更新與 herdr 的安裝、啟動已由 #123 實作,Agent 整合已由 #125 實作,已配對裝置已由 #126 實作,用 SSH 安裝主機服務已由 #124 實作,核准新裝置已由 #127 實作,Tailscale 重新登入已由 #184 實作,用量分頁的方案用量已由 #130 實作,`purrdr://` 連結已由 #129 實作,每日流量與各主機中繼的圖表已由 #131 實作,「關於」視窗已由 #171 實作。

- 來自拋棄式原型 [Purrdr 桌面版畫面原型](https://claude.ai/artifact/FmEmAzCKd8DYuzRJUFUk1a)(只有擁有者能打開)。編號和原型裡的相同。
- 圖和 [`DESIGN.md`](../../../../DESIGN.md) 衝突時,以 `DESIGN.md` 為準;行為以 #76 為準。
- macOS 的樣式見 `DESIGN.md` 的「macOS 27 風格」。圓角與高度是估的,沒有在 macOS 27 實機比對過。
- 檔名 `Dark…` 是深色,`English…` 是英文;沒有的寫「—」。圖壓成 256 色,取色請用色票,不要從圖上取。
- 名稱、主機與對話都是假資料。
- 沒有註明系統的畫面以 macOS 為例;Windows、Linux 內容相同,外觀照各自的系統,不套玻璃。

## 選定的做法

| 項目 | 選定 | 沒選 |
|---|---|---|
| ⑩ 用量分頁的方案用量 | 圓環,和聊天面板一致 | 長條 |
| 核准新裝置 | 輸入新裝置上的 6 位數驗證碼 | 兩邊比對 |
| 核准的按鈕 | 「允許」「不允許」 | 「核准」「拒絕」「稍後」 |
| macOS 的「關於」 | 獨立的小視窗 | 設定裡的一個分頁 |
| 一次清除多台 | 按「選取多台⋯」才出現勾選框 | 一直顯示勾選框 |
| 帳號的電子郵件 | 沿用 231 的開關,預設遮住 | 點郵件才顯示 |
| 每日流量 | 長條圖,收到用實色、送出用斜線 | 每台主機一種顏色 |
| 各主機的中繼用量 | 橫條加主機名稱與數字 | 圓餅圖 |

## 畫面與票

### 關於

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 20 | 關於 Purrdr：從 Purrdr 選單打開 | [看](SettingsAbout.png) | [看](DarkSettingsAbout.png) | [看](EnglishSettingsAbout.png) | #130 |

### 單台主機與圖示

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 195 | 設定「主機」：點一台打開它的頁面 | [看](HostList.png) | [看](DarkHostList.png) | [看](EnglishHostList.png) | #122 |
| 196 | 單台主機的頁面（整頁內容） | [看](Host.png) | [看](DarkHost.png) | [看](EnglishHost.png) | #122 |
| 197 | 選擇主機圖示 | [看](HostIcon.png) | [看](DarkHostIcon.png) | [看](EnglishHostIcon.png) | #122 |
| 198 | 主機圖示出現的地方，與重新命名 | [看](HostIconPlaces.png) | [看](DarkHostIconPlaces.png) | [看](EnglishHostIconPlaces.png) | #122 |
| 199 | 單台主機：未連上 | [看](HostOffline.png) | [看](DarkHostOffline.png) | [看](EnglishHostOffline.png) | #122 |
| 200 | 單台主機：唯讀裝置 | [看](HostReadOnly.png) | [看](DarkHostReadOnly.png) | [看](EnglishHostReadOnly.png) | #122 |

### 主機服務與更新頻道

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 201 | 主機服務：有新版 | [看](HostService.png) | [看](DarkHostService.png) | [看](EnglishHostService.png) | #123 |
| 202 | 更新主機服務前：會中斷什麼 | [看](HostServiceUpdate.png) | [看](DarkHostServiceUpdate.png) | [看](EnglishHostServiceUpdate.png) | #123 |
| 203 | 主機服務：更新中、結果與不能更新的時候 | [看](HostServiceStates.png) | [看](DarkHostServiceStates.png) | [看](EnglishHostServiceStates.png) | #123 |
| 204 | 更新頻道 | [看](HostServiceChannel.png) | [看](DarkHostServiceChannel.png) | [看](EnglishHostServiceChannel.png) | #123 |
| 205 | 更新頻道：改之前先問 | [看](HostServiceChannelAsk.png) | [看](DarkHostServiceChannelAsk.png) | [看](EnglishHostServiceChannelAsk.png) | #123 |

### 更新 herdr

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 206 | herdr：有新版 | [看](Herdr.png) | [看](DarkHerdr.png) | [看](EnglishHerdr.png) | #123 |
| 207 | 更新 herdr 前：會中斷什麼 | [看](HerdrUpdate.png) | [看](DarkHerdrUpdate.png) | [看](EnglishHerdrUpdate.png) | #123 |
| 208 | herdr：更新中、結果與沒準備好的時候 | [看](HerdrStates.png) | [看](DarkHerdrStates.png) | [看](EnglishHerdrStates.png) | #123 |

### 安裝與移除主機服務

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 209 | 用 SSH 安裝主機服務：先列出會改變什麼 | [看](HostInstall.png) | [看](DarkHostInstall.png) | [看](EnglishHostInstall.png) | #124 |
| 210 | 安裝主機服務：進度 | [看](HostInstalling.png) | [看](DarkHostInstalling.png) | [看](EnglishHostInstalling.png) | #124 |
| 211 | 安裝主機服務：結果與下一步 | [看](HostInstallStates.png) | [看](DarkHostInstallStates.png) | [看](EnglishHostInstallStates.png) | #124 |
| 212 | 這台電腦：只顯示安裝指令 | [看](HostInstallHere.png) | [看](DarkHostInstallHere.png) | [看](EnglishHostInstallHere.png) | #124 |
| 213 | 移除主機服務前先確認 | [看](HostServiceRemove.png) | [看](DarkHostServiceRemove.png) | [看](EnglishHostServiceRemove.png) | #124 |
| 214 | 移除主機服務：結果 | [看](HostServiceRemoveStates.png) | [看](DarkHostServiceRemoveStates.png) | [看](EnglishHostServiceRemoveStates.png) | #124 |

### Agent 整合與已配對裝置

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 215 | Agent 整合 | [看](HostAgents.png) | [看](DarkHostAgents.png) | [看](EnglishHostAgents.png) | #125 |
| 216 | Agent 整合：需要處理與不能改的時候 | [看](HostAgentStates.png) | [看](DarkHostAgentStates.png) | [看](EnglishHostAgentStates.png) | #125 |
| 217 | 已配對裝置 | [看](PairedDevices.png) | [看](DarkPairedDevices.png) | [看](EnglishPairedDevices.png) | #126 |
| 218 | 清除裝置授權前先確認 | [看](PairedDevicesClear.png) | [看](DarkPairedDevicesClear.png) | [看](EnglishPairedDevicesClear.png) | #126 |
| 219 | 已配對裝置：結果與不能清除的時候 | [看](PairedDevicesStates.png) | [看](DarkPairedDevicesStates.png) | [看](EnglishPairedDevicesStates.png) | #126 |

### 核准新裝置

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 220 | 核准新裝置 | [看](ApproveDevice.png) | [看](DarkApproveDevice.png) | [看](EnglishApproveDevice.png) | #127 |
| 221 | 核准新裝置：各種狀態 | [看](ApproveDeviceStates.png) | [看](DarkApproveDeviceStates.png) | [看](EnglishApproveDeviceStates.png) | #127 |
| 222 | 核准新裝置的系統通知 | [看](ApproveDeviceNotif.png) | [看](DarkApproveDeviceNotif.png) | [看](EnglishApproveDeviceNotif.png) | #127 |

### 連線測試與 Tailscale

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 223 | 連線測試：進行中 | [看](ConnectionTest.png) | [看](DarkConnectionTest.png) | [看](EnglishConnectionTest.png) | #128 |
| 224 | 連線測試：有問題的那一步與怎麼處理 | [看](ConnectionTestResult.png) | [看](DarkConnectionTestResult.png) | [看](EnglishConnectionTestResult.png) | #128 |
| 225 | 連線測試：各種連線方式與拷貝的結果 | [看](ConnectionTestStates.png) | [看](DarkConnectionTestStates.png) | [看](EnglishConnectionTestStates.png) | #128 |
| 226 | Tailscale 需要重新登入 | [看](TailscaleSignIn.png) | [看](DarkTailscaleSignIn.png) | [看](EnglishTailscaleSignIn.png) | #184 |
| 227 | Tailscale 登入：其他狀態 | [看](TailscaleStates.png) | [看](DarkTailscaleStates.png) | [看](EnglishTailscaleStates.png) | #184 |

### 點連結打開 Purrdr

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 228 | 點配對連結：填好的新增主機 | [看](LinkAddHost.png) | [看](DarkLinkAddHost.png) | [看](EnglishLinkAddHost.png) | #129 |
| 229 | 看不懂的連結 | [看](LinkUnknown.png) | [看](DarkLinkUnknown.png) | [看](EnglishLinkUnknown.png) | #129 |
| 230 | 連結的其他情況 | [看](LinkStates.png) | [看](DarkLinkStates.png) | [看](EnglishLinkStates.png) | #129 |

### 用量

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 231 | 設定「用量」（整頁內容） | [看](Usage.png) | [看](DarkUsage.png) | [看](EnglishUsage.png) | #130、#131 |
| 232 | 用量：顯示剩餘 | [看](UsageLeft.png) | [看](DarkUsageLeft.png) | [看](EnglishUsageLeft.png) | #130 |
| 233 | 重設流量統計前先確認 | [看](UsageReset.png) | [看](DarkUsageReset.png) | [看](EnglishUsageReset.png) | #131 |
| 234 | 用量：沒有資料、失敗與沒有權杖 | [看](UsageTabStates.png) | [看](DarkUsageTabStates.png) | [看](EnglishUsageTabStates.png) | #130、#131 |

### Windows、Linux 不同的地方

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 235 | 單台主機的頁面（Windows、Linux） | [看](HostWin.png) | [看](DarkHostWin.png) | [看](EnglishHostWin.png) | #122 |
| 236 | 這台電腦：安裝指令（Windows） | [看](HostInstallHereWin.png) | [看](DarkHostInstallHereWin.png) | [看](EnglishHostInstallHereWin.png) | #124 |
| 237 | 這台電腦：安裝指令（Linux） | [看](HostInstallHereLinux.png) | [看](DarkHostInstallHereLinux.png) | [看](EnglishHostInstallHereLinux.png) | #124 |
| 238 | 核准新裝置的系統通知（Windows、Linux） | [看](ApproveDeviceNotifWin.png) | [看](DarkApproveDeviceNotifWin.png) | [看](EnglishApproveDeviceNotifWin.png) | #127 |
| 239 | 設定「用量」（Windows、Linux） | [看](UsageWin.png) | [看](DarkUsageWin.png) | [看](EnglishUsageWin.png) | #130、#131 |

### 一次清除多台裝置

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 368 | 選取多台裝置 | [看](DevicesSelect.png) | [看](DarkDevicesSelect.png) | [看](EnglishDevicesSelect.png) | #126 |
| 369 | 清除多台前先確認 | [看](DevicesSelectAsk.png) | [看](DarkDevicesSelectAsk.png) | [看](EnglishDevicesSelectAsk.png) | #126 |
| 370 | 清除多台：各種狀態 | [看](DevicesSelectStates.png) | [看](DarkDevicesSelectStates.png) | [看](EnglishDevicesSelectStates.png) | #126 |

### 每日流量、中繼用量與電子郵件

| 編號 | 畫面 | 淺色 | 深色 | 英文 | 票 |
|---|---|---|---|---|---|
| 371 | 用量：完整電子郵件、各主機的中繼與每日流量（整頁內容） | [看](UsageCharts.png) | [看](DarkUsageCharts.png) | [看](EnglishUsageCharts.png) | #130、#131、#148 |
| 372 | 每日流量與中繼用量：各種狀態 | [看](UsageChartStates.png) | [看](DarkUsageChartStates.png) | [看](EnglishUsageChartStates.png) | #131、#148 |

## 看圖時要注意

- 196、199、200、235 的「ADE」一列屬於 [Orca 與 ADE](../orca-and-ade/README.md),不在 #76 的範圍。
- 209:列出的改變以主機端完成後的實際項目為準。
- 217:清單下方少了「選取多台⋯」,以 368、370 為準。
- 231:沒有每日流量與各主機中繼的圖表,以 371、372 為準。
- 372:更新到有這項功能的版本之前只有總數,沒有每日的數字。
