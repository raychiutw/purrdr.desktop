mod support;

use purrdr_desktop_core::{
    Action, DrawOrder, DrawTrouble, Drawable, Drawing, Formula, Palette, PaletteMode, RowContent,
    Typed, ViewAct, Viewer, formulas_in, without_formula_marks,
};
use purrdr_desktop_testing::{FakeChat, FakeMessage};
use support::Running;

fn talking(text: &str) -> Running {
    let mut running = Running::with_a_host();
    let host = &running.computer.host;
    host.writes("t1", [FakeMessage::agent("a1", text)]);
    host.shows([FakeChat::new("t1", "Refund retries")]);
    running.settle();
    running.apply(Action::OpenChat(running.key("Refund retries")));
    running
}

fn shown(text: &str) -> Vec<String> {
    let running = talking(text);
    let rows = &running.state().conversation().rows;
    let shown = rows.iter().map(|row| match &row.content {
        RowContent::Prose(text) => format!("agent: {}", without_formula_marks(text)),
        RowContent::Table(text) => format!("table: {}", without_formula_marks(text)),
        RowContent::Code(code) => format!("code: {}", code.text),
        RowContent::Diagram(source) => format!("diagram: {source}"),
        RowContent::Formula(formula) => format!("formula: {}", formula.source),
        _ => "other".to_owned(),
    });
    shown.collect()
}

fn formulas(text: &str) -> Vec<String> {
    let running = talking(text);
    let rows = &running.state().conversation().rows;
    let formulas = rows.iter().flat_map(|row| match &row.content {
        RowContent::Prose(text) | RowContent::Table(text) => formulas_in(text),
        RowContent::Formula(formula) => vec![formula.clone()],
        _ => Vec::new(),
    });
    let told = formulas.map(|formula| match formula.stands_alone {
        true => format!("[{}]", formula.source),
        false => formula.source,
    });
    told.collect()
}

#[test]
fn formulas_are_found_like_on_the_phone() {
    let found: [(&str, &[&str]); 12] = [
        ("能量 $E=mc^2$ 守恆", &["E=mc^2"]),
        (
            "前文\n$$\n\\int_0^1 x\\,dx\n$$\n後文",
            &["[\\int_0^1 x\\,dx]"],
        ),
        ("設 \\(x+1\\) 為正", &["x+1"]),
        ("\\[\\frac{a}{b}\\]", &["[\\frac{a}{b}]"]),
        ("花了 $5,其中 $x^2$ 是變數,另外 $10。", &["x^2"]),
        ("\\$x$ 與 $y$", &["y"]),
        ("``a ` $x$ b`` 與 $y$", &["y"]),
        ("```sh\necho $A and $B$\n```\n$z$", &["z"]),
        ("$a$ 與 \\(b\\) 與 $$c$$", &["a", "b", "[c]"]),
        ("數學😀 $x$ 完", &["x"]),
        ("$$a \\text{ costs \\$5}$$", &["[a \\text{ costs \\$5}]"]),
        ("設 $a_b * c_d$ 為 **看 $x^2$**", &["a_b * c_d", "x^2"]),
    ];
    for (text, wanted) in found {
        assert_eq!(formulas(text), wanted, "{text}");
    }
}

#[test]
fn money_and_unfinished_formulas_stay_words() {
    for text in [
        "這個要 $5,另一個要 $10。",
        "$5 and $10",
        "price $5-$10 total",
        "只有一個 $ 符號",
        "a $ x $ b",
        "a $x $ b",
        "a $ x$ b",
        "$a$1",
        "$a\nb$",
        "$$ 沒有結尾",
        "\\(x+1 沒有結尾",
        "\\[x 沒有結尾",
        "$$$$",
        "\\(  \\)",
        "用 `$HOME` 與 `$PATH` 當變數",
        "```\n$x$\n$y$",
        "~~~\n$x$\n~~~",
    ] {
        assert!(formulas(text).is_empty(), "{text}");
    }
}

#[test]
fn a_formula_on_its_own_stands_between_the_words() {
    assert_eq!(
        shown("First\n$$a$$\nthen \\[b\\] and $c$.\n\n1. In a list: $$d$$"),
        [
            "agent: First",
            "formula: a",
            "agent: then",
            "formula: b",
            "agent: and $c$.\n\n1. In a list: $$d$$",
        ]
    );
}

#[test]
fn a_formula_keeps_a_line_that_only_has_a_sign() {
    assert_eq!(formulas("$$\nA\n=\nB\n$$"), ["[A\n=\nB]"]);
    assert_eq!(formulas("$$\nA\n-\nB\n$$"), ["[A\n-\nB]"]);
    assert_eq!(formulas("設 $x$ 如下\n==="), ["x"]);
}

