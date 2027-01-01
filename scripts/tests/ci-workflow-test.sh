#!/bin/sh
# CI 的結構:往 master 的 PR 代表全平台都通過、一次最多占一台 runner、快取只由 master 存。
# 這份檢查自己也要驗:最後逐一把 workflow 改壞，每一種都必須被抓到。需要 python3 與 PyYAML。
set -eu
cd "$(dirname "$0")/../.."
python3 - <<'PY'
import copy
import glob
import json
import re
import sys

import yaml

FILES = ("ci", "warm-cache", "retarget")
EVERY = ["linux-x64", "windows-x64", "macos-arm64", "macos-x64"]
RUNNERS = {
    "linux-x64": "ubuntu-22.04",
    "windows-x64": "windows-2025",
    "macos-arm64": "macos-15",
    "macos-x64": "macos-15-intel",
}
CACHE = "Swatinem/rust-cache@"
TESTS = "cargo test --workspace --locked --no-fail-fast"
RELEASE = "cargo build --release --locked -p purrdr-desktop"


def load(name):
    with open(f".github/workflows/{name}.yml", encoding="utf-8") as stream:
        workflow = yaml.safe_load(stream)
    workflow["on"] = workflow.pop(True)  # PyYAML 把 `on` 讀成 True
    return workflow


def runs(job, command):
    return next((step for step in job["steps"] if step.get("run") == command), {})


def uses(job, action):
    return next((step for step in job["steps"] if step.get("uses", "").startswith(action)), {})


def platforms(matrix, base):
    """依 matrix 的判斷式，base 是這個分支時跑哪些平台。"""
    parts = re.fullmatch(
        r"\$\{\{ fromJSON\(startsWith\(github\.base_ref, '([^']+)'\) && '([^']+)' \|\| '([^']+)'\) \}\}",
        str(matrix.get("name")),
    )
    if not parts or set(matrix) != {"name"}:
        return None
    prefix, some, every = parts.groups()
    return json.loads(some if base.startswith(prefix) else every)


def runners(job):
    parts = re.fullmatch(r"\$\{\{ fromJSON\('([^']+)'\)\[matrix\.name\] \}\}", job["runs-on"])
    return json.loads(parts[1]) if parts else None


def position(job, match):
    return next((at for at, step in enumerate(job["steps"]) if match(step)), -1)


