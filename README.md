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
