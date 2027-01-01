# purrdr.desktop

## Matt Pocock skill 工作流

程式變更一律走這個流程：

`/grill-with-docs → /to-spec → /to-tickets → /implement → /code-review → /pr`

1. **釐清 `/grill-with-docs`**：能從 repo 查到的自己查，確認共識後才實作。詞彙寫進 `GLOSSARY.md`；難以逆轉、缺脈絡會困惑、有真實取捨三者都成立才開 ADR。
2. **規格 `/to-spec`**：發到 GitHub Issues，標 `ready-for-agent`。
3. **拆票 `/to-tickets`**：拆成可獨立驗證的垂直切片，標明 blocking。
4. **實作 `/implement`**：在 feature branch 上以 `/tdd` 一次一個紅綠切片。整份 spec 一次做完用 `/implement-spec`。
5. **審查 `/code-review`**：Standards 與 Spec 分開列，處理完所有採納的問題。
6. **開 PR `/pr`**：不直接 commit 到 `master`。CI 通過後以 merge commit 合併，不用 squash。

- 單一 session 做得完的小功能，釐清後可以直接 `/implement`。
- 步驟 1–3 在同一個 context 完成，不中途 compact；接近上限用 `/handoff`。每個 `/implement` 用新的 context。

### 其他入口

| 情境 | 用 |
|---|---|
| Bug、效能退化 | `/diagnosing-bugs`，先建立會變紅的指令再修 |
| 外部進來的 issue | `/triage`；`/to-tickets` 產的票不用再 triage |
| 需要跑起來才能回答的設計問題 | `/prototype` |
| 大到一個 session 裝不下、方向未明 | `/wayfinder`，產出決策後交給 `/to-spec` |
| 模組介面、架構 | `/codebase-design` |
| 詞彙、ADR | `/domain-modeling` |
| 不確定用哪個 | `/ask-matt` |

### 哪些 skill 可以自主呼叫

- **只能由擁有者輸入 `/name`**：`ask-matt`、`grill-with-docs`、`grill-me`、`to-spec`、`to-tickets`、`implement`、`implement-spec`、`triage`、`wayfinder`、`improve-codebase-architecture`、`handoff`、`retro`、`setup-matt-pocock-skills`、`teach`。
- **agent 可自主呼叫**：`tdd`、`code-review`、`diagnosing-bugs`、`domain-modeling`、`codebase-design`、`prototype`、`research`、`grilling`、`pr`、`wizard`、`writing-for-agents`。
- 沒出現在 session 的 skill 清單不代表沒安裝。Codex 裝在 `~/.agents/skills/`，Claude Code 裝在 `~/.claude/plugins/cache/`。

### 設定

- **Issue tracker**：GitHub Issues（`raychiutw/purrdr.desktop`），用 `gh` 操作。
- **Triage labels**：`needs-triage`、`needs-info`、`ready-for-agent`、`ready-for-human`、`wontfix`。

## CI 與測試

- `ci.yml` 一次只占一台 runner：先 check，再依序跑 Linux、Windows、macOS arm64、Intel Mac，前一個失敗就停。結構由 `scripts/tests/ci-workflow-test.sh` 檢查。
- 往 `integration/` 開頭的分支的 PR 只跑 Linux；其他 PR 都跑全平台（只改 `.md` 的不跑），整合分支往 `master` 的 PR 全綠才合併。
- Intel Mac 只編譯、打包與試裝。發版前手動執行一次 CI，勾選 `intel_tests`。
- 相依套件的快取由 `warm-cache.yml` 在 `master` 存，PR 只讀。改 `[profile.*]` 時，把兩個 workflow 的 `shared-key` 一起換新。
- 每個套件的測試編進同一個執行檔：新的測試檔要在該套件的 `tests/main.rs` 加 `mod`。會改整個行程狀態（panic hook、signal、共用的繪圖名額）的測試才另列 `[[test]]`。

## 版號規則

格式是 `主版.次版.修訂`（`x.y.z`）。purrdr 四個 repo（ios、host、server、desktop）各自獨立編號，不必相同。

| 遞增 | 什麼時候 |
|---|---|
| 主版 `x` | 舊版不能再用，或產品大改版。由擁有者決定 |
| 次版 `y` | 新功能，或使用者明顯感覺得到的改變；修訂歸零 |
| 修訂 `z` | 修正問題、小幅調整 |

- 一版有多項改動時，取最高的一級。
- 版號只增不減，發過的不重用。
- 只改文件或 CI、使用者不受影響時，不遞增版號。
- 功能 PR 不改版號；發版 PR 集中改版號與 CHANGELOG。只有一個 PR 的版本可以直接在那個 PR 改。
- CHANGELOG 用一般使用者看得懂的白話寫，不寫內部實作、協定名稱或 issue 編號。
- 版號只寫在根目錄 `Cargo.toml` 的 `[workspace.package]`，安裝檔與檔名都從那裡讀。
