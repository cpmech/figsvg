//! A tiny LaTeX subset typesetter, inline `$...$` rich-text renderer, and glyph-width estimator.
//!
//! The module turns math expressions or mixed text + `$...$` strings into one SVG `<text>`
//! element with nested `<tspan>`s, ready for [`Canvas::label`](crate::Canvas::label) or
//! [`Canvas::rich_text`](crate::Canvas::rich_text). No external TeX engine or font file is read;
//! layout width estimates come from an embedded approximate Libertinus Serif advance table.
//!
//! Supported constructs:
//!
//! - Greek letters (`\alpha` through `\omega`, `\Gamma` through `\Omega`, plus `\varepsilon`,
//!   `\vartheta`, `\varrho`, `\varsigma`, and `\varphi`) and operators/symbols `\pm`, `\mp`,
//!   `\cdot`, `\times`, `\le`, `\ge`, `\ne`, `\approx`, `\to`, `\rightarrow`, `\leftarrow`,
//!   `\Rightarrow`, `\Leftarrow`, `\leftrightarrow`, `\equiv`, `\in`, `\notin`, `\Vert`,
//!   `\|`, `\infty`, `\partial`, `\nabla`, `\circ`, `\ell`, `\propto`, `\sim`, `\perp`,
//!   `\parallel`, `\angle`, `\sum`, `\int`, plus spacing commands `\,`, `\;`, `\:`, `\quad`.
//! - Upright operator names `\sin`, `\cos`, `\tan`, `\ln`, `\log`, `\exp`, `\min`, `\max`,
//!   `\det`, `\tr`.
//! - Combining accents `\hat{x}`, `\bar{x}`, `\tilde{x}`, `\dot{x}`.
//! - Scripts `_x`, `_{ab}`, `^x`, `^{ab}` at 0.72em, with pixel `dy` shifts that return
//!   subsequent glyphs to the enclosing baseline.
//! - `\sqrt{x}`, which draws the radical glyph and an overline over the radicand.
//! - `\frac{a}{b}`, an inline solidus `a/b`.
//! - `\dfrac{a}{b}`, a stacked fraction that must stand alone as the entire expression.
//! - `\mathrm{...}` and `\text{...}` for upright runs, `\mathbf{...}` for bold upright runs,
//!   `\bm{...}` for bold math runs, `\mathbb{...}` for uppercase blackboard-bold symbols, and
//!   `\underline{...}` for underlined runs.
//! - Any other character is literal text and is XML-escaped.
//!
//! Latin and lowercase Greek letters are italic; uppercase Greek letters, digits, operators,
//! punctuation, and `\mathrm` or `\text` runs are upright. A space that terminates a Greek
//! or ordinary symbol command before a letter or digit (such as `\Delta s`) is consumed rather
//! than emitted as word spacing. A barred run (a radicand or a `\dfrac` part) may not contain a
//! space, because librsvg stops an overline at the first space; scripts inside a barred
//! run must be flat and are written with Unicode subscript and superscript characters,
//! since a shifted `<tspan>` would break the bar.

use crate::canvas::{escape, fmt_number, Anchor, Label};
use crate::geom::Pt;
use crate::style::{Color, StrError};

/// Scale of a script relative to the enclosing run.
const SCRIPT_SCALE: f64 = 0.72;

/// Baseline shift of a subscript, in ems of the script size.
const SUBSCRIPT_DY: f64 = 0.22;

/// Baseline shift of a superscript, in ems of the script size.
const SUPERSCRIPT_DY: f64 = -0.38;

/// Baseline of a `\dfrac` numerator, in ems of the label size.
const NUMERATOR_DY: f64 = -1.0;

/// Baseline of a `\dfrac` denominator, in ems of the label size.
const DENOMINATOR_DY: f64 = 0.35;

/// Reported height above the baseline, in ems.
const HEIGHT_EM: f64 = 1.75;

/// Reported depth below the baseline, in ems.
const DEPTH_EM: f64 = 0.7;

const NO_SPACE: StrError = "no spaces inside a barred run (librsvg stops the bar at a space)";
const DFRAC_ALONE: StrError = "\\dfrac must stand alone as the entire expression";

/// Typesets a limited math expression in black ink into a label ready for `Canvas::label`.
///
/// Place the returned label with [`Anchor::StartBaseline`] (or centered on the origin for a
/// standalone `\dfrac`). The reported `width_px` is `0.0` so `Canvas::label` does not apply an
/// estimated horizontal shift on top of SVG's `text-anchor`; use [`estimate_math_width`] when an
/// approximate bounding width is needed for layout.
///
/// # Errors
///
/// Returns a static message for a non-positive or non-finite font size, an unknown
/// command, unbalanced braces, an empty argument, a missing braced argument, a `\dfrac`
/// combined with other tokens, a space inside a barred run, or an unsupported script
/// inside a barred run.
pub fn label(expr: &str, size_px: f64) -> Result<Label, StrError> {
    label_color(expr, size_px, Color::BLACK)
}

/// Typesets a limited math expression in `color` into a label ready for `Canvas::label`.
///
/// Behaves identically to [`label`], writing `color` as the `<text>` fill attribute.
///
/// # Errors
///
/// Returns the same errors as [`label`].
pub fn label_color(expr: &str, size_px: f64, color: Color) -> Result<Label, StrError> {
    label_aligned(expr, size_px, Anchor::StartBaseline, color)
}

/// Typesets a limited math expression in `color` with a horizontal `text-anchor` from `anchor`.
///
/// Horizontal centering (`Anchor::MiddleBaseline`, `Anchor::MiddleTop`, `Anchor::MiddleBottom`)
/// and right alignment (`End*`) use SVG `text-anchor`, while keeping `dominant-baseline="auto"`
/// so script baseline offsets remain anchored to the alphabetic baseline.
///
/// # Errors
///
/// Returns the same errors as [`label`].
pub fn label_aligned(expr: &str, size_px: f64, anchor: Anchor, color: Color) -> Result<Label, StrError> {
    if !size_px.is_finite() || size_px <= 0.0 {
        return Err("font size must be finite and positive");
    }
    let parsed = Parser::new(expr).parse()?;
    let text_anchor = anchor.horizontal();
    let mut fragment = format!(
        "<text x=\"0\" y=\"0\" font-family=\"Libertinus Serif\" font-size=\"{}\" fill=\"{}\" text-anchor=\"{}\" dominant-baseline=\"auto\">",
        fmt_number(size_px),
        color.to_hex(),
        text_anchor
    );
    match parsed {
        Expr::Inline(nodes) => {
            let mut cursor = Cursor::default();
            render(&nodes, size_px, 0.0, &mut cursor, &mut fragment)?;
            flush_trailing_dx(&mut cursor, &mut fragment);
        }
        Expr::Stacked { numerator, denominator } => {
            render_fraction_part(&numerator, 0.0, NUMERATOR_DY * size_px, false, size_px, &mut fragment)?;
            render_fraction_part(&denominator, 0.0, DENOMINATOR_DY * size_px, true, size_px, &mut fragment)?;
        }
    }
    fragment.push_str("</text>");
    Ok(Label {
        fragment,
        width_px: 0.0,
        height_px: HEIGHT_EM * size_px,
        depth_px: DEPTH_EM * size_px,
    })
}

/// Estimates the advance width, in pixels, of plain Libertinus Serif text at `size_px`.
pub fn estimate_text_width(text: &str, size_px: f64) -> f64 {
    if !size_px.is_finite() || size_px <= 0.0 {
        return 0.0;
    }
    let plain = Style {
        italic: false,
        bold: false,
        underline: false,
    };
    text.chars().map(|ch| char_em_width(ch, plain)).sum::<f64>() * size_px
}

/// Estimates the advance width, in pixels, of a math expression at `size_px`.
///
/// Falls back to [`estimate_text_width`] if `expr` fails to parse.
pub fn estimate_math_width(expr: &str, size_px: f64) -> f64 {
    if !size_px.is_finite() || size_px <= 0.0 {
        return 0.0;
    }
    match Parser::new(expr).parse() {
        Ok(Expr::Inline(nodes)) => estimate_nodes_em(&nodes) * size_px,
        Ok(Expr::Stacked { numerator, denominator }) => estimate_nodes_em(&numerator).max(estimate_nodes_em(&denominator)) * size_px,
        Err(_) => estimate_text_width(expr, size_px),
    }
}

/// Estimates the advance width, in pixels, of mixed plain text and inline `$...$` math spans.
pub fn estimate_rich_width(text: &str, size_px: f64) -> f64 {
    if !size_px.is_finite() || size_px <= 0.0 {
        return 0.0;
    }
    let segments = split_rich_segments(text);
    let mut total_em = 0.0;
    let plain = Style {
        italic: false,
        bold: false,
        underline: false,
    };
    for seg in segments {
        match seg {
            RichSegment::Plain(s) => {
                total_em += s.chars().map(|ch| char_em_width(ch, plain)).sum::<f64>();
            }
            RichSegment::Math(expr) => match Parser::new(&expr).parse() {
                Ok(Expr::Inline(nodes)) => total_em += estimate_nodes_em(&nodes),
                Ok(Expr::Stacked { numerator, denominator }) => {
                    total_em += estimate_nodes_em(&numerator).max(estimate_nodes_em(&denominator));
                }
                Err(_) => {
                    total_em += expr.chars().map(|ch| char_em_width(ch, plain)).sum::<f64>();
                }
            },
        }
    }
    total_em * size_px
}

