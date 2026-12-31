use purrdr_desktop_core::{
    CursorShape, ScreenPoint, ScreenRun, SelectionUnit, TERMINAL_BACKGROUND, TERMINAL_FOREGROUND,
    TerminalScreen, TerminalSize,
};

const SIZE: TerminalSize = TerminalSize {
    columns: 20,
    rows: 4,
};

fn showing(output: &str) -> TerminalScreen {
    let mut screen = TerminalScreen::new(SIZE);
    screen.show(SIZE, output.as_bytes());
    screen
}

fn remembering(output: &str) -> TerminalScreen {
    TerminalScreen::remembered(SIZE, output.as_bytes())
}

fn lines(range: std::ops::RangeInclusive<usize>) -> String {
    let lines: Vec<_> = range.map(|line| format!("line {line}")).collect();
    lines.join("\r\n")
}

fn redraw(rows: &[&str]) -> String {
    let rows = rows.iter().enumerate();
    rows.map(|(row, text)| format!("\x1b[{};1H\x1b[2K{text}", row + 1))
        .collect()
}

fn rows(screen: &TerminalScreen) -> Vec<String> {
    let rows = 0..usize::from(screen.size().rows);
    rows.map(|row| screen.row_text(row)).collect()
}

fn run(screen: &TerminalScreen, text: &str) -> ScreenRun {
    let mut runs = screen.runs().into_iter();
    let run = runs.find(|run| run.text == text);
    run.unwrap_or_else(|| panic!("畫面上有「{text}」"))
}

fn at(row: usize, column: usize) -> ScreenPoint {
    ScreenPoint {
        row,
        column,
        right_half: false,
    }
}

#[test]
fn wide_characters_take_two_cells_and_stay_aligned_with_table_lines() {
    let screen = showing("│注音│\r\n│abcd│");
    let places: Vec<_> = screen
        .runs()
        .into_iter()
        .map(|run| (run.row, run.column, run.width, run.text))
        .collect();
    let place = |row, column, width, text: &str| (row, column, width, text.to_owned());
    assert_eq!(
        places,
        [
            place(0, 0, 1, "│"),
            place(0, 1, 2, "注"),
            place(0, 3, 2, "音"),
            place(0, 5, 1, "│"),
            place(1, 0, 1, "│"),
            place(1, 1, 4, "abcd"),
            place(1, 5, 1, "│"),
        ]
    );
}

#[test]
fn combining_characters_stay_with_the_letter_before_them() {
    assert_eq!(run(&showing("e\u{301}x"), "e\u{301}").width, 1);
}

#[test]
fn text_has_the_same_colors_as_the_phone() {
    let screen = showing(
        "\x1b[31mred\x1b[92mgreen\x1b[0mplain \
         \x1b[38;5;208morange\x1b[48;5;236;39mgrey\r\n\
         \x1b[0;38;2;1;2;3mexact\x1b[0;7minverse\x1b[0;2mdim",
    );
    assert_eq!(run(&screen, "red").foreground, 0x99_0001);
    assert_eq!(run(&screen, "green").foreground, 0x00_d800);
    assert_eq!(run(&screen, "plain").foreground, TERMINAL_FOREGROUND);
    assert_eq!(run(&screen, "plain").background, None);
    assert_eq!(run(&screen, "orange").foreground, 0xff_8700);
    assert_eq!(run(&screen, "grey").background, Some(0x30_3030));
    assert_eq!(run(&screen, "exact").foreground, 0x01_0203);
    let inverse = run(&screen, "inverse");
    assert_eq!(inverse.foreground, TERMINAL_BACKGROUND);
    assert_eq!(inverse.background, Some(TERMINAL_FOREGROUND));
    assert!(run(&screen, "dim").foreground < TERMINAL_FOREGROUND);
    assert_eq!((TERMINAL_BACKGROUND, TERMINAL_FOREGROUND), (0, 0xeb_ebeb));
}

#[test]
fn text_keeps_its_styles() {
    let screen = showing("\x1b[1mbold\x1b[0;3mitalic\x1b[0;4munder\x1b[0;9mgone\x1b[0;8mhid");
    assert!(run(&screen, "bold").bold);
    assert!(run(&screen, "italic").italic);
    assert!(run(&screen, "under").underline);
    assert!(run(&screen, "gone").strikeout);
    assert!(!screen.runs().iter().any(|run| run.text.contains("hid")));
}