#[test]
fn formulas_in_code_are_code() {
    assert_eq!(
        shown("Words\n\n    price = $x$\n\nMore"),
        ["agent: Words", "code: price = $x$", "agent: More"]
    );
    assert_eq!(shown("    see \\(a\\)"), ["code: see \\(a\\)"]);
    assert_eq!(
        shown("Title\n===\n    price = $x$"),
        ["agent: Title\n===", "code: price = $x$"]
    );
}

#[test]
fn a_bar_in_a_table_parts_the_cells_like_on_the_phone() {
    let table = |cell: &str| format!("| A | B |\n|---|---|\n| {cell} | 2 |");
    assert_eq!(formulas(&table("$\\|x\\|$")), ["|x|"]);
    assert!(formulas(&table("$|x|$")).is_empty());
}

#[test]
fn a_formula_never_reaches_past_its_paragraph() {
    let text = "Costs $$ a lot\n\n```sh\necho $$\n```\n\nand \\(x\n\nthen \\) and $y$";
    assert_eq!(formulas(text), ["y"]);
    assert_eq!(
        shown("$$ open\n\n```sh\nkill $$\n```"),
        ["agent: \\$$ open", "code: kill $$"]
    );
}

#[test]
fn a_link_keeps_its_address() {
    for text in [
        "See https://h.example/?$filter=a&$top=5 now",
        "See <https://h.example/?$filter=a&$top=5> now",
        "See [the list](https://h.example/?$filter=a&$top=5) now",
        "See ![cost $x$](/tmp/a.png) now",
    ] {
        assert!(formulas(text).is_empty(), "{text}");
    }
    let named = "See [cost $x$](https://h.example/?$a=1&$b=2)";
    assert_eq!(formulas(named), ["x"]);
    assert_eq!(shown(named), [format!("agent: {named}")]);
}

#[test]
fn a_picture_is_told_as_it_was_written() {
    let running = talking("![cost $x$](/tmp/a.png)");
    let rows = &running.state().conversation().rows;
    let told = rows.iter().find_map(|row| match &row.content {
        RowContent::Pictures(pictures) => Some(pictures[0].told.clone()),
        _ => None,
    });
    assert_eq!(told.as_deref(), Some("cost $x$"));
}

#[test]
fn a_formula_in_a_quote_leaves_the_quote_marks_out() {
    assert_eq!(formulas("> $$\n> x\n> $$"), ["[x]"]);
    assert_eq!(formulas("> > $$\n> > a > b\n> > $$"), ["[a > b]"]);
}

#[test]
fn formulas_side_by_side_and_beside_a_backtick_stay_apart() {
    for (text, wanted) in [
        ("\\(x\\)\\(x\\)", ["x", "x"].as_slice()),
        ("a ` b $x$ c", &["x"]),
        ("a `$x$ c", &["x"]),
    ] {
        assert_eq!(formulas(text), wanted, "{text}");
        let written = text.replace("\\(", "$").replace("\\)", "$");
        assert_eq!(shown(text), [format!("agent: {written}")]);
    }
}

#[test]
fn a_mermaid_block_is_a_diagram() {
    assert_eq!(
        shown("Look:\n\n``` Mermaid\ngraph TD;\n  A-->B;\n```\n\n```mermaid-js\nx\n```"),
        ["agent: Look:", "diagram: graph TD;\n  A-->B;", "code: x",]
    );
}

#[test]
fn formulas_and_diagrams_can_be_found() {
    let mut running = talking("So $x^2$ is x.\n\n$$x$$\n\n```mermaid\ngraph TD; x-->y\n```");
    let act = |act| Action::InView(Viewer::Main, act);
    running.apply(act(ViewAct::Find));
    for (looked_for, count) in [("x", 4), ("$", 6)] {
        running.apply(act(ViewAct::FindText(Typed::new(looked_for))));
        let finding = running.state().conversation().finding().expect("搜尋");
        assert_eq!(finding.count(), count, "{looked_for}");
    }
}

const FLOW: &str =
    "flowchart LR\n  A[讀取資料] --> B{有逗號?}\n  B -->|有| C[加引號]\n  B -->|沒有| D[直接寫入]";

const TIMELINE: &str = "timeline\n  title Releases\n  2025 : First beta\n  2026 : Desktop";
const JOURNEY: &str =
    "journey\n  title Pairing\n  section Phone\n    Scan: 5: Ada\n    Approve: 3: Ada, Host";
const GANTT: &str = "gantt\n  dateFormat YYYY-MM-DD\n  section Work\n  Pictures :active, a1, 2026-12-01, 5d\n  Release :crit, a2, 2026-12-06, 5d";

fn drawn(what: Drawable, mode: PaletteMode, text_size: f32) -> Result<Drawing, DrawTrouble> {
    what.draw(Palette::new(mode), text_size, &DrawOrder::default(), Some)
}

