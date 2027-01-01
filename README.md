# Purrdr 桌面版

在 macOS、Windows 和 Linux 上看、回覆、操作主機上的 coding agent。這是 [Purrdr](https://github.com/raychiutw/purrdr.ios) 的桌面版,目前是測試版。

- 在一個列表看到所有主機的聊天,閱讀完整對話,傳訊息、圖片與檔案給 Agent,也能請它停止。
- 開新聊天、接續以前的對話,或在新的 Git 分支裡開始。
- Agent 需要你同意或有問題時,直接在對話裡允許、拒絕或回答。
- 看 Agent 改了哪些檔案,對某一行寫評論再送回去。
- 管理主機上的檔案,打開終端機操作主機。
- 主機離線時照樣能看讀過的對話,也能先送出訊息,連上後再送到主機。
- Agent 需要你時通知你,關閉視窗後也收得到。

安裝 Purrdr 的電腦不需要另外裝別的東西;主機要有 [purrdr.host](https://github.com/raychiutw/purrdr.host) 0.30.0 以上,用 SSH 連的主機可以由 Purrdr 代為安裝。直接連線與部分功能需要更新的版本,太舊時 Purrdr 會說明。各版本做得到與做不到的事寫在 [CHANGELOG.md](CHANGELOG.md)。

## 連到主機的方式

有一種能用就可以。同一台主機可以加入好幾種,再選要用哪一種。

| 方式 | 什麼時候用 | 主機要準備什麼 |
|---|---|---|
| 這台電腦 | 主機就是安裝 Purrdr 的這台電腦 | 主機服務正在執行 |
| HTTPS | 這台電腦連得到主機,例如在同一個網路 | 開啟 HTTPS 位址 |
| SSH | 平常就用 `ssh` 和金鑰登入主機,不必輸入密碼 | 不必先裝主機服務,Purrdr 會先問再代為安裝 |
| 中繼服務 | 兩邊不在同一個網路,也沒有別的方法連到 | 設定中繼服務 |

打開 Purrdr 按「新增主機」,照畫面做。HTTPS 與中繼要在主機執行 `purrdr pair --computer`;主機說不認得這個指令時,先執行 `purrdr update --channel beta` 換成 Beta 版;目前的正式版 0.30.0 還沒有這個指令。

加入後,Purrdr 會看主機上有哪些工具可以用,並說明還要安裝、啟動或配對什麼。連不上時,到「設定 > 主機」點那台主機,在「連線方式」按「測試連線」,看是哪一段有問題。

### 設定中繼服務

中繼服務放在你自己的 Cloudflare 帳號,用免費額度就能開始。可以用手機上的 Purrdr 設定,也可以在電腦上設定:

1. 在「設定 > 主機」下方的「中繼服務」按「設定中繼⋯」。
2. 照畫面到 Cloudflare 建立權杖,貼回 Purrdr。權杖存在系統的密碼儲存區,只會送給 Cloudflare。
3. 照步驟把畫面上的指令與設定碼貼到主機。主機接上後,Purrdr 會自己加上這種連線方式。

平常經中繼連線不需要權杖,更新或刪除中繼時才需要。「用量」分頁看得到今天用了多少免費額度。

## 通知與背景執行

- 第一次加入主機後會問要不要開啟通知。之後在「設定 > 通知」更改,可以選每台主機要通知什麼、要不要聲音、要不要顯示內容,也可以送一則測試通知。
- 想在 Agent 等太久、主機服務有新版或方案用量快用完時也收到通知,同樣在這一頁開啟。
- 關閉視窗後 Purrdr 繼續執行。圖示在 Mac 的選單列、Windows 與 Linux 的系統匣;Windows 可能把它收在工作列的「^」裡。
- 要完全關閉,按圖示選「結束 Purrdr」。結束後就收不到通知。
- 有些 Linux 桌面沒有系統匣,關閉視窗就會結束。想繼續收到通知,請把視窗縮到最小。使用 GNOME 時,可以安裝 AppIndicator 擴充功能來加上系統匣。
- 有新裝置想加入你的主機時也會通知。點通知,再輸入新裝置上的驗證碼就能允許。
- 收不到通知時,打開「設定 > 通知」看說明,再到系統設定確認已允許 Purrdr 通知。

## 離線內容與診斷記錄

- 讀過的對話會存在這台電腦,主機離線時照樣看得到。在「設定 > 一般」可以看占用的空間、清除或關閉。
- 離線時送出的訊息會先排隊,連上後照順序送出。聊天可能有新內容時不會自動送出,會請你確認。
- 遇到問題時,可以從「輔助說明」匯出診斷記錄。裡面沒有對話、主機名稱、位址與帳號,也不會自動傳送。

## 系統需求

| 系統 | 最低版本 | 處理器 |
|---|---|---|
| macOS | 14 | Apple 晶片、Intel |
| Windows | 11 | x64 |
| Linux | Ubuntu 22.04(Wayland 或 X11) | x64 |

macOS 14 還沒有在真的電腦上測過。

## 下載

1. 開啟 [Releases 頁](https://github.com/raychiutw/purrdr.desktop/releases)。
2. 點最上面的版本。
3. 在「Assets」下載你的系統那一個。

| 電腦 | 下載 |
|---|---|
| Mac(Apple 晶片) | `Purrdr-<版號>-macos-arm64.dmg` |
| Mac(Intel) | `Purrdr-<版號>-macos-x64.dmg` |
| Windows | `Purrdr-<版號>-windows-x64-setup.exe` |
| Linux | `Purrdr-<版號>-linux-x64.deb` |

不知道是哪一種 Mac:按左上角的蘋果選單 >「關於這台 Mac」,看「晶片」或「處理器」。

## 安裝與第一次開啟

測試版沒有經過 Apple 或 Microsoft 驗證,第一次會被系統擋下。請只使用從上面的頁面下載的檔案。

**macOS**

1. 打開 `.dmg`,把 `Purrdr` 拖到旁邊的 `Applications`(應用程式)。
2. 到「應用程式」開啟 `Purrdr`,看到警告時按「完成」。
3. 到「系統設定 > 隱私權與安全性」,往下找到 `Purrdr`,按「強制打開」。

**Windows**

1. 開啟安裝檔。
2. 看到「Windows 已保護您的電腦」時,按「其他資訊」,再按「仍要執行」。
3. 照畫面安裝,不需要系統管理員密碼。之後從「開始」開啟 `Purrdr`。

**Linux(Ubuntu)**

在安裝檔所在的資料夾打開終端機,執行:

```bash
sudo apt install ./Purrdr-*-linux-x64.deb
```

之後從應用程式選單開啟 `Purrdr`。

Purrdr 每天檢查有沒有新版,有新版時會提示;不會自動下載或安裝。不想檢查的話,在「設定 > 一般」關閉「自動檢查更新」。

更新時,先結束 Purrdr(按選單列或系統匣的圖示,選「結束 Purrdr」),再下載新的安裝檔裝一次。Windows 的安裝程式會自己關閉它。主機和設定都會留著。macOS 更新後可能會問要不要讓 Purrdr 使用鑰匙圈:輸入 Mac 的登入密碼,按「永遠允許」。

## 移除

**移除程式不會刪掉設定和主機的登入資料。** 不想留下的話,先做前兩步:

1. 打開 Purrdr 的「設定 > 主機」,逐一點進每台主機,按最下面的「移除主機⋯」。這會刪掉這台電腦上的登入資料,也會請主機把這台電腦從清單拿掉。在這台電腦設定過中繼服務的話,也在「設定 > 主機」把它「從這台電腦移除」,存著的 Cloudflare 權杖才會刪掉;Cloudflare 上的中繼與其他裝置不受影響。
2. 開過「登入時自動啟動」(macOS 是「在登入時打開」)的話,先在「設定 > 通知」關閉。
3. 按選單列或系統匣的圖示,選「結束 Purrdr」,再移除程式。只關閉視窗的話,Purrdr 還在執行:
   - macOS:把「應用程式」裡的 `Purrdr` 丟到垃圾桶。
   - Windows:「設定 > 應用程式 > 已安裝的應用程式」,找到 `Purrdr`,按「解除安裝」。
   - Linux:`sudo apt remove purrdr-desktop`
4. 想連設定、離線內容、還沒送出的訊息與診斷記錄也刪掉,就刪除下面的資料夾。離線內容是沒有另外加密的對話文字:

| 系統 | 設定的資料夾 |
|---|---|
| macOS | `~/Library/Application Support/purrdr-desktop` |
| Windows | `%APPDATA%\purrdr-desktop` 與 `%LOCALAPPDATA%\purrdr-desktop` |
| Linux | `~/.config/purrdr-desktop` |

Linux 先移除了程式才想到登入時自動啟動的話,刪除 `~/.config/autostart/Purrdr.desktop`。Windows 解除安裝時會一併移除;macOS 可以在「系統設定 > 一般 > 登入項目」移除。

已經先移除程式的話:重新安裝再做第一步最簡單。也可以自己刪除系統密碼儲存區裡名稱有 `purrdr-desktop` 的項目(macOS「鑰匙圈存取」、Windows「認證管理員 > Windows 認證」、Ubuntu「密碼和金鑰」),再到主機執行 `purrdr devices` 找到這台電腦,用 `purrdr revoke` 加上它的 ID 移除。

## 從原始碼建置

需要 [Rust](https://rustup.rs);版本由 `rust-toolchain.toml` 決定,第一次執行會自動下載。

- macOS:另外需要完整的 Xcode(只有 Command Line Tools 不夠)。Xcode 26 以後還要執行一次 `xcodebuild -downloadComponent MetalToolchain`。
- Windows:另外需要 Visual Studio Build Tools 的「使用 C++ 的桌面開發」。
- Linux:先安裝

  ```bash
  sudo apt-get install build-essential pkg-config libfontconfig-dev libwayland-dev \
    libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libvulkan1
  ```

```bash
cargo run -p purrdr-desktop
cargo test --workspace
cargo build --release -p purrdr-desktop
```

### 做出安裝檔

先產生第三方授權清單(需要 [cargo-about](https://github.com/EmbarkStudios/cargo-about) 0.9.3),再到各系統上打包:

```bash
scripts/licenses.sh dist/THIRD-PARTY-LICENSES.html

# macOS
scripts/bundle-macos.sh target/release/purrdr-desktop dist/THIRD-PARTY-LICENSES.html dist/Purrdr.dmg
scripts/check-installer-macos.sh dist/Purrdr.dmg "$(uname -m)"

# Ubuntu 22.04,另外需要 libegl1 與 desktop-file-utils
scripts/bundle-linux.sh target/release/purrdr-desktop dist/THIRD-PARTY-LICENSES.html dist/Purrdr.deb
docker run --rm -v "$PWD:/work:ro" -w /work ubuntu:22.04 scripts/check-installer-linux.sh dist/Purrdr.deb
```

```powershell
# Windows,需要 PowerShell 7 與 Inno Setup 6
scripts/bundle-windows.ps1 target/release/purrdr-desktop.exe dist/THIRD-PARTY-LICENSES.html dist/Purrdr-setup.exe
scripts/check-installer-windows.ps1 dist/Purrdr-setup.exe
```

`check-installer-*` 會安裝、開啟、確認視窗出現、再移除,不連任何主機。Windows 還會檢查關閉視窗後繼續執行、再開一次、結束,以及在背景執行時更新與移除。macOS 只裝到暫存資料夾;Windows 會真的裝到目前的使用者,已經有 Purrdr 時不執行。

圖示由貓掌產生。改了 `crates/purrdr-desktop/assets/paw.svg` 後執行 `cargo run -p purrdr-desktop-icons`,一起提交 `packaging/icons`。

程式碼上色用的語法定義另有授權,清單在 `packaging/syntax-licenses.html`。更新 `two-face` 後重新產生:

```bash
UPDATE_SYNTAX_LICENSES=1 cargo test -p purrdr-desktop-core --test main syntax_licenses
```

## 專案結構

| 位置 | 內容 |
|---|---|
| `crates/purrdr-desktop-core` | 核心:狀態、規則、文字、色票與設定檔。不依賴 GPUI |
| `crates/purrdr-desktop-testing` | 測試用的假主機與假的密碼儲存區,不進成品 |
| `crates/purrdr-desktop` | 畫面:用 [GPUI](https://www.gpui.rs) 把核心的狀態畫出來 |
| `crates/purrdr-desktop-icons` | 產生各系統的圖示,不進成品 |
| `packaging`、`scripts` | 安裝檔、安裝檢查與第三方授權清單 |

- 版號只寫在根目錄 `Cargo.toml` 的 `[workspace.package]`。
- 畫面設計規則見 [DESIGN.md](DESIGN.md)。
- 發出測試版前要在真的電腦上做的檢查見 [docs/manual-checks.md](docs/manual-checks.md)。

設定檔的位置:macOS 是 `~/Library/Application Support/purrdr-desktop/settings.json`,Windows 是 `%APPDATA%\purrdr-desktop\settings.json`,Linux 是 `~/.config/purrdr-desktop/settings.json`。刪掉它就回到預設值,主機也要重新加入。在 Purrdr 裡確認過的 SSH 主機指紋記在同一個資料夾的 `ssh_known_hosts`,不會改你自己的 `known_hosts`。移除主機,或刪除、改掉它的 SSH 連線方式時,用不到的紀錄會一起刪掉;刪不掉時 Purrdr 會說明。加入後改過自己的 SSH 設定,或改完連線位置就馬上結束 Purrdr 時,舊的紀錄可能留著,不需要時請自己刪除那一行。讀不懂的設定檔會先在同一個資料夾原樣留一份,檔名是 `settings.damaged` 開頭。裡面可能有中繼服務的網址,之後移除中繼服務也不會刪掉它,不需要時請自己刪除。

離線內容、還沒送出的訊息與診斷記錄在 macOS 與 Linux 也放在這個資料夾;Windows 另外放在 `%LOCALAPPDATA%\purrdr-desktop`,不會跟著網域帳號同步到別台電腦。

同一個設定資料夾同時只能開一個 Purrdr;再開一次會把已經開著的視窗帶到前面。同一個資料夾裡的 `purrdr.lock` 與 `purrdr.port` 就是用來做這件事,可以不用理會。

主機的登入資料不在設定檔裡,每一種連線方式各有一份,只存在系統的密碼儲存區:macOS 鑰匙圈、Windows 認證管理員、Linux 的 Secret Service(例如 GNOME Keyring)。

連線與配對使用 [purrdr.host](https://github.com/raychiutw/purrdr.host) 的 `purrdr-relay-client`,版本以 commit 釘在根目錄 `Cargo.toml`。
