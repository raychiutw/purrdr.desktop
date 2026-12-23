use purrdr_desktop_validation::terminal_screen::{
    ScreenCell, ScreenPoint, SelectionUnit, TerminalScreen,
};

const COLORS: &[u8] = include_bytes!("../recordings/colors.bin");
const VIM: &[u8] = include_bytes!("../recordings/vim.bin");

fn screen(columns: usize, rows: usize, output: &str) -> TerminalScreen {
    let mut screen = TerminalScreen::new(columns, rows);
    screen.feed(output.as_bytes());
    screen
}

fn cell(screen: &TerminalScreen, row: usize, column: usize) -> ScreenCell {
    screen
        .cells()
        .into_iter()
        .find(|cell| (cell.row, cell.column) == (row, column))
        .unwrap_or_else(|| panic!("第 {row} 列第 {column} 欄沒有內容"))
}

fn left(row: usize, column: usize) -> ScreenPoint {
    ScreenPoint {
        row,
        column,
        right_half: false,
    }
}

fn right(row: usize, column: usize) -> ScreenPoint {
    ScreenPoint {
        right_half: true,
        ..left(row, column)
    }
}

fn select(screen: &mut TerminalScreen, from: ScreenPoint, to: ScreenPoint) -> Option<String> {
    screen.start_selection(SelectionUnit::Character, from);
    screen.extend_selection(to);
    screen.selected_text()
}

#[test]
fn chinese_takes_two_columns() {
    let screen = screen(20, 3, "a中b注");
    let placed: Vec<_> = screen
        .cells()
        .into_iter()
        .map(|cell| (cell.text, cell.column, cell.width))
        .collect();
    assert_eq!(
        placed,
        [
            ("a".into(), 0, 1),
            ("中".into(), 1, 2),
            ("b".into(), 3, 1),
            ("注".into(), 4, 2)
        ]
    );
    assert_eq!(screen.cursor(), Some((0, 6)));
}

#[test]
fn colors_are_resolved_to_rgb() {
    let screen = screen(
        20,
        3,
        "\x1b[31mA\x1b[38;5;196mB\x1b[38;5;244mC\x1b[38;2;1;2;3mD\x1b[0mE\x1b[48;5;21mF",
    );
    assert_eq!(cell(&screen, 0, 0).foreground, 0xcd3131);
    assert_eq!(cell(&screen, 0, 1).foreground, 0xff0000);
    assert_eq!(cell(&screen, 0, 2).foreground, 0x808080);
    assert_eq!(cell(&screen, 0, 3).foreground, 0x010203);
    assert_eq!(cell(&screen, 0, 4).background, None);
    assert_eq!(cell(&screen, 0, 5).background, Some(0x0000ff));
}

#[test]
fn inverse_swaps_the_colors() {
    let screen = screen(20, 3, "\x1b[31;42;7mA\x1b[0;7mB");
    let red_on_green = cell(&screen, 0, 0);
    assert_eq!(red_on_green.foreground, 0x0dbc79);
    assert_eq!(red_on_green.background, Some(0xcd3131));
    let default = cell(&screen, 0, 1);
    assert_eq!(default.foreground, 0x1e1e1e);
    assert_eq!(default.background, Some(0xd4d4d4));
}

#[test]
fn text_styles_are_kept() {
    let screen = screen(20, 3, "\x1b[1mA\x1b[0;3mB\x1b[0;4mC\x1b[0;9mD\x1b[0;8mE");
    assert!(cell(&screen, 0, 0).bold);
    assert!(cell(&screen, 0, 1).italic);
    assert!(cell(&screen, 0, 2).underline);
    assert!(cell(&screen, 0, 3).strikeout);
    assert_eq!(screen.cells().len(), 4);
}

#[test]
fn output_split_inside_a_character_or_an_escape_still_parses() {
    let mut whole = TerminalScreen::new(80, 60);
    whole.feed(COLORS);
    let mut split = TerminalScreen::new(80, 60);
    for byte in COLORS {
        split.feed(&[*byte]);
    }
    assert!(!whole.cells().is_empty());
    assert_eq!(split.cells(), whole.cells());
}

#[test]
fn the_recorded_table_lines_up() {
    let mut screen = TerminalScreen::new(80, 60);
    screen.feed(COLORS);
    let top = (0..60)
        .find(|row| screen.row_text(*row).starts_with('┌'))
        .expect("表格在畫面上");
    assert_eq!(
        screen.row_text(top + 4),
        "│ 注音輸入 │ 組字與選字 │ 完成 ✅  │"
    );
    for row in top..top + 8 {
        let borders: Vec<_> = screen
            .cells()
            .into_iter()
            .filter(|cell| cell.row == row && "┌┬┐├┼┤└┴┘│".contains(&cell.text))
            .map(|cell| cell.column)
            .collect();
        assert_eq!(borders, [0, 11, 24, 35], "第 {row} 列");
    }
}

