# 系統匣、通知權限與登入項目

查證日期:2026-12-28。對應 purrdr.desktop#57,規格是 #56。

**標記**

- 【執行】用拋棄式小程式實際執行過。macOS 是 Intel Mac 15.8.3、ad-hoc 簽章;Linux 是 Ubuntu 22.04 容器,X11、Xfce 面板、Xfce 通知服務 0.6.3。
- 【建置】只通過 `cargo check`,沒有執行過。
- 【原始碼】、【文件】讀套件原始碼或官方文件得到的,沒有執行。
- 【未確認】還不知道。

Windows 全部沒有執行過。Apple 晶片、macOS 14、GNOME、KDE 與 Wayland 也沒有執行過。

## 結論

1. **系統匣做得到。** 用 `tray-icon` 0.29.0,關掉預設功能、開 `ksni`。macOS 與 Linux 已實際和 GPUI 在同一個程式裡運作,Windows 只通過型別檢查。
2. **登入項目做得到。** Windows、Linux 用 `auto-launch` 0.6.1,macOS 直接用 `smappservice-rs`(`SMAppService`)。ad-hoc 簽章可以加入,更新後還在。
3. **ad-hoc 簽章不影響通知。** 換成新版本後,已經有的權限保留。人按「允許」的那一步還沒有執行。
4. **GPUI 內建的通知不夠用。** Linux 收不回,同一個聊天也不會取代舊的;Windows 強制靜音;macOS 沒有聲音。改由自己的轉接層送出,見 [ADR-0002](../adr/0002-notification-adapter.md)。
5. **Linux 查不到通知權限。** macOS 查得到,Windows 有查詢的 API。

## 驗收條件

| 條件 | macOS | Windows | Linux |
|---|---|---|---|
| 系統匣和 GPUI 同一個程式 | 【執行】可以 | 【建置】;【原始碼】看起來可以 | 【執行】可以(Xfce、X11) |
| 判斷有沒有系統匣 | 一定有 | 一定有 | 【執行】看 `org.kde.StatusNotifierWatcher` 有沒有擁有者 |
| 查通知權限 | 【執行】查得到「還沒問」「允許」「安靜送達」;「拒絕」【未確認】 | 【建置】`ToastNotifier.Setting` | 【文件】標準介面沒有 |
| 打開通知設定 | 【未確認】有對應的網址 | 【建置】`ms-settings:notifications` | 【未確認】沒有共通做法 |
| 系統提示音 | 【執行】通知可以帶聲音送出;有沒有聽到【未確認】 | 【建置】 | 【執行】有送出 `sound-name`;Xfce 的服務不支援聲音 |
| 登入項目 | 【執行】加入、查詢、更新後保留、移除;真的登出再登入【未確認】 | 【建置】 | 【執行】檔案寫入與移除;真的登入【未確認】 |
| 更新後的權限 | 【執行】保留 | 【未確認】 | 不適用 |
| 第三方授權檢查 | 【執行】通過,四個平台一起檢查 | 同左 | 同左 |

## 系統匣

**套件:`tray-icon` 0.29.0**(MIT 或 Apache-2.0),`default-features = false, features = ["ksni"]`。

- 三個系統同一套介面。`ksni` 在 Linux 走 D-Bus,不需要 GTK 與 `libappindicator`,也就不必多一個 GTK 事件迴圈。
- 直接用 `ksni` 也能做 Linux,但 macOS 與 Windows 還是要另外接,所以不選。

**事件怎麼接**:`MenuEvent::set_event_handler` 與 `TrayIconEvent::set_event_handler` 把事件丟進 channel,GPUI 的前景工作再取出來處理。

**執行結果**

- macOS:圖示建立、換圖、換選單、隱藏與重新顯示都成功。選單開著時 GPUI 的計時照常跑(1.5 秒 14 到 15 次,間隔 100 毫秒),沒有互相卡住。選「開啟」會打開視窗。選單是由程式打開與選取的,沒有用真的滑鼠點。
- Linux:用滑鼠在 Xfce 面板點圖示、打開選單、選項目都收到事件;加點的圖示會更新。
- 兩個系統關掉最後一個視窗後程式都繼續執行,要設 `QuitMode::Explicit`。
- Windows:GPUI 用 `GetMessageW(None)` 收整個執行緒的訊息,`tray-icon` 在同一個執行緒開隱藏視窗,也會在工作列重開後補回圖示。【原始碼】

**要注意**

- Linux 按左鍵不會打開選單,只送出點擊事件,由程式決定做什麼。Windows、macOS 預設左右鍵都打開選單。
- Windows 新的圖示預設收在「^」裡,只有使用者能拉出來([Notification area][w-area],文件寫的是 Windows 7;Windows 11 【未確認】)。`with_guid` 可以讓這個選擇在更新後保留,但 GUID 綁定執行檔路徑([NOTIFYICONDATAW][w-nid])。