/// Renders mixed plain text and inline `$...$` math spans into one SVG `<text>` element at `at`.
///
/// Escaped `\$` produces a literal dollar sign. If a `$...$` span fails to parse as valid math,
/// it falls back to literal upright text so plot labels never drop or panic.
pub(crate) fn render_rich_text(text: &str, at: Pt, size_px: f64, anchor: Anchor, color: Color) -> String {
    let segments = split_rich_segments(text);
    let has_math = segments.iter().any(|seg| matches!(seg, RichSegment::Math(_)));
    if !has_math {
        let plain: String = segments
            .into_iter()
            .map(|seg| match seg {
                RichSegment::Plain(s) | RichSegment::Math(s) => s,
            })
            .collect();
        let body = if plain.chars().any(needs_math_font) {
            render_plain_with_math_font(&plain)
        } else {
            escape(&plain)
        };
        return format!(
            "<text x=\"{}\" y=\"{}\" font-family=\"Libertinus Serif\" font-size=\"{}\" fill=\"{}\" text-anchor=\"{}\" dominant-baseline=\"{}\">{}</text>",
            fmt_number(at[0]),
            fmt_number(at[1]),
            fmt_number(size_px),
            color.to_hex(),
            anchor.horizontal(),
            anchor.vertical(),
            body
        );
    }

    // Shift baseline vertically for Top/Bottom anchors so `dominant-baseline="auto"` keeps
    // script `dy` offsets consistent across SVG renderers including librsvg.
    let baseline_y = match anchor {
        Anchor::StartBaseline | Anchor::MiddleBaseline | Anchor::EndBaseline => at[1],
        Anchor::StartTop | Anchor::MiddleTop | Anchor::EndTop => at[1] + size_px * 0.78,
        Anchor::StartBottom | Anchor::MiddleBottom | Anchor::EndBottom => at[1] - size_px * 0.22,
    };

    // Standalone stacked fraction: `$\\dfrac{a}{b}$` as the sole content.
    if segments.len() == 1 {
        if let RichSegment::Math(expr) = &segments[0] {
            if let Ok(Expr::Stacked { numerator, denominator }) = Parser::new(expr).parse() {
                let mut out = format!(
                    "<text x=\"{}\" y=\"{}\" font-family=\"Libertinus Serif\" font-size=\"{}\" fill=\"{}\" text-anchor=\"{}\" dominant-baseline=\"auto\">",
                    fmt_number(at[0]),
                    fmt_number(baseline_y),
                    fmt_number(size_px),
                    color.to_hex(),
                    anchor.horizontal()
                );
                let mut body = String::new();
                let ok_num = render_fraction_part(&numerator, at[0], baseline_y + NUMERATOR_DY * size_px, false, size_px, &mut body);
                let ok_den = render_fraction_part(&denominator, at[0], baseline_y + DENOMINATOR_DY * size_px, true, size_px, &mut body);
                if ok_num.is_ok() && ok_den.is_ok() {
                    out.push_str(&body);
                    out.push_str("</text>");
                    return out;
                }
            }
        }
    }

    let plain_style = Style {
        italic: false,
        bold: false,
        underline: false,
    };
    let mut nodes: Vec<Node> = Vec::new();
    for seg in segments {
        match seg {
            RichSegment::Plain(s) => {
                for ch in s.chars() {
                    push_run(&mut nodes, ch, plain_style);
                }
            }
            RichSegment::Math(expr) => match Parser::new(&expr).parse() {
                Ok(Expr::Inline(parsed)) => nodes.extend(parsed),
                Ok(Expr::Stacked { numerator, denominator }) => {
                    nodes.push(Node::Frac { numerator, denominator });
                }
                Err(_) => {
                    for ch in expr.chars() {
                        push_run(&mut nodes, ch, plain_style);
                    }
                }
            },
        }
    }

    let mut body = String::new();
    let mut cursor = Cursor::default();
    if render(&nodes, size_px, 0.0, &mut cursor, &mut body).is_err() {
        body = escape(text);
    } else {
        flush_trailing_dx(&mut cursor, &mut body);
    }
    format!(
        "<text x=\"{}\" y=\"{}\" font-family=\"Libertinus Serif\" font-size=\"{}\" fill=\"{}\" text-anchor=\"{}\" dominant-baseline=\"auto\">{}</text>",
        fmt_number(at[0]),
        fmt_number(baseline_y),
        fmt_number(size_px),
        color.to_hex(),
        anchor.horizontal(),
        body
    )
}

/// One segment of a mixed plain-text and `$...$` math string.
enum RichSegment {
    Plain(String),
    Math(String),
}

/// Splits `input` into alternating plain text and `$...$` math spans, honoring `\$`.
fn split_rich_segments(input: &str) -> Vec<RichSegment> {
    let mut segments = Vec::new();
    let mut current = String::new();
    let mut in_math = false;
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' && chars.peek() == Some(&'$') {
            chars.next();
            current.push('$');
            continue;
        }
        if ch == '$' {
            if in_math {
                if !current.is_empty() {
                    segments.push(RichSegment::Math(std::mem::take(&mut current)));
                }
                in_math = false;
            } else {
                if !current.is_empty() {
                    segments.push(RichSegment::Plain(std::mem::take(&mut current)));
                }
                in_math = true;
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        if in_math {
            // Unclosed `$`: treat literally with its leading `$`.
            let mut literal = String::with_capacity(current.len() + 1);
            literal.push('$');
            literal.push_str(&current);
            segments.push(RichSegment::Plain(literal));
        } else {
            segments.push(RichSegment::Plain(current));
        }
    }
    segments
}

/// Estimates the advance width of parsed math nodes in em units.
fn estimate_nodes_em(nodes: &[Node]) -> f64 {
    let mut width = 0.0;
    for node in nodes {
        match node {
            Node::Run(text, style) => {
                width += text.chars().map(|ch| char_em_width(ch, *style)).sum::<f64>();
            }
            Node::Script { body, .. } => {
                width += estimate_nodes_em(body) * SCRIPT_SCALE;
            }
            Node::Scripts { sub, sup } => {
                width += estimate_nodes_em(sub).max(estimate_nodes_em(sup)) * SCRIPT_SCALE;
            }
            Node::Accent { body, .. } => {
                width += estimate_nodes_em(body);
            }
            Node::Sqrt(body) => {
                width += 0.56 + estimate_nodes_em(body);
            }
            Node::Frac { numerator, denominator } => {
                width += estimate_nodes_em(numerator) + 0.34 + estimate_nodes_em(denominator);
            }
        }
    }
    width
}

/// Approximate advance width of a character in Libertinus Serif, in ems.
fn char_em_width(ch: char, style: Style) -> f64 {
    // Zero-width combining marks add no advance width.
    if matches!(ch, '\u{0300}'..='\u{036F}') {
        return 0.0;
    }
    let base = match ch {
        ' ' => 0.25,
        '\u{2009}' => 0.17,
        '\u{2005}' => 0.25,
        '\u{2003}' => 1.0,
        'i' | 'j' | 'l' | 'I' | '!' | '.' | ',' | ':' | ';' | '\'' | '|' => 0.28,
        'f' | 'r' | 't' | '(' | ')' | '[' | ']' | '/' | '\\' | '`' => 0.34,
        '-' | '−' | '–' => 0.44,
        '1' => 0.48,
        '0'..='9' => 0.50,
        'a' | 'c' | 'e' | 'g' | 'o' | 's' | 'v' | 'x' | 'z' => 0.46,
        'b' | 'd' | 'h' | 'k' | 'n' | 'p' | 'q' | 'u' | 'y' => 0.52,
        'm' | 'w' => 0.76,
        'J' | 'L' | 'F' | 'P' | 'S' | 'E' | 'Z' => 0.58,
        'A'..='Z' => {
            if matches!(ch, 'M' | 'W') {
                0.88
            } else if matches!(ch, 'G' | 'H' | 'N' | 'O' | 'Q' | 'U') {
                0.72
            } else {
                0.65
            }
        }
        '+' | '=' | '<' | '>' | '±' | '∓' | '×' | '≤' | '≥' | '≠' | '≈' | '≡' | '∈' | '∉' | '∼' | '∝' => 0.58,
        '⋅' | '°' => 0.32,
        '→' | '←' | '⇒' | '⇐' | '↔' | '∞' => 0.85,
        'α' | 'β' | 'γ' | 'δ' | 'ε' | 'ϵ' | 'ζ' | 'η' | 'θ' | 'ϑ' | 'κ' | 'λ' | 'μ' | 'ν' | 'ξ' | 'π' | 'ρ' | 'ϱ' | 'σ' | 'ς' | 'τ' | 'υ' | 'ϕ'
        | 'φ' | 'χ' | 'ψ' | 'ω' => 0.54,
        'ι' => 0.32,
        'Γ' | 'Δ' | 'Θ' | 'Λ' | 'Ξ' | 'Π' | 'Σ' | 'Υ' | 'Φ' | 'Ψ' | 'Ω' => 0.72,
        '\u{1D49C}'..='\u{1D4B5}' | 'ℬ' | 'ℰ' | 'ℱ' | 'ℋ' | 'ℐ' | 'ℒ' | 'ℳ' | 'ℛ' => 0.72,
        '₀'..='₉' | '⁰'..='⁹' | '₊'..='₎' | '⁺'..='⁾' => 0.38,
        _ => 0.54,
    };
    let factor = if style.bold { 1.06 } else { 1.0 };
    base * factor
}

/// The style of a text run.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Style {
    italic: bool,
    bold: bool,
    underline: bool,
}

/// Active parsing style flags inherited across brace groups.
#[derive(Clone, Copy, Default)]
struct StyleMode {
    upright: bool,
    bold: bool,
    underline: bool,
}

/// Top-level form of a parsed math expression.
enum Expr {
    /// An inline sequence of runs, scripts, radicals, and solidus fractions.
    Inline(Vec<Node>),
    /// A standalone stacked fraction centered on `x = 0`.
    Stacked { numerator: Vec<Node>, denominator: Vec<Node> },
}

/// Accent mark rendered centered above a base expression.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AccentKind {
    Hat,
    Bar,
    Tilde,
    Dot,
}

impl AccentKind {
    fn glyph(self) -> char {
        match self {
            Self::Hat => 'ˆ',
            Self::Bar => 'ˉ',
            Self::Tilde => '˜',
            Self::Dot => '˙',
        }
    }

    fn em_width(self) -> f64 {
        match self {
            Self::Dot => 0.36,
            Self::Hat | Self::Bar | Self::Tilde => 0.46,
        }
    }

    fn combining(self) -> char {
        match self {
            Self::Hat => '\u{0302}',
            Self::Bar => '\u{0304}',
            Self::Tilde => '\u{0303}',
            Self::Dot => '\u{0307}',
        }
    }
}

