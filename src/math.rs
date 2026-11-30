//! A tiny LaTeX subset typeset into a [`Label`].
//!
//! The module turns a small math expression into one SVG `<text>` element with nested
//! `<tspan>`s, ready for [`Canvas::label`](crate::Canvas::label). It reads no font metrics
//! and invokes no external tool, so it cannot report an advance width.
//!
//! Supported constructs:
//!
//! - Greek letters (`\alpha`, `\Gamma`, ...) and the operators `\pm`, `\mp`, `\cdot`,
//!   `\times`, `\le`, `\ge`, `\ne`, `\approx`, `\to`, `\infty`, `\partial`, `\nabla`.
//! - Scripts `_x`, `_{ab}`, `^x`, `^{ab}` at 0.72em, with relative `dy` shifts.
//! - `\sqrt{x}`, which draws the radical glyph and an overline over the radicand.
//! - `\frac{a}{b}`, an inline solidus `a/b`.
//! - `\dfrac{a}{b}`, a stacked fraction that may only end the expression.
//! - `\mathrm{...}`, an upright run.
//! - Any other character is literal text and is XML-escaped.
//!
//! Latin and Greek letters are italic; digits, operators, punctuation, and `\mathrm`
//! runs are upright. A barred run (a radicand or a `\dfrac` part) may not contain a
//! space, because librsvg stops an overline at the first space; scripts inside a barred
//! run are written with Unicode subscript and superscript characters, since a shifted
//! `<tspan>` would break the bar.

use crate::canvas::{escape, fmt_number, Label};

/// A static error message returned by [`label`].
pub type StrError = &'static str;

/// Scale of a script relative to the enclosing run.
const SCRIPT_SCALE: f64 = 0.72;

/// Baseline shift of a subscript, in ems of the small size.
const SUBSCRIPT_DY: f64 = 0.22;

/// Baseline shift of a superscript, in ems of the small size.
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
const DIVIDED_LAST: StrError = "\\dfrac must be the final element of the expression";

