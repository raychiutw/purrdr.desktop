use purrdr_desktop_core::{Area, Columns, Display, WindowPlacement};

const LAPTOP: Area = Area::new(0., 25., 1440., 800.);
const MONITOR: Area = Area::new(1440., 0., 2560., 1400.);

fn displays() -> Vec<Display> {
    vec![
        Display {
            id: Some("laptop".into()),
            usable: LAPTOP,
        },
        Display {
            id: Some("monitor".into()),
            usable: MONITOR,
        },
    ]
}

fn placed(display: &str, area: Area) -> WindowPlacement {
    WindowPlacement {
        display: Some(display.into()),
        area,
        maximized: false,
    }
}

#[test]
fn a_wide_window_has_two_columns_and_a_narrow_one_has_one() {
    assert_eq!(Columns::for_width(1080.), Columns::Two);
    assert_eq!(Columns::for_width(720.), Columns::Two);
    assert_eq!(Columns::for_width(719.), Columns::One);
    assert_eq!(Columns::for_width(480.), Columns::One);
}

#[test]
fn the_first_window_is_centered_on_the_main_display() {
    assert_eq!(
        WindowPlacement::opening(None, &displays()),
        placed("laptop", Area::new(180., 65., 1080., 720.))
    );
}

#[test]
fn a_window_opens_where_it_was() {
    let saved = WindowPlacement {
        maximized: true,
        ..placed("monitor", Area::new(1500., 40., 900., 700.))
    };
    assert_eq!(WindowPlacement::opening(Some(&saved), &displays()), saved);
}

#[test]
fn a_window_from_a_missing_display_keeps_its_size_on_the_main_display() {
    let saved = placed("projector", Area::new(5000., 40., 900., 700.));
    assert_eq!(
        WindowPlacement::opening(Some(&saved), &displays()),
        placed("laptop", Area::new(270., 75., 900., 700.))
    );
}

#[test]
fn a_window_that_would_be_out_of_reach_is_centered_on_its_display() {
    for (x, y) in [(3990., 40.), (600., 40.), (1500., 1390.), (1500., -300.)] {
        let saved = placed("monitor", Area::new(x, y, 900., 700.));
        assert_eq!(
            WindowPlacement::opening(Some(&saved), &displays()),
            placed("monitor", Area::new(2270., 350., 900., 700.)),
            "{x}, {y}"
        );
    }
}

#[test]
fn a_window_is_never_larger_than_its_display_or_too_small_to_use() {
    for ((width, height), expected) in [((5000., 3000.), (1440., 800.)), ((10., 10.), (480., 420.))]
    {
        let saved = placed("laptop", Area::new(0., 25., width, height));
        let opening = WindowPlacement::opening(Some(&saved), &displays());
        assert_eq!((opening.area.width, opening.area.height), expected);
    }
}
