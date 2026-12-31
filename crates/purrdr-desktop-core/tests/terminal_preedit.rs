use purrdr_desktop_core::{Preedit, PreeditCell};

fn places(preedit: &Preedit, cursor: (usize, usize)) -> Vec<(usize, usize, usize, String)> {
    let layout = preedit.layout(cursor, 10, 3);
    let place = |cell: &PreeditCell| (cell.row, cell.column, cell.width, cell.text.clone());
    layout.cells.iter().map(place).collect()
}

fn place(row: usize, column: usize, width: usize, text: &str) -> (usize, usize, usize, String) {
    (row, column, width, text.into())
}

#[test]
fn composing_text_starts_at_the_cursor() {
    let preedit = Preedit::new("ㄋㄧˇ", None);
    assert_eq!(
        places(&preedit, (1, 2)),
        [
            place(1, 2, 2, "ㄋ"),
            place(1, 4, 2, "ㄧ"),
            place(1, 6, 1, "ˇ")
        ]
    );
    let layout = preedit.layout((1, 2), 10, 3);
    assert_eq!(layout.position(0), (1, 2));
    assert_eq!(layout.position(2), (1, 6));
    assert_eq!(layout.position(3), (1, 7));
    assert_eq!(preedit.selection(), 3..3);
}

#[test]
fn composing_text_goes_on_in_the_next_row() {
    let preedit = Preedit::new("你好", None);
    assert_eq!(
        places(&preedit, (0, 7)),
        [place(0, 7, 2, "你"), place(1, 0, 2, "好")]
    );
}

#[test]
fn composing_at_the_bottom_stays_in_sight() {
    let preedit = Preedit::new("你好嗎", None);
    assert_eq!(
        places(&preedit, (2, 7)),
        [
            place(1, 7, 2, "你"),
            place(2, 0, 2, "好"),
            place(2, 2, 2, "嗎")
        ]
    );
}

#[test]
fn places_are_counted_as_input_methods_count_them() {
    let preedit = Preedit::new("𠮷a", Some(2..9));
    assert_eq!(preedit.length(), 3);
    assert_eq!(preedit.selection(), 2..3);
    let layout = preedit.layout((0, 0), 10, 3);
    assert_eq!(layout.position(1), (0, 0));
    assert_eq!(layout.position(2), (0, 2));
}

#[test]
fn composing_text_stays_out_of_debug_output() {
    let written = format!("{:?}", Preedit::new("秘密", None));
    assert!(!written.contains("秘密"), "{written}");
}