#[test]
fn the_cursor_has_the_place_and_shape_the_program_chose() {
    let screen = showing("ab中\x1b[1;3H");
    let cursor = screen.cursor().expect("游標看得到");
    assert_eq!((cursor.row, cursor.column, cursor.width), (0, 2, 2));
    assert_eq!(cursor.shape, CursorShape::Block);
    let bar = showing("\x1b[5 qab").cursor().expect("游標看得到");
    assert_eq!((bar.column, bar.shape), (2, CursorShape::Bar));
    let hidden = showing("\x1b[?25lab");
    assert_eq!(hidden.cursor(), None);
    assert_eq!(hidden.insertion_point(), (0, 2));
}

#[test]
fn a_frame_that_never_finishes_is_still_shown() {
    let mut screen = showing("\x1b[?2026hhello");
    assert_eq!(screen.row_text(0), "hello");
    screen.show(SIZE, b" again");
    assert_eq!(screen.row_text(0), "hello again");
}

#[test]
fn the_screen_takes_the_size_of_each_frame() {
    let mut screen = showing("hello");
    let size = TerminalSize {
        columns: 40,
        rows: 6,
    };
    screen.show(size, b"\x1b[6;30Hthere");
    assert_eq!(screen.size(), size);
    assert_eq!(rows(&screen)[5].trim(), "there");
}

#[test]
fn output_can_not_reach_outside_the_screen() {
    let screen = showing(
        "\x1b]52;c;c3RvbGVu\x07\x1b]0;title\x07\x1b]8;;https://example.com\x1b\\link\x1b]8;;\x1b\\\
         \x1b]4;1;rgb:ff/ff/ff\x1b\\\x1b[31mred\x1b[6n\x1b[c",
    );
    assert_eq!(screen.row_text(0), "linkred");
    assert!(!run(&screen, "link").underline);
    assert_eq!(run(&screen, "red").foreground, 0x99_0001);
}

#[test]
fn history_can_be_read_and_left_again() {
    let mut screen = remembering(&lines(1..=10));
    assert_eq!(rows(&screen), ["line 7", "line 8", "line 9", "line 10"]);
    assert!(screen.has_history());
    screen.scroll(3);
    assert!(!screen.is_at_latest());
    assert_eq!(rows(&screen), ["line 4", "line 5", "line 6", "line 7"]);
    assert_eq!(screen.cursor(), None);
    screen.scroll_to_latest();
    assert!(screen.is_at_latest());
    assert_eq!(rows(&screen)[3], "line 10");
}

#[test]
fn a_full_screen_program_has_no_history() {
    let screen = remembering(&format!("{}\x1b[?1049hprogram", lines(1..=10)));
    assert!(!screen.has_history());
}

#[test]
fn redrawing_everything_does_not_repeat_the_screen_in_the_history() {
    let mut screen = remembering(&lines(1..=5));
    screen.show(SIZE, b"\x1b[2J\x1b[1;1Hline 2\x1b[2;1Hline 3");
    screen.scroll(10);
    assert_eq!(rows(&screen), ["line 1", "line 2", "line 3", ""]);
}

#[test]
fn lines_that_scroll_off_a_redrawn_screen_are_kept() {
    let mut screen = remembering(&lines(1..=4));
    let next = redraw(&["line 3", "line 4", "line 5", "line 6"]);
    screen.show(SIZE, next.as_bytes());
    assert_eq!(rows(&screen), ["line 3", "line 4", "line 5", "line 6"]);
    screen.scroll(2);
    assert_eq!(rows(&screen), ["line 1", "line 2", "line 3", "line 4"]);
}

#[test]
fn lines_pushed_off_by_new_lines_are_kept_once() {
    let mut screen = showing(&lines(1..=4));
    for line in 5..=8 {
        screen.show(SIZE, format!("\r\nline {line}").as_bytes());
    }
    screen.scroll(100);
    assert_eq!(rows(&screen), ["line 1", "line 2", "line 3", "line 4"]);
    screen.scroll(-4);
    assert_eq!(rows(&screen), ["line 5", "line 6", "line 7", "line 8"]);
}

#[test]
fn a_full_history_keeps_new_lines_once_too() {
    let mut screen = remembering(&lines(1..=20_000));
    screen.show(SIZE, b"\r\nline 20001\r\nline 20002");
    screen.scroll(4);
    let expected = ["line 19995", "line 19996", "line 19997", "line 19998"];
    assert_eq!(rows(&screen), expected);
}