/// One inline element of an expression.
enum Node {
    /// Literal text with a fixed style.
    Run(String, Style),
    /// A single subscript or superscript.
    Script { superscript: bool, body: Vec<Node> },
    /// A stacked subscript and superscript attached to the same base.
    Scripts { sub: Vec<Node>, sup: Vec<Node> },
    /// An accented base expression (`\hat`, `\bar`, `\tilde`, `\dot`).
    Accent { kind: AccentKind, body: Vec<Node> },
    /// A radical with its radicand.
    Sqrt(Vec<Node>),
    /// An inline fraction.
    Frac { numerator: Vec<Node>, denominator: Vec<Node> },
}

/// Maximum parser nesting depth to prevent call-stack overflow on adversarial inputs.
const MAX_MATH_DEPTH: usize = 32;

/// Parses an expression into an [`Expr`].
struct Parser<'a> {
    input: &'a str,
    pos: usize,
    depth: usize,
    stacked: Option<(Vec<Node>, Vec<Node>)>,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            pos: 0,
            depth: 0,
            stacked: None,
        }
    }

    fn parse(mut self) -> Result<Expr, StrError> {
        let nodes = self.parse_sequence(true, StyleMode::default())?;
        if self.pos != self.input.len() {
            return Err("unbalanced braces");
        }
        if let Some((numerator, denominator)) = self.stacked {
            Ok(Expr::Stacked { numerator, denominator })
        } else {
            Ok(Expr::Inline(nodes))
        }
    }

    /// Parses until the end of the input or an unmatched closing brace.
    fn parse_sequence(&mut self, top_level: bool, mode: StyleMode) -> Result<Vec<Node>, StrError> {
        if self.depth > MAX_MATH_DEPTH {
            return Err("math nesting depth exceeded");
        }
        self.depth += 1;
        let result = (|| {
            let mut nodes = Vec::new();
            while let Some(ch) = self.peek() {
                if ch == '}' {
                    break;
                }
                self.bump();
                match ch {
                    '\\' => self.parse_command(&mut nodes, top_level, mode)?,
                    '_' | '^' => {
                        let superscript = ch == '^';
                        let body = self.parse_script_argument(mode)?;
                        if let Some(Node::Script { superscript: prev_sup, .. }) = nodes.last() {
                            if *prev_sup != superscript {
                                if let Some(Node::Script {
                                    superscript: prev_sup,
                                    body: prev_body,
                                }) = nodes.pop()
                                {
                                    let (sub, sup) = if prev_sup { (body, prev_body) } else { (prev_body, body) };
                                    nodes.push(Node::Scripts { sub, sup });
                                    continue;
                                }
                            }
                        }
                        nodes.push(Node::Script { superscript, body });
                    }
                    '{' => {
                        let group = self.parse_group(mode, false)?;
                        nodes.extend(group);
                    }
                    other => push_run(&mut nodes, other, style_for(other, mode)),
                }
            }
            Ok(nodes)
        })();
        self.depth -= 1;
        result
    }

    /// Parses the body of a brace group whose opening brace has been consumed.
    fn parse_group(&mut self, mode: StyleMode, argument: bool) -> Result<Vec<Node>, StrError> {
        let nodes = self.parse_sequence(false, mode)?;
        if self.peek() != Some('}') {
            return Err("unbalanced braces");
        }
        self.bump();
        if argument && nodes.is_empty() {
            return Err("empty argument");
        }
        Ok(nodes)
    }

    /// Parses a braced command argument.
    fn parse_argument(&mut self, mode: StyleMode) -> Result<Vec<Node>, StrError> {
        if self.peek() != Some('{') {
            return Err("expected a braced argument");
        }
        self.bump();
        self.parse_group(mode, true)
    }

    /// Parses the argument of `_` or `^`: a brace group or one token.
    fn parse_script_argument(&mut self, mode: StyleMode) -> Result<Vec<Node>, StrError> {
        match self.peek() {
            None | Some('}') => Err("empty argument"),
            Some('{') => {
                self.bump();
                self.parse_group(mode, true)
            }
            Some('\\') => {
                self.bump();
                let mut body = Vec::new();
                self.parse_command(&mut body, false, mode)?;
                Ok(body)
            }
            Some(ch) => {
                self.bump();
                Ok(vec![Node::Run(ch.to_string(), style_for(ch, mode))])
            }
        }
    }

    /// Parses one command after its backslash has been consumed.
    fn parse_command(&mut self, nodes: &mut Vec<Node>, top_level: bool, mode: StyleMode) -> Result<(), StrError> {
        let start = self.pos;
        while let Some(ch) = self.peek() {
            if ch.is_ascii_alphabetic() {
                self.bump();
            } else {
                break;
            }
        }
        let name = &self.input[start..self.pos];
        if name.is_empty() {
            let escaped = match self.peek() {
                Some(',') => '\u{2009}',
                Some(';') | Some(':') => '\u{2005}',
                Some('|') => '‖',
                _ => return Err("unknown command"),
            };
            self.bump();
            push_run(
                nodes,
                escaped,
                Style {
                    italic: false,
                    bold: mode.bold,
                    underline: mode.underline,
                },
            );
            return Ok(());
        }
        if let Some((ch, gobble_space)) = lookup(name) {
            if gobble_space {
                self.skip_delimiter_spaces_before_alphanumeric();
            }
            push_run(nodes, ch, style_for(ch, mode));
            return Ok(());
        }
        match name {
            "sin" | "cos" | "tan" | "ln" | "log" | "exp" | "min" | "max" | "det" | "tr" => {
                for ch in name.chars() {
                    push_run(
                        nodes,
                        ch,
                        Style {
                            italic: false,
                            bold: mode.bold,
                            underline: mode.underline,
                        },
                    );
                }
            }
            "quad" => push_run(
                nodes,
                '\u{2003}',
                Style {
                    italic: false,
                    bold: mode.bold,
                    underline: mode.underline,
                },
            ),
            "hat" | "bar" | "tilde" | "dot" => {
                let kind = match name {
                    "hat" => AccentKind::Hat,
                    "bar" => AccentKind::Bar,
                    "tilde" => AccentKind::Tilde,
                    _ => AccentKind::Dot,
                };
                let body = self.parse_argument(mode)?;
                nodes.push(Node::Accent { kind, body });
            }
            "sqrt" => {
                let body = self.parse_argument(mode)?;
                reject_space(&body)?;
                nodes.push(Node::Sqrt(body));
            }
            "frac" => {
                let numerator = self.parse_argument(mode)?;
                let denominator = self.parse_argument(mode)?;
                nodes.push(Node::Frac { numerator, denominator });
            }
            "dfrac" => {
                if !top_level || !nodes.is_empty() {
                    return Err(DFRAC_ALONE);
                }
                let numerator = self.parse_argument(mode)?;
                let denominator = self.parse_argument(mode)?;
                reject_space(&numerator)?;
                reject_space(&denominator)?;
                if self.peek().is_some() {
                    return Err(DFRAC_ALONE);
                }
                self.stacked = Some((numerator, denominator));
            }
            "mathrm" | "text" => {
                let run = self.parse_argument(StyleMode { upright: true, ..mode })?;
                nodes.extend(run);
            }
            "mathbf" => {
                let run = self.parse_argument(StyleMode {
                    upright: true,
                    bold: true,
                    ..mode
                })?;
                nodes.extend(run);
            }
            "bm" | "boldsymbol" => {
                let run = self.parse_argument(StyleMode { bold: true, ..mode })?;
                nodes.extend(run);
            }
            "underline" => {
                let run = self.parse_argument(StyleMode { underline: true, ..mode })?;
                nodes.extend(run);
            }
            "mathbb" => {
                let body = self.parse_argument(StyleMode { upright: true, ..mode })?;
                for node in body {
                    match node {
                        Node::Run(text, _) => {
                            for ch in text.chars() {
                                let mapped = double_struck(ch).ok_or("unsupported blackboard-bold symbol")?;
                                push_run(
                                    nodes,
                                    mapped,
                                    Style {
                                        italic: false,
                                        bold: mode.bold,
                                        underline: mode.underline,
                                    },
                                );
                            }
                        }
                        _ => return Err("unsupported blackboard-bold symbol"),
                    }
                }
            }
            "mathcal" => {
                let body = self.parse_argument(StyleMode { upright: true, ..mode })?;
                for node in body {
                    match node {
                        Node::Run(text, _) => {
                            for ch in text.chars() {
                                let mapped = math_script(ch).ok_or("unsupported calligraphic symbol")?;
                                push_run(
                                    nodes,
                                    mapped,
                                    Style {
                                        italic: false,
                                        bold: mode.bold,
                                        underline: mode.underline,
                                    },
                                );
                            }
                        }
                        _ => return Err("unsupported calligraphic symbol"),
                    }
                }
            }
            _ => return Err("unknown command"),
        }
        Ok(())
    }

    fn peek(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    /// Consumes ASCII spaces that terminate a symbol command immediately before a letter or digit.
    fn skip_delimiter_spaces_before_alphanumeric(&mut self) {
        let rest = &self.input[self.pos..];
        let trimmed = rest.trim_start_matches(' ');
        if trimmed.len() < rest.len() {
            if let Some(next) = trimmed.chars().next() {
                if next.is_ascii_alphanumeric() {
                    self.pos += rest.len() - trimmed.len();
                }
            }
        }
    }
}

