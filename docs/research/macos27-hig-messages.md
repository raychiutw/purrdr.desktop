# macOS 27 的 HIG 與系統 App 慣例(以「訊息」為主)

研究日期:2026-12-24。連結的查閱日期是 2026-12-24;[補查](#補查液態玻璃與-gpui)的是 2026-12-28。

用途:檢查 Purrdr 桌面版的「畫面設計」規格(purrdr.desktop#15,以下稱 `layout.md`)。桌面版用 Rust 的 GPUI 自己畫,不是 AppKit,也支援 Windows 與 Linux。

**標記**

- 【一手】Apple、Microsoft、GNOME 的官方文件、WWDC 逐字稿、SDK 標頭或系統 App 的字串資源直接寫出來的。
- 【推論】由一手事實推出來的,或拿到我們的情境套用。
- 【判斷】沒有官方依據,是我們的設計選擇。
- 【查不到】找過一手來源,沒有找到。

**取法**:HIG 全文、macOS 26/27 release notes、WWDC25/26 逐字稿、macOS 27 版使用手冊;另在一台 macOS 27.3.1(26C91)的 Mac 上唯讀看了「訊息」的字串資源與 Xcode 27.0 的 AppKit 標頭。沒有開啟「訊息」、沒有截圖、沒有讀任何對話,所以**外觀細節只寫文件有寫的,沒有目視確認**。

## 結論

1. **兩欄、側欄頂端搜尋、可收合、13 點內文、終端機鈕在標題列尾端,都合乎慣例**,可以照做。
2. **最該改的是三件事**:側欄底部不要放重要資訊與動作、選單項目不能用時要停用而不是隱藏、主機的快速鍵不要佔用 Cmd+N。
3. **用系統材質,不自己模擬折射與反光;內容層不用玻璃**(2026-12-28 修改,原本是「不要仿 Liquid Glass」)。HIG 說不要自製視窗框、也不要仿系統外觀,所以側欄、選單與提示用系統的,視窗框與紅黃綠也是。理由見[補查](#補查液態玻璃與-gpui)。
4. **「訊息」的鍵盤慣例可以直接沿用**:Return 送出、Option-Return 或 Shift-Return 換行、Cmd+F 搜尋所有對話、Control-Tab 切換對話。
5. **AI 聊天怎麼排版,HIG 沒有規定**。Agent 長回覆用滿版文字、使用者訊息用泡泡,是我們的判斷,不能寫成「HIG 要求」。
6. Apple **沒有公布**視窗圓角、泡泡最大寬度、側欄最小與最大寬度的數值。`layout.md` 的 260、200–400、720 都是我們的判斷。

## layout.md 要改的地方(依重要性)

| # | 現在寫的 | 建議 | 理由與來源 |
|---|---|---|---|
| 1 | 側欄最下方放主機狀態與新增主機;Windows、Linux 的選單鈕也在側欄底部 | 三者移到側欄**上方**(搜尋列旁或標題列)。主機離線這種重要狀態,放在側欄上方或該主機的聊天列 | HIG:側欄底部不要放重要資訊或動作,因為視窗底緣常被移出畫面([Sidebars][h-side]、[Layout][h-layout])。GNOME:有側欄時,主選單放在側欄清單上方([GNOME Menus][g-menu]) |
| 2 | 選單「只列出能用的項目」 | 改成「目前不能用的項目**停用,不隱藏**;這一版還沒做的功能才不列」 | HIG:選單項目要固定,不能用就停用([The menu bar][h-menu]) |
| 3 | 新增主機是 Cmd+N | Cmd+N 留給日後的「新增聊天」。新增主機改 **Shift+Cmd+N**,第一版 Cmd+N 不綁 | 「訊息」的 Cmd+N 是新訊息([訊息快速鍵][m-keys]);HIG:標準快速鍵不要挪作他用([Keyboards][h-keys]) |
| 4 | 選單列只寫了六個選單的名稱 | 在「顯示方式」與「視窗」之間加一個**「聊天」選單**,並補齊標準項目(見[選單列](#選單列)) | HIG:App 專屬指令要有自己的選單,位置在 View 與 Window 之間([The menu bar][h-menu]);「訊息」有 Conversation(對話)選單([追蹤訊息][m-track]) |
| 5 | 沒寫鍵盤怎麼切換聊天 | 加 **Control-Tab/Control-Shift-Tab** 切換下一個、上一個聊天;三個平台相同 | 「訊息」就是這一組([訊息快速鍵][m-keys]);Microsoft 也用 Ctrl+Tab 切換分頁([Windows 鍵盤指引][w-guide]) |
| 6 | 選取列只有一種外觀,也沒寫鍵盤焦點 | 分成三態:清單有鍵盤焦點、沒有焦點、視窗在背景。選取列的聊天名稱用**半粗體**,不要只靠底色 | HIG:有焦點的清單列用強調色底、沒焦點用灰底([Focus and selection][h-focus]);macOS 27 側欄選取改用 semi-bold([WWDC26 289][w289])。色票的選取底與側欄底對比只有 1.28:1(淺色),見[對比](#色票對比實算) |
| 7 | 沒寫視窗在背景時的樣子 | 加一條:視窗不在最前面時,標題列與選取列變淡,Windows 的標題列元素改半透明 | HIG:自製元件要自己處理 main、key、inactive 三種狀態([Windows][h-win]);Microsoft 同樣要求([Title bar][w-title]) |
| 8 | 輔助使用只寫了增加對比 | 補上減少透明度、減少動態效果、不以顏色區分、全鍵盤操作、VoiceOver 標籤(見[輔助使用](#輔助使用)) | [Accessibility][h-acc]、[輔助使用顯示設定][s-display]。GPUI 自己畫,這些都不會自動有【推論】 |
| 9 | 設定視窗用左側分類 | 可以維持側欄式,但補上:停用最小化與放大鈕、標題跟著分類變、記住上次看的分類 | HIG 寫的標準形式是**工具列**切換,並有上述三條([Settings][h-set]);「訊息」與「郵件」也是上方切換([訊息設定][m-set]、[郵件設定][s-mailset])。側欄式的先例是「系統設定」([系統設定][s-sys]) |
| 10 | 標題列是「聊天名稱 · 主機 · 狀態」連成一串 | 聊天名稱當標題、可截斷;主機當副標題或較淡的字;狀態是純文字,不要畫得像按鈕 | HIG:標題簡短,15 字元以內([Toolbars][h-tool]);標題與狀態不要放在玻璃上([WWDC25 310][w310]) |
| 11 | 快速鍵表缺標準項 | macOS 補 Cmd+M、Cmd+H、Option-Cmd+H、Control-Cmd+F、Cmd+加號與減號;Windows、Linux 補 F11、Alt+F4、終端機的 Ctrl+Shift+C/V | [Mac 快速鍵][s-keys]、[Windows 快速鍵][w-keys]、[GNOME 鍵盤][g-keys]。逐項見[快速鍵](#快速鍵逐項比對) |
| 12 | 密度只寫「內文約 13 點」 | 補字級表,並寫明最小 10 點、控制項預設 28×28 點、最小 20×20 點 | [Typography][h-type]、[Accessibility][h-acc] |
| 13 | 沒寫訊息的時間、送達狀態與未讀 | 補:時間平常不顯示、有方法叫出來;送出失敗要看得到並可再試;還沒看過的聊天有記號,不只靠顏色 | 「訊息」的做法([追蹤訊息][m-track]、[讀取回條][m-read]) |
| 14 | 只記住側欄寬度與收合 | 連同視窗位置與大小、選取的聊天、捲動位置一起還原 | HIG:重開時回到離開時的狀態([Launching][h-launch]) |

## layout.md 逐項檢查

| 規格 | 結果 | 說明 |
|---|---|---|
| 主色與色票單一來源 | 沒有依據(判斷) | 自訂強調色可以。但使用者在系統選了強調色時,他們預期側欄圖示跟著變([Sidebars][h-side])。GPUI 要自己讀這個設定;第一版固定用品牌色,就要知道這是刻意的差異 |
| 增加對比的兩組顏色 | 符合 | 預設對比不足時,至少要在增加對比時補足([Accessibility][h-acc]) |
| `accent` 配 `on-accent` | **深色要改** | 深色是白字配 `#6DB19A`,實算 2.50:1,低於 4.5:1。見[對比](#色票對比實算) |
| 側欄加內容兩欄 | 符合 | 「訊息」就是左邊對話清單、右邊對話([傳送訊息][m-send]) |
| 側欄約 260 點、200–400 | 沒有依據(判斷) | SDK 只說系統側欄有標準最小與最大寬度、偏好比例 0.15,**沒有寫出點數**(Xcode 27.0 `NSSplitViewItem.h`)。要有上下限這件事本身有依據([Split views][h-split]) |
| 可收合並記住 | 符合 | 要同時給按鈕、選單項與快速鍵([Sidebars][h-side]、[Split views][h-split]) |
| 720 點以下一次一欄 | 做法符合,數字是判斷 | HIG 舉「郵件」視窗縮小時自動收合側欄([Sidebars][h-side])。Mac 上「返回」的單欄畫面沒有 HIG 依據;另一個做法是收合側欄、需要時蓋在內容上 |
| 側欄上方搜尋 | 符合 | 「訊息」的搜尋欄在側欄頂端([搜尋訊息][m-search])。邊打邊找、提示字寫明範圍([Search fields][h-search]) |
| 依狀態分組、顯示數量 | 沒有依據(判斷) | HIG 允許用短標題分組,最多兩層([Sidebars][h-side])。「備忘錄」在資料夾右邊顯示數量([檢視備忘錄][s-notes])。「訊息」不依狀態分組,只有釘選區加清單。**同一組內要用最近活動排序**,而且狀態變了不要讓使用者正要點的列跳走【判斷】 |
| 空的組不顯示 | 沒有依據(判斷) | 與選單規則不同:選單要固定,清單分組沒有這個規定 |
| 選取列圓角中性底色 | **要決定** | 見[需要使用者決定的](#需要使用者決定的)第 1 項 |
| 側欄底部的狀態與按鈕 | **要改** | 上表第 1 項 |
| 標題列與內容連成一體 | 符合 | 標題列可以和控制項放在同一排([Windows][h-win]、[Toolbars][h-tool]) |
| 保留紅黃綠、各平台按鈕位置 | 符合 | 用系統的按鈕,不要自己畫([Windows][h-win]) |
| 空白處可拖動、點兩下照系統設定 | 符合 | macOS 的動作由「桌面與 Dock」設定決定([視窗操作][s-win]);Windows 是最大化與還原([Title bar][w-title]) |
| 對話置中並限寬 | 沒有依據(判斷) | HIG 沒有 Mac 的行寬數字【查不到】 |
| 輸入框固定底部 | 符合「訊息」,與一般原則不同 | HIG 說控制項不要放視窗底部([Layout][h-layout]),但「訊息」的輸入欄就在底部([傳送訊息][m-send])。聊天照「訊息」做 |
| 輸入框裡的「送出」鈕 | 符合 | 「訊息」以 Return 送出,也有傳送按鈕([傳送訊息][m-send]、[格式與動畫][m-format]) |
| 終端機在同一區切換 | 沒有依據(判斷) | 切換鈕放標題列尾端符合 HIG([Toolbars][h-tool])。建議另外在「聊天」選單提供「在新視窗打開」:「訊息」與「備忘錄」都能把內容開成獨立視窗,預設不開([Windows][h-win]、[檢視備忘錄][s-notes])。可以留到第二版 |
| 沒主機、沒選聊天的畫面 | 大致符合 | HIG 沒有空狀態專頁【查不到】。「訊息」的資源有「沒有選取對話」與「沒有訊息」加一句說明、「新增訊息」按鈕。GNOME 明文寫標題、一句說明、可加動作([GNOME Placeholder][g-place])。**有主機但沒選聊天時,只要一句「沒有選取聊天」,不必硬放按鈕**【判斷】 |
| 設定立即生效 | 沒有依據(判斷) | HIG 設定頁沒有寫儲存鈕的規定 |
| Cmd+, 開設定 | 符合 | [Settings][h-set]。設定鈕不要放標題列,放 App 選單 |
| 外觀選項放在 App 裡 | 與 HIG 不同,已決定保留 | HIG 建議不要重做系統層級的設定;使用者已決定留著 |
| 六個選單 | **要改** | 上表第 2、4 項 |
| 桌面密度、系統字型、13 點 | 符合 | macOS 預設 13 點、最小 10 點([Typography][h-type]) |
| 等寬字型給程式碼與終端機 | 符合 | 「備忘錄」也有 Monostyled 段落([備忘錄快速鍵][s-noteskeys]) |
| 不要分頁、圖示列、狀態列 | 符合 | 狀態列在底部,和第 1 項同一個問題 |

## 快速鍵逐項比對

### macOS

| 動作 | 現在 | 結果 | 建議 |
|---|---|---|---|
| 設定 | Cmd+, | 符合 [HIG][h-keys] | 不變 |
| 新增主機 | Cmd+N | 與慣例衝突 | Shift+Cmd+N。它不是全系統保留鍵,但各 App 用法不同:Finder 與「備忘錄」是新增檔案夾、「郵件」是收信、「終端機」是新指令([Mac 快速鍵][s-keys]、[備忘錄][s-noteskeys]、[郵件][s-mailkeys]、[終端機][s-termkeys]) |
| 搜尋聊天 | Cmd+F | 與「訊息」相同 | 不變。日後要在對話裡尋找時會撞到:「備忘錄」是 Cmd+F 找目前這則、Option-Cmd+F 找全部([備忘錄快速鍵][s-noteskeys]),HIG 也把 Option-Cmd+F 定為跳到搜尋欄([Keyboards][h-keys])。**建議現在就讓 Option-Cmd+F 也能用** |
| 收合側欄 | Ctrl+Cmd+S | 與「郵件」「備忘錄」相同 | 不變。Finder 用的是 Option-Cmd+S,系統沒有唯一答案([郵件][s-mailkeys]、[備忘錄][s-noteskeys]、[Mac 快速鍵][s-keys]) |
| 關閉視窗 | Cmd+W | 符合 | 不變。關掉視窗後要能再打開主視窗:「訊息」用 Cmd+0([訊息快速鍵][m-keys]),建議照做 |
| 結束 | Cmd+Q | 符合 | 不變 |

**要避開的系統保留鍵**([Mac 快速鍵][s-keys]):Cmd+Space、Cmd+Tab、Cmd+`、Shift-Cmd+3/4/5、Control-Cmd+Q(鎖定螢幕)、Shift-Cmd+Q(登出)、Control+方向鍵(指揮中心)、Control-Space(切換輸入方式)、Option-Cmd+D(Dock)。macOS 27 另外新增 Shift-Cmd+6 與 Shift-Cmd-Space(Siri AI Beta 開啟時)。現在的表沒有撞到。

**要補的**

| 動作 | 快速鍵 | 依據 |
|---|---|---|
| 下一個、上一個聊天 | Control-Tab、Control-Shift-Tab | [訊息][m-keys]。開啟「全鍵盤操作」時,Control-Tab 會被用來移到下一個項目([全鍵盤操作][s-fka]),所以選單也要有這兩項 |
| 第 1–9 個聊天 | Cmd+1–9 | 「訊息」是釘選的對話([訊息][m-keys])。我們沒有釘選,對應「目前清單前 9 個」會隨狀態變動。**建議先不做**【判斷】 |
| 打開主視窗 | Cmd+0 | [訊息][m-keys] |
| 縮到最小、隱藏、隱藏其他、全螢幕 | Cmd+M、Cmd+H、Option-Cmd+H、Control-Cmd+F | [Mac 快速鍵][s-keys] |
| 字放大、縮小 | Cmd+加號、Cmd+減號 | [訊息][m-keys]、[終端機][s-termkeys]。macOS 沒有 Dynamic Type([Typography][h-type]),所以更需要 |
| 送出、換行 | Return;Option-Return 或 Shift-Return | [訊息][m-keys]。**兩種換行都要支援** |
| 停止 Agent | Cmd+. | HIG 定為取消目前動作([Keyboards][h-keys])。「終端機」把 Cmd+. 當成 Control-C([終端機][s-termkeys]),意思相近【推論】 |

### Windows、Linux

| 動作 | 現在 | 結果 | 建議 |
|---|---|---|---|
| 設定 | Ctrl+, | 與 Windows Terminal、GNOME 相同([設定檔][w-term]、[GNOME][g-keys]) | 不變 |
| 新增主機 | Ctrl+Shift+N | 鍵可用;在 Windows Terminal 與 GNOME 終端機是開新視窗 | 可以留,和 macOS 的 Shift+Cmd+N 對得起來 |
| 搜尋聊天 | Ctrl+Shift+F | 兩個終端機都用它**在終端機裡**尋找([Windows Terminal][w-term]、[GNOME 終端機][g-term]) | 留給搜尋聊天,但日後終端機畫面加尋找時會撞。先記下來。焦點不在終端機時,另外接受 Ctrl+F |
| 收合側欄 | Ctrl+Shift+B | 兩個終端機的官方預設都沒用到 | 不變。GNOME 的側邊面板是 F9([GNOME][g-keys]),但 F9 要留給終端機裡的程式【判斷】 |
| 關閉視窗 | Ctrl+Shift+W | 兩個終端機都是關閉分頁或窗格,意思相近 | 不變,另外一定要接受 Alt+F4 |
| 結束 | Ctrl+Shift+Q | GNOME 終端機是關閉視窗;GNOME 標準的結束是 Ctrl+Q | 可以留。Ctrl+Q 不能攔,終端機要用(XON)【推論】 |

- Microsoft 把「Ctrl+Shift+任一字母或數字」列為**不會衝突**、適合較少用指令的組合([Windows 鍵盤指引][w-guide]),所以整組用 Ctrl+Shift 的方向是對的。
- **Ctrl+Shift 單獨按**在 Windows 有多個鍵盤配置時會切換配置;Ctrl+Space 開關中文輸入法([Windows 快速鍵][w-keys])。Ctrl+Shift+字母會不會誤觸切換,文件沒寫,**要在裝了多個配置的機器上實測**。
- 不要用 Ctrl+Alt 組合(某些語言等於 AltGr)與 Windows 鍵組合([Windows 鍵盤指引][w-guide])。
- 終端機畫面要有 Ctrl+Shift+C、Ctrl+Shift+V 複製貼上,這是兩個平台的慣例([設定檔][w-term]、[GNOME 終端機][g-term])。不能攔 Ctrl+C。
- 切換聊天用 Ctrl+Tab、Ctrl+Shift+Tab;全螢幕用 F11([GNOME 終端機][g-term])。GNOME 另有 Ctrl+?(快速鍵一覽)、F10(主選單)、F1(輔助說明),F10 與 F1 在終端機有焦點時要讓給終端機【判斷】。
- GNOME 的主選單**不放**關閉與結束([GNOME Menus][g-menu])。Linux 的選單可以照做。

## macOS 27 的視窗與材質

### 三個版本差在哪

| 項目 | macOS 15 → 26 | macOS 26 → 27 |
|---|---|---|
| 側欄 | 變成浮在內容上的玻璃([WWDC25 310][w310]) | **延伸到視窗邊緣**,內容仍從後面透過([WWDC26 102][w102]、[289][w289]) |
| 側欄圖示 | — | 恢復 App 的強調色,較容易看出哪個視窗在使用中([102][w102]) |
| 側欄選取 | — | 用半粗體字強調([289][w289]) |
| 視窗圓角 | 變大,而且隨視窗樣式不同([310][w310]) | **所有視窗改成同一個較小的圓角**([102][w102]) |
| 捲到標題列底下 | 新增 scroll edge effect | 頂端呈現一致的工具列底;有浮動文字(例如標題)時用清楚的硬邊([102][w102]、[289][w289]) |
| 玻璃 | 新材質 Liquid Glass | 更能擴散背景;使用者可以從很透明調到全染色([102][w102]) |
| 控制項 | mini、small、medium 變高,仍是圓角矩形;large 以上是膠囊;新增 extra large([310][w310]) | 可以顯示按鈕外框的設定([102][w102]、[顯示設定][s-display]) |
| 選單圖示 | 常用動作加圖示([Adopting Liquid Glass][d-glass]) | 改成少用圖示([macOS 27 release notes][rn27]、[Menus][h-menus]) |
| 硬體 | 最後支援 Intel 的版本 | 只有 Apple silicon([102][w102]) |

- 圓角、控制項高度、工具列高度的**數值 Apple 沒有寫出來**【查不到】。
- 我們支援 Intel Mac 與 macOS 14 以上。Intel 使用者最高停在 macOS 26,**自己畫出 27 的外觀,在他們的機器上反而不像系統**【推論】。所以要用系統材質,讓外觀跟著系統版本走。
- 2026-10-28 起 HIG 加了觸控 Mac 的指引([Designing for macOS][h-mac])。滑過才出現的按鈕要有別的方法叫出來,例如右鍵選單。

### 自己畫時,做與不做

**要做**

- 用系統的視窗框、陰影、圓角與紅黃綠按鈕;內容延伸到標題列底下。
- 側欄用系統的側欄材質,一路到視窗左緣與上緣。減少透明度或視窗不在最前面時用不透明的 `surface-list`。
- 側欄與內容之間 1 點分隔線([Split views][h-split])。
- 對話捲到標題列底下時,標題列用不透明底加一條細線。兩欄的標題列高度一致([Scroll views][h-scroll])。沒有內容在底下時不要畫線:這個效果不是裝飾。
- 處理使用中與背景視窗兩種外觀。

**不要自己模擬**

- 玻璃的折射、反光與按下的彈跳。HIG 說不要仿系統外觀,做不像會讓 App 感覺壞掉([Windows][h-win])。
- macOS 26 那種浮起的玻璃側欄;27 已經改成延伸到視窗邊緣。
- 工具列的玻璃。第一版由 GPUI 畫膠囊形的底與細邊,不畫折射與反光;系統玻璃先做實驗再決定。
- 在對話內容上用玻璃或半透明。HIG 說內容層不要用 Liquid Glass([Materials][h-mat])。
- 量出系統圓角再寫死。三個版本的圓角都不同。

## 補查:液態玻璃與 GPUI

查閱日期:2026-12-28。擁有者要求 macOS 的畫面符合 macOS 27 的風格,所以重新查證,並修改原本「不要仿 Liquid Glass」的結論。定案寫在 [`DESIGN.md`](../../DESIGN.md) 的「macOS 27 風格」,由 #79 實作。

**這次看了什麼**:HIG、WWDC 影片的內容、macOS 27 使用手冊裡訊息、Finder、備忘錄與系統設定的截圖,以及 GPUI 0.3.0 與 gpui-component 1.1.0 的原始碼。**沒有在 macOS 27 實機並排比對,也沒有寫程式試過 GPUI 的做法。**

### 官方依據

| 項目 | 做法 | 來源 |
|---|---|---|
| 玻璃的範圍 | 只用在浮在內容上的控制層,內容層不用 | 【一手】[Materials][h-mat] |
| 側欄 | 延伸到視窗邊緣,選取用半粗體 | 【一手】[WWDC26 289][w289]、[訊息][m-welcome] |
| 工具列 | 按鈕依功能分組;標題不放在玻璃上 | 【一手】[Toolbars][h-tool]、[WWDC25 310][w310] |
| 捲動邊緣 | 有標題這類浮動文字時用清楚的分界 | 【一手】[Scroll views][h-scroll]、[WWDC26 289][w289] |
| 按鈕形狀 | mini 到 medium 是圓角矩形,large 以上是膠囊 | 【一手】[WWDC25 310][w310]、[Buttons][h-buttons] |
| 選單 | 少用圖示 | 【一手】[Menus][h-menus]、[macOS 27 release notes][rn27] |
| 確認對話框 | 圖示、標題與說明靠左,膠囊按鈕上下排 | 【一手】[Alerts][h-alerts] 的示意圖 |
| 有欄位的對話框 | 附在視窗上的 sheet,父視窗變暗 | 【一手】[Sheets][h-sheets] |
| 設定視窗 | 縮小與放大按鈕停用,標題跟著分類 | 【一手】[Settings][h-set] |
| 彈出式按鈕、開關 | 文字加小圓鈕;圓鈕是寬的膠囊形 | 【推論】看[系統設定][s-sys]的截圖 |

### GPUI 0.3.0 做得到什麼

都是讀原始碼的結論,【推論】,實作時要先試。

| 效果 | 結論 | 做法或原因 |
|---|---|---|
| 系統的側欄材質 | 做得到 | `attach_native_view` 把 `NSVisualEffectView` 放在 GPUI 內容下方。內建的 `WindowBackgroundAppearance::Blurred` 只是模糊,不是側欄材質 |
| 系統的提示與 sheet | 做得到 | `window.prompt` 用 `NSAlert`;`WindowKind::Dialog` 用 `beginSheet` |
| 右鍵與彈出選單 | 做得到,有限制 | gpui-component 的 `native_menu` 用系統選單,但項目沒有第二行說明 |
| 工具列的系統玻璃 | 要另外接 | GPUI 沒有 `NSToolbar` 的 API,要自己接 `NSToolbar` 或 `NSGlassEffectView`(macOS 26 起)。先做實驗再決定 |
| 內容從側欄或按鈕後面透出、折射、反光 | 做不到 | GPUI 沒有背景模糊,系統材質也讀不到 GPUI 畫的內容 |
| 漸淡的捲動邊緣 | 做不到 | 同上,改用清楚的分界 |

### 估的數值

Apple 沒有公布這些數值。以下是從官方截圖的比例估的,只給原型用,不是規格:標題列高 52、工具列按鈕高 32、視窗圓角 14、選單圓角 13、提示圓角 26、sheet 圓角 20、區段圓角 12。例如視窗圓角是用紅黃綠按鈕直徑的 1.0 到 1.2 倍推的。視窗、選單與提示交給系統畫,就不會受估計誤差影響。

### 舊版 macOS 與輔助使用

- macOS 14、15:側欄用 `NSVisualEffectView`,按鈕不透明;選單與提示照該版系統。
- Intel:最高到 macOS 26,照所用的版本。用系統材質就不會出現「在舊系統仿 27」的問題。
- 減少透明度:讀 [`accessibilityDisplayShouldReduceTransparency`][d-reduce],側欄改成不透明。
- 增加對比:用色票的高對比值,按鈕與區段加邊框。

## 「訊息」在 macOS 27 的做法

字串取自 `ChatKit.loctable`。這份資源和 iPhone、iPad 共用,**有這個字串不代表 Mac 一定會顯示**,所以只當輔助證據。

| 項目 | 實際做法 | 來源 |
|---|---|---|
| 側欄內容 | 依對話分組成清單,每列有名稱與預覽。預覽是最近一則訊息,或 Apple Intelligence 摘要;沒送出的顯示「草稿:…」 | [追蹤訊息][m-track];字串 `DRAFT_CONVERSATION_LIST_SUMMARY` |
| 順序 | 釘選的在最上面。其餘的排序,手冊沒寫 | [追蹤訊息][m-track];排序【查不到】 |
| 釘選 | 拖到側欄頂端,或 Control-click > Pin;最多 9 個 | [追蹤訊息][m-track];字串 `CANNOT_PIN_MORE_CONVERSATIONS_ALERT_MESSAGE` |
| 未讀 | 對話旁有圓點;可以手動標示未讀(Shift-Cmd+U);進入對話後有按鈕跳到第一則未讀 | [追蹤訊息][m-track]、[快速鍵][m-keys] |
| 搜尋 | 搜尋欄在側欄頂端,結果分類,點了捲到那一則 | [搜尋][m-search] |
| 篩選 | 側欄頂端有篩選鈕;選單「顯示方式」也有,快速鍵 Control-Cmd+1–5 | [過濾訊息][m-filter]、[快速鍵][m-keys] |
| 對話標題 | 聯絡人圖示在對話頂端,點它開詳細資訊;快速鍵 Option-Cmd+I | [傳送訊息][m-send]、[快速鍵][m-keys] |
| 靜音 | 詳細資訊裡的「隱藏提示」,或在側欄滑動、右鍵 | [通知][m-mute] |
| 泡泡顏色 | iMessage 藍色、SMS/MMS/RCS 綠色 | [傳送訊息][m-send] 與同一本手冊 |
| 泡泡對齊、最大寬度 | 手冊沒寫 | 【查不到】。「自己的靠右、對方的靠左」在本研究沒有找到文字依據 |
| 時間 | **平常不顯示**;Control-click > Show Times,或兩指往左滑 | [追蹤訊息][m-track] |
| 送達狀態 | 寫在送出的訊息下方:Delivered、Read;失敗是 Not Delivered(繁中「已送達」「已讀」「尚未送達」) | [讀取回條][m-read];字串 `MESSAGE_STATUS_*` |
| 輸入框 | 視窗底部;左邊有加入鈕,另有表情符號與錄音 | [傳送訊息][m-send] |
| 送出與換行 | Return 送出;Option-Return 或 Shift-Return 換行 | [快速鍵][m-keys] |
| 新增對話 | 側欄的編寫鈕或 Cmd+N,在「收件人」欄輸入 | [傳送訊息][m-send]、[快速鍵][m-keys] |
| 對單則訊息的動作 | Control-click:回覆、點按回應、轉寄、編輯、取消傳送 | [傳送訊息][m-send]、[編輯與取消][m-edit] |
| 選單 | 除標準選單外有 Conversation(對話) | [追蹤訊息][m-track];字串 `CONVERSATIONS_MENU` |
| 獨立視窗 | 有「以新視窗打開對話」 | 字串 `OPEN_CONVERSATION_IN_NEW_WINDOW`;手冊沒寫 |
| 空畫面 | 「沒有選取對話」;「沒有訊息」加「你傳送或接收的訊息會顯示在此處。」與「新增訊息」 | 字串 `NO_CONVERSATION_SELECTED`、`NO_MESSAGES*` |
| 設定 | 視窗上方切換 General、iMessage、Shared with You | [訊息設定][m-set] |

**其他系統 App 的對照**

- **郵件**:側欄是信箱、中間清單、右邊內容;未讀是藍點;搜尋在工具列;Cmd+N 新郵件;Control-Cmd+S 收合側欄([閱讀郵件][s-mailread]、[搜尋郵件][s-mailsearch]、[快速鍵][s-mailkeys])。
- **備忘錄**:預設依日期排,釘選的在最上面;清單上點兩下開獨立視窗;設定裡可以調預設字級([檢視][s-notes]、[排序與釘選][s-notespin])。
- **Finder**:側欄放常用位置,可以在設定裡自訂([Finder][s-finder])。
- **系統設定**:左邊側欄分類、右邊內容([系統設定][s-sys])。

## HIG 其他規定

### 選取色與強調色

- 清單用整列底色表示焦點,文字欄與搜尋欄用 focus ring([Focus and selection][h-focus])。
- 清單列有焦點:強調色底、白字。沒焦點:一般文字色、灰底([Focus and selection][h-focus])。
- HIG 的側欄頁**沒有**另外規定選取底色,上面是清單的通則【查不到側欄專用規定】。

### 字級

macOS 內建 text style([Typography][h-type]):

| Style | 大小/行高(點) | 建議用在(判斷) |
|---|---|---|
| Large Title | 26/32 | 不用 |
| Title 1、2、3 | 22/26、17/22、15/20 | 空畫面標題用 Title 3 |
| Headline | 13 粗體/16 | 聊天名稱、分組標題 |
| Body | 13/16 | 對話內文、側欄列 |
| Callout | 12/15 | 工具步驟 |
| Subheadline | 11/14 | 主機、Workspace、時間 |
| Footnote、Caption 1 | 10/13 | 盡量少用 |

系統行高對長篇中文偏緊。對話內文可以放寬到約 1.5 倍,這是我們的判斷。

### 尺寸與間距

- 控制項預設 28×28 點、最小 20×20 點([Accessibility][h-acc])。
- 有框的元件周圍留約 12 點,沒有框的約 24 點([Accessibility][h-acc])。
- 側欄列高、字與圖示有小、中、大三種,跟著系統的「側邊欄圖像大小」([Sidebars][h-side]、[外觀設定][s-appear])。GPUI 要自己讀;第一版固定用中,並提供字放大縮小【判斷】。
- 視窗最小尺寸沒有 Mac 的數字【查不到】。

### 選單列

順序:App、檔案、編輯、格式、顯示方式、App 專屬、視窗、輔助說明([The menu bar][h-menu])。建議的內容(項目名稱照系統的繁中字串):

| 選單 | 項目 |
|---|---|
| Purrdr | 關於、設定⋯、服務、隱藏、隱藏其他、顯示全部、結束 |
| 檔案 | 新增主機⋯、關閉視窗。HIG 允許不處理檔案的 App 改名或拿掉這個選單 |
| 編輯 | 還原、重做、剪下、拷貝、貼上、全選、尋找 |
| 顯示方式 | 顯示/隱藏側邊欄、放大、縮小、進入/離開全螢幕 |
| **聊天** | 下一個聊天、上一個聊天、切換終端機、停止 |
| 視窗 | 縮到最小、縮放、Purrdr(Cmd+0) |
| 輔助說明 | Purrdr 輔助說明 |

- 會切換的項目,標題要反映現在的狀態。
- 標題列上的每個按鈕,選單都要有同樣的指令([Toolbars][h-tool])。
- 會再開視窗的項目加「⋯」。
- 系統用字是「側**邊**欄」(AppKit `MenuCommands.loctable`),`layout.md` 寫「側欄」。選單文字用系統的。

### 通知徽章

只表示未讀通知數,看過立刻更新([Notifications][h-notif])。第一版沒有通知,先不做。

### 輔助使用

- **對比**:17 點以下 4.5:1,18 點以上或粗體 3:1([Accessibility][h-acc])。
- **不以顏色區分**:系統有這個設定([顯示設定][s-display])。需要你、工作中要同時有文字或不同形狀。
- **減少透明度**:改用不透明底。側欄改用系統材質後要讀這個設定(#79)。
- **減少動態效果**:關掉自動與重複的動畫([動態效果][s-motion])。工作中的轉圈改成靜止圖示加文字。同一頁還有「游標不閃爍」,輸入框與終端機要跟著【推論】。
- **顯示工具列按鈕形狀**:開啟時標題列按鈕加外框([顯示設定][s-display])。
- **鍵盤**:Tab 走遍所有控制項,上下鍵在清單裡移動,Space 選取([全鍵盤操作][s-fka])。終端機會吃掉 Tab,**一定要有離開終端機的鍵**,Control-Tab 或選單都可以【推論】。
- **VoiceOver**:每個控制項要有標籤,訊息要分組,新回覆要通知([VoiceOver][h-vo])。GPUI 支援到什麼程度沒有在這次研究裡確認,**要先試做**。

### 色票對比(實算)

以 WCAG 公式計算,色碼取自 iOS 的 `tokens.json`。

| 用途 | 組合 | 對比 | 結果 |
|---|---|---|---|
| 綠底黑字(淺色 `on-accent`) | `#000000` / `#6DB19A` | 8.41 | 通過 |
| 綠底白字(深色 `on-accent`) | `#FFFFFF` / `#6DB19A` | 2.50 | **不足**,連大字的 3:1 都不到 |
| 綠字在白底(淺色 `accent-text`) | `#28705A` / `#FFFFFF` | 5.91 | 通過 |
| 綠字在 `surface-field` | `#28705A` / `#E3E3E8` | 4.62 | 通過 |
| 綠字在深色選取列 | `#6DB19A` / `#262628` | 6.05 | 通過 |
| 選取底對 `surface-field`(淺) | `#FFFFFF` / `#E3E3E8` | 1.28 | 只靠底色不容易看出 |
| 選取底對 `surface-field`(深) | `#262628` / `#1C1C1E` | 1.13 | 只靠底色不容易看出 |

色票註明 `accent` 不承載小字,所以 iOS 的用法不一定違規;桌面版的「送出」鈕與選取列若放小字就會不足。

## AI/Agent 聊天和一般聊天的差別

**HIG 有寫的**([Generative AI][h-ai])

- 不可逆或可能出問題的動作,做之前先問。對應核准卡。
- 等待時說明正在做什麼,不要只寫「處理中」。對應工具步驟的即時狀態。
- 結果旁邊給編輯、還原、重試之類的動作。
- 出錯時講清楚,並給下一步。

**HIG 沒寫的**【查不到】:聊天泡泡、長回覆、程式碼區塊、工具步驟怎麼排。全站沒有相關規定。

**我們的判斷**

| 內容 | 建議 | 理由 |
|---|---|---|
| 使用者訊息 | 泡泡,靠右,最寬約內容欄的 75% | 短、要一眼找到自己說過什麼 |
| Agent 回覆 | 滿版文字,不用泡泡 | 常有標題、清單、表格與程式碼;放進泡泡會變窄、多一層框。接近文件閱讀,HIG 對長文字的做法是可選取的文字區([Text views][h-text]) |
| 程式碼 | 等寬字型、`surface-raised` 底、可左右捲動、有拷貝鈕 | 折行會破壞縮排 |
| 工具步驟 | 一行收合,點開看內容;失敗的預設展開 | 可收合的做法有依據([Disclosure controls][h-disc]),預設收合是判斷 |
| 核准與提問 | 卡片,留在對話最下面,按鈕清楚 | 需要使用者決定,不能被長回覆推走 |
| 時間 | 平常不顯示,滑過或右鍵可看 | 和「訊息」一致;滑過要有替代方式 |

`bubble-agent` 這個色票在桌面版就用不到了,除非決定 Agent 也用泡泡。

## 查不到的

- 視窗圓角、工具列高度、系統側欄最小與最大寬度的點數。
- 「訊息」泡泡的對齊、最大寬度、間距,以及未釘選對話的排序規則。
- Mac 視窗最小尺寸、對話適合的行寬。
- 空畫面的 HIG 專頁。
- HIG 對側欄選取底色的專門規定;只有清單通則。
- 任何 AI 聊天版面的 HIG 規定。
- Ctrl+Shift+字母在 Windows 會不會誤觸切換鍵盤配置。

## 需要使用者決定的

1. **側欄選取列的底色。** 建議:維持中性底,加半粗體與較明顯的底色差。它不像主色那麼搶眼,而且不必處理綠底對比;代價是和 HIG 的清單通則不同。另一個選擇是有鍵盤焦點時用綠底黑字、沒焦點用灰底,完全照 HIG。
2. **Cmd+N。** 建議:留給日後的新增聊天,新增主機用 Shift+Cmd+N。
3. **設定視窗的形式。** 建議:維持左側分類。三個平台一致,也有「系統設定」的先例。另一個選擇是 HIG 的上方切換,四個分類也放得下。
4. **深色的 `on-accent`。** 建議:桌面版的綠底一律配黑字(8.41:1)。這會和 iOS 色票不同,最好從 iOS 的色票來源改,兩邊一起變。

## 來源

[h-side]: https://developer.apple.com/design/human-interface-guidelines/sidebars
[h-split]: https://developer.apple.com/design/human-interface-guidelines/split-views
[h-layout]: https://developer.apple.com/design/human-interface-guidelines/layout
[h-menu]: https://developer.apple.com/design/human-interface-guidelines/the-menu-bar
[h-menus]: https://developer.apple.com/design/human-interface-guidelines/menus
[h-keys]: https://developer.apple.com/design/human-interface-guidelines/keyboards
[h-focus]: https://developer.apple.com/design/human-interface-guidelines/focus-and-selection
[h-win]: https://developer.apple.com/design/human-interface-guidelines/windows
[h-tool]: https://developer.apple.com/design/human-interface-guidelines/toolbars
[h-set]: https://developer.apple.com/design/human-interface-guidelines/settings
[h-acc]: https://developer.apple.com/design/human-interface-guidelines/accessibility
[h-type]: https://developer.apple.com/design/human-interface-guidelines/typography
[h-launch]: https://developer.apple.com/design/human-interface-guidelines/launching
[h-search]: https://developer.apple.com/design/human-interface-guidelines/search-fields
[h-mat]: https://developer.apple.com/design/human-interface-guidelines/materials
[h-alerts]: https://developer.apple.com/design/human-interface-guidelines/alerts
[h-sheets]: https://developer.apple.com/design/human-interface-guidelines/sheets
[h-buttons]: https://developer.apple.com/design/human-interface-guidelines/buttons
[h-scroll]: https://developer.apple.com/design/human-interface-guidelines/scroll-views
[h-mac]: https://developer.apple.com/design/human-interface-guidelines/designing-for-macos
[h-notif]: https://developer.apple.com/design/human-interface-guidelines/notifications
[h-vo]: https://developer.apple.com/design/human-interface-guidelines/voiceover
[h-ai]: https://developer.apple.com/design/human-interface-guidelines/generative-ai
[h-text]: https://developer.apple.com/design/human-interface-guidelines/text-views
[h-disc]: https://developer.apple.com/design/human-interface-guidelines/disclosure-controls
[d-glass]: https://developer.apple.com/documentation/technologyoverviews/adopting-liquid-glass
[d-reduce]: https://developer.apple.com/documentation/appkit/nsworkspace/accessibilitydisplayshouldreducetransparency
[rn27]: https://developer.apple.com/documentation/macos-release-notes/macos-27-release-notes
[w310]: https://developer.apple.com/videos/play/wwdc2025/310/
[w102]: https://developer.apple.com/videos/play/wwdc2026/102/
[w289]: https://developer.apple.com/videos/play/wwdc2026/289/
[m-welcome]: https://support.apple.com/guide/messages/welcome/mac
[m-keys]: https://support.apple.com/guide/messages/keyboard-shortcuts-ichtc78b3bff/mac
[m-track]: https://support.apple.com/guide/messages/keep-track-of-messages-ichtd3bb127f/mac
[m-send]: https://support.apple.com/guide/messages/send-messages-icht35827/mac
[m-search]: https://support.apple.com/guide/messages/search-for-a-conversation-icht6d66aae3/mac
[m-set]: https://support.apple.com/guide/messages/change-settings-ichtcd5737fa/mac
[m-read]: https://support.apple.com/guide/messages/turn-read-receipts-on-or-off-ichtee6857f6/mac
[m-filter]: https://support.apple.com/guide/messages/screen-and-filter-texts-icht1019/mac
[m-mute]: https://support.apple.com/guide/messages/mute-and-manage-notifications-icht3a134ea1/mac
[m-edit]: https://support.apple.com/guide/messages/unsend-or-edit-messages-ichtd68328c6/mac
[m-format]: https://support.apple.com/guide/messages/format-text-and-animate-messages-icht7316c157/mac
[s-keys]: https://support.apple.com/en-us/102650
[s-mailkeys]: https://support.apple.com/guide/mail/keyboard-shortcuts-mlhlb94f262b/mac
[s-mailread]: https://support.apple.com/guide/mail/read-and-respond-to-emails-mlhlp1010/mac
[s-mailsearch]: https://support.apple.com/guide/mail/search-for-emails-mlhlp1003/mac
[s-mailset]: https://support.apple.com/guide/mail/change-settings-mlhl075989ef/mac
[s-noteskeys]: https://support.apple.com/guide/notes/keyboard-shortcuts-and-gestures-apd46c25187e/mac
[s-notes]: https://support.apple.com/guide/notes/view-your-notes-apd8b73d28be/mac
[s-notespin]: https://support.apple.com/guide/notes/sort-and-pin-notes-apdb54e469b6/mac
[s-termkeys]: https://support.apple.com/guide/terminal/keyboard-shortcuts-trmlshtcts/mac
[s-finder]: https://support.apple.com/guide/mac-help/organize-your-files-in-the-finder-mchle9f0a1b2/mac
[s-sys]: https://support.apple.com/guide/mac-help/change-system-settings-mh15217/mac
[s-win]: https://support.apple.com/guide/mac-help/work-with-app-windows-mchlp2469/mac
[s-fka]: https://support.apple.com/guide/mac-help/use-full-keyboard-access-mchlc06d1059/mac
[s-motion]: https://support.apple.com/guide/mac-help/customize-onscreen-motion-mchlc03f57a1/mac
[s-appear]: https://support.apple.com/guide/mac-help/change-appearance-settings-mchlp1225/mac
[s-display]: https://support.apple.com/guide/mac-help/change-display-settings-for-accessibility-unac089/mac
[w-keys]: https://support.microsoft.com/en-us/accessibility/windows/keyboard-shortcuts-in-windows
[w-guide]: https://learn.microsoft.com/en-us/windows/win32/uxguide/inter-keyboard
[w-title]: https://learn.microsoft.com/en-us/windows/apps/design/basics/titlebar-design
[w-term]: https://github.com/microsoft/terminal/blob/main/src/cascadia/TerminalSettingsModel/defaults.json
[g-keys]: https://developer.gnome.org/hig/reference/keyboard.html
[g-menu]: https://developer.gnome.org/hig/patterns/controls/menus.html
[g-place]: https://developer.gnome.org/hig/patterns/feedback/placeholders.html
[g-term]: https://help.gnome.org/gnome-terminal/adv-keyboard-shortcuts.html

- HIG:[Sidebars][h-side]、[Split views][h-split]、[Windows][h-win]、[Toolbars][h-tool]、[The menu bar][h-menu]、[Keyboards][h-keys]、[Accessibility][h-acc] 等,連結在各處。
- WWDC:[2025 310][w310]、[2026 102][w102]、[2026 289][w289]。
- 使用手冊:訊息、郵件、備忘錄、終端機、Mac 使用手冊的 macOS 27 版。
- 本機資源(唯讀):macOS 27.3.1 的 `ChatKit.loctable` 與 AppKit `MenuCommands.loctable`;Xcode 27.0 的 `NSSplitViewItem.h`。
- 其他平台:[Windows][w-keys]、[Windows Terminal 預設按鍵][w-term]、[GNOME HIG][g-keys]、[GNOME 終端機][g-term]。