fn diagram(source: &str) -> Result<Drawing, DrawTrouble> {
    drawn(
        Drawable::Diagram(source.to_owned()),
        PaletteMode::Light,
        13.,
    )
}

fn formula(source: &str) -> Result<Drawing, DrawTrouble> {
    let formula = Formula {
        source: source.to_owned(),
        stands_alone: true,
    };
    drawn(Drawable::Formula(formula), PaletteMode::Light, 13.)
}

#[test]
fn a_diagram_is_drawn_in_the_colors_of_the_appearance() {
    let light = diagram(FLOW).expect("圖表");
    assert!(light.svg.contains("加引號"));
    assert!(light.svg.to_lowercase().contains("#e9e9eb"));
    let dark = Drawable::Diagram(FLOW.to_owned());
    let dark = drawn(dark, PaletteMode::Dark, 13.).expect("圖表");
    assert!(dark.svg.to_lowercase().contains("#2c2c2e"));
}

fn in_both_appearances(source: &str) -> [String; 2] {
    [PaletteMode::Light, PaletteMode::Dark].map(|mode| {
        let what = Drawable::Diagram(source.to_owned());
        drawn(what, mode, 13.).expect("圖表").svg.to_lowercase()
    })
}

fn color_in_effect<'a>(svg: &'a str, rule: &str) -> Option<&'a str> {
    let (_, rest) = svg.rsplit_once(rule)?;
    rest.split([';', '}']).next()
}

#[test]
fn the_line_of_a_timeline_stands_out_from_the_page() {
    let timelines = in_both_appearances(TIMELINE);
    let lines = timelines
        .each_ref()
        .map(|svg| color_in_effect(svg, ".linewrapper line{stroke:"));
    assert_eq!(lines, [Some("#636366"), Some("#8d8d93")]);
}

#[test]
fn an_urgent_task_has_a_pale_background() {
    let [light, dark] = in_both_appearances(GANTT);
    assert!(
        light.contains("#f0dce3") && !light.contains("#d70015"),
        "{light}"
    );
    assert!(
        dark.contains("#492828") && !dark.contains("#ff5a50"),
        "{dark}"
    );
}

#[test]
fn people_in_a_journey_have_colors_of_the_app() {
    let journeys = in_both_appearances(JOURNEY);
    for (rule, wanted) in [
        (".actor-0{fill:", ["#3a5687", "#46659a"]),
        (".face{fill:", ["#f2f2f7", "#1c1c1e"]),
    ] {
        let colors = journeys.each_ref().map(|svg| color_in_effect(svg, rule));
        assert_eq!(colors, wanted.map(Some), "{rule}");
    }
}

#[test]
fn the_usual_kinds_of_diagrams_are_drawn() {
    for source in [
        "flowchart LR\n  A --> A\n  A --o B\n  B -.-> C{{Relay}}",
        "sequenceDiagram\n  actor U\n  U->>+D: Send\n  Note over U,D: Safe\n  D-->>-U: OK",
        "classDiagram\n  class Dog { +bark() }\n  Animal <|-- Dog\n  <<interface>> Animal",
        "stateDiagram-v2\n  [*] --> Idle\n  Idle --> Working: message\n  Working --> [*]",
        "erDiagram\n  CUSTOMER ||--o{ ORDER : places",
        "gantt\n  dateFormat YYYY-MM-DD\n  Pictures :a1, 2026-12-01, 5d",
        "pie title Usage\n  \"Relay\" : 42\n  \"Direct\" : 58",
        "gitGraph\n  commit\n  branch feature\n  commit",
        "mindmap\n  root((Purrdr))\n    Chats",
        TIMELINE,
        JOURNEY,
    ] {
        assert_eq!(diagram(source).err(), None, "{source}");
    }
}

#[test]
fn a_diagram_that_cannot_be_drawn_says_why() {
    let broken = diagram("flowchart LR\n  A[rows] --> B{comma?}\n  B --> C[quote");
    assert_eq!(broken, Err(DrawTrouble::Mistake));
    let unknown = diagram("someFutureDiagram\n  A --> B");
    assert_eq!(unknown, Err(DrawTrouble::Unsupported));
    let long = format!("flowchart LR\n  A[{}]", "很長".repeat(10_000));
    assert_eq!(diagram(&long), Err(DrawTrouble::TooLarge));
}

#[test]
fn a_diagram_never_runs_or_loads_anything() {
    let drawing = diagram(
        "flowchart LR\n  A[\"<img src='https://example.com/x.png'><script>alert(1)</script>\"] --> B\n  click B \"javascript:alert(1)\"",
    );
    for risky in ["<script", "<image", "<foreignObject", "javascript:"] {
        assert!(
            !drawing.as_ref().is_ok_and(|it| it.svg.contains(risky)),
            "{risky}"
        );
    }
}