/// Matches a command name to its character and whether it is an ordinary symbol rather than an operator.
fn lookup(name: &str) -> Option<(char, bool)> {
    let ordinary = match name {
        "alpha" => Some('α'),
        "beta" => Some('β'),
        "gamma" => Some('γ'),
        "delta" => Some('δ'),
        "epsilon" => Some('ϵ'),
        "varepsilon" => Some('ε'),
        "zeta" => Some('ζ'),
        "eta" => Some('η'),
        "theta" => Some('θ'),
        "vartheta" => Some('ϑ'),
        "iota" => Some('ι'),
        "kappa" => Some('κ'),
        "lambda" => Some('λ'),
        "mu" => Some('μ'),
        "nu" => Some('ν'),
        "xi" => Some('ξ'),
        "pi" => Some('π'),
        "rho" => Some('ρ'),
        "varrho" => Some('ϱ'),
        "sigma" => Some('σ'),
        "varsigma" => Some('ς'),
        "tau" => Some('τ'),
        "upsilon" => Some('υ'),
        "phi" => Some('ϕ'),
        "varphi" => Some('φ'),
        "chi" => Some('χ'),
        "psi" => Some('ψ'),
        "omega" => Some('ω'),
        "Gamma" => Some('Γ'),
        "Delta" => Some('Δ'),
        "Theta" => Some('Θ'),
        "Lambda" => Some('Λ'),
        "Xi" => Some('Ξ'),
        "Pi" => Some('Π'),
        "Sigma" => Some('Σ'),
        "Upsilon" => Some('Υ'),
        "Phi" => Some('Φ'),
        "Psi" => Some('Ψ'),
        "Omega" => Some('Ω'),
        "Vert" => Some('‖'),
        "infty" => Some('∞'),
        "partial" => Some('∂'),
        "nabla" => Some('∇'),
        "ell" => Some('ℓ'),
        "circ" | "deg" => Some('°'),
        "star" => Some('⋆'),
        "angle" => Some('∠'),
        "sum" => Some('∑'),
        "int" => Some('∫'),
        _ => None,
    };
    if let Some(ch) = ordinary {
        return Some((ch, true));
    }
    let operator = match name {
        "pm" => '±',
        "mp" => '∓',
        "cdot" => '⋅',
        "times" => '×',
        "le" => '≤',
        "ge" => '≥',
        "ne" => '≠',
        "approx" => '≈',
        "to" | "rightarrow" => '→',
        "leftarrow" => '←',
        "Rightarrow" => '⇒',
        "Leftarrow" => '⇐',
        "leftrightarrow" => '↔',
        "equiv" => '≡',
        "in" => '∈',
        "notin" => '∉',
        "propto" => '∝',
        "sim" => '∼',
        "perp" => '⊥',
        "parallel" => '∥',
        _ => return None,
    };
    Some((operator, false))
}

/// Maps an uppercase ASCII letter to its Unicode mathematical double-struck character.
fn double_struck(ch: char) -> Option<char> {
    Some(match ch {
        'C' => 'ℂ',
        'H' => 'ℍ',
        'N' => 'ℕ',
        'P' => 'ℙ',
        'Q' => 'ℚ',
        'R' => 'ℝ',
        'Z' => 'ℤ',
        'A'..='Z' => char::from_u32(0x1D538 + (ch as u32 - 'A' as u32))?,
        _ => return None,
    })
}

/// Maps an uppercase ASCII letter to its Unicode mathematical script character.
fn math_script(ch: char) -> Option<char> {
    Some(match ch {
        'B' => '\u{212C}',
        'E' => '\u{2130}',
        'F' => '\u{2131}',
        'H' => '\u{210B}',
        'I' => '\u{2110}',
        'L' => '\u{2112}',
        'M' => '\u{2133}',
        'R' => '\u{211B}',
        'A'..='Z' => char::from_u32(0x1D49C + (ch as u32 - 'A' as u32))?,
        _ => return None,
    })
}

/// Returns whether `ch` requires the `Libertinus Math` font family.
///
/// Covers the Unicode Mathematical Alphanumeric Symbols block (`>= U+1D400`) and the eight BMP
/// letterlike calligraphic capitals omitted by `Libertinus Serif`.
fn needs_math_font(ch: char) -> bool {
    (ch as u32) >= 0x1D400
        || matches!(
            ch,
            '\u{210B}' | '\u{2110}' | '\u{2112}' | '\u{211B}' | '\u{212C}' | '\u{2130}' | '\u{2131}' | '\u{2133}'
        )
}

/// XML-escapes plain text while wrapping contiguous `needs_math_font` runs in `Libertinus Math`.
fn render_plain_with_math_font(plain: &str) -> String {
    let mut out = String::new();
    let mut run = String::new();
    let mut run_is_math = false;
    for ch in plain.chars() {
        let ch_is_math = needs_math_font(ch);
        if !run.is_empty() && ch_is_math != run_is_math {
            if run_is_math {
                out.push_str("<tspan font-family=\"Libertinus Math\">");
                out.push_str(&escape(&run));
                out.push_str("</tspan>");
            } else {
                out.push_str(&escape(&run));
            }
            run.clear();
        }
        run_is_math = ch_is_math;
        run.push(ch);
    }
    if !run.is_empty() {
        if run_is_math {
            out.push_str("<tspan font-family=\"Libertinus Math\">");
            out.push_str(&escape(&run));
            out.push_str("</tspan>");
        } else {
            out.push_str(&escape(&run));
        }
    }
    out
}

/// Returns the style of a literal character.
fn style_for(ch: char, mode: StyleMode) -> Style {
    Style {
        italic: !mode.upright && is_italic_letter(ch),
        bold: mode.bold,
        underline: mode.underline,
    }
}

/// Returns whether `ch` is typeset in italic by default (Latin and lowercase Greek letters).
fn is_italic_letter(ch: char) -> bool {
    ch.is_ascii_alphabetic() || (matches!(ch, '\u{0370}'..='\u{03FF}' | '\u{1F00}'..='\u{1FFF}') && !matches!(ch, '\u{0391}'..='\u{03A9}'))
}

/// Appends a character, merging it with the previous run when the style and font family match.
fn push_run(nodes: &mut Vec<Node>, ch: char, style: Style) {
    let ch_math = needs_math_font(ch);
    if let Some(Node::Run(text, previous)) = nodes.last_mut() {
        if *previous == style && text.chars().next().is_some_and(|c| needs_math_font(c) == ch_math) {
            text.push(ch);
            return;
        }
    }
    nodes.push(Node::Run(ch.to_string(), style));
}

/// Rejects whitespace anywhere in a barred argument.
fn reject_space(nodes: &[Node]) -> Result<(), StrError> {
    if contains_space(nodes) {
        Err(NO_SPACE)
    } else {
        Ok(())
    }
}

fn contains_space(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Run(text, _) => text.chars().any(char::is_whitespace),
        Node::Script { body, .. } | Node::Accent { body, .. } | Node::Sqrt(body) => contains_space(body),
        Node::Scripts { sub, sup } => contains_space(sub) || contains_space(sup),
        Node::Frac { numerator, denominator } => contains_space(numerator) || contains_space(denominator),
    })
}

/// Active SVG baseline and deferred horizontal offset tracked across inline math nodes.
#[derive(Default)]
struct Cursor {
    y: f64,
    pending_dx: f64,
}

impl Cursor {
    fn take_dx(&mut self) -> Option<String> {
        let dx = self.pending_dx;
        self.pending_dx = 0.0;
        let text = fmt_number(dx);
        if text == "0" {
            None
        } else {
            Some(text)
        }
    }
}

/// Emits a zero-width advance at the end of a `<text>` when a trailing horizontal offset remains.
fn flush_trailing_dx(cursor: &mut Cursor, out: &mut String) {
    if cursor.pending_dx.abs() > 0.25 {
        if let Some(dx_text) = cursor.take_dx() {
            out.push_str(&format!("<tspan dx=\"{dx_text}\">&#x200B;</tspan>"));
        }
    } else {
        cursor.pending_dx = 0.0;
    }
}

/// Returns whether any glyph in `nodes` rises above x-height (uppercase, digits, or tall ascenders).
fn nodes_are_tall(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Run(text, _) => text.chars().any(|ch| {
            ch.is_uppercase()
                || ch.is_ascii_digit()
                || matches!(
                    ch,
                    'b' | 'd'
                        | 'f'
                        | 'h'
                        | 'i'
                        | 'j'
                        | 'k'
                        | 'l'
                        | 't'
                        | 'β'
                        | 'δ'
                        | 'ζ'
                        | 'θ'
                        | 'ϑ'
                        | 'λ'
                        | 'ξ'
                        | 'ϕ'
                        | 'φ'
                        | 'ψ'
                        | 'ℓ'
                        | '\u{1D49C}'..='\u{1D4B5}' | 'ℬ' | 'ℰ' | 'ℱ' | 'ℋ' | 'ℐ' | 'ℒ' | 'ℳ' | 'ℛ'
                )
        }),
        Node::Accent { body, .. } | Node::Script { body, .. } | Node::Sqrt(body) => nodes_are_tall(body),
        Node::Scripts { sub, sup } => nodes_are_tall(sub) || nodes_are_tall(sup),
        Node::Frac { numerator, denominator } => nodes_are_tall(numerator) || nodes_are_tall(denominator),
    })
}

/// Returns whether the primary run of `nodes` is italic (for slight rightward accent optical lean).
fn nodes_are_italic(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Run(_, style) => style.italic,
        Node::Accent { body, .. } => nodes_are_italic(body),
        _ => false,
    })
}

/// Returns the formatted `dy` string and its exact decimal value when `target_y` differs from `current_y`.
fn snap_delta(target_y: f64, current_y: f64) -> Option<(String, f64)> {
    let text = fmt_number(target_y - current_y);
    if text == "0" {
        None
    } else {
        let applied = text.parse::<f64>().unwrap_or(0.0);
        Some((text, applied))
    }
}