### Linux 怎麼判斷有沒有系統匣

1. 連不上 session bus:沒有。
2. 問 D-Bus 的 `NameHasOwner("org.kde.StatusNotifierWatcher")`。沒有擁有者:沒有。
3. 讀 `IsStatusNotifierHostRegistered`,是 `false` 就當作沒有。`ksni` 的原始碼註解說 KDE 與 GNOME 的擴充功能都固定回答 `true`,所以主要靠第 2 步。
4. 監聽 `NameOwnerChanged`,之後出現或消失都會知道。

面板開啟、關閉時,上面的判斷與事件都正確。【執行】

**不能看 `tray-icon` 有沒有回報錯誤**:沒有系統匣時它照樣建立成功,之後面板出現才自動登記。【執行】

GNOME 本身沒有系統匣,要靠 [AppIndicator 擴充功能][g-ext]。

## 通知

### GPUI 0.3.0 內建通知的限制

| 項目 | macOS | Windows | Linux |
|---|---|---|---|
| 同一個聊天取代舊的 | 【執行】可以 | 【原始碼】可以 | 【執行】**不行**,會出現兩則 |
| 收回 | 【執行】可以 | 【原始碼】可以 | 【執行】**不行**,函式是空的 |
| 點擊回呼 | 【未確認】(原始碼有) | 【原始碼】有 | 【執行】可以 |
| 聲音 | 【原始碼】沒有 | 【原始碼】強制靜音 | 【原始碼】沒有 |
| 其他 | 每次執行第一次送出時一定會要求權限 | 要先呼叫 `set_app_identity` | Xfce 會多一個寫著「default」的按鈕 |

原始碼在 `gpui_platform_macos`、`gpui_platform_windows` 與 `gpui_platform_linux` 的 `system_notifications.rs`。

### 採用的做法:各系統的轉接層自己送

- **macOS**:用 `objc2-user-notifications` 送,帶 `UNNotificationSound::defaultSound()`。識別碼和 GPUI 的 tag 相同時,可以用 GPUI 的方法收回。【執行】點擊應該也會走 GPUI 的回呼,因為它用同一個識別碼。【原始碼】
- **macOS 的例外**:Purrdr 在最前面時,GPUI 的 delegate 只要求橫幅,不要求聲音。【原始碼】看著別的聊天時也要有聲音,所以要換成自己的 delegate;還沒有執行過。【未確認】
- **Windows**:自己建 toast,`<audio src="ms-winsoundevent:Notification.Default"/>`。【建置】收回與點擊也要自己處理,因為 GPUI 只管自己送的。
- **Linux**:用已經在相依清單裡的 `zbus` 呼叫 `org.freedesktop.Notifications`。`replaces_id` 取代與 `CloseNotification` 收回都成功。【執行】

聲音跟著通知送,系統的專注模式與每個 App 的聲音設定就由系統處理。另外自己播放音效(`NSBeep`、`PlaySoundW`)比較簡單,但不受這些設定控制。【推論】

### 權限

- macOS:`getNotificationSettings` 查得到。只登記點擊回呼不會要求權限。【執行】按「開啟」時呼叫 `requestAuthorization`,在那之前不能用 GPUI 送任何通知。
- 測試時用「安靜送達」(provisional)取得權限,不需要人按。之後再要求完整權限,系統約 0.3 秒內就給了,沒有人按過(沒有看畫面確認有沒有出現詢問)。這只用於測試,正式版不要這樣做。
- 換成 CDHash 不同的新版後,「安靜送達」與「允許」兩種狀態都保留。【執行】
- Windows:`ToastNotifier.Setting` 分得出這個 App 被關、使用者全部關閉、群組原則關閉([NotificationSetting][w-setting])。【建置】
- Linux:[通知規格][f-notify]沒有查權限的方法。照規格固定顯示說明。

### 打開系統設定

- macOS:`x-apple.systempreferences:com.apple.Notifications-Settings.extension?id=<bundle ID>`。這台有這個設定元件,但 Apple 沒有公開說明這個網址,也還沒有實際打開。
- Windows:`ms-settings:notifications`([文件][w-settings])。
- Linux:GNOME 可能是 `gnome-control-center notifications`,KDE 可能是 `systemsettings kcm_notifications`。【未確認】找不到就只顯示文字。

## 登入項目

**套件:Windows、Linux 用 `auto-launch` 0.6.1(MIT),macOS 用 `smappservice-rs`。** `auto-launch` 在 macOS 底下也是它,但會少回報一種狀態,原因在下面。

| 系統 | 做法 | 怎麼知道是登入時啟動 |
|---|---|---|
| macOS | `SMAppService`(macOS 13 以上)。Apple 要求要有簽章,ad-hoc 可以【執行】 | 不能帶參數。讀啟動時的 Apple event,`prdt` 是 `lgit` |
| Windows | `HKCU\...\Run`,要指定 `CurrentUser`;看得到工作管理員的停用【原始碼】 | 帶 `--at-login` |
| Linux | `~/.config/autostart/<名稱>.desktop`【執行】 | 帶 `--at-login`【執行】檔案內容正確 |