def problems(workflows):
    found = []

    def need(condition, message):
        if not condition:
            found.append(message)

    ci, warm, retarget = (workflows[name] for name in FILES)
    check, build = ci["jobs"]["check"], ci["jobs"]["build"]

    need(set(ci["on"]) == {"pull_request", "workflow_dispatch"}, "CI 的觸發條件")
    need(ci["on"]["pull_request"] == {"paths-ignore": ["**/*.md"]}, "只有全是文件的 PR 可以不跑")
    need(list(ci["jobs"]) == ["check", "build"], "job 清單變了，確認仍是一個接一個")
    need("strategy" not in check, "只有平台可以有 matrix")
    need("if" not in check and "if" not in build, "略過的 job 會被當成通過")

    # 一次最多占一台
    need(build.get("needs") == "check", "檢查通過才跑平台")
    for name, job in (("CI", build), ("暖快取", warm["jobs"]["warm"])):
        strategy = job["strategy"]
        need(strategy.get("max-parallel") == 1, f"{name}:平台要依序跑")
        need(strategy.get("fail-fast") is True, f"{name}:前一個失敗，後面的就不跑")
        need(runners(job) == RUNNERS, f"{name}:平台與 runner 的對應")

    # 往整合分支只跑 Linux，其他一律全平台
    matrix = build["strategy"]["matrix"]
    need(platforms(matrix, "integration/gaps") == ["linux-x64"], "往整合分支只跑 Linux")
    need(platforms(matrix, "master") == EVERY, "往 master 要跑全平台，Linux 先")
    need(platforms(matrix, "") == EVERY, "手動執行要跑全平台")
    for other in ("feature/x", "int", "integration-fix"):
        need(platforms(matrix, other) == EVERY, "不是整合分支就跑全平台")
    need(build["name"] == "${{ matrix.name }}", "檢查的名稱")

    for job in (check, build):
        need("continue-on-error" not in job, "job 失敗不能當成通過")
        for step in job["steps"]:
            need("continue-on-error" not in step, "步驟失敗不能當成通過")

    # Intel Mac 不跑測試，其他平台一定跑；四個平台都要編譯與打包
    need(runs(build, TESTS).get("if") == "matrix.name != 'macos-x64' || inputs.intel_tests", "只有 Intel Mac 可以不跑測試")
    by_hand = ci["on"]["workflow_dispatch"] or {}
    need("intel_tests" in by_hand.get("inputs", {}), "手動執行可以加跑 Intel Mac 的測試")
    release = runs(build, RELEASE)
    need(release and "if" not in release, "每個平台都要編譯")
    for system in ("Linux", "macOS", "Windows"):
        for title in (f"打包({system})", f"安裝、開啟、移除({system})"):
            step = next((step for step in build["steps"] if step.get("name") == title), {})
            need(step.get("if") == f"runner.os == '{system}'", title)
    for system, script in (("Linux", "linux.sh"), ("macOS", "macos.sh"), ("Windows", "windows.ps1")):
        for title, command in (("打包", "bundle"), ("安裝、開啟、移除", "check-installer")):
            step = next(step for step in build["steps"] if step.get("name") == f"{title}({system})")
            need(f"scripts/{command}-{script}" in step["run"], f"{title}({system})的指令")
    formatted = runs(check, "cargo fmt --all --check")
    need(formatted and "if" not in formatted, "格式")
    lint = runs(check, "cargo clippy --workspace --all-targets --locked -- -D warnings")
    need(lint and "if" not in lint, "lint")
    guard = runs(check, "scripts/tests/ci-workflow-test.sh")
    need(guard and "if" not in guard, "CI 要跑這份檢查")

    # 快取:PR 只讀，master 才存；兩邊的鍵與編譯環境相同才用得到
    job = warm["jobs"]["warm"]
    need(list(warm["jobs"]) == ["warm"] and "if" not in job, "暖快取一定要跑")
    for name, one in (("lint", check), ("平台", build), ("暖快取", job)):
        removed = position(one, lambda step: step.get("run") == "rustup toolchain uninstall stable")
        cached = position(one, lambda step: step.get("uses", "").startswith(CACHE))
        need(0 <= removed < cached and "if" not in one["steps"][removed], f"{name}:映像內建的 Rust 會改變快取的鍵")
    saved = uses(job, CACHE)
    key = saved["with"]["shared-key"]
    need(saved["with"] == {"shared-key": key, "lookup-only": True}, "暖快取要存，而且不拿舊的當底")
    need(saved.get("id") == "cache", "有沒有快取看這一步")
    need(key.startswith("${{ matrix.name }}-"), "每個平台一份快取")
    need(uses(build, CACHE).get("with") == {"shared-key": key, "save-if": False}, "PR 只讀 master 存的快取")
    linux = key.replace("${{ matrix.name }}", "linux-x64")
    need(uses(check, CACHE).get("with") == {"shared-key": linux, "save-if": False}, "lint 讀 Linux 的快取")
    need(uses(build, CACHE)["uses"] == saved["uses"] == uses(check, CACHE)["uses"], "同一版 rust-cache")
    need(warm["env"] == ci["env"] and job["env"] == build["env"], "編譯環境不同就用不到快取")
    push = warm["on"]["push"]
    need(set(warm["on"]) == {"push", "workflow_dispatch"} and push["branches"] == ["master"], "只有 master 存快取")
    wanted = ["Cargo.lock", "crates/*/Cargo.toml", "rust-toolchain.toml", ".cargo/config.toml", ".github/workflows/warm-cache.yml"]
    need(push["paths"] == wanted, "會改變相依套件的檔案")
    need(job["strategy"]["matrix"] == {"name": EVERY}, "每個平台都要有快取")
    need(warm["concurrency"]["cancel-in-progress"] is False, "存到一半不取消")
    missing = "steps.cache.outputs.cache-hit != 'true'"
    for command, when in (
        ("cargo clippy --workspace --all-targets --locked", f"{missing} && runner.os == 'Linux'"),
        ("cargo test --workspace --locked --no-run", f"{missing} && matrix.name != 'macos-x64'"),
        (RELEASE, missing),
    ):
        need(runs(job, command).get("if") == when, f"暖快取:{command}")

    # 從整合分支改往其他分支時，先前只跑過 Linux，要補跑全平台
    need(
        retarget["on"] == {"pull_request": {"types": ["edited"], "branches-ignore": ["integration/**"]}},
        "改往整合分支以外的 PR",
    )
    again = retarget["jobs"]["retarget"]
    need(again.get("if") == "github.event.changes.base", "只有換了目標分支才補跑")
    need(retarget["permissions"] == {"actions": "write"}, "只給啟動 CI 的權限")
    need(
        again["steps"] == [{
            "env": {
                "GH_TOKEN": "${{ github.token }}",
                "HEAD": "${{ github.head_ref }}",
                "MERGED": "${{ github.sha }}",
            },
            "run": 'gh workflow run ci.yml --repo "$GITHUB_REPOSITORY" --ref "$HEAD" -f commit="$MERGED"',
        }],
        "補跑 CI",
    )
    merged = {"ref": "${{ inputs.commit }}"}
    for one in (check, build):
        need(uses(one, "actions/checkout@").get("with") == merged, "補跑時測合併後的結果，和一般 PR 一樣")
    return found