#[test]
fn the_recorded_vim_session_ends_on_a_split_screen() {
    let mut screen = TerminalScreen::new(80, 24);
    screen.feed(VIM);
    assert!(screen.is_full_screen());
    assert!(screen.uses_application_cursor_keys());
    assert_eq!(
        screen.row_text(0),
        r#"  3     let names = ["注音", "倉頡", "速成"];"#
    );
    assert_eq!(screen.row_text(10), " 13 │ 注音     │ 可用   │");
    assert_eq!(screen.row_text(15), " 14 │ zhuyin   │ ok     │");
    assert_eq!(screen.row_text(20), " 19 // 第 19 行:emoji 🚀 與 ✅");
    assert_eq!(screen.cursor(), Some((21, 4)));
}

#[test]
fn leaving_the_full_screen_program_restores_the_text() {
    let mut screen = screen(20, 3, "before\x1b[?1049h\x1b[Hfull");
    assert_eq!(screen.row_text(0), "full");
    screen.feed(b"\x1b[?1049l");
    assert!(!screen.is_full_screen());
    assert_eq!(screen.row_text(0), "before");
}

#[test]
fn narrowing_and_widening_reflows_without_losing_text() {
    let mut screen = screen(12, 2, "一二三四五六\r\nabcdefghij");
    screen.resize(5, 2);
    assert_eq!(screen.row_text(0), "abcde");
    assert_eq!(screen.row_text(1), "fghij");
    screen.scroll(3);
    assert_eq!(screen.row_text(0), "一二");
    assert_eq!(screen.row_text(1), "三四");
    screen.scroll_to_bottom();
    screen.resize(12, 2);
    assert_eq!(screen.row_text(0), "一二三四五六");
    assert_eq!(screen.row_text(1), "abcdefghij");
}

#[test]
fn a_tiny_size_is_raised_to_something_usable() {
    let mut screen = screen(20, 5, "中文");
    screen.resize(0, 0);
    assert_eq!((screen.columns(), screen.rows()), (2, 1));
    screen.feed("中".as_bytes());
}

#[test]
fn selected_text_keeps_chinese_and_drops_padding() {
    let mut screen = screen(20, 3, "ab中文cd\r\nnext");
    assert_eq!(
        select(&mut screen, left(0, 2), right(0, 5)).as_deref(),
        Some("中文")
    );
    assert_eq!(
        select(&mut screen, left(0, 4), right(1, 3)).as_deref(),
        Some("文cd\nnext")
    );
}

#[test]
fn selecting_either_half_of_a_wide_character_selects_all_of_it() {
    let mut screen = screen(20, 3, "ab中文cd");
    assert_eq!(
        select(&mut screen, left(0, 3), right(0, 3)).as_deref(),
        Some("中")
    );
    assert!(cell(&screen, 0, 2).selected);
    assert!(!cell(&screen, 0, 4).selected);
    assert_eq!(
        select(&mut screen, left(0, 2), right(0, 2)).as_deref(),
        Some("中")
    );
    assert!(cell(&screen, 0, 2).selected);
}

#[test]
fn a_wrapped_line_is_copied_as_one_line() {
    let mut screen = screen(6, 4, "一二三四五");
    assert_eq!(
        select(&mut screen, left(0, 0), right(1, 3)).as_deref(),
        Some("一二三四五")
    );
}

#[test]
fn a_selection_can_end_on_the_gap_before_a_wrapped_wide_character() {
    let mut screen = screen(5, 3, "一二三");
    assert_eq!(
        select(&mut screen, left(0, 0), right(0, 4)).as_deref(),
        Some("一二")
    );
    assert_eq!(select(&mut screen, left(0, 4), right(0, 4)), None);
    assert_eq!(
        select(&mut screen, left(0, 0), right(1, 1)).as_deref(),
        Some("一二三")
    );
}

#[test]
fn words_and_lines_can_be_selected() {
    let mut screen = screen(20, 3, "one two\r\nthree");
    screen.start_selection(SelectionUnit::Word, left(0, 5));
    assert_eq!(screen.selected_text().as_deref(), Some("two"));
    screen.start_selection(SelectionUnit::Line, left(0, 5));
    assert_eq!(screen.selected_text().as_deref(), Some("one two\n"));
    screen.clear_selection();
    assert_eq!(screen.selected_text(), None);
}

#[test]
fn scrolling_back_shows_history_and_hides_the_cursor() {
    let mut screen = screen(10, 2, "1\r\n2\r\n3\r\n4");
    screen.scroll(2);
    assert_eq!(screen.row_text(0), "1");
    assert_eq!(screen.cursor(), None);
    assert_eq!(
        select(&mut screen, left(0, 0), right(1, 0)).as_deref(),
        Some("1\n2")
    );
    screen.scroll_to_bottom();
    assert_eq!(screen.row_text(1), "4");
    assert_eq!(screen.cursor(), Some((1, 1)));
}

#[test]
fn text_after_a_full_row_is_inserted_on_the_next_row() {
    let mut screen = screen(4, 3, "abc");
    assert_eq!(screen.insertion_point(), Some((0, 3)));
    screen.feed(b"d");
    assert_eq!(screen.insertion_point(), Some((1, 0)));
}
