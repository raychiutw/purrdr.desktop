# Purrdr 桌面版

在 macOS、Windows 和 Linux 上看、回覆、操作主機上的 coding agent。這是 [Purrdr](https://github.com/raychiutw/purrdr.ios) 的桌面版,開發中:目前可以管理主機,在一個列表看到所有主機的聊天,閱讀完整對話,也能打開終端機操作;還不能在對話裡回覆。

## 系統需求

| 系統 | 最低版本 | 處理器 |
|---|---|---|
| macOS | 14 | Apple 晶片、Intel |
| Windows | 11 | x64 |
| Linux | Ubuntu 22.04(Wayland 或 X11) | x64 |

## 下載

還沒有正式發行。要試用開發中的版本:

1. 登入 GitHub,開啟 [Actions 的 CI 頁](https://github.com/raychiutw/purrdr.desktop/actions/workflows/ci.yml)。
2. 點最上面一次成功的執行。
3. 在最下方「Artifacts」下載你的系統那一個:`purrdr-desktop-macos-arm64`(Apple 晶片)、`purrdr-desktop-macos-x64`(Intel)、`purrdr-desktop-windows-x64` 或 `purrdr-desktop-linux-x64`。檔案保留 30 天。

## 開啟

開發中的版本沒有經過 Apple 或 Microsoft 驗證,第一次開啟會被系統擋下。

**macOS**

1. 解壓縮,把 `Purrdr` 拖到「應用程式」。
2. 開啟 `Purrdr`,看到警告時按「完成」。
3. 到「系統設定 > 隱私權與安全性」,往下找到 `Purrdr`,按「強制打開」。

**Windows**

1. 解壓縮,開啟 `purrdr-desktop.exe`。
2. 看到「Windows 已保護您的電腦」時,按「其他資訊」,再按「仍要執行」。

**Linux**

```bash
tar -xzf purrdr-desktop-linux-x64.tar.gz
./purrdr-desktop
```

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

打包 macOS 的 `Purrdr.app`(需要 [cargo-about](https://github.com/EmbarkStudios/cargo-about) 0.9.3 產生第三方授權清單):

```bash
scripts/licenses.sh dist/THIRD-PARTY-LICENSES.html
scripts/bundle-macos.sh target/release/purrdr-desktop dist/THIRD-PARTY-LICENSES.html dist/purrdr-desktop.tar.gz
```

程式碼上色用的語法定義另有授權,清單在 `packaging/syntax-licenses.html`。更新 `two-face` 後重新產生:

```bash
UPDATE_SYNTAX_LICENSES=1 cargo test -p purrdr-desktop-core --test syntax_licenses
```

## 專案結構

| 位置 | 內容 |
|---|---|
| `crates/purrdr-desktop-core` | 核心:狀態、規則、文字、色票與設定檔。不依賴 GPUI |
| `crates/purrdr-desktop-testing` | 測試用的假主機與假的密碼儲存區,不進成品 |
| `crates/purrdr-desktop` | 畫面:用 [GPUI](https://www.gpui.rs) 把核心的狀態畫出來 |
| `packaging`、`scripts` | 打包與第三方授權清單 |

- 版號只寫在根目錄 `Cargo.toml` 的 `[workspace.package]`。
- 畫面設計規則見 [DESIGN.md](DESIGN.md)。

設定檔的位置:macOS 是 `~/Library/Application Support/purrdr-desktop/settings.json`,Windows 是 `%APPDATA%\purrdr-desktop\settings.json`,Linux 是 `~/.config/purrdr-desktop/settings.json`。刪掉它就回到預設值,主機也要重新加入。

主機的登入資料不在設定檔裡,只存在系統的密碼儲存區:macOS 鑰匙圈、Windows 認證管理員、Linux 的 Secret Service(例如 GNOME Keyring)。

連線與配對使用 [purrdr.host](https://github.com/raychiutw/purrdr.host) 的 `purrdr-relay-client`,版本以 commit 釘在根目錄 `Cargo.toml`。
