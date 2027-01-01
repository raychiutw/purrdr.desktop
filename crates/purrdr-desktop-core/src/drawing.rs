use std::fmt;
use std::num::NonZero;
use std::sync::{Condvar, Mutex, PoisonError, mpsc};
use std::thread;
use std::time::Duration;

use merman::svg::{RenderResourcePolicy, SvgPipeline};
use merman::{
    MermaidEngine, OperationControl, ParseOptions, RenderError, RenderOutput, RenderRequest,
    Renderer, SourcePresentationConfig, SvgEnvironment, SvgRequest,
};
use ratex_layout::LayoutOptions;
use ratex_svg::{SvgColorSyntax, SvgOptions};
use ratex_types::color::Color as FormulaColor;
use ratex_types::math_style::MathStyle;
use serde_json::json;

use crate::{Color, Formula, Palette, Token};

const LONGEST_DIAGRAM: usize = 20_000;
const MOST_LINES: usize = 1000;
const LARGEST_SVG: usize = 4 * 1024 * 1024;
const WIDEST_FORMULA: f64 = 240.;
const TALLEST_FORMULA: f64 = 80.;
const MOST_MARKS: usize = 4000;
const FORMULA_EDGE: f64 = 1.;
const MOST_SERIES: usize = 12;
const SERIES: [Token; 6] = [
    Token::Avatar2,
    Token::SelectedFill,
    Token::Avatar1,
    Token::Avatar4,
    Token::Avatar5,
    Token::Avatar6,
];
const TIME_TO_DRAW: Duration = Duration::from_secs(3);
const TIME_FOR_ALL: Duration = Duration::from_secs(5);
const TIME_TO_WAIT: Duration = Duration::from_secs(60);
const MOST_AT_ONCE: usize = 4;
const STACK: usize = 16 * 1024 * 1024;

#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Drawable {
    Diagram(String),
    Formula(Formula),
}

#[derive(Clone, PartialEq)]
pub struct Drawing {
    pub svg: String,
    pub size: Option<(f32, f32)>,
    pub baseline: f32,
}

impl fmt::Debug for Drawable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Drawable(..)")
    }
}

impl fmt::Debug for Drawing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Drawing(..)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawTrouble {
    Mistake,
    TooLarge,
    TookTooLong,
    Unsupported,
}

#[derive(Clone, Default)]
pub struct DrawOrder(OperationControl);

impl DrawOrder {
    pub fn call_off(&self) {
        self.0.cancel();
    }

    fn go_on(&self) -> Result<(), DrawTrouble> {
        match self.0.is_cancelled() {
            true => Err(DrawTrouble::TookTooLong),
            false => Ok(()),
        }
    }
}

struct Desk {
    taken: Mutex<usize>,
    left: Condvar,
}

struct Seat;

static DESK: Desk = Desk {
    taken: Mutex::new(0),
    left: Condvar::new(),
};

impl Seat {
    fn taken() -> Option<Self> {
        let most = thread::available_parallelism().map_or(1, NonZero::get);
        let most = most.min(MOST_AT_ONCE);
        let taken = DESK.taken.lock().unwrap_or_else(PoisonError::into_inner);
        let waited = DESK
            .left
            .wait_timeout_while(taken, TIME_TO_WAIT, |taken| *taken >= most);
        let (mut taken, waited) = waited.unwrap_or_else(PoisonError::into_inner);
        if waited.timed_out() {
            return None;
        }
        *taken += 1;
        Some(Self)
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        *DESK.taken.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
        DESK.left.notify_one();
    }
}

impl Drawable {
    pub fn source(&self) -> &str {
        match self {
            Self::Diagram(source) => source,
            Self::Formula(formula) => &formula.source,
        }
    }

    pub fn draw<T: Send + 'static>(
        &self,
        palette: Palette,
        text_size: f32,
        order: &DrawOrder,
        show: impl FnOnce(Drawing) -> Option<T> + Send + 'static,
    ) -> Result<T, DrawTrouble> {
        let drawable = self.clone();
        let is_too_long = match self {
            Self::Diagram(source) => {
                source.chars().count() > LONGEST_DIAGRAM || source.lines().count() > MOST_LINES
            }
            Self::Formula(formula) => formula.is_too_long(),
        };
        if is_too_long {
            return Err(DrawTrouble::TooLarge);
        }
        let going = order.clone();
        in_time(TIME_FOR_ALL, order, move || {
            let drawing = match drawable {
                Self::Diagram(source) => diagram(&source, palette, text_size, &going),
                Self::Formula(formula) => typeset(&formula, palette, text_size),
            }?;
            if drawing.svg.len() > LARGEST_SVG {
                return Err(DrawTrouble::TooLarge);
            }
            going.go_on()?;
            show(drawing).ok_or(DrawTrouble::Unsupported)
        })
    }
}

