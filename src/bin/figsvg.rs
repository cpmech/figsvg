//! Zero-dependency CLI for `figsvg`, designed for coding agents and reproducible pipelines.
//!
//! Subcommands:
//! - `figsvg render [spec.json | -] [-o out.svg]`
//! - `figsvg plot data.csv --x <col> --y <col1,col2,...> [-o out.svg] [options]`
//! - `figsvg schema`

#![forbid(unsafe_code)]

use std::io::{self, Read};
use std::path::Path;
use std::process::ExitCode;

use figsvg::spec::{parse_csv, parse_legend_pos, render_json_with_base, SPEC_SCHEMA};
use figsvg::{Axes, Color, Figure, LegendPos};

const USAGE: &str = "\
figsvg — Pure-Rust publication SVG figure & plot generator (zero dependencies)

USAGE:
  figsvg render [spec.json | -] [-o out.svg]
  figsvg plot <data.csv | -> --x <col> --y <col1,col2,...> [OPTIONS]
  figsvg schema
  figsvg --help

PLOT OPTIONS:
  -o, --output <path>     Write SVG to file (default: stdout)
  --x <col>               X column name or 0-based index (default: 0)
  --y <c1,c2,...>         Comma-separated Y column names or indices (default: 1)
  --labels <l1,l2,...>    Comma-separated legend labels
  --width <px>            Figure width in pixels (default: 420)
  --height <px>           Figure height in pixels (default: 280)
  --title <text>          Plot title (supports inline $...$ math)
  --xlabel <text>         X-axis label (supports inline $...$ math)
  --ylabel <text>         Y-axis label (supports inline $...$ math)
  --grid                  Enable major grid lines
  --log-x                 Use base-10 log scale on x-axis
  --log-y                 Use base-10 log scale on y-axis
  --x-break <from,to>     Collapse x-axis interval [from, to] with a Z break
  --y-break <from,to>     Collapse y-axis interval [from, to] with a Z break
  --open-frame            Use open left+bottom spines
  --legend <pos>          Legend position (best, upper_right, outside_top, ...)
  --bg <color|none>       Page background color (default #ffffff; none for transparent)
";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("figsvg error: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        print!("{USAGE}");
        return Ok(());
    };
    match cmd {
        "-h" | "--help" | "help" => {
            print!("{USAGE}");
            Ok(())
        }
        "schema" => {
            print!("{SPEC_SCHEMA}");
            Ok(())
        }
        "render" => cmd_render(&args[1..]),
        "plot" => cmd_plot(&args[1..]),
        other => Err(format!("unknown subcommand `{other}` (run `figsvg --help`)")),
    }
}

fn cmd_render(args: &[String]) -> Result<(), String> {
    let mut input: Option<String> = None;
    let mut output: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(());
            }
            "-o" | "--output" => {
                i += 1;
                let path = args.get(i).ok_or_else(|| "missing path after -o/--output".to_string())?;
                output = Some(path.clone());
            }
            arg if arg.starts_with('-') && arg != "-" => {
                return Err(format!("unknown option `{arg}`"));
            }
            arg => {
                if input.is_none() {
                    input = Some(arg.to_string());
                } else {
                    return Err(format!("unexpected argument `{arg}`"));
                }
            }
        }
        i += 1;
    }

    let (json_text, base_dir) = match input.as_deref() {
        None | Some("-") => {
            let mut buf = String::new();
            io::stdin().read_to_string(&mut buf).map_err(|e| format!("failed reading stdin: {e}"))?;
            (buf, None)
        }
        Some(path) => {
            let p = Path::new(path);
            let buf = std::fs::read_to_string(p).map_err(|e| format!("cannot read `{path}`: {e}"))?;
            (buf, p.parent().map(Path::to_path_buf))
        }
    };

    let svg = render_json_with_base(&json_text, base_dir.as_deref())?;
    write_output(&svg, output.as_deref())
}

