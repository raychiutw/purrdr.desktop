#!/usr/bin/env python3
import fcntl
import os
import pathlib
import pty
import select
import struct
import sys
import tempfile
import termios
import time

COLUMNS, ROWS = 80, 24
OUTPUT = pathlib.Path(__file__).resolve().parent.parent / "recordings"
ESC = "\x1b"


def sgr(codes, text):
    return f"{ESC}[{codes}m{text}{ESC}[0m"


def colors_text():
    lines = [sgr("1", "== 16 色 =="), ""]
    for first, name in ((30, "一般"), (90, "亮色")):
        lines.append(
            f"{name}文字 " + " ".join(sgr(first + i, f"色{i:<2}") for i in range(8))
        )
        lines.append(
            f"{name}底色 " + " ".join(sgr(first + 10 + i, f" {i:<3}") for i in range(8))
        )
    lines += ["", sgr("1", "== 256 色 ==")]
    for start in range(16, 232, 72):
        lines.append("".join(sgr(f"48;5;{n}", " ") for n in range(start, start + 72)))
    lines.append("".join(sgr(f"48;5;{n}", "   ") for n in range(232, 256)))
    lines += ["", sgr("1", "== 24-bit 色 ==")]
    lines.append(
        "".join(
            sgr(f"48;2;{255 - i * 255 // 71};{i * 255 // 71};160", " ") for i in range(72)
        )
    )
    lines += [
        sgr("38;2;255;128;0", "橘色文字 #ff8000") + "  " + sgr("38;2;0;200;255", "天藍文字 #00c8ff"),
        "",
        sgr("1", "== 樣式 =="),
        "  ".join(
            [
                sgr("1", "粗體"),
                sgr("2", "淡色"),
                sgr("3", "斜體 italic"),
                sgr("4", "底線"),
                sgr("7", "反白"),
                sgr("9", "刪除線"),
                sgr("1;4;33", "粗體底線黃"),
            ]
        ),
        "",
        sgr("1", "== 寬字與表格線(右邊的直線要對齊)=="),
        "┌──────────┬────────────┬──────────┐",
        "│ 項目     │ 說明       │ 狀態     │",
        "├──────────┼────────────┼──────────┤",
        "│ abcdefgh │ 0123456789 │ ok       │",
        "│ 注音輸入 │ 組字與選字 │ 完成 ✅  │",
        "│ 混排 abc │ 中文12中文 │ 進行 🚀  │",
        "│ ㄅㄆㄇㄈ │ 「標點」,  │ 等待 ⏳  │",
        "└──────────┴────────────┴──────────┘",
        "",
        "0123456789" * 8,
        "一二三四五六七八九十" * 4,
        "這一行比終端機寬,用來檢查改變視窗大小後的重新排列:"
        + "春眠不覺曉,處處聞啼鳥。夜來風雨聲,花落知多少。" * 2,
        "",
        sgr("32", "demo") + ":" + sgr("34", "~") + "$ ",
    ]
    return "\n".join(lines)


VIM_TEXT = """// 全螢幕程式的示範檔
fn main() {
    let names = ["注音", "倉頡", "速成"];
    for (index, name) in names.iter().enumerate() {
        println!("{index}: {name}");
    }
}

/*
┌──────────┬────────┐
│ 輸入法   │ 狀態   │
├──────────┼────────┤
│ 注音     │ 可用   │
│ zhuyin   │ ok     │
└──────────┴────────┘
*/

// 第 18 行:中英文 mixed 排列 1234
// 第 19 行:emoji 🚀 與 ✅
// 第 20 行:結尾
"""


def record(command, keys, directory):
    pid, master = pty.fork()
    if pid == 0:
        os.chdir(directory)
        os.execve(
            command[0],
            command,
            {
                "TERM": "xterm-256color",
                "LANG": "en_US.UTF-8",
                "LC_ALL": "en_US.UTF-8",
                "HOME": directory,
                "PATH": "/usr/bin:/bin",
            },
        )
    fcntl.ioctl(master, termios.TIOCSWINSZ, struct.pack("HHHH", ROWS, COLUMNS, 0, 0))
    data = bytearray()

    def drain(seconds):
        end = time.monotonic() + seconds
        while (left := end - time.monotonic()) > 0:
            if select.select([master], [], [], left)[0]:
                try:
                    chunk = os.read(master, 65536)
                except OSError:
                    return
                if not chunk:
                    return
                data.extend(chunk)

    drain(2)
    for key in keys:
        os.write(master, key.encode())
        drain(0.5)
    try:
        os.kill(pid, 9)
    except ProcessLookupError:
        pass
    os.waitpid(pid, 0)
    os.close(master)
    return bytes(data)


def main():
    OUTPUT.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as directory:
        pathlib.Path(directory, "colors.txt").write_text(colors_text(), encoding="utf-8")
        pathlib.Path(directory, "demo.rs").write_text(VIM_TEXT, encoding="utf-8")
        colors = record(["/bin/sh", "-c", "sleep 1; cat colors.txt"], [], directory)
        vim = record(
            [
                "/usr/bin/vim", "-u", "NONE", "-i", "NONE", "-n", "-N",
                "--cmd", "set encoding=utf-8 ambiwidth=single noesckeys",
                "-c", "syntax on | set number laststatus=2 hlsearch ruler",
                "demo.rs",
            ],
            ["5j", ":split\r", "/zhuyin\r", "/注音\r", "\x17j", "G"],
            directory,
        )
        for name, data in (("colors", colors), ("vim", vim)):
            if directory.encode() in data or os.path.expanduser("~").encode() in data:
                sys.exit(f"{name} 含有本機路徑")
            (OUTPUT / f"{name}.bin").write_bytes(data)
            print(name, len(data))


main()