/// Writes the inline nodes of an expression while tracking the active SVG `y` baseline and `dx` in pixels.
fn render(nodes: &[Node], font_size_px: f64, baseline_y: f64, cursor: &mut Cursor, out: &mut String) -> Result<(), StrError> {
    for node in nodes {
        match node {
            Node::Run(text, style) => render_positioned_run(text, *style, baseline_y, cursor, out),
            Node::Script { superscript, body } => {
                let script_size = font_size_px * SCRIPT_SCALE;
                let shift = if *superscript { SUPERSCRIPT_DY } else { SUBSCRIPT_DY };
                let script_baseline = baseline_y + shift * script_size;
                let dx_text = cursor.take_dx();
                out.push_str("<tspan");
                if let Some(dx) = dx_text {
                    out.push_str(" dx=\"");
                    out.push_str(&dx);
                    out.push('"');
                }
                if let Some((dy_text, applied)) = snap_delta(script_baseline, cursor.y) {
                    out.push_str(" dy=\"");
                    out.push_str(&dy_text);
                    out.push('"');
                    cursor.y += applied;
                }
                out.push_str(&format!(" font-size=\"{}em\">", fmt_number(SCRIPT_SCALE)));
                render(body, script_size, script_baseline, cursor, out)?;
                out.push_str("</tspan>");
            }
            Node::Scripts { sub, sup } => {
                let script_size = font_size_px * SCRIPT_SCALE;
                let sub_baseline = baseline_y + 0.28 * script_size;
                let sup_baseline = baseline_y - 0.52 * script_size;
                let w_sub = estimate_nodes_em(sub) * 1.08 * script_size;
                let w_sup = estimate_nodes_em(sup) * 1.08 * script_size;

                // Subscript first (consuming any pending dx from an accented base).
                let dx_sub = cursor.take_dx();
                out.push_str("<tspan");
                if let Some(dx) = dx_sub {
                    out.push_str(" dx=\"");
                    out.push_str(&dx);
                    out.push('"');
                }
                if let Some((dy_text, applied)) = snap_delta(sub_baseline, cursor.y) {
                    out.push_str(" dy=\"");
                    out.push_str(&dy_text);
                    out.push('"');
                    cursor.y += applied;
                }
                out.push_str(&format!(" font-size=\"{}em\">", fmt_number(SCRIPT_SCALE)));
                render(sub, script_size, sub_baseline, cursor, out)?;
                out.push_str("</tspan>");

                // Step horizontally back by `-w_sub` so the superscript sits directly above the subscript.
                let back_dx = cursor.pending_dx - w_sub;
                cursor.pending_dx = 0.0;
                out.push_str("<tspan");
                let back_text = fmt_number(back_dx);
                if back_text != "0" {
                    out.push_str(" dx=\"");
                    out.push_str(&back_text);
                    out.push('"');
                }
                if let Some((dy_text, applied)) = snap_delta(sup_baseline, cursor.y) {
                    out.push_str(" dy=\"");
                    out.push_str(&dy_text);
                    out.push('"');
                    cursor.y += applied;
                }
                out.push_str(&format!(" font-size=\"{}em\">", fmt_number(SCRIPT_SCALE)));
                render(sup, script_size, sup_baseline, cursor, out)?;
                out.push_str("</tspan>");

                // Advance past the wider of sub/sup for whatever follows.
                cursor.pending_dx += (w_sub - w_sup).max(0.0);
            }
            Node::Accent { kind, body } => {
                // Draw the base expression first.
                render(body, font_size_px, baseline_y, cursor, out)?;
                let w_base = estimate_nodes_em(body) * 1.08 * font_size_px;
                let w_acc = kind.em_width() * font_size_px;
                let tall = nodes_are_tall(body);
                let lean = if nodes_are_italic(body) { 0.02 * font_size_px } else { 0.0 };
                let dx_back = cursor.pending_dx - (w_base + w_acc) * 0.5 + lean;
                cursor.pending_dx = 0.0;
                let dy_up = match kind {
                    AccentKind::Hat | AccentKind::Tilde => {
                        if tall {
                            -0.22
                        } else {
                            -0.04
                        }
                    }
                    AccentKind::Bar => {
                        if tall {
                            -0.24
                        } else {
                            -0.07
                        }
                    }
                    AccentKind::Dot => {
                        if tall {
                            -0.22
                        } else {
                            -0.06
                        }
                    }
                } * font_size_px;
                let acc_y = baseline_y + dy_up;

                out.push_str("<tspan");
                let dx_text = fmt_number(dx_back);
                if dx_text != "0" {
                    out.push_str(" dx=\"");
                    out.push_str(&dx_text);
                    out.push('"');
                }
                if let Some((dy_text, applied)) = snap_delta(acc_y, cursor.y) {
                    out.push_str(" dy=\"");
                    out.push_str(&dy_text);
                    out.push('"');
                    cursor.y += applied;
                }
                out.push_str(" font-style=\"normal\">");
                out.push(kind.glyph());
                out.push_str("</tspan>");

                // Restore horizontal pen to the right edge of the base glyph.
                cursor.pending_dx = (w_base - w_acc) * 0.5 - lean;
            }
            Node::Sqrt(body) => {
                let upright = Style {
                    italic: false,
                    bold: false,
                    underline: false,
                };
                render_positioned_run("√", upright, baseline_y, cursor, out);
                render_barred(body, out)?;
            }
            Node::Frac { numerator, denominator } => {
                render(numerator, font_size_px, baseline_y, cursor, out)?;
                let upright = Style {
                    italic: false,
                    bold: false,
                    underline: false,
                };
                render_positioned_run("/", upright, baseline_y, cursor, out);
                render(denominator, font_size_px, baseline_y, cursor, out)?;
            }
        }
    }
    Ok(())
}

/// Writes a non-barred run at `baseline_y`, keeping whitespace outside any `dx`/`dy`-shifted `<tspan>`.
fn render_positioned_run(text: &str, style: Style, baseline_y: f64, cursor: &mut Cursor, out: &mut String) {
    let dx_text = cursor.take_dx();
    let dy_opt = snap_delta(baseline_y, cursor.y);
    if dy_opt.is_none() && dx_text.is_none() {
        render_run(text, style, false, None, None, out);
        return;
    }
    let trimmed_start = text.trim_start_matches(char::is_whitespace);
    let leading_len = text.len() - trimmed_start.len();
    if leading_len > 0 {
        out.push_str(&escape(&text[..leading_len]));
    }
    if !trimmed_start.is_empty() {
        let core = trimmed_start.trim_end_matches(char::is_whitespace);
        let trailing = &trimmed_start[core.len()..];
        let dy_ref = dy_opt.as_ref().map(|(s, _)| s.as_str());
        render_run(core, style, false, dx_text.as_deref(), dy_ref, out);
        if !trailing.is_empty() {
            out.push_str(&escape(trailing));
        }
        if let Some((_, applied)) = dy_opt {
            cursor.y += applied;
        }
    } else if let Some(dx) = dx_text {
        // Re-queue `dx` for the next visible glyph if this run was whitespace-only.
        cursor.pending_dx = dx.parse::<f64>().unwrap_or(0.0);
    }
}

/// Writes the leaf runs of a barred region, with an overline on every leaf.
fn render_barred(nodes: &[Node], out: &mut String) -> Result<(), StrError> {
    let plain = Style {
        italic: false,
        bold: false,
        underline: false,
    };
    for node in nodes {
        match node {
            Node::Run(text, style) => render_run(text, *style, true, None, None, out),
            Node::Script { superscript, body } => {
                let text = unicode_script_run(body, *superscript)?;
                render_run(&text, plain, true, None, None, out);
            }
            Node::Scripts { sub, sup } => {
                let sub_text = unicode_script_run(sub, false)?;
                let sup_text = unicode_script_run(sup, true)?;
                render_run(&format!("{sub_text}{sup_text}"), plain, true, None, None, out);
            }
            Node::Accent { kind, body } => {
                let mut combined = String::new();
                for subnode in body {
                    match subnode {
                        Node::Run(text, _) => combined.push_str(text),
                        _ => return Err("barred accent must be flat"),
                    }
                }
                if combined.chars().count() != 1 {
                    return Err("barred accent requires a single symbol");
                }
                combined.push(kind.combining());
                let style = if nodes_are_italic(body) {
                    Style { italic: true, ..plain }
                } else {
                    plain
                };
                render_run(&combined, style, true, None, None, out);
            }
            Node::Sqrt(body) => {
                render_run("√", plain, true, None, None, out);
                render_barred(body, out)?;
            }
            Node::Frac { numerator, denominator } => {
                render_barred(numerator, out)?;
                render_run("/", plain, true, None, None, out);
                render_barred(denominator, out)?;
            }
        }
    }
    Ok(())
}

/// Writes one part of a stacked fraction centered on `x_px`.
fn render_fraction_part(nodes: &[Node], x_px: f64, y_px: f64, barred: bool, size_px: f64, out: &mut String) -> Result<(), StrError> {
    let x_text = fmt_number(x_px);
    let y_text = fmt_number(y_px);
    let part_baseline = y_text.parse::<f64>().unwrap_or(0.0);
    out.push_str(&format!("<tspan x=\"{x_text}\" y=\"{y_text}\" text-anchor=\"middle\">"));
    if barred {
        render_barred(nodes, out)?;
    } else {
        let mut cursor = Cursor {
            y: part_baseline,
            pending_dx: 0.0,
        };
        render(nodes, size_px, part_baseline, &mut cursor, out)?;
        flush_trailing_dx(&mut cursor, out);
    }
    out.push_str("</tspan>");
    Ok(())
}

/// Writes one leaf run, wrapped in `<tspan>` when styled, underlined, overlined, shifted, or using `Libertinus Math`.
fn render_run(text: &str, style: Style, overline: bool, dx: Option<&str>, dy: Option<&str>, out: &mut String) {
    let use_math_font = text.chars().any(needs_math_font);
    if style.italic || style.bold || style.underline || overline || use_math_font || dx.is_some() || dy.is_some() {
        out.push_str("<tspan");
        if let Some(dx_text) = dx {
            out.push_str(" dx=\"");
            out.push_str(dx_text);
            out.push('"');
        }
        if let Some(dy_text) = dy {
            out.push_str(" dy=\"");
            out.push_str(dy_text);
            out.push('"');
        }
        if use_math_font {
            out.push_str(" font-family=\"Libertinus Math\"");
        }
        if style.italic {
            out.push_str(" font-style=\"italic\"");
        }
        if style.bold {
            out.push_str(" font-weight=\"bold\"");
        }
        if style.underline && overline {
            out.push_str(" text-decoration=\"underline overline\"");
        } else if overline {
            out.push_str(" text-decoration=\"overline\"");
        } else if style.underline {
            out.push_str(" text-decoration=\"underline\"");
        }
        out.push('>');
        out.push_str(&escape(text));
        out.push_str("</tspan>");
    } else {
        out.push_str(&escape(text));
    }
}

/// Converts a flat script body to Unicode subscript or superscript characters.
fn unicode_script_run(body: &[Node], superscript: bool) -> Result<String, StrError> {
    let mut out = String::new();
    for node in body {
        match node {
            Node::Run(text, _) => {
                for ch in text.chars() {
                    let mapped = unicode_script(ch, superscript).ok_or("barred script has no Unicode form")?;
                    out.push(mapped);
                }
            }
            _ => return Err("barred script must be flat"),
        }
    }
    Ok(out)
}

