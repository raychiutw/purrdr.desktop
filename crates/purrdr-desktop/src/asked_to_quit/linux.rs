use std::thread;

use gpui_kit::App;
use signal_hook::consts::SIGTERM;
use signal_hook::iterator::Signals;
use signal_hook::low_level::emulate_default_handler;

use crate::app::quit_now;

pub fn quit_when_asked(cx: &mut App) {
    let mut signals = match Signals::new([SIGTERM]) {
        Ok(signals) => signals,
        Err(error) => return went_wrong(&error),
    };
    let (asks, asked) = async_channel::bounded(1);
    let waiting = thread::Builder::new().name("asked-to-quit".into());
    let waiting = waiting.spawn(move || {
        for signal in signals.forever() {
            if asks.try_send(()).is_err() {
                emulate_default_handler(signal).ok();
            }
        }
    });
    if let Err(error) = waiting {
        return went_wrong(&error);
    }
    cx.spawn(async move |cx| {
        if asked.recv().await.is_ok() {
            cx.update(quit_now);
        }
    })
    .detach();
}

fn went_wrong(error: &std::io::Error) {
    eprintln!(
        "Purrdr could not listen for the system asking it to quit / Purrdr 聽不到系統要求結束:{error}"
    );
}