fn cmd_plot(args: &[String]) -> Result<(), String> {
    let mut csv_path: Option<String> = None;
    let mut x_col = "0".to_string();
    let mut y_cols = vec!["1".to_string()];
    let mut labels: Vec<String> = Vec::new();
    let mut output: Option<String> = None;
    let mut width = 420.0;
    let mut height = 280.0;
    let mut title = String::new();
    let mut xlabel: Option<String> = None;
    let mut ylabel: Option<String> = None;
    let mut grid = false;
    let mut log_x = false;
    let mut log_y = false;
    let mut x_break: Option<(f64, f64)> = None;
    let mut y_break: Option<(f64, f64)> = None;
    let mut open_frame = false;
    let mut legend_pos: Option<LegendPos> = None;
    let mut bg: Option<Option<Color>> = None;

    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        let next = |idx: &mut usize, name: &str| -> Result<String, String> {
            *idx += 1;
            args.get(*idx).cloned().ok_or_else(|| format!("missing value for {name}"))
        };
        match flag {
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(());
            }
            "-o" | "--output" => output = Some(next(&mut i, flag)?),
            "--x" => x_col = next(&mut i, flag)?,
            "--y" => {
                let raw = next(&mut i, flag)?;
                y_cols = raw.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                if y_cols.is_empty() {
                    return Err("--y requires at least one column selector".to_string());
                }
            }
            "--labels" => {
                let raw = next(&mut i, flag)?;
                labels = raw.split(',').map(|s| s.trim().to_string()).collect();
            }
            "--width" => {
                let raw = next(&mut i, flag)?;
                width = raw.parse::<f64>().map_err(|_| format!("invalid --width `{raw}`"))?;
                if !width.is_finite() || width <= 0.0 {
                    return Err(format!("--width must be finite and positive, got `{raw}`"));
                }
            }
            "--height" => {
                let raw = next(&mut i, flag)?;
                height = raw.parse::<f64>().map_err(|_| format!("invalid --height `{raw}`"))?;
                if !height.is_finite() || height <= 0.0 {
                    return Err(format!("--height must be finite and positive, got `{raw}`"));
                }
            }
            "--title" => title = next(&mut i, flag)?,
            "--xlabel" => xlabel = Some(next(&mut i, flag)?),
            "--ylabel" => ylabel = Some(next(&mut i, flag)?),
            "--grid" => grid = true,
            "--log-x" => log_x = true,
            "--log-y" => log_y = true,
            "--x-break" => x_break = Some(parse_break_pair(&next(&mut i, flag)?, "--x-break")?),
            "--y-break" => y_break = Some(parse_break_pair(&next(&mut i, flag)?, "--y-break")?),
            "--open-frame" => open_frame = true,
            "--legend" => {
                let raw = next(&mut i, flag)?;
                legend_pos = Some(parse_legend_pos(&raw)?);
            }
            "--bg" => {
                let raw = next(&mut i, flag)?;
                bg = if raw.eq_ignore_ascii_case("none") || raw.eq_ignore_ascii_case("transparent") {
                    Some(None)
                } else {
                    Some(Some(Color::parse(&raw).map_err(|e| format!("--bg `{raw}`: {e}"))?))
                };
            }
            other if other.starts_with('-') && other != "-" => {
                return Err(format!("unknown option `{other}`"));
            }
            positional => {
                if csv_path.is_none() {
                    csv_path = Some(positional.to_string());
                } else {
                    return Err(format!("unexpected argument `{positional}`"));
                }
            }
        }
        i += 1;
    }

    let Some(csv_path) = csv_path else {
        return Err("missing CSV file path (usage: figsvg plot data.csv --x 0 --y 1)".to_string());
    };
    let text = if csv_path == "-" {
        let mut buf = String::new();
        io::stdin().read_to_string(&mut buf).map_err(|e| format!("failed reading stdin: {e}"))?;
        buf
    } else {
        std::fs::read_to_string(&csv_path).map_err(|e| format!("cannot read `{csv_path}`: {e}"))?
    };
    let table = parse_csv(&text)?;
    let x = table.column(&x_col)?;

    let mut fig = Figure::new(width, height);
    if let Some(bg_color) = bg {
        fig.background(bg_color);
    }
    let ax: &mut Axes = fig.axes(0, 0);
    ax.grid(grid).log_x(log_x).log_y(log_y);
    if let Some((b0, b1)) = x_break {
        ax.x_break(b0, b1);
    }
    if let Some((b0, b1)) = y_break {
        ax.y_break(b0, b1);
    }
    if open_frame {
        ax.open_frame();
    }
    if !title.is_empty() {
        ax.title(&title);
    }
    ax.xlabel(&xlabel.unwrap_or_else(|| table.header_for(&x_col)));
    if let Some(yl) = ylabel {
        ax.ylabel(&yl);
    } else if y_cols.len() == 1 {
        ax.ylabel(&table.header_for(&y_cols[0]));
    }

    for (idx, yc) in y_cols.iter().enumerate() {
        let y = table.column(yc)?;
        let lbl = labels.get(idx).filter(|s| !s.is_empty()).cloned().unwrap_or_else(|| table.header_for(yc));
        ax.plot(&x, &y).label(&lbl);
    }

    if let Some(pos) = legend_pos {
        ax.legend(pos);
    } else if y_cols.len() > 1 {
        ax.legend(LegendPos::Best);
    }

    let svg = fig.finish();
    write_output(&svg, output.as_deref())
}

fn parse_break_pair(raw: &str, flag: &str) -> Result<(f64, f64), String> {
    let Some((a, b)) = raw.split_once(',') else {
        return Err(format!("invalid {flag} `{raw}` (expected `from,to`, e.g. `0,20`)"));
    };
    let from = a.trim().parse::<f64>().map_err(|_| format!("invalid {flag} start `{}`", a.trim()))?;
    let to = b.trim().parse::<f64>().map_err(|_| format!("invalid {flag} end `{}`", b.trim()))?;
    if !from.is_finite() || !to.is_finite() || from == to {
        return Err(format!("{flag} requires two distinct finite numbers, got `{raw}`"));
    }
    Ok((from, to))
}

fn write_output(svg: &str, path: Option<&str>) -> Result<(), String> {
    match path {
        Some(p) => {
            if let Some(parent) = Path::new(p).parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent).map_err(|e| format!("cannot create directory `{}`: {e}", parent.display()))?;
                }
            }
            std::fs::write(p, svg).map_err(|e| format!("cannot write `{p}`: {e}"))
        }
        None => {
            print!("{svg}");
            Ok(())
        }
    }
}