/// Maps one character to its Unicode subscript or superscript form.
fn unicode_script(ch: char, superscript: bool) -> Option<char> {
    if superscript {
        Some(match ch {
            '0' => '⁰',
            '1' => '¹',
            '2' => '²',
            '3' => '³',
            '4' => '⁴',
            '5' => '⁵',
            '6' => '⁶',
            '7' => '⁷',
            '8' => '⁸',
            '9' => '⁹',
            '+' => '⁺',
            '-' => '⁻',
            '=' => '⁼',
            '(' => '⁽',
            ')' => '⁾',
            'a' => 'ᵃ',
            'b' => 'ᵇ',
            'c' => 'ᶜ',
            'd' => 'ᵈ',
            'e' => 'ᵉ',
            'f' => 'ᶠ',
            'g' => 'ᵍ',
            'h' => 'ʰ',
            'i' => 'ⁱ',
            'j' => 'ʲ',
            'k' => 'ᵏ',
            'l' => 'ˡ',
            'm' => 'ᵐ',
            'n' => 'ⁿ',
            'o' => 'ᵒ',
            'p' => 'ᵖ',
            'r' => 'ʳ',
            's' => 'ˢ',
            't' => 'ᵗ',
            'u' => 'ᵘ',
            'v' => 'ᵛ',
            'w' => 'ʷ',
            'x' => 'ˣ',
            'y' => 'ʸ',
            'z' => 'ᶻ',
            _ => return None,
        })
    } else {
        Some(match ch {
            '0' => '₀',
            '1' => '₁',
            '2' => '₂',
            '3' => '₃',
            '4' => '₄',
            '5' => '₅',
            '6' => '₆',
            '7' => '₇',
            '8' => '₈',
            '9' => '₉',
            '+' => '₊',
            '-' => '₋',
            '=' => '₌',
            '(' => '₍',
            ')' => '₎',
            'a' => 'ₐ',
            'e' => 'ₑ',
            'h' => 'ₕ',
            'i' => 'ᵢ',
            'j' => 'ⱼ',
            'k' => 'ₖ',
            'l' => 'ₗ',
            'm' => 'ₘ',
            'n' => 'ₙ',
            'o' => 'ₒ',
            'p' => 'ₚ',
            'r' => 'ᵣ',
            's' => 'ₛ',
            't' => 'ₜ',
            'u' => 'ᵤ',
            'v' => 'ᵥ',
            'x' => 'ₓ',
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::STEEL_BLUE;

    fn wrap_color(content: &str, size: &str, hex: &str) -> String {
        format!(
            "<text x=\"0\" y=\"0\" font-family=\"Libertinus Serif\" font-size=\"{size}\" fill=\"{hex}\" text-anchor=\"start\" dominant-baseline=\"auto\">{content}</text>"
        )
    }

    fn wrap(content: &str, size: &str) -> String {
        wrap_color(content, size, "#000000")
    }

    #[test]
    fn greek_letters_cover_the_alphabet_with_italic_lowercase_and_upright_uppercase() {
        let lower = concat!(
            "\\alpha\\beta\\gamma\\delta\\epsilon\\varepsilon\\zeta\\eta\\theta\\vartheta",
            "\\iota\\kappa\\lambda\\mu\\nu\\xi\\pi\\rho\\varrho\\sigma\\varsigma\\tau",
            "\\upsilon\\phi\\varphi\\chi\\psi\\omega"
        );
        let upper = "\\Gamma\\Delta\\Theta\\Lambda\\Xi\\Pi\\Sigma\\Upsilon\\Phi\\Psi\\Omega";
        let lower_fragment = label(lower, 10.0).unwrap().fragment;
        assert_eq!(
            lower_fragment,
            wrap("<tspan font-style=\"italic\">αβγδϵεζηθϑικλμνξπρϱσςτυϕφχψω</tspan>", "10")
        );
        let upper_fragment = label(upper, 10.0).unwrap().fragment;
        assert_eq!(upper_fragment, wrap("ΓΔΘΛΞΠΣΥΦΨΩ", "10"));
    }

    #[test]
    fn symbol_command_delimiter_spaces_before_letters_are_consumed() {
        let delta_s = label(r"\kappa\,\Delta s_{\mathrm{eff}}", 10.0).unwrap().fragment;
        assert_eq!(
            delta_s,
            wrap(
                "<tspan font-style=\"italic\">κ</tspan>\u{2009}Δ<tspan font-style=\"italic\">s</tspan><tspan dy=\"1.584\" font-size=\"0.72em\">eff</tspan>",
                "10"
            )
        );

        let op_space = label(r"h \ge h_{\min}", 10.0).unwrap().fragment;
        assert_eq!(
            op_space,
            wrap(
                "<tspan font-style=\"italic\">h</tspan> ≥ <tspan font-style=\"italic\">h</tspan><tspan dy=\"1.584\" font-size=\"0.72em\">min</tspan>",
                "10"
            )
        );
    }

    #[test]
    fn symbols_are_upright() {
        let fragment = label("\\pm\\mp\\cdot\\times\\le\\ge\\ne\\approx\\to\\infty\\partial\\nabla", 10.0)
            .unwrap()
            .fragment;
        assert_eq!(fragment, wrap("±∓⋅×≤≥≠≈→∞∂∇", "10"));
    }

    #[test]
    fn a_single_variable_is_italic_and_brace_groups_flatten() {
        let fragment = label("{xy}", 10.0).unwrap().fragment;
        assert_eq!(fragment, wrap("<tspan font-style=\"italic\">xy</tspan>", "10"));
    }

    #[test]
    fn a_mathrm_run_is_upright() {
        let fragment = label("\\mathrm{max}", 10.0).unwrap().fragment;
        assert_eq!(fragment, wrap("max", "10"));
    }

    #[test]
    fn label_color_writes_the_requested_fill() {
        let colored = label_color("\\beta = 1.43", 10.0, STEEL_BLUE).unwrap();
        assert_eq!(
            colored.fragment,
            wrap_color("<tspan font-style=\"italic\">β</tspan> = 1.43", "10", "#2f6f9f")
        );
    }

    #[test]
    fn a_subscript_is_lowered_and_small() {
        let fragment = label("x_1", 10.0).unwrap().fragment;
        assert_eq!(
            fragment,
            wrap(
                "<tspan font-style=\"italic\">x</tspan><tspan dy=\"1.584\" font-size=\"0.72em\">1</tspan>",
                "10"
            )
        );
    }

    #[test]
    fn a_superscript_is_raised_and_small() {
        let fragment = label("x^2", 10.0).unwrap().fragment;
        assert_eq!(
            fragment,
            wrap(
                "<tspan font-style=\"italic\">x</tspan><tspan dy=\"-2.736\" font-size=\"0.72em\">2</tspan>",
                "10"
            )
        );
    }

    #[test]
    fn scripts_reset_the_baseline_for_following_runs_and_sibling_scripts() {
        let fragment = label("x_1^2 + \\alpha", 10.0).unwrap().fragment;
        assert_eq!(
            fragment,
            wrap(
                "<tspan font-style=\"italic\">x</tspan><tspan dy=\"2.016\" font-size=\"0.72em\">1</tspan><tspan dx=\"-3.732\" dy=\"-5.76\" font-size=\"0.72em\">2</tspan> <tspan dy=\"3.744\">+</tspan> <tspan font-style=\"italic\">α</tspan>",
                "10"
            )
        );

        let equation = label("\\sigma_t = -\\eta_{cs} \\sigma_s", 10.0).unwrap().fragment;
        assert_eq!(
            equation,
            wrap(
                "<tspan font-style=\"italic\">σ</tspan><tspan dy=\"1.584\" font-size=\"0.72em\"><tspan font-style=\"italic\">t</tspan></tspan> <tspan dy=\"-1.584\">= -</tspan><tspan font-style=\"italic\">η</tspan><tspan dy=\"1.584\" font-size=\"0.72em\"><tspan font-style=\"italic\">cs</tspan></tspan> <tspan dy=\"-1.584\" font-style=\"italic\">σ</tspan><tspan dy=\"1.584\" font-size=\"0.72em\"><tspan font-style=\"italic\">s</tspan></tspan>",
                "10"
            )
        );
    }

    #[test]
    fn unbraced_command_scripts_and_nested_scripts_track_baselines() {
        let cmd_script = label("x_\\alpha^\\beta", 10.0).unwrap().fragment;
        assert_eq!(
            cmd_script,
            wrap(
                "<tspan font-style=\"italic\">x</tspan><tspan dy=\"2.016\" font-size=\"0.72em\"><tspan font-style=\"italic\">α</tspan></tspan><tspan dx=\"-4.199\" dy=\"-5.76\" font-size=\"0.72em\"><tspan font-style=\"italic\">β</tspan></tspan>",
                "10"
            )
        );

        let nested = label("x^{a_b + 1} + y", 10.0).unwrap().fragment;
        assert_eq!(
            nested,
            wrap(
                "<tspan font-style=\"italic\">x</tspan><tspan dy=\"-2.736\" font-size=\"0.72em\"><tspan font-style=\"italic\">a</tspan><tspan dy=\"1.14\" font-size=\"0.72em\"><tspan font-style=\"italic\">b</tspan></tspan> <tspan dy=\"-1.14\">+ 1</tspan></tspan> <tspan dy=\"2.736\">+</tspan> <tspan font-style=\"italic\">y</tspan>",
                "10"
            )
        );
    }

    #[test]
    fn frac_and_sqrt_after_scripts_return_to_the_baseline() {
        let ratio = label("\\frac{t_s}{t_n}", 10.0).unwrap().fragment;
        assert_eq!(
            ratio,
            wrap(
                "<tspan font-style=\"italic\">t</tspan><tspan dy=\"1.584\" font-size=\"0.72em\"><tspan font-style=\"italic\">s</tspan></tspan><tspan dy=\"-1.584\">/</tspan><tspan font-style=\"italic\">t</tspan><tspan dy=\"1.584\" font-size=\"0.72em\"><tspan font-style=\"italic\">n</tspan></tspan>",
                "10"
            )
        );

        let root = label("x_1+\\sqrt{y}", 10.0).unwrap().fragment;
        assert_eq!(
            root,
            wrap(
                "<tspan font-style=\"italic\">x</tspan><tspan dy=\"1.584\" font-size=\"0.72em\">1</tspan><tspan dy=\"-1.584\">+</tspan>√<tspan font-style=\"italic\" text-decoration=\"overline\">y</tspan>",
                "10"
            )
        );
    }

    #[test]
    fn dfrac_stacks_both_parts_centered() {
        let fragment = label("\\dfrac{a_1+b}{c_2}", 10.0).unwrap().fragment;
        assert_eq!(
            fragment,
            wrap(
                "<tspan x=\"0\" y=\"-10\" text-anchor=\"middle\"><tspan font-style=\"italic\">a</tspan><tspan dy=\"1.584\" font-size=\"0.72em\">1</tspan><tspan dy=\"-1.584\">+</tspan><tspan font-style=\"italic\">b</tspan></tspan><tspan x=\"0\" y=\"3.5\" text-anchor=\"middle\"><tspan font-style=\"italic\" text-decoration=\"overline\">c</tspan><tspan text-decoration=\"overline\">₂</tspan></tspan>",
                "10"
            )
        );
    }

    #[test]
    fn sqrt_supports_unicode_scripts_nested_roots_and_inline_fractions() {
        let sup_all = label("\\sqrt{x^{0123456789+-=()abcdefghijklmoprstuvwxyz}}", 10.0).unwrap().fragment;
        assert!(sup_all.contains("⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ᵃᵇᶜᵈᵉᶠᵍʰⁱʲᵏˡᵐᵒᵖʳˢᵗᵘᵛʷˣʸᶻ"));
        assert!(label("\\sqrt{x^n}", 10.0).unwrap().fragment.contains('ⁿ'));

        let sub_all = label("\\sqrt{x_{0123456789+-=()aehijklmnoprstuvx}}", 10.0).unwrap().fragment;
        assert!(sub_all.contains("₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓ"));
        assert!(!sub_all.contains("dy="));

        let nested = label("\\sqrt{\\sqrt{\\frac{a}{b}}}", 10.0).unwrap().fragment;
        assert_eq!(
            nested,
            wrap(
                "√<tspan text-decoration=\"overline\">√</tspan><tspan font-style=\"italic\" text-decoration=\"overline\">a</tspan><tspan text-decoration=\"overline\">/</tspan><tspan font-style=\"italic\" text-decoration=\"overline\">b</tspan>",
                "10"
            )
        );
    }

    #[test]
    fn special_characters_are_escaped() {
        let fragment = label("a<b & c>d", 10.0).unwrap().fragment;
        assert_eq!(
            fragment,
            wrap(
                "<tspan font-style=\"italic\">a</tspan>&lt;<tspan font-style=\"italic\">b</tspan> &amp; <tspan font-style=\"italic\">c</tspan>&gt;<tspan font-style=\"italic\">d</tspan>",
                "10"
            )
        );
    }

    #[test]
    fn invalid_inputs_and_unsupported_barred_forms_return_errors() {
        assert_eq!(label("x", 0.0).err(), Some("font size must be finite and positive"));
        assert_eq!(label("x", -5.0).err(), Some("font size must be finite and positive"));
        assert_eq!(label("x", f64::NAN).err(), Some("font size must be finite and positive"));

        assert_eq!(label("x_{a", 10.0).err(), Some("unbalanced braces"));
        assert_eq!(label("{x", 10.0).err(), Some("unbalanced braces"));
        assert_eq!(label("x}", 10.0).err(), Some("unbalanced braces"));

        assert_eq!(label("\\sqrt{}", 10.0).err(), Some("empty argument"));
        assert_eq!(label("\\dfrac{}{b}", 10.0).err(), Some("empty argument"));
        assert_eq!(label("x_", 10.0).err(), Some("empty argument"));
        assert_eq!(label("{x^}", 10.0).err(), Some("empty argument"));

        assert_eq!(label("\\sqrt x", 10.0).err(), Some("expected a braced argument"));
        assert_eq!(label("\\unknown", 10.0).err(), Some("unknown command"));
        assert_eq!(label("\\", 10.0).err(), Some("unknown command"));
        assert_eq!(label("\\1", 10.0).err(), Some("unknown command"));

        assert_eq!(label("\\sqrt{x^q}", 10.0).err(), Some("barred script has no Unicode form"));
        assert_eq!(label("\\sqrt{x_b}", 10.0).err(), Some("barred script has no Unicode form"));
        assert_eq!(label("\\sqrt{x_{a_1}}", 10.0).err(), Some("barred script must be flat"));
    }

    #[test]
    fn dfrac_must_stand_alone() {
        assert_eq!(label("x+\\dfrac{a}{b}", 10.0).err(), Some(DFRAC_ALONE));
        assert_eq!(label("\\dfrac{a}{b}+x", 10.0).err(), Some(DFRAC_ALONE));
        assert_eq!(label("\\dfrac{a}{b} x", 10.0).err(), Some(DFRAC_ALONE));
        assert_eq!(label("{\\dfrac{a}{b}}", 10.0).err(), Some(DFRAC_ALONE));
        assert_eq!(label("\\sqrt{\\dfrac{a}{b}}", 10.0).err(), Some(DFRAC_ALONE));
    }

    #[test]
    fn barred_runs_reject_spaces() {
        assert_eq!(label("\\sqrt{x y}", 10.0).err(), Some(NO_SPACE));
        assert_eq!(label("\\sqrt{x_{a b}}", 10.0).err(), Some(NO_SPACE));
        assert_eq!(label("\\sqrt{\\sqrt{a b}}", 10.0).err(), Some(NO_SPACE));
        assert_eq!(label("\\sqrt{\\frac{a b}{c}}", 10.0).err(), Some(NO_SPACE));
        assert_eq!(label("\\dfrac{a b}{c}", 10.0).err(), Some(NO_SPACE));
        assert_eq!(label("\\dfrac{a}{b c}", 10.0).err(), Some(NO_SPACE));
        assert!(label("\\frac{a b}{c d}", 10.0).is_ok());
    }

    #[test]
    fn identical_calls_give_identical_labels_and_dimensions() {
        let first = label("\\sqrt{x_1}+\\frac{a}{b}", 10.7).unwrap();
        let second = label("\\sqrt{x_1}+\\frac{a}{b}", 10.7).unwrap();
        assert_eq!(first, second);

        let sized = label("x", 10.0).unwrap();
        assert_eq!(sized.width_px, 0.0);
        assert_eq!(sized.height_px, 17.5);
        assert_eq!(sized.depth_px, 7.0);
    }

    #[test]
    fn bold_text_blackboard_underline_and_aligned_labels_work() {
        let aligned = label_aligned(
            r"\text{Solve }\mathbf{J}\,\delta\mathbf{x} = -\mathbf{y}",
            10.0,
            Anchor::MiddleBaseline,
            Color::BLACK,
        )
        .unwrap();
        assert!(aligned.fragment.contains("text-anchor=\"middle\""));
        assert!(aligned.fragment.contains("Solve <tspan font-weight=\"bold\">J</tspan>"));
        assert!(aligned
            .fragment
            .contains("<tspan font-style=\"italic\">δ</tspan><tspan font-weight=\"bold\">x</tspan>"));

        let bold_greek = label(r"\bm{\sigma}_{\bm{1}} \leftarrow \mathbb{C}_\mathrm{e}", 10.0).unwrap();
        assert!(bold_greek
            .fragment
            .contains("<tspan font-style=\"italic\" font-weight=\"bold\">σ</tspan>"));
        assert!(bold_greek.fragment.contains("<tspan font-weight=\"bold\">1</tspan>"));
        assert!(bold_greek.fragment.contains("← ℂ"));

        let under = label(r"\underline{\mathrm{z}}_{\bm{0}}", 10.0).unwrap();
        assert!(under.fragment.contains("<tspan text-decoration=\"underline\">z</tspan>"));

        let norm_check = label(r"\|\mathbf{y}\| \le \mathrm{TOL}", 10.0).unwrap();
        assert!(norm_check.fragment.contains("‖<tspan font-weight=\"bold\">y</tspan>‖ ≤ TOL"));

        let trig = label(r"\tan\,\phi", 10.0).unwrap();
        assert!(trig.fragment.contains("tan <tspan font-style=\"italic\">ϕ</tspan>"));

        let hat = label(r"\hat{\sigma}_1^\star", 10.0).unwrap();
        assert!(hat.fragment.contains("<tspan font-style=\"italic\">σ</tspan><tspan dx=\"-"));
        assert!(hat.fragment.contains("font-style=\"normal\">ˆ</tspan>"));
        assert!(hat.fragment.contains("⋆</tspan>"));

        let hat_beta = label(r"\hat{\beta} = 20", 10.0).unwrap();
        assert!(hat_beta.fragment.contains("dy=\"-2.2\" font-style=\"normal\">ˆ</tspan> <tspan dx=\""));

        let stacked = label(r"\mathbf{C}_{\mathrm{ep}}^{\mathrm{alg}}", 10.0).unwrap();
        assert!(stacked.fragment.contains("ep</tspan><tspan dx=\"-"));
        assert!(stacked.fragment.contains("alg</tspan>"));

        assert_eq!(label(r"\mathbb{a}", 10.0).err(), Some("unsupported blackboard-bold symbol"));
    }

    #[test]
    fn rich_text_renders_mixed_plain_and_inline_math() {
        let svg = render_rich_text(r"Stress $\sigma_{zz}$ (kPa)", [10.0, 20.0], 10.0, Anchor::MiddleBaseline, Color::BLACK);
        assert!(svg.contains("text-anchor=\"middle\""));
        assert!(svg.contains("Stress <tspan font-style=\"italic\">σ</tspan>"));
        assert!(svg.contains("dy=\"-1.584\">(kPa)"));

        let plain = render_rich_text(r"Cost \$50", [0.0, 0.0], 10.0, Anchor::StartBaseline, Color::BLACK);
        assert!(plain.contains(">Cost $50</text>"));

        // A single plain segment bypasses the standalone-fraction branch.
        let only_plain = render_rich_text("plain only", [0.0, 0.0], 10.0, Anchor::StartBaseline, Color::BLACK);
        assert!(only_plain.contains(">plain only</text>"));

        // Tiny font sizes collapse script and accent deltas to zero, exercising the no-shift paths.
        assert!(label("x_1^2", 0.001).is_ok());
        assert!(label(r"\hat{x}", 0.001).is_ok());

        // A delimiter space followed by punctuation is preserved instead of being consumed.
        assert!(label(r"\alpha  ", 10.0).is_ok());

        let fallback = render_rich_text(r"Bad $\notacommand$ ok", [0.0, 0.0], 10.0, Anchor::StartBaseline, Color::BLACK);
        assert!(fallback.contains("Bad \\notacommand ok"));
    }

    #[test]
    fn width_estimators_order_strings_sensibly() {
        let narrow = estimate_text_width("iii", 10.0);
        let wide = estimate_text_width("MMM", 10.0);
        assert!(narrow > 0.0 && wide > narrow * 2.0);
        let math_w = estimate_rich_width(r"$\sigma_{zz}$ (kPa)", 10.0);
        assert!(math_w > 20.0 && math_w < 90.0);

        // Size guards, estimate_math_width (inline, stacked, err), estimate_rich_width (stacked, err).
        assert_eq!(estimate_text_width("x", 0.0), 0.0);
        assert_eq!(estimate_text_width("x", -1.0), 0.0);
        assert_eq!(estimate_text_width("x", f64::NAN), 0.0);
        assert_eq!(estimate_math_width("x", 0.0), 0.0);
        assert!(estimate_math_width("x_1 + y", 10.0) > 0.0);
        assert!(estimate_math_width(r"\dfrac{a+b}{c}", 10.0) > 0.0);
        assert!(estimate_math_width(r"\unknown", 10.0) > 0.0);
        assert_eq!(estimate_rich_width("$x$", 0.0), 0.0);
        assert!(estimate_rich_width(r"$\dfrac{a+b}{c}$", 10.0) > 0.0);
        assert!(estimate_rich_width(r"$\unknown$", 10.0) > 0.0);

        // char_em_width specialized glyph classes.
        let wide_chars = "x\u{0302}a\u{2009}b\u{2005}c\u{2003}d⋅°→←⇒⇐↔∞ιΓΩ₀₉⁰⁹";
        assert!(estimate_text_width(wide_chars, 10.0) > 0.0);
    }

    #[test]
    fn accents_symbols_scripts_barred_and_rich_text_edge_branches() {
        // All AccentKind variants (Hat, Bar, Tilde, Dot) on short/tall/upright/nested bases and in sqrt.
        let acc = label(
            r"\bar{x}\bar{H}\tilde{x}\tilde{H}\dot{x}\dot{H}\hat{\mathrm{x}}\hat{\bar{H}}\hat{x_1}\hat{\sqrt{x}}\hat{x_1^2}\hat{\frac{a}{b}}",
            10.0,
        )
        .unwrap();
        assert!(acc.fragment.contains('ˉ'));
        assert!(acc.fragment.contains("˜"));
        assert!(acc.fragment.contains("˙"));

        let barred_acc = label(r"\sqrt{\hat{x}\bar{1}\tilde{z}\dot{y}}", 10.0).unwrap();
        assert!(barred_acc.fragment.contains("√"));
        let barred_scripts = label(r"\sqrt{x_1^2}", 10.0).unwrap();
        assert!(barred_scripts.fragment.contains("√"));
        let barred_under = label(r"\sqrt{\underline{x}}", 10.0).unwrap();
        assert!(barred_under.fragment.contains("underline overline"));
        let dfrac_scripts = label(r"\dfrac{a}{x_1^2}", 10.0).unwrap();
        assert!(dfrac_scripts.fragment.contains("overline"));

        // Scripts ordering (^ before _, same-side _ _, trailing dx flush, pending_dx consumed by script and across space).
        assert!(label("x^2_1", 10.0).is_ok());
        assert!(label("x_1_2", 10.0).is_ok());
        assert!(label(r"\hat{M}", 10.0).unwrap().fragment.contains("&#x200B;"));
        assert!(label(r"\hat{M}_1", 10.0).is_ok());
        assert!(label(r"\hat{M} \alpha", 10.0).is_ok());
        assert!(label(r"x_{\mathrm{long}}^1 + y", 10.0).is_ok());
        assert!(label(r"x_{\mathrm{long}}^1", 10.0).unwrap().fragment.contains("&#x200B;"));

        // Spacing commands, upright operators, blackboard bold letters, and all lookup symbols.
        let cmds = label(
            r"a\;b\:c\quad\sin\cos\ln\log\exp\max\det\tr\mathbb{AHNPQRZ}\Vert\ell\circ\deg\angle\sum\int\rightarrow\Rightarrow\Leftarrow\leftrightarrow\equiv\in\notin\propto\sim\perp\parallel",
            10.0,
        )
        .unwrap();
        assert!(cmds.fragment.contains("sin"));
        assert!(cmds.fragment.contains("ℝ"));
        assert!(cmds.fragment.contains("⊥"));

        // Error branches in \mathbb and contains_space inside barred runs.
        assert!(label(r"\mathbb{R_1}", 10.0).is_err());
        assert!(label(r"\mathbb{\sqrt{R}}", 10.0).is_err());
        assert!(label(r"\sqrt{\hat{a b}}", 10.0).is_err());
        assert!(label(r"\sqrt{x_{a b}^2}", 10.0).is_err());
        assert!(label(r"\sqrt{x_1^{a b}}", 10.0).is_err());
        assert!(label(r"\sqrt{\frac{a}{b c}}", 10.0).is_err());

        // render_rich_text branches: Bottom anchor, standalone dfrac success & error fallthrough,
        // mixed dfrac, inline render error, empty $$, unclosed $.
        assert!(render_rich_text(r"$\sigma$", [10.0, 20.0], 10.0, Anchor::MiddleBottom, Color::BLACK).contains("σ"));
        assert!(render_rich_text(r"$\dfrac{a}{b}$", [10.0, 20.0], 10.0, Anchor::MiddleBaseline, Color::BLACK).contains("overline"));
        assert!(render_rich_text(r"$\dfrac{a}{x^q}$", [10.0, 20.0], 10.0, Anchor::StartBaseline, Color::BLACK).contains("<text "));
        assert!(render_rich_text(r"v = $\dfrac{a}{b}$", [0.0, 0.0], 10.0, Anchor::StartBaseline, Color::BLACK).contains("v = "));
        assert!(render_rich_text(r"$\sqrt{x^q}$", [0.0, 0.0], 10.0, Anchor::StartBaseline, Color::BLACK).contains("sqrt"));
        assert!(render_rich_text("a$$b", [0.0, 0.0], 10.0, Anchor::StartBaseline, Color::BLACK).contains("ab"));
        assert!(render_rich_text("price $50", [0.0, 0.0], 10.0, Anchor::StartBaseline, Color::BLACK).contains("$50"));
    }

    #[test]
    fn mathcal_emits_libertinus_math_run_and_paper_expressions_parse() {
        let c = label(r"\mathcal{C}", 12.0).unwrap();
        assert_eq!(c.fragment.matches("font-family=\"Libertinus Math\"").count(), 1);
        assert!(c.fragment.contains("<tspan font-family=\"Libertinus Math\">\u{1D49E}</tspan>"));
        // BMP script letters (like B = U+212C, L = U+2112) also route to Libertinus Math and merge with SMP runs.
        let b = label(r"\mathcal{B}", 12.0).unwrap();
        assert_eq!(b.fragment.matches("font-family=\"Libertinus Math\"").count(), 1);
        assert!(b.fragment.contains("<tspan font-family=\"Libertinus Math\">\u{212C}</tspan>"));
        let l = label(r"\mathcal{L}", 12.0).unwrap();
        assert_eq!(l.fragment.matches("font-family=\"Libertinus Math\"").count(), 1);
        assert!(l.fragment.contains("<tspan font-family=\"Libertinus Math\">\u{2112}</tspan>"));
        let cl = label(r"\mathcal{CL}", 12.0).unwrap();
        assert_eq!(cl.fragment.matches("font-family=\"Libertinus Math\"").count(), 1);
        assert!(cl.fragment.contains("<tspan font-family=\"Libertinus Math\">\u{1D49E}\u{2112}</tspan>"));
        // All 26 uppercase letters map cleanly into a single Libertinus Math run (zero bare Serif script capitals).
        let all_upper = label(r"\mathcal{ABCDEFGHIJKLMNOPQRSTUVWXYZ}", 12.0).unwrap();
        assert_eq!(all_upper.fragment.matches("font-family=\"Libertinus Math\"").count(), 1);
        for ch in [
            '\u{212C}', '\u{2130}', '\u{2131}', '\u{210B}', '\u{2110}', '\u{2112}', '\u{2133}', '\u{211B}',
        ] {
            assert!(all_upper.fragment.contains(ch));
        }
        // Plain-text render_rich_text without `$...$` also wraps BMP/SMP script capitals in Libertinus Math.
        let plain_bmp = render_rich_text("Cost \u{2112} and \u{1D49E} end", [0.0, 0.0], 10.0, Anchor::StartBaseline, Color::BLACK);
        assert!(plain_bmp.contains(
            "Cost <tspan font-family=\"Libertinus Math\">\u{2112}</tspan> and <tspan font-family=\"Libertinus Math\">\u{1D49E}</tspan> end"
        ));
        let plain_merged = render_rich_text("\u{1D49E}\u{2112}", [0.0, 0.0], 10.0, Anchor::StartBaseline, Color::BLACK);
        assert!(plain_merged.contains("<tspan font-family=\"Libertinus Math\">\u{1D49E}\u{2112}</tspan>"));
        // Non-uppercase and structured arguments are rejected.
        assert!(label(r"\mathcal{1}", 12.0).is_err());
        assert!(label(r"\mathcal{\sqrt{A}}", 12.0).is_err());

        // Width estimator and tall-glyph check handle script capitals.
        assert!(estimate_rich_width(r"$L_{\mathcal{C}}$", 10.0) > 0.0);
        assert!(label(r"\hat{\mathcal{C}}", 12.0).is_ok());

        // Manuscript math expressions all parse and render cleanly.
        for expr in [
            r"\sigma_\theta^{\mathrm{res}}(a)",
            r"\bar{u}_y",
            r"\|\phi\|_\infty",
            r"D_{\mathbf{1}}",
            r"(\mathbf{u}_k, \lambda_k)",
            r"\dot{\mathbf{u}}",
        ] {
            let lbl = label(expr, 11.0).unwrap_or_else(|e| panic!("failed to parse `{expr}`: {e}"));
            assert!(lbl.fragment.starts_with("<text "));
        }
    }
}
