# 新增主機與連線方式的定案畫面

擁有者於 2026-12-29 確認定案。照程式已有的功能補齊的畫面,沒有另外的規格。

- 來自拋棄式原型 [Purrdr 桌面版畫面原型](https://claude.ai/artifact/FmEmAzCKd8DYuzRJUFUk1a)(只有擁有者能打開)。編號和原型裡的相同。
- 圖和 [`DESIGN.md`](../../../../DESIGN.md) 衝突時,以 `DESIGN.md` 為準。
- macOS 的樣式見 `DESIGN.md` 的「macOS 27 風格」。圓角與高度是估的,沒有在 macOS 27 實機比對過。
- 檔名 `Dark…` 是深色,`English…` 是英文;沒有的寫「—」。圖壓成 256 色,取色請用色票,不要從圖上取。
- 名稱、主機與對話都是假資料。
- 沒有註明系統的畫面以 macOS 為例;Windows、Linux 內容相同,外觀照各自的系統,不套玻璃。

## 畫面

### 既有的畫面

| 編號 | 畫面 | 淺色 | 深色 | 英文 |
|---|---|---|---|---|
| 2 | 新增主機：首頁 | [看](AddHost.png) | [看](DarkAddHost.png) | [看](EnglishAddHost.png) |
| 3 | 新增主機：驗證碼 | [看](AddHostCode.png) | [看](DarkAddHostCode.png) | [看](EnglishAddHostCode.png) |
| 4 | 新增主機：失敗 | [看](AddHostFailed.png) | [看](DarkAddHostFailed.png) | [看](EnglishAddHostFailed.png) |
| 5 | 新增主機：完成 | [看](HostReady.png) | [看](DarkHostReady.png) | [看](EnglishHostReady.png) |
| 18 | 設定：主機 | [看](SettingsHosts.png) | [看](DarkSettingsHosts.png) | [看](EnglishSettingsHosts.png) |
| 19 | 移除主機 | [看](RemoveHost.png) | — | — |

### 新增主機：開始與連線

| 編號 | 畫面 | 淺色 | 深色 | 英文 |
|---|---|---|---|---|
| 137 | 新增主機：這台電腦的主機服務沒有在執行 | [看](AddHostStopped.png) | [看](DarkAddHostStopped.png) | [看](EnglishAddHostStopped.png) |
| 138 | 新增主機：這台電腦沒有安裝主機服務 | [看](AddHostPlain.png) | [看](DarkAddHostPlain.png) | [看](EnglishAddHostPlain.png) |
| 139 | 貼上連結：各種狀態 | [看](AddHostLinks.png) | [看](DarkAddHostLinks.png) | [看](EnglishAddHostLinks.png) |
| 140 | 新增主機：正在連上主機 | [看](AddHostConnecting.png) | [看](DarkAddHostConnecting.png) | [看](EnglishAddHostConnecting.png) |
| 141 | 新增主機：連不到時詢問要不要經中繼 | [看](AddHostRelay.png) | [看](DarkAddHostRelay.png) | [看](EnglishAddHostRelay.png) |

### 新增主機：位址、指紋與 SSH

| 編號 | 畫面 | 淺色 | 深色 | 英文 |
|---|---|---|---|---|
| 142 | 新增主機：輸入位址與配對碼 | [看](AddHostAddress.png) | [看](DarkAddHostAddress.png) | [看](EnglishAddHostAddress.png) |
| 143 | 新增主機：比對指紋（HTTPS） | [看](AddHostFingerprint.png) | [看](DarkAddHostFingerprint.png) | [看](EnglishAddHostFingerprint.png) |
| 144 | 新增主機：使用 SSH | [看](AddHostSsh.png) | [看](DarkAddHostSsh.png) | [看](EnglishAddHostSsh.png) |
| 145 | 新增主機：比對指紋（SSH） | [看](AddHostSshKey.png) | [看](DarkAddHostSshKey.png) | [看](EnglishAddHostSshKey.png) |
| 146 | 新增主機：SSH 指紋和之前不同，停下來 | [看](AddHostSshChanged.png) | [看](DarkAddHostSshChanged.png) | [看](EnglishAddHostSshChanged.png) |
| 147 | 新增主機：其他狀態 | [看](AddHostSteps.png) | [看](DarkAddHostSteps.png) | [看](EnglishAddHostSteps.png) |

### 新增主機：驗證碼與完成

| 編號 | 畫面 | 淺色 | 深色 | 英文 |
|---|---|---|---|---|
| 150 | 這台主機已經加入過：詢問要不要加為連線方式 | [看](AddHostSame.png) | [看](DarkAddHostSame.png) | [看](EnglishAddHostSame.png) |

### 新增主機：失敗一覽

| 編號 | 畫面 | 淺色 | 深色 | 英文 |
|---|---|---|---|---|
| 152 | 失敗頁：其他代表性的情況 | [看](AddHostFailedMore.png) | [看](DarkAddHostFailedMore.png) | [看](EnglishAddHostFailedMore.png) |
| 153 | 失敗頁一覽：連結、位址與配對碼 | [看](AddHostFailTable.png) | [看](DarkAddHostFailTable.png) | [看](EnglishAddHostFailTable.png) |
| 154 | 失敗頁一覽：這台電腦、SSH | [看](AddHostFailTableSsh.png) | [看](DarkAddHostFailTableSsh.png) | [看](EnglishAddHostFailTableSsh.png) |

### 新增連線方式與主機頁

| 編號 | 畫面 | 淺色 | 深色 | 英文 |
|---|---|---|---|---|
| 155 | 為已有的主機新增連線方式 | [看](AddConnection.png) | [看](DarkAddConnection.png) | [看](EnglishAddConnection.png) |
| 156 | 新增連線方式：完成 | [看](AddConnectionDone.png) | [看](DarkAddConnectionDone.png) | [看](EnglishAddConnectionDone.png) |
| 157 | 完成頁：其他情況 | [看](AddConnectionStates.png) | [看](DarkAddConnectionStates.png) | [看](EnglishAddConnectionStates.png) |
| 159 | 設定「主機」：各種狀態 | [看](HostStates.png) | [看](DarkHostStates.png) | [看](EnglishHostStates.png) |

### 連線方式頁

| 編號 | 畫面 | 淺色 | 深色 | 英文 |
|---|---|---|---|---|
| 160 | 連線方式頁（整頁內容） | [看](Connections.png) | [看](DarkConnections.png) | [看](EnglishConnections.png) |
| 161 | 連線方式頁：「⋯」選單 | [看](ConnectionsMenu.png) | [看](DarkConnectionsMenu.png) | [看](EnglishConnectionsMenu.png) |
| 162 | 連線方式頁：備援中 | [看](ConnectionsBackup.png) | [看](DarkConnectionsBackup.png) | [看](EnglishConnectionsBackup.png) |
| 163 | 連線方式：各種狀態 | [看](ConnectionStates.png) | [看](DarkConnectionStates.png) | [看](EnglishConnectionStates.png) |
| 164 | 移除目前使用的連線方式 | [看](ConnectionRemove.png) | [看](DarkConnectionRemove.png) | [看](EnglishConnectionRemove.png) |
| 165 | 移除連線方式：其他情況 | [看](ConnectionRemoveMore.png) | [看](DarkConnectionRemoveMore.png) | [看](EnglishConnectionRemoveMore.png) |

### 新增主機與主機頁（Windows）

| 編號 | 畫面 | 淺色 | 深色 | 英文 |
|---|---|---|---|---|
| 166 | 新增主機：首頁（Windows） | [看](AddHostWin.png) | [看](DarkAddHostWin.png) | — |
| 167 | 新增主機：首頁（Linux） | [看](AddHostLinux.png) | — | — |
| 168 | 設定「主機」（Windows） | [看](SettingsHostsWin.png) | [看](DarkSettingsHostsWin.png) | — |
| 169 | 連線方式頁（Windows、Linux） | [看](ConnectionsWin.png) | [看](DarkConnectionsWin.png) | — |

## 看圖時要注意

- 文字以程式的 `text.rs` 為準。
- 主視窗工具列沒有「主機」按鈕、設定沒有「關於」分頁(只有 macOS)是新的決定,程式還沒改,見 `DESIGN.md` 的「還沒實作的定案規則」。