fn in_time<T: Send + 'static>(
    limit: Duration,
    order: &DrawOrder,
    work: impl FnOnce() -> Result<T, DrawTrouble> + Send + 'static,
) -> Result<T, DrawTrouble> {
    let seat = Seat::taken().ok_or(DrawTrouble::TookTooLong)?;
    order.go_on()?;
    let (done, drawn) = mpsc::sync_channel(1);
    let started = thread::Builder::new()
        .name("purrdr-drawing".to_owned())
        .stack_size(STACK)
        .spawn(move || {
            let _seat = seat;
            done.send(work()).ok()
        });
    if started.is_err() {
        return Err(DrawTrouble::TookTooLong);
    }
    match drawn.recv_timeout(limit) {
        Ok(shown) => shown,
        Err(mpsc::RecvTimeoutError::Timeout) => {
            order.call_off();
            Err(DrawTrouble::TookTooLong)
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(DrawTrouble::Mistake),
    }
}

fn typeset(formula: &Formula, palette: Palette, text_size: f32) -> Result<Drawing, DrawTrouble> {
    let nodes = ratex_parser::parse(&formula.source).map_err(|_| DrawTrouble::Mistake)?;
    let ink = palette.color(Token::OnBubbleAgent);
    let share = |part: u8| f32::from(part) / 255.;
    let style = match formula.stands_alone {
        true => MathStyle::Display,
        false => MathStyle::Text,
    };
    let options = LayoutOptions {
        style,
        color: FormulaColor::rgb(share(ink.red), share(ink.green), share(ink.blue)),
        ..LayoutOptions::default()
    };
    let shown = ratex_layout::to_display_list(&ratex_layout::layout(&nodes, &options));
    let is_small = shown.width <= WIDEST_FORMULA && shown.total_height() <= TALLEST_FORMULA;
    if !is_small || shown.items.len() > MOST_MARKS {
        return Err(DrawTrouble::TooLarge);
    }
    let size = f64::from(text_size);
    let options = SvgOptions {
        font_size: size,
        padding: FORMULA_EDGE,
        stroke_width: size / 26.,
        embed_glyphs: true,
        font_dir: String::new(),
    };
    let edges = FORMULA_EDGE * 2.;
    Ok(Drawing {
        svg: ratex_svg::render_to_svg_with_color_syntax(&shown, &options, SvgColorSyntax::Rgb),
        size: Some((
            (shown.width * size + edges) as f32,
            (shown.total_height() * size + edges) as f32,
        )),
        baseline: (shown.height * size + FORMULA_EDGE) as f32,
    })
}

fn diagram(
    source: &str,
    palette: Palette,
    text_size: f32,
    order: &DrawOrder,
) -> Result<Drawing, DrawTrouble> {
    let request = SvgRequest {
        environment: SvgEnvironment::deterministic()
            .with_resource_policy(RenderResourcePolicy::interactive()),
        pipeline: Some(SvgPipeline::resvg_safe()),
        ..SvgRequest::default()
    }
    .with_auto_output_profile();
    let look = SourcePresentationConfig::from_value(look(palette, text_size));
    let control = order.0.child().with_deadline(TIME_TO_DRAW);
    let drawn = Renderer::new()
        .with_presentation_engine(MermaidEngine::new().with_site_config(look))
        .with_parse_options(ParseOptions::strict())
        .render(RenderRequest::svg(source, control, request));
    match drawn {
        Ok(RenderOutput::Svg(Some(svg))) => Ok(Drawing {
            svg: svg.into_parts().0,
            size: None,
            baseline: 0.,
        }),
        Ok(_) => Err(DrawTrouble::Unsupported),
        Err(error) => Err(trouble(&error)),
    }
}

fn trouble(error: &RenderError) -> DrawTrouble {
    match error {
        RenderError::Cancelled(_) => DrawTrouble::TookTooLong,
        RenderError::ResourceLimitExceeded(_) => DrawTrouble::TooLarge,
        RenderError::Parse(told) if told.is_resource_limit() => DrawTrouble::TooLarge,
        RenderError::Parse(told) => match told.terminal_diagnostic_details().code.as_str() {
            "merman.parse.no_diagram_detected" | "merman.parse.unsupported_diagram" => {
                DrawTrouble::Unsupported
            }
            _ => DrawTrouble::Mistake,
        },
        _ => DrawTrouble::Unsupported,
    }
}

fn look(palette: Palette, text_size: f32) -> serde_json::Value {
    let color = |token| hex(palette.color(token));
    let (ink, quiet) = (color(Token::Ink), color(Token::InkSecondary));
    let (fill, page) = (color(Token::BubbleAgent), color(Token::SurfaceRaised));
    let shared: [(&str, &[&str]); 6] = [
        (
            &page,
            &[
                "background",
                "secondaryColor",
                "tertiaryColor",
                "edgeLabelBackground",
                "faceColor",
                "clusterBkg",
                "sectionBkgColor",
                "sectionBkgColor2",
                "altSectionBkgColor",
                "doneTaskBkgColor",
                "pieStrokeColor",
                "pieOuterStrokeColor",
                "commitLabelBackground",
            ],
        ),
        (&fill, &["primaryColor", "noteBkgColor"]),
        (
            &quiet,
            &[
                "primaryBorderColor",
                "secondaryBorderColor",
                "tertiaryBorderColor",
                "lineColor",
                "clusterBorder",
                "noteBorderColor",
                "taskBorderColor",
                "activeTaskBorderColor",
                "doneTaskBorderColor",
            ],
        ),
        (
            &ink,
            &[
                "primaryTextColor",
                "secondaryTextColor",
                "tertiaryTextColor",
                "textColor",
                "titleColor",
                "noteTextColor",
                "commitLabelColor",
            ],
        ),
        (
            &color(Token::Destructive),
            &["critBorderColor", "todayLineColor"],
        ),
        (
            &color(Token::OnFill),
            &["pieSectionTextColor", "scaleLabelColor", "branchLabelColor"],
        ),
    ];
    let pale = |token| {
        hex(over(
            palette.color(token),
            palette.color(Token::SurfaceRaised),
        ))
    };
    let mut variables = json!({
        "fontFamily": "sans-serif",
        "fontSize": format!("{text_size}px"),
        "useGradient": false,
        "dropShadow": "none",
        "activeTaskBkgColor": pale(Token::DiffAddedWash),
        "critBkgColor": pale(Token::DiffRemovedWash),
        "gridColor": color(Token::Separator),
        "pieOpacity": "1",
        "xyChart": { "plotColorPalette": SERIES.map(color).join(",") },
    });
    for (color, names) in shared {
        for name in names {
            variables[*name] = json!(color);
        }
    }
    for (color, names) in [
        (&page, &["backgroundColor"][..]),
        (
            &ink,
            &[
                "titleColor",
                "xAxisLabelColor",
                "xAxisTitleColor",
                "yAxisLabelColor",
                "yAxisTitleColor",
            ][..],
        ),
        (
            &quiet,
            &[
                "xAxisTickColor",
                "xAxisLineColor",
                "yAxisTickColor",
                "yAxisLineColor",
            ][..],
        ),
    ] {
        for name in names {
            variables["xyChart"][*name] = json!(color);
        }
    }
    for place in 0..MOST_SERIES {
        let fill = color(SERIES[place % SERIES.len()]);
        variables[format!("pie{}", place + 1)] = json!(fill);
        variables[format!("cScale{place}")] = json!(fill);
        variables[format!("git{place}")] = json!(fill);
        variables[format!("cScaleInv{place}")] = json!(quiet);
    }
    for (place, token) in SERIES.into_iter().enumerate() {
        variables[format!("actor{place}")] = json!(color(token));
    }
    let axis = MOST_SERIES - 1;
    variables[format!("cScale{axis}")] = json!(page);
    variables[format!("cScaleLabel{axis}")] = json!(quiet);
    json!({
        "theme": "base",
        "fontFamily": "sans-serif",
        "themeVariables": variables,
    })
}

fn over(color: Color, page: Color) -> Color {
    let mixed = |part: u8, below: u8| {
        let part = f32::from(part) * color.opacity + f32::from(below) * (1. - color.opacity);
        part.round() as u8
    };
    Color {
        red: mixed(color.red, page.red),
        green: mixed(color.green, page.green),
        blue: mixed(color.blue, page.blue),
        opacity: 1.,
    }
}

fn hex(color: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", color.red, color.green, color.blue)
}