/// Typesets a limited math expression into a label ready for `Canvas::label`.
///
/// The label is anchored with `Anchor::StartBaseline`; its width is not measured, so
/// anchors that shift by width are not supported. The reported width is `0.0`, and the
/// height and depth are fixed approximations of 1.75em and 0.7em, not measurements.
///
/// A `\dfrac` may only end the expression, because the pen cannot advance past it. Its
/// stack is centered on the label origin; no font metrics are available to place it at
/// an arbitrary pen position.
///
/// # Errors
///
/// Returns a static message for an unknown command, unbalanced braces, an empty
/// argument, a missing braced argument, a `\dfrac` followed by more text, or a space
/// inside a barred run.
pub fn label(expr: &str, size_px: f64) -> Result<Label, StrError> {
    if !size_px.is_finite() || size_px <= 0.0 {
        return Err("font size must be finite and positive");
    }
    let nodes = Parser::new(expr).parse()?;
    let mut fragment = format!(
        "<text x=\"0\" y=\"0\" font-family=\"Libertinus Serif\" font-size=\"{}\" fill=\"#000000\" text-anchor=\"start\" dominant-baseline=\"auto\">",
        fmt_number(size_px)
    );
    render(&nodes, size_px, &mut fragment)?;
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
enum Style {
    Italic,
    Upright,
}

/// One parsed element of an expression.
enum Node {
    /// Literal text with a fixed style.
    Run(String, Style),
    /// A subscript or superscript.
    Script { superscript: bool, body: Vec<Node> },
    /// A radical with its radicand.
    Sqrt(Vec<Node>),
    /// An inline fraction.
    Frac { numerator: Vec<Node>, denominator: Vec<Node> },
    /// A stacked fraction.
    Dfrac { numerator: Vec<Node>, denominator: Vec<Node> },
}

/// Parses an expression into nodes.
struct Parser<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self { input, pos: 0 }
    }

    fn parse(mut self) -> Result<Vec<Node>, StrError> {
        let nodes = self.parse_sequence(true, false)?;
        if self.pos != self.input.len() {
            return Err("unbalanced braces");
        }
        Ok(nodes)
    }

    /// Parses until the end of the input or an unmatched closing brace.
    fn parse_sequence(&mut self, top_level: bool, upright: bool) -> Result<Vec<Node>, StrError> {
        let mut nodes = Vec::new();
        while let Some(ch) = self.peek() {
            if ch == '}' {
                break;
            }
            self.bump();
            match ch {
                '\\' => self.parse_command(&mut nodes, top_level, upright)?,
                '_' | '^' => {
                    let superscript = ch == '^';
                    let body = self.parse_script_argument(upright)?;
                    nodes.push(Node::Script { superscript, body });
                }
                '{' => {
                    let group = self.parse_group(upright, false)?;
                    nodes.extend(group);
                }
                other => push_run(&mut nodes, other, style_for(other, upright)),
            }
        }
        Ok(nodes)
    }

    /// Parses the body of a brace group whose opening brace has been consumed.
    fn parse_group(&mut self, upright: bool, argument: bool) -> Result<Vec<Node>, StrError> {
        let nodes = self.parse_sequence(false, upright)?;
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
    fn parse_argument(&mut self, upright: bool) -> Result<Vec<Node>, StrError> {
        if self.peek() != Some('{') {
            return Err("expected a braced argument");
        }
        self.bump();
        self.parse_group(upright, true)
    }

    /// Parses the argument of `_` or `^`: a brace group or one token.
    fn parse_script_argument(&mut self, upright: bool) -> Result<Vec<Node>, StrError> {
        match self.peek() {
            None => Err("empty argument"),
            Some('{') => {
                self.bump();
                self.parse_group(upright, true)
            }
            Some('}') => Err("empty argument"),
            Some('\\') => {
                self.bump();
                let mut body = Vec::new();
                self.parse_command(&mut body, false, upright)?;
                Ok(body)
            }
            Some(ch) => {
                self.bump();
                Ok(vec![Node::Run(ch.to_string(), style_for(ch, upright))])
            }
        }
    }

    /// Parses one command after its backslash has been consumed.
    fn parse_command(&mut self, nodes: &mut Vec<Node>, top_level: bool, upright: bool) -> Result<(), StrError> {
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
            return Err("unknown command");
        }
        if let Some(ch) = lookup(name) {
            push_run(nodes, ch, style_for(ch, upright));
            return Ok(());
        }
        match name {
            "sqrt" => {
                let body = self.parse_argument(upright)?;
                reject_space(&body)?;
                nodes.push(Node::Sqrt(body));
            }
            "frac" => {
                let numerator = self.parse_argument(upright)?;
                let denominator = self.parse_argument(upright)?;
                nodes.push(Node::Frac { numerator, denominator });
            }
            "dfrac" => {
                if !top_level {
                    return Err(DIVIDED_LAST);
                }
                let numerator = self.parse_argument(upright)?;
                let denominator = self.parse_argument(upright)?;
                reject_space(&numerator)?;
                reject_space(&denominator)?;
                if self.peek().is_some() {
                    return Err(DIVIDED_LAST);
                }
                nodes.push(Node::Dfrac { numerator, denominator });
            }
            "mathrm" => {
                let run = self.parse_argument(true)?;
                nodes.extend(run);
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
}

/// Matches a command name to its character, if it is a Greek letter or a symbol.
fn lookup(name: &str) -> Option<char> {
    Some(match name {
        "alpha" => 'α',
        "beta" => 'β',
        "gamma" => 'γ',
        "delta" => 'δ',
        "epsilon" => 'ϵ',
        "varepsilon" => 'ε',
        "eta" => 'η',
        "theta" => 'θ',
        "lambda" => 'λ',
        "mu" => 'μ',
        "nu" => 'ν',
        "xi" => 'ξ',
        "rho" => 'ρ',
        "sigma" => 'σ',
        "tau" => 'τ',
        "phi" => 'ϕ',
        "varphi" => 'φ',
        "chi" => 'χ',
        "psi" => 'ψ',
        "omega" => 'ω',
        "Gamma" => 'Γ',
        "Delta" => 'Δ',
        "Theta" => 'Θ',
        "Lambda" => 'Λ',
        "Xi" => 'Ξ',
        "Pi" => 'Π',
        "Sigma" => 'Σ',
        "Phi" => 'Φ',
        "Psi" => 'Ψ',
        "Omega" => 'Ω',
        "pm" => '±',
        "mp" => '∓',
        "cdot" => '⋅',
        "times" => '×',
        "le" => '≤',
        "ge" => '≥',
        "ne" => '≠',
        "approx" => '≈',
        "to" => '→',
        "infty" => '∞',
        "partial" => '∂',
        "nabla" => '∇',
        _ => return None,
    })
}

/// Returns the style of a literal character.
fn style_for(ch: char, upright: bool) -> Style {
    if !upright && is_letter(ch) {
        Style::Italic
    } else {
        Style::Upright
    }
}

/// Returns whether `ch` is a Latin or Greek letter.
fn is_letter(ch: char) -> bool {
    ch.is_ascii_alphabetic() || matches!(ch, '\u{0370}'..='\u{03FF}' | '\u{1F00}'..='\u{1FFF}')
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
        Node::Dfrac { numerator, denominator } => contains_space(numerator) || contains_space(denominator),
    })
}