#[test]
fn the_selection_follows_text_pushed_off_by_new_lines() {
    let mut screen = showing(&lines(1..=4));
    screen.select(SelectionUnit::Word, at(3, 5));
    screen.show(SIZE, b"\r\nline 5");
    assert_eq!(screen.selected_text().as_deref(), Some("4"));
}

#[test]
fn new_output_does_not_move_what_is_being_read() {
    let mut screen = remembering(&lines(1..=8));
    screen.scroll(3);
    let read = rows(&screen);
    let next = redraw(&["line 6", "line 7", "line 8", "line 9"]);
    screen.show(SIZE, next.as_bytes());
    assert_eq!(rows(&screen), read);
}

#[test]
fn a_cleared_screen_is_not_mistaken_for_scrolling() {
    let mut screen = remembering(&lines(1..=4));
    screen.show(SIZE, redraw(&["", "", "", ""]).as_bytes());
    assert!(!screen.has_history());
}

#[test]
fn text_can_be_selected_by_letter_word_and_line() {
    let mut screen = showing("say 你好 to-day ok");
    screen.select(SelectionUnit::Letter, at(0, 4));
    screen.extend_selection(at(0, 8));
    assert_eq!(screen.selected_text().as_deref(), Some("你好"));
    assert!(run(&screen, "你").selected);
    assert!(!run(&screen, "say").selected);
    screen.select(SelectionUnit::Word, at(0, 11));
    assert_eq!(screen.selected_text().as_deref(), Some("to-day"));
    screen.select(SelectionUnit::Line, at(0, 0));
    assert_eq!(
        screen.selected_text().as_deref(),
        Some("say 你好 to-day ok\n")
    );
    screen.clear_selection();
    assert_eq!(screen.selected_text(), None);
}

#[test]
fn a_wrapped_line_is_copied_as_one_line() {
    let mut screen = showing("abcdefghijklmnopqrstuvwxyz");
    screen.select(SelectionUnit::Letter, at(0, 0));
    screen.extend_selection(at(3, 19));
    let text = screen.selected_text().expect("選了文字");
    assert_eq!(text.trim_end(), "abcdefghijklmnopqrstuvwxyz");
}

#[test]
fn the_selection_follows_text_that_scrolls_off() {
    let mut screen = remembering(&lines(1..=4));
    screen.select(SelectionUnit::Word, at(3, 5));
    let next = redraw(&["line 2", "line 3", "line 4", "line 5"]);
    screen.show(SIZE, next.as_bytes());
    assert_eq!(screen.selected_text().as_deref(), Some("4"));
}

#[test]
fn what_is_on_the_screen_stays_out_of_debug_output() {
    let mut screen = showing("a secret");
    screen.select(SelectionUnit::Line, at(0, 0));
    let written = format!("{screen:?} {:?}", screen.runs());
    assert!(!written.contains("secret"), "{written}");
}

#[test]
fn the_selection_stays_only_while_its_text_does() {
    let mut screen = showing("one two");
    screen.select(SelectionUnit::Word, at(0, 0));
    screen.show(SIZE, redraw(&["one six"]).as_bytes());
    assert_eq!(screen.selected_text().as_deref(), Some("one"));
    screen.show(SIZE, redraw(&["two six"]).as_bytes());
    assert_eq!(screen.selected_text(), None);
}

#[test]
fn letters_know_their_columns_and_reach_the_cursor() {
    let screen = showing("a注e\u{301} b   \r\n$ ");
    let letters = |row| -> Vec<_> {
        let letters = screen.letters(row).into_iter();
        letters
            .map(|letter| (letter.text, letter.column, letter.width))
            .collect()
    };
    let letter = |text: &str, column, width| (text.to_owned(), column, width);
    let first = [
        letter("a", 0, 1),
        letter("注", 1, 2),
        letter("e\u{301}", 3, 1),
        letter(" ", 4, 1),
        letter("b", 5, 1),
    ];
    assert_eq!(letters(0), first);
    assert_eq!(letters(1), [letter("$", 0, 1), letter(" ", 1, 1)]);
    assert!(letters(2).is_empty());
}

#[test]
fn the_cursor_is_before_a_letter_or_after_a_full_line() {
    let before = |output: &str| showing(output).letter_at_cursor();
    assert_eq!(before("注音\x1b[1;3H"), Some((0, 1)));
    assert_eq!(before("$ "), Some((0, 2)));
    assert_eq!(before(&"a".repeat(19)), Some((0, 19)));
    assert_eq!(before(&"a".repeat(20)), Some((0, 20)));
    assert_eq!(before("\x1b[?25lab"), None);
}
