# purrdr.desktop

Purrdr 桌面版(macOS、Windows、Linux),規劃中。

目前這裡只有一個**驗證用的小程式**,用來判斷 GPUI 能不能做到注音輸入、長對話與終端機(spec:#1)。它用完即丟,不會變成正式程式。

- 不連線,也不讀真的對話。
- 打進去的字只留在記憶體,關掉視窗就消失。

## 下載

執行檔在 GitHub Actions 的 CI 執行結果頁最下方的 Artifacts,保留 30 天。需要能讀這個 repo 的帳號。

| 電腦 | Artifact |
| --- | --- |
| Mac(Apple 晶片) | `macos-arm64` |
| Mac(Intel) | `macos-x86_64` |
| Windows 11 x64 | `windows-x64` |
| Linux x64 | `linux-x64` |

也可以用指令下載(`<run id>` 是 CI 執行結果網址裡的數字):

```bash
gh run download <run id> -R raychiutw/purrdr.desktop -n macos-x86_64
```

## 開啟

### macOS

1. 解開下載的檔案,得到 `Purrdr Desktop Validation.app`。用指令下載時:

   ```bash
   tar -xzf purrdr-desktop-validation-macos-x86_64.tar.gz
   ```

2. 打開它。
3. 程式沒有經過 Apple 公證。用瀏覽器下載時 macOS 會擋下來,請到「系統設定 > 隱私權與安全性」按「強制打開」,或執行:

   ```bash
   xattr -dr com.apple.quarantine "Purrdr Desktop Validation.app"
   ```

### Windows

1. 解開 zip,打開 `purrdr-desktop-validation.exe`。
2. 程式沒有簽章。出現 SmartScreen 時按「其他資訊」,再按「仍要執行」。

### Linux

需要圖形桌面、支援 Vulkan 或 OpenGL 的顯示驅動程式,以及 glibc 2.35 以上(Ubuntu 22.04 起)。

1. 安裝執行時需要的套件與中文字型(一般桌面多半已經有):

   ```bash
   # Debian、Ubuntu
   sudo apt install libwayland-client0 libxkbcommon0 libxkbcommon-x11-0 libxcb1 libvulkan1 fonts-noto-cjk
   # Fedora
   sudo dnf install libwayland-client libxkbcommon libxkbcommon-x11 libxcb vulkan-loader google-noto-sans-cjk-fonts
   # Arch
   sudo pacman -S --needed wayland libxkbcommon libxkbcommon-x11 libxcb vulkan-icd-loader noto-fonts-cjk
   ```

2. 解開並執行:

   ```bash
   tar -xzf purrdr-desktop-validation-linux-x64.tar.gz
   ./purrdr-desktop-validation
   ```

有 `WAYLAND_DISPLAY` 時用 Wayland,否則用 X11。在 Wayland 桌面要改測 XWayland:

```bash
env -u WAYLAND_DISPLAY ./purrdr-desktop-validation
```

視窗上方會顯示實際使用的是 Wayland 或 X11。XWayland 不等於 X11 桌面,請分開記錄。

## 怎麼操作

- 在訊息輸入框打字,按 Enter 把內容加到上方,Shift+Enter 換行。
- 最下面的輸入框只用來測試切換焦點。請用滑鼠點;訊息輸入框裡的 Tab 是縮排。
- 狀態列的「組字中」是輸入框目前的狀態。「擋下的 Enter」是組字中仍收到 Enter、由這個程式擋下的次數;0 代表 Enter 由輸入法處理,沒有傳到程式。

### 長對話

按上方的「長對話」分頁。內容是 1 萬則固定的假對話,每次、每台電腦都一樣。

清單愈大,每格要畫的內容愈多。測試前先把視窗放大到平常使用的大小;結果會附上清單的大小。

- **自動加入新訊息**:開關,可選每秒 1、5、20 則。
- **自動捲動**:「慢」每格 24 點、「快」每格 240 點,先往上,到頂再往下。再按一次就停。
- 停在最底時會跟著最新訊息;往上捲就停止跟隨,右下的「跳到最新」回到最底。
- **時間歸零**:重新開始統計。換一種操作前先按。
- **拷貝結果**:把版本、環境與統計數字放到剪貼簿。

也可以自動跑四段固定的操作(約 70 秒),把結果寫進檔案後自動結束。執行時螢幕要亮著、不能鎖定,也不要遮住或縮小視窗;看不到視窗時系統不會畫任何一格,結果會是「尚無資料」:

```bash
./purrdr-desktop-validation --long-chat-report 結果.txt
```

macOS 的執行檔在 `Purrdr Desktop Validation.app/Contents/MacOS/` 裡。

## 要記錄的環境資訊

每一項測試都要附上:

- 視窗上方的兩行版本與環境文字(含 commit、GPUI 與 gpui-kit 版本、Wayland 或 X11、縮放)
- 作業系統與版本;Linux 另記發行版、桌面環境,以及 Fcitx5 或 IBus 的版本
- 電腦型號、處理器、顯示卡與驅動程式版本
- 螢幕解析度與更新率
- 輸入法名稱與版本
- 通過或失敗,以及截圖或錄影

沒有測的組合寫「未驗證」。虛擬機的結果要註明是虛擬機。

## 輸入框用了什麼

- 輸入框是 gpui-kit 1.1.0 的 `Textarea` 與 `Input`,底下是 GPUI 0.3.0。**沒有修改它們的輸入法處理**,組字顯示、候選窗位置與失去焦點時的處理都是原本的行為。
- 這個程式只加了一條規則:收到 Enter 時,如果輸入框還在組字就不送出。gpui-kit 在組字中收到 Enter 仍會發出送出事件,所以要由程式自己擋。
- 自動測試只模擬「組字中」的狀態,不經過真的輸入法。測試通過不代表注音可用,要由人實際打字確認。

## 長對話用了什麼

- 捲動清單是 gpui-kit 1.1.0 的 `MessageScroller`(底下是 GPUI 的 `list`,只畫看得到的訊息),訊息內容是 gpui-kit 的 `TextView`(Markdown、表格),程式碼上色是 gpui-kit 內建的 tree-sitter。**跟隨最新、保住閱讀位置、捲動與排版都是它們原本的行為**,沒有修改。
- 這個程式自己寫的只有:假對話、工具列、自動捲動(每格送一個模擬的滾輪事件)、統計,以及下一項的處理。
- **已知限制與處理**:`TextView` 遇到超過 4 KB 的內容會改在背景解析,解析完之前高度是 0。直接使用時,往上捲到這種長訊息,畫面會跳一大段(自動測試實測跳了 660 點)。GPUI 的 `list` 有處理這種情況的設定,但 `MessageScroller` 沒有開放。這個程式改成先建立並保留這些長訊息的解析結果(1 萬則裡有 63 則),跳動就消失。正式畫面也要這樣做。
- 還沒量過高度的訊息先以固定高度估計,所以拖動捲軸時,捲軸長度與位置會隨著量到的高度微調。

### 每格時間量的是什麼

數字來自 GPUI 內建的 profiler,只計入捲動位置有變或有新訊息加入的那幾格,閒置與其他重畫不算。

| 名稱 | 內容 |
| --- | --- |
| 每格主執行緒時間 | 從螢幕要求下一格(或畫面需要更新,取較晚的)到把畫面交給系統之前,包含排版與繪製指令。這是主要的判斷依據 |
| 送出畫面 | 把畫面交給系統花的時間,可能包含等待系統空出緩衝區 |
| 自動捲動時的格間隔 | 前後兩格送出完成的時間差。只有自動捲動時每格都會更新,才量得到;用手捲動時沒有這一項 |
| 超過一格預算 | 主執行緒時間超過螢幕一格時間的格數(螢幕快於 120 Hz 時以 8.3 ms 計) |

量不到的:GPU 實際畫完的時間、系統合成器的時間、畫面真正出現在螢幕上的時間,以及滑鼠或觸控板事件送到程式之前的延遲。所以數字正常仍要用眼睛確認有沒有停頓。量測本身也會佔一點時間。

## 從原始碼建置

需要 [rustup](https://rustup.rs/),Rust 版本由 `rust-toolchain.toml` 指定。

- macOS:Xcode 或 Command Line Tools
- Windows:Visual Studio Build Tools 的「使用 C++ 的桌面開發」與 Windows SDK
- Linux(Debian、Ubuntu):

  ```bash
  sudo apt install build-essential pkg-config libfontconfig-dev libwayland-dev \
    libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libvulkan1
  ```

```bash
cargo run --release --locked
cargo test --locked
```

GPUI 與 gpui-kit 的版本由 `Cargo.toml` 的 `=1.1.0` 與 `Cargo.lock` 釘住;gpui-kit 1.1.0 指定 `gpui =0.3.0`。
