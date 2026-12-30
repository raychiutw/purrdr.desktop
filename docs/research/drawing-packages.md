# 圖表與數學式的繪製套件

查證日期:2026-12-30。對應 purrdr.desktop#107,規格是 #74,使用的票是 #108、#109。

**標記**

- 【執行】用拋棄式小程式實際畫過。第一輪在 M4,第二、三輪在 Intel Mac,兩台的大小與時間不能互相比較。
- 【原始碼】、【文件】讀套件原始碼、套件頁或官方文件得到的,沒有執行。
- 【未確認】還不知道。

Windows 與 Linux 沒有執行過,只看原始碼與授權檢查。

## 結論

1. **Mermaid 用 `merman` 0.14.0。** 14 種常見的圖都畫得出來,深色與淺色都看得清楚;能設期限、能取消,400 個節點也不到半秒。代價是執行檔大約多 32 MB。
2. **數學式用 RaTeX 0.1.16**(`ratex-parser`、`ratex-layout`、`ratex-svg`)。正常案例全部畫對,包含中文與化學式;寫錯或惡意的內容很快回錯。
3. **兩者都在程式裡直接畫成 SVG**,再用 `resvg` 轉成圖片。不用 WebView,不執行 script,也不連網路。
4. **大小與時間要自己限制。** 套件的上限不夠:RaTeX 會照要求排出幾百萬點寬的內容。限制寫在 `drawing.rs`。

決定與取捨見 [ADR-0004](../adr/0004-drawing-packages.md)。

## Mermaid 候選

| | `merman` | `mermaid-rs-renderer` | `selkie-rs` |
|---|---|---|---|
| 版本、最近更新【文件】 | 0.14.0,2026-12-25 | 0.3.1,2026-07-06 | 0.3.0,2026-02-07 |
| 授權【文件】 | MIT 或 Apache-2.0 | MIT | MIT |
| 使用情形【文件】 | 下載約 63 萬次,Zed 採用 | 較少 | 下載約 2.2 萬次 |
| 三個系統【原始碼】 | 純 Rust,沒有系統相依 | 同左 | 同左 |
| 14 個常見案例【執行】 | 14 個 | 12 個 | 14 個 |
| 刻意難畫的內容【執行】 | 全部畫完;400 個節點 0.32 秒,大量重複的線 0.31 秒,很深的巢狀 0.05 秒(Intel) | 400 個節點超過 25 秒;大量重複的線花 21 秒 | 400 個節點超過 25 秒;不支援圖片節點 |
| 寫錯與不認得的圖 | 分得出是寫錯、不支援還是太大 | 只有錯誤訊息 | 分得出不支援 |
| 時間與資源上限【原始碼】 | 有期限、取消與資源上限 | 沒有 | 沒有 |
| 執行檔 | M4 30.9 MB;Intel 39.1 MB,其中 `parity-svg` 佔 4.8 MB | 7.3 MB | 10.0 MB |

空的小程式是 3.4 MB(M4)。M4 那次沒有開 `parity-svg`,所以實際約多 32 MB 是推算的。

- `mermaid-rs-renderer` 畫不出常見寫法:時序圖的 `->>+`、類別圖的 `<<interface>>` 都當成錯誤。
- `selkie-rs` 會把 Markdown 粗體與實體字原樣顯示,也停不下來。
- 沒有選官方的 `mermaid.js`:它要瀏覽器或 JavaScript 引擎,不符合「不執行 script」。

### merman 要這樣設定

- 功能開 `all-diagrams`、`layout-shoal`、`native-compact`、`parity-svg`、`svg`,關掉預設功能。
- 輸出用 `with_auto_output_profile()`。只用精簡輸出時,Mermaid 預設的 `neo` 外觀會被拒絕,流程圖、時序圖、類別圖與狀態圖都畫不出來【執行】。
- 套用 `SvgPipeline::resvg_safe()`,去掉 `resvg` 不支援或會連到外部的內容。
- 顏色由 `themeVariables` 帶入設計系統的顏色,深色與淺色各畫一次。
- 遠端圖片的節點只剩空框與說明文字,不會載入;HTML 標籤只留文字【執行】。

![merman 用深色畫出的圖](drawing-packages/merman-dark.png)

![merman 畫出的圖](drawing-packages/merman.png)

![selkie-rs 畫出的圖](drawing-packages/selkie.png)

![mermaid-rs-renderer 畫出的圖](drawing-packages/mermaid-rs-renderer.png)

## 數學式候選

| 套件 | 輸出 | 結果 |
|---|---|---|
| RaTeX 0.1.16(MIT,字型 OFL),2026-11-16 更新 | SVG,字型包在程式裡 | 【執行】採用。每式 0.2–2.7 ms,執行檔 7.5 MB,比空的多約 4 MB |
| `katex-rs` | HTML 與 MathML | 【文件】要瀏覽器才能顯示,不合用 |
| `pulldown-latex`、`latex2mathml` | MathML | 【文件】同上 |
| `mathjax_svg` | SVG | 【文件】要 JavaScript 引擎,不合用 |
| `typst` 加 `mitex` | SVG | 【未確認】沒有測。要先轉成另一種語法,也大得多 |

30 個案例的結果【執行】:

- 積分、分數、矩陣、對齊、分段、中文、重音、化學式、顏色與箭頭都畫對。
- `\includegraphics` 不支援,所以不會讀檔或連網路。
- 無限展開的巨集與過深的巢狀在 1 ms 內回錯。
- `\rule` 可以要到 533 萬點寬,很長的式子產生 15 MB 的 SVG。所以要自己限制長度與尺寸。

![RaTeX 畫出的數學式](drawing-packages/ratex.png)

## 時間與記憶體

| | 畫成 SVG | 轉成圖片 |
|---|---|---|
| 常見圖表 | 4–13 ms(Intel) | M4 約 1–150 ms,Intel 約 30–650 ms;每個程式第一次載入系統字型另加 0.2–0.4 秒(M4)或 0.6–3.4 秒(Intel) |
| 數學式 | 0.2–2.7 ms | 1 ms 以內 |

小程式的記憶體約 780 MB(M4)或 345 MB(Intel),幾乎都是 `resvg` 映射的系統字型檔,四個候選都一樣,不是繪製套件用掉的。實際 App 的用量【未確認】。

## 限制

寫在 `crates/purrdr-desktop-core/src/drawing.rs`:

| 項目 | 上限 | 超過時 |
|---|---|---|
| 圖表原文 | 20,000 字、1,000 行 | 顯示原文 |
| 數學式原文 | 4,000 字 | 顯示原文 |
| 數學式尺寸 | 寬 240 字、高 80 字 | 顯示原文 |
| SVG | 4 MB | 顯示原文 |
| 時間 | 畫圖 3 秒,連同轉成圖片 5 秒 | 取消並顯示原文 |
| 同時進行 | 最多 4 個 | 排隊 |

## 授權檢查

`scripts/licenses.sh` 在 Linux 容器通過,四個平台一起檢查。兩個套件自己附的字型與資料另外寫在 `packaging/drawing-licenses.html`。