/// Writes the nodes of an expression.
fn render(nodes: &[Node], size_px: f64, out: &mut String) -> Result<(), StrError> {
    for node in nodes {
        match node {
            Node::Run(text, style) => render_run(text, *style, false, out),
            Node::Script { superscript, body } => {
                let dy = if *superscript { SUPERSCRIPT_DY } else { SUBSCRIPT_DY };
                out.push_str(&format!(
                    "<tspan dy=\"{}em\" font-size=\"{}em\">",
                    fmt_number(dy),
                    fmt_number(SCRIPT_SCALE)
                ));
                render(body, size_px, out)?;
                out.push_str("</tspan>");
            }
            Node::Sqrt(body) => {
                out.push_str(&escape("√"));
                render_barred(body, out)?;
            }
            Node::Frac { numerator, denominator } => {
                render(numerator, size_px, out)?;
                out.push_str(&escape("/"));
                render(denominator, size_px, out)?;
            }
            Node::Dfrac { numerator, denominator } => {
                render_fraction_part(numerator, NUMERATOR_DY * size_px, false, size_px, out)?;
                render_fraction_part(denominator, DENOMINATOR_DY * size_px, true, size_px, out)?;
            }
        }
    }
    Ok(())
}

/// Writes the leaf runs of a barred region, with an overline on every leaf.
///
/// An overline on a wrapper that holds nested `<tspan>`s is not drawn by librsvg, and a
/// shifted `<tspan>` moves the text away from the bar, so the leaves carry the
/// decoration themselves and scripts become Unicode characters.
fn render_barred(nodes: &[Node], out: &mut String) -> Result<(), StrError> {
    for node in nodes {
        match node {
            Node::Run(text, style) => render_run(text, *style, true, out),
            Node::Script { superscript, body } => {
                let text = unicode_script_run(body, *superscript)?;
                render_run(&text, Style::Upright, true, out);
            }
            Node::Sqrt(body) => {
                render_run("√", Style::Upright, true, out);
                render_barred(body, out)?;
            }
            Node::Frac { numerator, denominator } => {
                render_barred(numerator, out)?;
                render_run("/", Style::Upright, true, out);
                render_barred(denominator, out)?;
            }
            Node::Dfrac { .. } => return Err(DIVIDED_LAST),
        }
    }
    Ok(())
}

/// Writes one part of a stacked fraction centered on the label origin.
fn render_fraction_part(nodes: &[Node], y_px: f64, barred: bool, size_px: f64, out: &mut String) -> Result<(), StrError> {
    out.push_str(&format!(
        "<tspan x=\"{}\" y=\"{}\" text-anchor=\"middle\">",
        fmt_number(0.0),
        fmt_number(y_px)
    ));
    if barred {
        render_barred(nodes, out)?;
    } else {
        render(nodes, size_px, out)?;
    }
    out.push_str("</tspan>");
    Ok(())
}

