use purrdr_desktop_validation::terminal_preedit::{Preedit, PreeditLayout};

fn placed(layout: &PreeditLayout) -> Vec<(&str, usize, usize, usize)> {
    layout
        .cells
        .iter()
        .map(|cell| (cell.text.as_str(), cell.row, cell.column, cell.width))
        .collect()
}

#[test]
fn zhuyin_is_laid_out_from_the_cursor() {
    let layout = Preedit::new("ㄋㄧˇ", None).layout((2, 5), 20, 6);
    assert_eq!(
        placed(&layout),
        [("ㄋ", 2, 5, 2), ("ㄧ", 2, 7, 2), ("ˇ", 2, 9, 1)]
    );
    assert_eq!(layout.position(0), (2, 5));
    assert_eq!(layout.position(1), (2, 7));
    assert_eq!(layout.position(3), (2, 10));
    assert_eq!(layout.position(99), (2, 10));
}

#[test]
fn a_long_composition_wraps_without_splitting_a_wide_character() {
    let layout = Preedit::new("一二三", None).layout((0, 5), 8, 6);
    assert_eq!(
        placed(&layout),
        [("一", 0, 5, 2), ("二", 1, 0, 2), ("三", 1, 2, 2)]
    );
    assert_eq!(layout.position(1), (1, 0));
}

#[test]
fn a_composition_on_the_last_row_moves_up_to_stay_visible() {
    let layout = Preedit::new("一二三", None).layout((3, 5), 8, 4);
    assert_eq!(
        placed(&layout),
        [("一", 2, 5, 2), ("二", 3, 0, 2), ("三", 3, 2, 2)]
    );
}

#[test]
fn a_composition_after_a_full_last_row_starts_on_a_visible_row() {
    let layout = Preedit::new("ㄅ", None).layout((4, 0), 8, 4);
    assert_eq!(placed(&layout), [("ㄅ", 3, 0, 2)]);
    assert_eq!(layout.position(0), (3, 0));
}

#[test]
fn a_composition_longer_than_the_screen_keeps_its_end_visible() {
    let layout = Preedit::new("一二三四五", None).layout((0, 0), 4, 2);
    assert_eq!(
        placed(&layout),
        [("三", 0, 0, 2), ("四", 0, 2, 2), ("五", 1, 0, 2)]
    );
    assert_eq!(layout.position(0), (0, 0));
}

#[test]
fn offsets_count_utf16_units_and_combining_marks_share_a_cell() {
    let layout = Preedit::new("𠮷e\u{301}a", None).layout((0, 0), 20, 2);
    assert_eq!(
        placed(&layout),
        [("𠮷", 0, 0, 2), ("e\u{301}", 0, 2, 1), ("a", 0, 3, 1)]
    );
    assert_eq!(layout.position(2), (0, 2));
    assert_eq!(layout.position(4), (0, 3));
}
