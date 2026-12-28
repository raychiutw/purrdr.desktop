use std::collections::VecDeque;

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

const COLORS: &[u8] = include_bytes!("../recordings/colors.bin");
const VIM: &[u8] = include_bytes!("../recordings/vim.bin");
const ENTER_FULL_SCREEN: &str = "\x1b[?1049h";
const PROMPT: &str = "輸入:";
const TABLE: [(&str, &str); 6] = [
    ("項目", "說明"),
    ("注音", "ㄓㄨˋ ㄧㄣ 組字與選字"),
    ("zhuyin", "0123456789 abcdef"),
    ("混排", "中文 mixed 排列 1234"),
    ("emoji", "🚀 ✅ ⏳"),
    ("標點", "「引號」、頓號。"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recording {
    Colors,
    Vim,
    Redrawing,
}

impl Recording {
    pub const ALL: [Self; 3] = [Self::Colors, Self::Vim, Self::Redrawing];

    pub fn label(self) -> &'static str {
        match self {
            Self::Colors => "顏色與寬字",
            Self::Vim => "vim(固定 80×24)",
            Self::Redrawing => "全螢幕(隨視窗重畫)",
        }
    }

    pub fn fixed_size(self) -> Option<(usize, usize)> {
        (self == Self::Vim).then_some((80, 24))
    }
}

pub struct ReplayHost {
    output: VecDeque<u8>,
    line: Vec<usize>,
    program: Option<RedrawingProgram>,
}

impl ReplayHost {
    pub fn new(recording: Recording, columns: usize, rows: usize) -> Self {
        let mut host = Self {
            output: VecDeque::new(),
            line: Vec::new(),
            program: None,
        };
        match recording {
            Recording::Colors => host.output.extend(COLORS),
            Recording::Vim => host.output.extend(VIM),
            Recording::Redrawing => {
                let program = RedrawingProgram {
                    input: String::new(),
                    columns,
                    rows,
                };
                host.write(ENTER_FULL_SCREEN);
                host.write(&program.frame());
                host.program = Some(program);
            }
        }
        host
    }

    pub fn receive(&mut self, input: &str) {
        if let Some(program) = &mut self.program {
            program.receive(input);
            let frame = program.frame();
            self.write(&frame);
            return;
        }
        for character in input.chars() {
            match character {
                '\r' => {
                    self.line.clear();
                    self.write("\r\n");
                }
                '\x7f' => {
                    let width = self.line.pop().unwrap_or(0);
                    let back = "\x08".repeat(width);
                    self.write(&format!("{back}{}{back}", " ".repeat(width)));
                }
                _ if character.is_ascii_control() => {
                    self.echo('^');
                    self.echo((character as u8 ^ 0x40) as char);
                }
                _ => self.echo(character),
            }
        }
    }

    pub fn resized(&mut self, columns: usize, rows: usize) {
        if let Some(program) = &mut self.program {
            (program.columns, program.rows) = (columns, rows);
            let frame = program.frame();
            self.write(&frame);
        }
    }

    pub fn has_output(&self) -> bool {
        !self.output.is_empty()
    }

    pub fn take_output(&mut self, limit: usize) -> Vec<u8> {
        let count = limit.min(self.output.len());
        self.output.drain(..count).collect()
    }

    fn echo(&mut self, character: char) {
        self.line.push(character.width().unwrap_or(0));
        self.write(character.encode_utf8(&mut [0; 4]));
    }

    fn write(&mut self, text: &str) {
        self.output.extend(text.as_bytes());
    }
}

struct RedrawingProgram {
    input: String,
    columns: usize,
    rows: usize,
}

impl RedrawingProgram {
    fn receive(&mut self, input: &str) {
        for character in input.chars() {
            match character {
                '\r' => self.input.clear(),
                '\x7f' => {
                    self.input.pop();
                }
                _ if character.is_control() => {}
                _ => self.input.push(character),
            }
        }
    }

    fn frame(&self) -> String {
        let (columns, rows) = (self.columns, self.rows);
        let mut frame = String::from("\x1b[0m\x1b[H\x1b[2J");
        let mut put = |row: usize, style: &str, text: &str| {
            frame.push_str(&format!("\x1b[{};1H\x1b[{style}m{text}\x1b[0m", row + 1));
        };
        put(
            0,
            "1;38;2;255;255;255;48;2;33;122;92",
            &fit("全螢幕程式的示範畫面", columns),
        );
        if rows >= 6 && columns >= 10 {
            let first = (columns - 3) / 3;
            let second = columns - 3 - first;
            let border = |left: char, middle: char, right: char| {
                format!(
                    "{left}{}{middle}{}{right}",
                    "─".repeat(first),
                    "─".repeat(second)
                )
            };
            let body = rows - 5;
            put(1, "36", &border('┌', '┬', '┐'));
            for line in 0..body {
                let (name, description) = TABLE.get(line).copied().unwrap_or_default();
                let style = if line == 0 { "1;33" } else { "0" };
                put(
                    line + 2,
                    "36",
                    &format!(
                        "│\x1b[{style}m{}\x1b[0;36m│\x1b[{style}m{}\x1b[0;36m│",
                        fit(name, first),
                        fit(description, second)
                    ),
                );
            }
            put(body + 2, "36", &border('└', '┴', '┘'));
        }
        put(
            rows - 1,
            "7",
            &fit(&format!("大小 {columns}×{rows}"), columns),
        );
        let input = format!("{PROMPT}{}", self.visible_input());
        put(rows.saturating_sub(2), "0", &fit(&input, columns));
        frame.push_str(&format!(
            "\x1b[{};{}H",
            rows.saturating_sub(2) + 1,
            input.width() + 1
        ));
        frame
    }

    fn visible_input(&self) -> &str {
        let available = self.columns.saturating_sub(PROMPT.width() + 1);
        let mut start = 0;
        while self.input[start..].width() > available {
            start += self.input[start..].chars().next().map_or(0, char::len_utf8);
        }
        &self.input[start..]
    }
}

fn fit(text: &str, columns: usize) -> String {
    let mut fitted = String::new();
    let mut width = 0;
    for character in text.chars() {
        let next = width + character.width().unwrap_or(0);
        if next > columns {
            break;
        }
        fitted.push(character);
        width = next;
    }
    fitted + &" ".repeat(columns - width)
}