- macOS 用同樣的 Apple event 模擬登入啟動,GPUI 的 `run` 回呼裡讀得到,也沒有打開視窗。【執行】真的登出再登入【未確認】。
- `auto-launch` 在 macOS 把「需要使用者同意」也回報成沒有啟用。所以 macOS 直接用它底下的 `smappservice-rs`。【原始碼】
- `auto-launch` 在 Linux 不看 `XDG_CONFIG_HOME`,固定寫 `~/.config`。桌面讀的是另一個位置,所以改過這個變數時不能開啟:移除剛寫入的檔案,說明沒有開啟。【原始碼】
- `auto-launch` 在 Linux 只看檔案在不在。使用者在桌面環境停用時,檔案還在,只多一行 `Hidden=true` 或 `X-GNOME-Autostart-enabled=false`,要自己讀。【原始碼】
- 每個 bundle id 只有一個登入項目,指向最近一次查詢或登記的那一份程式。光是查詢狀態就會改掉它指的位置。【執行】(#69,看 `backgroundtaskmanagementd` 的紀錄)
- 從 `.dmg` 直接執行時,系統照樣接受登記並回報已啟用,項目指到 `/Volumes/…`,退出映像檔後就找不到。【執行】
- 被系統隔離、從暫時位置執行時,項目指到原本下載的位置,不是暫時位置。【執行】
- 兩種情況的磁碟都是唯讀(`NSURLVolumeIsReadOnlyKey`),用它判斷。這時不登記也不查詢,請使用者先移到「應用程式」。【執行】

### Linux 登入後系統匣多久出現

容器(Ubuntu 22.04、Xvfb、X11),從登入項目啟動算到 `IsStatusNotifierHostRegistered` 變成 true,各 3 次【執行】:

| 桌面 | 2 顆處理器 | 半顆處理器 |
|---|---|---|
| Xfce | 19–27 毫秒 | 89–94 毫秒 |
| KDE Plasma | 1.9–2.0 秒 | 5.8–6.4 秒 |

所以最多等 10 秒:比最慢的 6.4 秒多一半以上。GNOME 與實體電腦沒有量過;LXQt 在容器裡 30 秒內都沒有出現,原因沒有查。

## 授權

在完整的 workspace 加入 `tray-icon`、`auto-launch`、`smappservice-rs`、`objc2-user-notifications`、`block2`、`zbus`,執行 `scripts/licenses.sh`,用 CI 指定的 `cargo-about` 0.9.3(雜湊值相同)。結果通過,不必改 `packaging/licenses.toml`。`Cargo.lock` 多 13 個套件。

## 已決定

擁有者於 2026-12-28 決定,5 項都採用建議的做法,#56 已經照著更新。

| # | 做不到或不夠的地方 | 決定 |
|---|---|---|
| 1 | GPUI 內建的通知在 Linux 收不回也不會取代;Windows、macOS 沒有聲音 | 三個系統都由轉接層自己送。原因與取捨見 [ADR-0002](../adr/0002-notification-adapter.md) |
| 2 | Linux 有沒有提示音要看通知服務,Xfce 0.6.3 不支援 | 不支援就沒有聲音,在設定說明,不自己播放 |
| 3 | Windows 圖示預設可能收在「^」裡 | 第一次關閉視窗的提示加一句,教人把圖示拉出來 |
| 4 | 主視窗關閉期間系統匣可能消失 | 自動打開主視窗 |
| 5 | Linux 登入時面板可能比 Purrdr 晚出現 | 先等幾秒再判斷有沒有系統匣,秒數由實測決定:[10 秒](#linux-登入後系統匣多久出現) |

第 1 項讓畫面測試不能再靠 GPUI 的測試平台記錄通知,改由轉接層的替身記錄。

## 還要實機確認

- macOS:按「允許」與「不允許」、真的聽到聲音、點通知、打開設定、登出再登入。
- Windows:全部,包含系統匣、toast 的聲音與點擊、權限、登入啟動。
- Linux:GNOME(有與沒有 AppIndicator 擴充功能)與 KDE,包含 Wayland、聲音、登入啟動。
- Apple 晶片與 macOS 14。

## 小程式

在本機的 `prototype/57-system-integration` 分支的 `prototypes/57/`,不併入。

[w-area]: https://learn.microsoft.com/en-us/windows/win32/shell/notification-area
[w-nid]: https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ns-shellapi-notifyicondataw
[w-setting]: https://learn.microsoft.com/en-us/uwp/api/windows.ui.notifications.notificationsetting
[w-settings]: https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-settings
[f-notify]: https://specifications.freedesktop.org/notification-spec/latest-single/
[g-ext]: https://extensions.gnome.org/extension/615/appindicator-support/
