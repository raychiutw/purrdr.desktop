use std::rc::Rc;

use gpui_kit::{
    App, Bounds, DisplayId, Pixels, PlatformDisplay, Size, Window, WindowBounds, point, px, size,
};
use purrdr_desktop_core::{Area, Display, WindowPlacement};

use crate::system::habits;

type Opening = (WindowBounds, Option<DisplayId>);

pub fn opening(saved: Option<&WindowPlacement>, cx: &App) -> Opening {
    among_displays(|displays| WindowPlacement::opening(saved, displays), cx)
}

pub fn opening_chat(saved: Option<&WindowPlacement>, others: usize, cx: &App) -> Opening {
    let others = u8::try_from(others).unwrap_or(u8::MAX);
    among_displays(
        |displays| WindowPlacement::opening_chat(saved, others, displays),
        cx,
    )
}

pub fn opening_beside(
    saved: Option<&WindowPlacement>,
    size: Size<Pixels>,
    others: usize,
    cx: &App,
) -> Opening {
    let others = u8::try_from(others).unwrap_or(u8::MAX);
    let size = (size.width.as_f32(), size.height.as_f32());
    among_displays(
        |displays| WindowPlacement::opening_beside(saved, size, others, displays),
        cx,
    )
}

fn among_displays(place: impl FnOnce(&[Display]) -> WindowPlacement, cx: &App) -> Opening {
    let mut displays = cx.displays();
    if let Some(main) = cx.primary_display() {
        displays.retain(|display| display.id() != main.id());
        displays.insert(0, main);
    }
    let choices: Vec<_> = displays
        .iter()
        .map(|display| Display {
            id: name(display),
            usable: area(display.visible_bounds()),
        })
        .collect();
    let placement = place(&choices);
    let bounds = Bounds::new(
        point(px(placement.area.x), px(placement.area.y)),
        size(px(placement.area.width), px(placement.area.height)),
    );
    let display = displays
        .iter()
        .find(|display| name(display) == placement.display)
        .map(|display| display.id());
    if placement.maximized {
        (WindowBounds::Maximized(bounds), display)
    } else {
        (WindowBounds::Windowed(bounds), display)
    }
}

pub fn current(window: &Window, cx: &App) -> Option<WindowPlacement> {
    if window.is_fullscreen() {
        return None;
    }
    let keeps_maximized = habits(cx).keeps_maximized;
    let bounds = if keeps_maximized {
        window.inner_window_bounds().get_bounds()
    } else {
        Bounds::new(window.bounds().origin, window.viewport_size())
    };
    Some(WindowPlacement {
        display: window.display(cx).as_ref().and_then(name),
        area: area(bounds),
        maximized: keeps_maximized && window.is_maximized(),
    })
}

fn name(display: &Rc<dyn PlatformDisplay>) -> Option<String> {
    display.uuid().ok().map(|id| id.to_string())
}

fn area(bounds: Bounds<Pixels>) -> Area {
    Area::new(
        bounds.origin.x.as_f32(),
        bounds.origin.y.as_f32(),
        bounds.size.width.as_f32(),
        bounds.size.height.as_f32(),
    )
}
