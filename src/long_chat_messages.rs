pub const INITIAL_COUNT: usize = 10_000;

const YOU: &str = "你";
const AGENT: &str = "Agent";

const SENTENCES: [&str; 12] = [
    "先確認匯出的欄位順序,再處理引號與換行。",
    "這一段改成一次讀一塊,避免整份檔案都放進記憶體。",
    "測試在 macOS 與 Linux 都通過,Windows 還沒有實機結果。",
    "The parser keeps the original line numbers, so errors still point at the right place.",
    "如果主機在途中斷線,會從上次收到的位置繼續,不會重送整段內容。",
    "舊的設定檔仍然讀得到,第一次儲存時才會換成新格式。",
    "這個函式同時負責讀取與排序,我把它拆成兩個,名稱也一起改清楚。",
    "目前只有一個地方會呼叫它,所以不需要保留舊的參數。",
    "效能差異主要來自重複計算寬度,快取之後只在內容改變時重算。",
    "We should keep the retry limit low; a stuck connection is easier to notice that way.",
    "表格裡的中文、English 與數字 1234 要能對齊,長字串則換行顯示。",
    "接下來會補上失敗時的說明文字,讓使用者知道下一步該做什麼。",
];

const REQUESTS: [&str; 8] = [
    "幫我看一下這個錯誤",
    "繼續",
    "先跑測試再改",
    "這樣可以,合併前再檢查一次",
    "把剛剛的結果整理成表格",
    "為什麼這裡要重算?",
    "換成比較短的名稱",
    "Windows 也要一起改嗎?",
];

const NAMES: [&str; 6] = [
    "export_rows",
    "read_chunk",
    "merge_ranges",
    "parse_header",
    "resume_stream",
    "format_width",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub author: &'static str,
    pub markdown: String,
}

pub fn message(index: usize) -> Message {
    let number = index + 1;
    let (author, body) = match index % 8 {
        0 | 6 => (YOU, pick(&REQUESTS, index, 0).to_string()),
        1 => (AGENT, steps(index)),
        2 => (AGENT, code(index)),
        3 => (AGENT, pick(&SENTENCES, index, 0).to_string()),
        4 => (AGENT, table(index)),
        5 if index % 160 == 5 => (AGENT, paragraphs(index, 16)),
        5 => (AGENT, paragraphs(index, 4)),
        _ => (AGENT, format!("{}\n\n{}", code(index), table(index))),
    };
    Message {
        author,
        markdown: format!("**#{number}**\n\n{body}"),
    }
}

fn pick<'a>(choices: &[&'a str], index: usize, salt: usize) -> &'a str {
    choices[scatter(index, salt) % choices.len()]
}

fn scatter(index: usize, salt: usize) -> usize {
    let mixed = (index as u64)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .wrapping_add((salt as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9));
    ((mixed ^ (mixed >> 31)).wrapping_mul(0x94d0_49bb_1331_11eb) >> 40) as usize
}

fn paragraph(index: usize, salt: usize) -> String {
    (0..4)
        .map(|sentence| pick(&SENTENCES, index, salt * 4 + sentence))
        .collect()
}

fn paragraphs(index: usize, count: usize) -> String {
    (0..count)
        .map(|salt| paragraph(index, salt))
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn steps(index: usize) -> String {
    let items: String = (0..3 + scatter(index, 9) % 4)
        .map(|step| {
            format!(
                "- `{}`:{}\n",
                pick(&NAMES, index, step),
                pick(&SENTENCES, index, step)
            )
        })
        .collect();
    format!("{}\n\n{items}", pick(&SENTENCES, index, 20))
}

fn code(index: usize) -> String {
    let body: String = (0..4 + scatter(index, 3) % 24)
        .map(|line| {
            let name = pick(&NAMES, index, line);
            let limit = scatter(index, line) % 4096;
            match line % 3 {
                0 => format!("    let {name} = source.take({limit}).collect::<Vec<_>>();\n"),
                1 => format!("    if {name}.len() > {limit} {{ return Err(\"內容太長\"); }}\n"),
                _ => format!("    // 第 {line} 步:{name}\n"),
            }
        })
        .collect();
    format!(
        "{}\n\n```rust\nfn {}(source: Source) -> Result<(), &'static str> {{\n{body}    Ok(())\n}}\n```",
        pick(&SENTENCES, index, 30),
        pick(&NAMES, index, 40),
    )
}

fn table(index: usize) -> String {
    let rows: String = (0..3 + scatter(index, 5) % 8)
        .map(|row| {
            format!(
                "| `{}` | {} | {} |\n",
                pick(&NAMES, index, row),
                scatter(index, row) % 100_000,
                pick(&SENTENCES, index, row),
            )
        })
        .collect();
    format!("| 函式 | 次數 | 說明 |\n| --- | --- | --- |\n{rows}")
}
