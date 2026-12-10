//! A tiny LaTeX subset typeset into a [`Label`].
//!
//! The module turns a small math expression into one SVG `<text>` element with nested
//! `<tspan>`s, ready for [`Canvas::label`](crate::Canvas::label). It reads no font metrics
//! and invokes no external tool, so it cannot report an advance width.
//!
//! Supported constructs:
//!
//! - Greek letters (`\alpha` through `\omega`, `\Gamma` through `\Omega`, plus `\varepsilon`,
//!   `\vartheta`, `\varrho`, `\varsigma`, and `\varphi`) and the operators `\pm`, `\mp`,
//!   `\cdot`, `\times`, `\le`, `\ge`, `\ne`, `\approx`, `\to`, `\rightarrow`, `\leftarrow`,
//!   `\Rightarrow`, `\Leftarrow`, `\leftrightarrow`, `\equiv`, `\in`, `\notin`, `\Vert`,
//!   `\|`, `\infty`, `\partial`, `\nabla`, plus spacing commands `\,`, `\;`, `\:`, `\quad`.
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
use crate::style::Color;

/// A static error message returned by [`label`] and [`label_color`].
pub type StrError = &'static str;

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
/// Place the returned label with [`Anchor::StartBaseline`]
/// (or centered on the origin for a standalone `\dfrac`); its width is not measured, so
/// anchors that shift by width have no horizontal effect. The reported width is `0.0`,
/// and the height and depth are fixed approximations of 1.75em and 0.7em.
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
    let text_anchor = match anchor {
        Anchor::StartBaseline | Anchor::StartTop | Anchor::StartBottom => "start",
        Anchor::MiddleBaseline | Anchor::MiddleTop | Anchor::MiddleBottom => "middle",
        Anchor::EndBaseline | Anchor::EndTop | Anchor::EndBottom => "end",
    };
    let mut fragment = format!(
        "<text x=\"0\" y=\"0\" font-family=\"Libertinus Serif\" font-size=\"{}\" fill=\"{}\" text-anchor=\"{}\" dominant-baseline=\"auto\">",
        fmt_number(size_px),
        color.to_hex(),
        text_anchor
    );
    match parsed {
        Expr::Inline(nodes) => {
            let mut current_y = 0.0;
            render(&nodes, size_px, 0.0, &mut current_y, &mut fragment)?;
        }
        Expr::Stacked { numerator, denominator } => {
            render_fraction_part(&numerator, NUMERATOR_DY * size_px, false, size_px, &mut fragment)?;
            render_fraction_part(&denominator, DENOMINATOR_DY * size_px, true, size_px, &mut fragment)?;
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

/// One inline element of an expression.
enum Node {
    /// Literal text with a fixed style.
    Run(String, Style),
    /// A subscript or superscript.
    Script { superscript: bool, body: Vec<Node> },
    /// A radical with its radicand.
    Sqrt(Vec<Node>),
    /// An inline fraction.
    Frac { numerator: Vec<Node>, denominator: Vec<Node> },
}

/// Parses an expression into an [`Expr`].
struct Parser<'a> {
    input: &'a str,
    pos: usize,
    stacked: Option<(Vec<Node>, Vec<Node>)>,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            pos: 0,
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
            "sin" | "cos" | "tan" | "ln" | "exp" | "min" | "max" | "det" | "tr" => {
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
            "bm" => {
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

/// Appends a character, merging it with the previous run when the style matches.
fn push_run(nodes: &mut Vec<Node>, ch: char, style: Style) {
    if let Some(Node::Run(text, previous)) = nodes.last_mut() {
        if *previous == style {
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
        Node::Script { body, .. } => contains_space(body),
        Node::Sqrt(body) => contains_space(body),
        Node::Frac { numerator, denominator } => contains_space(numerator) || contains_space(denominator),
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

/// Writes the inline nodes of an expression while tracking the active SVG `y` baseline in pixels.
///
/// In SVG, a `dy` attribute on `<tspan>` shifts the text pen persistently for every
/// glyph that follows in the enclosing `<text>`. Tracking `current_y` against the
/// enclosing `baseline_y` lets subsequent runs and sibling scripts emit the exact
/// compensating `dy` needed to land on their intended baselines.
fn render(nodes: &[Node], font_size_px: f64, baseline_y: f64, current_y: &mut f64, out: &mut String) -> Result<(), StrError> {
    for node in nodes {
        match node {
            Node::Run(text, style) => render_positioned_run(text, *style, baseline_y, current_y, out),
            Node::Script { superscript, body } => {
                let script_size = font_size_px * SCRIPT_SCALE;
                let shift = if *superscript { SUPERSCRIPT_DY } else { SUBSCRIPT_DY };
                let script_baseline = baseline_y + shift * script_size;
                if let Some((dy_text, applied)) = snap_delta(script_baseline, *current_y) {
                    out.push_str(&format!("<tspan dy=\"{dy_text}\" font-size=\"{}em\">", fmt_number(SCRIPT_SCALE)));
                    *current_y += applied;
                } else {
                    out.push_str(&format!("<tspan font-size=\"{}em\">", fmt_number(SCRIPT_SCALE)));
                }
                render(body, script_size, script_baseline, current_y, out)?;
                out.push_str("</tspan>");
            }
            Node::Sqrt(body) => {
                let upright = Style {
                    italic: false,
                    bold: false,
                    underline: false,
                };
                render_positioned_run("√", upright, baseline_y, current_y, out);
                render_barred(body, out)?;
            }
            Node::Frac { numerator, denominator } => {
                render(numerator, font_size_px, baseline_y, current_y, out)?;
                let upright = Style {
                    italic: false,
                    bold: false,
                    underline: false,
                };
                render_positioned_run("/", upright, baseline_y, current_y, out);
                render(denominator, font_size_px, baseline_y, current_y, out)?;
            }
        }
    }
    Ok(())
}

/// Writes a non-barred run at `baseline_y`, keeping whitespace outside any `dy`-shifted `<tspan>`.
///
/// Under SVG's default whitespace handling, librsvg strips a leading space at the start
/// of a positioned `<tspan>`. Emitting leading and trailing spaces outside the shifted
/// `<tspan>` preserves word spacing while applying `dy` on the first visible glyph.
fn render_positioned_run(text: &str, style: Style, baseline_y: f64, current_y: &mut f64, out: &mut String) {
    let Some((dy_text, applied)) = snap_delta(baseline_y, *current_y) else {
        render_run(text, style, false, None, out);
        return;
    };
    let trimmed_start = text.trim_start_matches(char::is_whitespace);
    let leading_len = text.len() - trimmed_start.len();
    if leading_len > 0 {
        out.push_str(&escape(&text[..leading_len]));
    }
    if !trimmed_start.is_empty() {
        let core = trimmed_start.trim_end_matches(char::is_whitespace);
        let trailing = &trimmed_start[core.len()..];
        render_run(core, style, false, Some(&dy_text), out);
        if !trailing.is_empty() {
            out.push_str(&escape(trailing));
        }
        *current_y += applied;
    }
}

/// Writes the leaf runs of a barred region, with an overline on every leaf.
///
/// An overline on a wrapper that holds nested `<tspan>`s is not drawn by librsvg, and a
/// shifted `<tspan>` moves the text away from the bar, so the leaves carry the
/// decoration themselves and scripts become Unicode characters.
fn render_barred(nodes: &[Node], out: &mut String) -> Result<(), StrError> {
    let plain = Style {
        italic: false,
        bold: false,
        underline: false,
    };
    for node in nodes {
        match node {
            Node::Run(text, style) => render_run(text, *style, true, None, out),
            Node::Script { superscript, body } => {
                let text = unicode_script_run(body, *superscript)?;
                render_run(&text, plain, true, None, out);
            }
            Node::Sqrt(body) => {
                render_run("√", plain, true, None, out);
                render_barred(body, out)?;
            }
            Node::Frac { numerator, denominator } => {
                render_barred(numerator, out)?;
                render_run("/", plain, true, None, out);
                render_barred(denominator, out)?;
            }
        }
    }
    Ok(())
}

/// Writes one part of a stacked fraction centered on the label origin.
fn render_fraction_part(nodes: &[Node], y_px: f64, barred: bool, size_px: f64, out: &mut String) -> Result<(), StrError> {
    let y_text = fmt_number(y_px);
    let part_baseline = y_text.parse::<f64>().unwrap_or(0.0);
    out.push_str(&format!("<tspan x=\"0\" y=\"{y_text}\" text-anchor=\"middle\">"));
    if barred {
        render_barred(nodes, out)?;
    } else {
        let mut current_y = part_baseline;
        render(nodes, size_px, part_baseline, &mut current_y, out)?;
    }
    out.push_str("</tspan>");
    Ok(())
}

/// Writes one leaf run, wrapped in `<tspan>` when styled, underlined, overlined, or shifted.
fn render_run(text: &str, style: Style, overline: bool, dy: Option<&str>, out: &mut String) {
    if style.italic || style.bold || style.underline || overline || dy.is_some() {
        out.push_str("<tspan");
        if let Some(dy_text) = dy {
            out.push_str(" dy=\"");
            out.push_str(dy_text);
            out.push('"');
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
                "<tspan font-style=\"italic\">x</tspan><tspan dy=\"1.584\" font-size=\"0.72em\">1</tspan><tspan dy=\"-4.32\" font-size=\"0.72em\">2</tspan> <tspan dy=\"2.736\">+</tspan> <tspan font-style=\"italic\">α</tspan>",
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
                "<tspan font-style=\"italic\">x</tspan><tspan dy=\"1.584\" font-size=\"0.72em\"><tspan font-style=\"italic\">α</tspan></tspan><tspan dy=\"-4.32\" font-size=\"0.72em\"><tspan font-style=\"italic\">β</tspan></tspan>",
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

        assert_eq!(label(r"\mathbb{a}", 10.0).err(), Some("unsupported blackboard-bold symbol"));
    }
}