#[test]
fn drawing_stops_when_it_takes_too_long() {
    let started = std::time::Instant::now();
    let mut heavy = "flowchart TB\n".to_owned();
    for from in 0..60 {
        for to in 0..12 {
            heavy.push_str(&format!("  n{from} --> n{}\n", (from * 7 + to * 5) % 60));
        }
    }
    diagram(&heavy).ok();
    assert!(started.elapsed() < std::time::Duration::from_secs(8));
}

#[test]
fn a_drawing_nobody_waits_for_is_given_up() {
    let what = Drawable::Diagram(FLOW.to_owned());
    let palette = Palette::new(PaletteMode::Light);
    let slow = what.draw(palette, 13., &DrawOrder::default(), |_| {
        std::thread::sleep(std::time::Duration::from_secs(6));
        Some(())
    });
    assert_eq!(slow, Err(DrawTrouble::TookTooLong));
    let order = DrawOrder::default();
    order.call_off();
    let dropped = what.draw(palette, 13., &order, Some);
    assert_eq!(dropped, Err(DrawTrouble::TookTooLong));
}

#[test]
fn a_long_diagram_is_counted_in_letters() {
    let long = format!("flowchart LR\n  A[{}]", "很長".repeat(5_000));
    assert_ne!(diagram(&long), Err(DrawTrouble::TooLarge));
}

#[test]
fn a_formula_is_typeset_at_the_size_of_the_text() {
    let small = formula("\\frac{a}{b}").expect("數學式");
    let what = Formula {
        source: "\\frac{a}{b}".to_owned(),
        stands_alone: true,
    };
    let large = drawn(Drawable::Formula(what), PaletteMode::Light, 26.).expect("數學式");
    let height = |drawing: &Drawing| drawing.size.expect("大小").1;
    assert!(height(&large) > height(&small) * 1.7);
    assert!(small.baseline > 0. && small.baseline < height(&small));
}

#[test]
fn a_formula_that_cannot_be_typeset_says_so() {
    assert_eq!(
        formula("T = \\sum_{i=1}^{n (a_i"),
        Err(DrawTrouble::Mistake)
    );
    assert_eq!(formula(&"x+".repeat(3000)), Err(DrawTrouble::TooLarge));
    assert_eq!(formula("\\rule{100000em}{1em}"), Err(DrawTrouble::TooLarge));
}

#[test]
fn the_largest_diagram_and_formula_are_still_drawn() {
    let letters = |count: usize| {
        let start = format!("{FLOW}\n%% ");
        let left = count - start.chars().count();
        start + &"x".repeat(left)
    };
    let lines = |count: usize| FLOW.to_owned() + &"\n%% x".repeat(count - FLOW.lines().count());
    for (largest, too_large) in [
        (letters(20_000), letters(20_001)),
        (lines(1_000), lines(1_001)),
    ] {
        assert_eq!(diagram(&largest).err(), None);
        assert_eq!(diagram(&too_large), Err(DrawTrouble::TooLarge));
    }
    let spaced = |count: usize| format!("a{}b", " ".repeat(count - 2));
    assert_eq!(formula(&spaced(4_000)).err(), None);
    assert_eq!(formula(&spaced(4_001)), Err(DrawTrouble::TooLarge));
}

#[test]
fn more_drawings_than_are_made_at_once_all_get_done() {
    let (tell, told) = std::sync::mpsc::channel();
    for number in 0..9 {
        let tell = tell.clone();
        std::thread::spawn(move || {
            let source = format!("{FLOW}\n  C --> E{number}");
            tell.send(diagram(&source).is_ok())
        });
    }
    for _ in 0..9 {
        let done = told.recv_timeout(std::time::Duration::from_secs(30));
        assert_eq!(done, Ok(true));
    }
}

#[test]
fn a_diagram_still_being_written_ends_up_whole_and_stays_offline() {
    let half = "```mermaid\ngraph TD;\n  A-->B;";
    let mut running = talking(half);
    let host = running.computer.host.clone();
    let whole = format!("{half}\n  B-->C;\n```");
    host.rewrites("t1", [FakeMessage::agent("a1", &whole)]);
    running.settle();
    let is_whole = |running: &Running| {
        let rows = &running.state().conversation().rows;
        let drawn = rows.iter().filter_map(|row| match &row.content {
            RowContent::Diagram(source) => Some(source.to_string()),
            _ => None,
        });
        drawn.collect::<Vec<_>>() == ["graph TD;\n  A-->B;\n  B-->C;"]
    };
    assert!(is_whole(&running));
    running.wait(5);
    host.goes_offline();
    let mut running = running.reopen();
    running.wait(30);
    running.apply(Action::OpenChat(running.key("Refund retries")));
    running.wait(5);
    assert!(is_whole(&running));
}
