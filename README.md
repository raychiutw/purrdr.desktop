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

上方的分頁切換要檢查的項目。

### 輸入框

- 在訊息輸入框打字,按 Enter 把內容加到上方,Shift+Enter 換行。
- 最下面的輸入框只用來測試切換焦點。請用滑鼠點;訊息輸入框裡的 Tab 是縮排。
- 狀態列的「組字中」是輸入框目前的狀態。「擋下的 Enter」是組字中仍收到 Enter、由這個程式擋下的次數;0 代表 Enter 由輸入法處理,沒有傳到程式。

### 終端機

按上方的「終端機」分頁。內容是回放固定的輸出,不連線,也不會啟動 shell;打的字由程式自己顯示,不會執行指令。

- 三個按鈕切換內容:
  - **顏色與寬字**:16 色、256 色、24-bit 色、中文、表格線與 emoji。改變視窗寬度時,長行會重新排列。
  - **vim(固定 80×24)**:錄下來的真 vim 全螢幕畫面,不會跟著視窗改變大小;視窗太小時右邊與下面會被切掉。
  - **全螢幕(隨視窗重畫)**:程式內模擬的全螢幕程式,視窗大小一變就重畫,最後一列顯示目前大小。
- 組字中的字畫在游標處(黃字、底線),確認後才送進終端機。狀態列的「已送出」是真正送進去的內容。
- 組字中的 Enter 不會送出換行,會記在「擋下的 Enter」。
- 用滑鼠拖曳選取,點兩下選詞,點三下選整行。複製:macOS 按 Cmd+C,Windows 與 Linux 按 Ctrl+Shift+C。
- 用滾輪或觸控板看上面的內容。
- 組字到一半切到別的分頁時,組字中的字會送進終端機一次。只是切到別的程式時,這個程式不會自己結束組字。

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

## 終端機用了什麼

終端機有問題時,先看是哪一部分:

| 部分 | 來源 | 檔案 |
| --- | --- | --- |
| 解讀終端機輸出、字元格、寬字寬度、改變寬度時的重新排列、選取範圍 | 套件 `alacritty_terminal` 0.26.0(Apache-2.0) | — |
| 顏色對照、選取轉成文字 | 自己寫 | `src/terminal_screen.rs` |
| 畫文字、底色、表格線、游標與組字 | 自己寫(字型與繪圖是 GPUI) | `src/terminal_paint.rs` |
| 組字中的字怎麼排、換行 | 自己寫 | `src/terminal_preedit.rs` |
| 鍵盤、滑鼠、複製、視窗大小、提供候選窗位置 | 自己寫 | `src/terminal_check.rs` |
| 接收系統輸入法事件、把候選窗位置交給系統 | GPUI 0.3.0,沒有修改 | — |
| 回放、顯示打的字、會重畫的全螢幕程式 | 自己寫,只供驗證 | `src/terminal_host.rs` |

選取轉成文字沒有用套件的函式:0.26.0 在選取結尾剛好是「寬字放不下、換到下一列」留下的空格時,會多複製下一個字。

`recordings/` 的內容由 `scripts/record-terminal.py` 產生(需要 Python 3 與 `/usr/bin/vim`),在暫存資料夾、以乾淨的環境變數執行,沒有個人資料、金鑰或真實路徑。

已知限制:

- 沒有貼上;Alt 組合鍵與 F1–F12 不會送出;滑鼠事件不會送給全螢幕程式。
- 由多個字元組成的 emoji(國旗、家庭)可能占錯格數。
- 退格不會跨過自動換行回到上一列(回放沒有真的 shell)。

自動測試涵蓋解析、寬字、選取、改變大小與組字狀態,但組字是模擬的。**注音、候選窗位置與切換焦點都要由人在各平台實際打字確認。**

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