/// Writes one leaf run, wrapped when it is italic or carries an overline.
fn render_run(text: &str, style: Style, overline: bool, out: &mut String) {
    if style == Style::Italic || overline {
        out.push_str("<tspan");
        if style == Style::Italic {
            out.push_str(" font-style=\"italic\"");
        }
        if overline {
            out.push_str(" text-decoration=\"overline\"");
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

    fn wrap(content: &str, size: &str) -> String {
        format!(
            "<text x=\"0\" y=\"0\" font-family=\"Libertinus Serif\" font-size=\"{size}\" fill=\"#000000\" text-anchor=\"start\" dominant-baseline=\"auto\">{content}</text>"
        )
    }

    #[test]
    fn greek_letters_are_italic() {
        let fragment = label("\\alpha \\beta \\Gamma \\Omega", 10.0).unwrap().fragment;
        assert_eq!(
            fragment,
            wrap(
                "<tspan font-style=\"italic\">α</tspan> <tspan font-style=\"italic\">β</tspan> <tspan font-style=\"italic\">Γ</tspan> <tspan font-style=\"italic\">Ω</tspan>",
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
    fn a_single_variable_is_italic() {
        let fragment = label("x", 10.0).unwrap().fragment;
        assert_eq!(fragment, wrap("<tspan font-style=\"italic\">x</tspan>", "10"));
    }

    #[test]
    fn a_mathrm_run_is_upright() {
        let fragment = label("\\mathrm{max}", 10.0).unwrap().fragment;
        assert_eq!(fragment, wrap("max", "10"));
    }

    #[test]
    fn a_subscript_is_lowered_and_small() {
        let fragment = label("x_1", 10.0).unwrap().fragment;
        assert_eq!(
            fragment,
            wrap(
                "<tspan font-style=\"italic\">x</tspan><tspan dy=\"0.22em\" font-size=\"0.72em\">1</tspan>",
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
                "<tspan font-style=\"italic\">x</tspan><tspan dy=\"-0.38em\" font-size=\"0.72em\">2</tspan>",
                "10"
            )
        );
    }

    #[test]
    fn a_nested_script_nests_the_shifts() {
        let fragment = label("x^{a_b}", 10.0).unwrap().fragment;
        assert_eq!(
            fragment,
            wrap(
                "<tspan font-style=\"italic\">x</tspan><tspan dy=\"-0.38em\" font-size=\"0.72em\"><tspan font-style=\"italic\">a</tspan><tspan dy=\"0.22em\" font-size=\"0.72em\"><tspan font-style=\"italic\">b</tspan></tspan></tspan>",
                "10"
            )
        );
    }

    #[test]
    fn frac_is_an_inline_solidus() {
        let fragment = label("\\frac{a}{b}", 10.0).unwrap().fragment;
        assert_eq!(
            fragment,
            wrap("<tspan font-style=\"italic\">a</tspan>/<tspan font-style=\"italic\">b</tspan>", "10")
        );
    }

    #[test]
    fn dfrac_stacks_both_parts_centered() {
        let fragment = label("\\dfrac{a}{b}", 10.0).unwrap().fragment;
        assert_eq!(
            fragment,
            wrap(
                "<tspan x=\"0\" y=\"-10\" text-anchor=\"middle\"><tspan font-style=\"italic\">a</tspan></tspan><tspan x=\"0\" y=\"3.5\" text-anchor=\"middle\"><tspan font-style=\"italic\" text-decoration=\"overline\">b</tspan></tspan>",
                "10"
            )
        );
    }

    #[test]
    fn dfrac_may_end_a_longer_expression() {
        let fragment = label("x+\\dfrac{a}{b}", 10.0).unwrap().fragment;
        assert_eq!(
            fragment,
            wrap(
                "<tspan font-style=\"italic\">x</tspan>+<tspan x=\"0\" y=\"-10\" text-anchor=\"middle\"><tspan font-style=\"italic\">a</tspan></tspan><tspan x=\"0\" y=\"3.5\" text-anchor=\"middle\"><tspan font-style=\"italic\" text-decoration=\"overline\">b</tspan></tspan>",
                "10"
            )
        );
    }

    #[test]
    fn sqrt_bars_the_radicand_with_a_unicode_subscript() {
        let fragment = label("\\sqrt{x_1}", 10.0).unwrap().fragment;
        assert_eq!(
            fragment,
            wrap(
                "√<tspan font-style=\"italic\" text-decoration=\"overline\">x</tspan><tspan text-decoration=\"overline\">₁</tspan>",
                "10"
            )
        );
        assert!(!fragment.contains("dy="), "a barred run must not use a shifted tspan");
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
    fn unbalanced_braces_are_rejected() {
        assert_eq!(label("x_{a", 10.0).err(), Some("unbalanced braces"));
        assert_eq!(label("{x", 10.0).err(), Some("unbalanced braces"));
        assert_eq!(label("x}", 10.0).err(), Some("unbalanced braces"));
    }

    #[test]
    fn empty_arguments_are_rejected() {
        assert_eq!(label("\\sqrt{}", 10.0).err(), Some("empty argument"));
        assert_eq!(label("\\dfrac{}{b}", 10.0).err(), Some("empty argument"));
    }

    #[test]
    fn unknown_commands_are_rejected() {
        assert_eq!(label("\\unknown", 10.0).err(), Some("unknown command"));
    }

    #[test]
    fn dfrac_must_be_the_final_element() {
        assert_eq!(label("\\dfrac{a}{b}+x", 10.0).err(), Some(DIVIDED_LAST));
        assert_eq!(label("\\dfrac{a}{b} x", 10.0).err(), Some(DIVIDED_LAST));
    }

    #[test]
    fn barred_runs_reject_spaces() {
        assert_eq!(label("\\sqrt{x y}", 10.0).err(), Some(NO_SPACE));
        assert_eq!(label("\\dfrac{a b}{c}", 10.0).err(), Some(NO_SPACE));
        assert_eq!(label("\\dfrac{a}{b c}", 10.0).err(), Some(NO_SPACE));
        assert!(label("\\frac{a b}{c d}", 10.0).is_ok());
    }

    #[test]
    fn identical_calls_give_identical_fragments() {
        let first = label("\\sqrt{x_1}+\\dfrac{a}{b}", 10.7).unwrap();
        let second = label("\\sqrt{x_1}+\\dfrac{a}{b}", 10.7).unwrap();
        assert_eq!(first.fragment, second.fragment);
    }

    #[test]
    fn dimensions_are_zero_width_and_finite() {
        let label = label("x", 10.0).unwrap();
        assert_eq!(label.width_px, 0.0);
        assert_eq!(label.height_px, 17.5);
        assert_eq!(label.depth_px, 7.0);
    }
}