def set_at(*path, to=None):
    def apply(workflows):
        target = workflows
        for key in path[:-1]:
            target = target[key]
        if to is None:
            del target[path[-1]]
        else:
            target[path[-1]] = to

    return apply


def set_step(name, job, find, key, to):
    def apply(workflows):
        target = find(workflows[name]["jobs"][job])
        assert target, (name, job, key)
        target[key] = to

    return apply


BUILD = ("ci", "jobs", "build")
WARM = ("warm-cache", "jobs", "warm")
ONLY_LINUX = "${{ fromJSON(startsWith(github.base_ref, '') && '[\"linux-x64\"]' || '[\"linux-x64\"]') }}"
TOO_WIDE = load("ci")["jobs"]["build"]["strategy"]["matrix"]["name"].replace("integration/", "i")
MUTATIONS = {
    "平台同時跑": set_at(*BUILD, "strategy", "max-parallel"),
    "失敗後繼續": set_at(*BUILD, "strategy", "fail-fast", to=False),
    "不等檢查": set_at(*BUILD, "needs"),
    "往 master 也只跑 Linux": set_at(*BUILD, "strategy", "matrix", "name", to=ONLY_LINUX),
    "整個 job 略過": set_at(*BUILD, "if", to="github.base_ref == 'master'"),
    "多一個 job": set_at("ci", "jobs", "extra", to={}),
    "多一維 matrix": set_at(*BUILD, "strategy", "matrix", "shard", to=[1, 2]),
    "測試失敗不算": set_step("ci", "build", lambda job: runs(job, TESTS), "continue-on-error", True),
    "Windows 不跑測試": set_step("ci", "build", lambda job: runs(job, TESTS), "if", "runner.os != 'Windows'"),
    "Intel Mac 不編譯": set_step("ci", "build", lambda job: runs(job, RELEASE), "if", "matrix.name != 'macos-x64'"),
    "PR 存快取": set_step("ci", "build", lambda job: uses(job, CACHE)["with"], "save-if", True),
    "快取的鍵不同": set_step("ci", "build", lambda job: uses(job, CACHE)["with"], "shared-key", "other"),
    "編譯環境不同": set_at("warm-cache", "env", "CARGO_INCREMENTAL", to=1),
    "不跑暖快取": set_at(*WARM, "if", to=False),
    "認不出有沒有快取": set_step("warm-cache", "warm", lambda job: uses(job, CACHE), "id", "other"),
    "留著映像的 Rust": set_step("ci", "build", lambda job: runs(job, "rustup toolchain uninstall stable"), "run", "true"),
    "不試裝": set_step("ci", "build", lambda job: job["steps"][-1], "run", "true"),
    "不檢查格式": set_step("ci", "check", lambda job: runs(job, "cargo fmt --all --check"), "run", "true"),
    "整合分支的前綴太寬": set_at(*BUILD, "strategy", "matrix", "name", to=TOO_WIDE),
    "補跑沒測合併後": set_step("ci", "build", lambda job: uses(job, "actions/checkout@"), "with", {}),
    "暖快取同時跑": set_at(*WARM, "strategy", "max-parallel"),
    "PR 觸發暖快取": set_at("warm-cache", "on", "pull_request", to={}),
    "相依變了不重存": set_at("warm-cache", "on", "push", "paths", to=["rust-toolchain.toml"]),
    "改標題也補跑": set_at("retarget", "jobs", "retarget", "if", to="always()"),
    "改往 master 不補跑": set_at("retarget", "on", "pull_request", "branches-ignore", to=["master"]),
}

listed = sorted(glob.glob(".github/workflows/*"))
if listed != sorted(f".github/workflows/{name}.yml" for name in FILES):
    sys.exit(f"workflow 清單變了，確認不會多占 runner 後更新這份檢查:{listed}")
original = {name: load(name) for name in FILES}
found = problems(original)
for name, mutate in MUTATIONS.items() if not found else ():
    broken = copy.deepcopy(original)
    mutate(broken)
    if not problems(broken):
        found.append(f"改壞了卻沒抓到:{name}")
for problem in found:
    print(f"CI 結構:{problem}", file=sys.stderr)
if found:
    sys.exit(1)
print(f"CI 結構正確，{len(MUTATIONS)} 種改壞都會被抓到")
PY
