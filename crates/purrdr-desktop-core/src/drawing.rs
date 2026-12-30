use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use merman::svg::{RenderResourcePolicy, SvgOutputProfile};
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
const TIME_TO_DRAW: Duration = Duration::from_secs(3);
const TIME_FOR_ALL: Duration = Duration::from_secs(5);
const STACK: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Drawable {
    Diagram(String),
    Formula(Formula),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub svg: String,
    pub size: Option<(f32, f32)>,
    pub baseline: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawTrouble {
    Mistake,
    TooLarge,
    TookTooLong,
    Unsupported,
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
        show: impl FnOnce(Drawing) -> Option<T> + Send + 'static,
    ) -> Result<T, DrawTrouble> {
        let drawable = self.clone();
        let is_too_long = match self {
            Self::Diagram(source) => {
                source.len() > LONGEST_DIAGRAM || source.lines().count() > MOST_LINES
            }
            Self::Formula(formula) => formula.is_too_long(),
        };
        if is_too_long {
            return Err(DrawTrouble::TooLarge);
        }
        in_time(TIME_FOR_ALL, move || {
            let drawing = match drawable {
                Self::Diagram(source) => diagram(&source, palette, text_size),
                Self::Formula(formula) => typeset(&formula, palette, text_size),
            }?;
            if drawing.svg.len() > LARGEST_SVG {
                return Err(DrawTrouble::TooLarge);
            }
            show(drawing).ok_or(DrawTrouble::Unsupported)
        })
    }
}

fn in_time<T: Send + 'static>(
    limit: Duration,
    work: impl FnOnce() -> Result<T, DrawTrouble> + Send + 'static,
) -> Result<T, DrawTrouble> {
    let (done, drawn) = mpsc::sync_channel(1);
    let started = thread::Builder::new()
        .name("purrdr-drawing".to_owned())
        .stack_size(STACK)
        .spawn(move || done.send(work()).ok());
    if started.is_err() {
        return Err(DrawTrouble::TookTooLong);
    }
    match drawn.recv_timeout(limit) {
        Ok(shown) => shown,
        Err(mpsc::RecvTimeoutError::Timeout) => Err(DrawTrouble::TookTooLong),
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

fn diagram(source: &str, palette: Palette, text_size: f32) -> Result<Drawing, DrawTrouble> {
    let request = SvgRequest {
        environment: SvgEnvironment::deterministic()
            .with_resource_policy(RenderResourcePolicy::interactive()),
        ..SvgRequest::default()
    }
    .with_output_profile(SvgOutputProfile::NativeCompact);
    let look = SourcePresentationConfig::from_value(look(palette, text_size));
    let control = OperationControl::new().with_deadline(TIME_TO_DRAW);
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
    json!({
        "theme": "base",
        "fontFamily": "sans-serif",
        "themeVariables": {
            "fontFamily": "sans-serif",
            "fontSize": format!("{text_size}px"),
            "background": page,
            "primaryColor": fill,
            "primaryBorderColor": quiet,
            "primaryTextColor": ink,
            "secondaryColor": page,
            "secondaryBorderColor": quiet,
            "secondaryTextColor": ink,
            "tertiaryColor": page,
            "tertiaryBorderColor": quiet,
            "tertiaryTextColor": ink,
            "textColor": ink,
            "titleColor": ink,
            "lineColor": quiet,
            "edgeLabelBackground": page,
            "clusterBkg": page,
            "clusterBorder": quiet,
            "noteBkgColor": fill,
            "noteBorderColor": quiet,
            "noteTextColor": ink,
        }
    })
}

fn hex(color: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", color.red, color.green, color.blue)
}
