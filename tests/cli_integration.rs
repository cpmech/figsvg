use std::io::Write;
use std::process::{Command, Stdio};

fn figsvg_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_figsvg"))
}

#[test]
fn cli_output_parent_that_is_a_file_fails_with_directory_error() {
    let dir = std::env::temp_dir().join(format!("figsvg_cli_bad_parent_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, b"not a directory").expect("write blocker");
    let output = blocker.join("nested").join("out.svg");

    let mut child = figsvg_bin()
        .arg("render")
        .arg("-o")
        .arg(&output)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn figsvg render");
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(br#"{"panels":[{"series":[{"type":"line","x":[0,1],"y":[0,1]}]}]}"#)
            .expect("write stdin");
    }
    let out = child.wait_with_output().expect("wait figsvg render");
    assert!(!out.status.success(), "writing under a regular file must fail");
    let stderr = String::from_utf8(out.stderr).expect("utf8 stderr");
    assert!(stderr.contains("cannot create directory"), "unexpected stderr: {stderr}");

    let _ = std::fs::remove_file(&blocker);
    let _ = std::fs::remove_dir(&dir);
}

#[test]
fn cli_schema_outputs_valid_spec_reference() {
    let out = figsvg_bin().arg("schema").output().expect("run figsvg schema");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8(out.stdout).expect("utf8");
    assert!(stdout.contains("figsvg-v2-spec"));
    assert!(stdout.contains("\"panels\""));
}

#[test]
fn cli_render_stdin_produces_deterministic_svg() {
    let spec = r#"{
        "width": 360,
        "height": 220,
        "panels": [{
            "xlabel": "$x$",
            "ylabel": "$y$",
            "grid": true,
            "legend": "best",
            "series": [
                {"type": "line", "x": [0, 1, 2], "y": [0, 1, 4], "label": "$x^2$"}
            ]
        }]
    }"#;

    let run_once = || -> Vec<u8> {
        let mut child = figsvg_bin()
            .arg("render")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn figsvg render");
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(spec.as_bytes()).expect("write stdin");
        }
        let out = child.wait_with_output().expect("wait figsvg render");
        assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
        out.stdout
    };

    let a = run_once();
    let b = run_once();
    assert_eq!(a, b);
    let svg = String::from_utf8(a).expect("utf8");
    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("<polyline"));
    assert!(svg.ends_with("</svg>\n"));
}

#[test]
fn cli_plot_csv_and_render_with_csv_file_work() {
    let dir = std::env::temp_dir().join(format!("figsvg_cli_test_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let csv_path = dir.join("data.csv");
    let out_plot = dir.join("plot.svg");
    let spec_path = dir.join("spec.json");
    let out_render = dir.join("render.svg");

    std::fs::write(&csv_path, "strain,stress_a,stress_b\n0.0,0.0,0.0\n0.5,42.0,35.0\n1.0,78.0,61.0\n").expect("write csv");

    let out = figsvg_bin()
        .args([
            "plot",
            csv_path.to_str().expect("path"),
            "--x",
            "strain",
            "--y",
            "stress_a,stress_b",
            "--xlabel",
            "Strain $\\varepsilon$",
            "--ylabel",
            "Stress $\\sigma$",
            "--grid",
            "--open-frame",
            "--legend",
            "best",
            "-o",
            out_plot.to_str().expect("path"),
        ])
        .output()
        .expect("run figsvg plot");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let svg_plot = std::fs::read_to_string(&out_plot).expect("read plot svg");
    assert!(svg_plot.contains("<svg") && svg_plot.contains("stress_a") && svg_plot.contains("stress_b"));

    let spec = r#"{
        "width": 380,
        "height": 240,
        "panels": [{
            "xlabel": "$\\varepsilon$",
            "ylabel": "$\\sigma$",
            "legend": "best",
            "series": [
                {"type": "line", "csv": "data.csv", "x_col": "strain", "y_col": "stress_a", "label": "Model A"}
            ]
        }]
    }"#;
    std::fs::write(&spec_path, spec).expect("write spec");

    let out2 = figsvg_bin()
        .args(["render", spec_path.to_str().expect("path"), "-o", out_render.to_str().expect("path")])
        .output()
        .expect("run figsvg render file");
    assert!(out2.status.success(), "stderr: {}", String::from_utf8_lossy(&out2.stderr));
    let svg_render = std::fs::read_to_string(&out_render).expect("read render svg");
    assert!(svg_render.contains("<svg") && svg_render.contains("Model A"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_reports_error_on_invalid_json() {
    let mut child = figsvg_bin()
        .arg("render")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(b"{invalid json").expect("write");
    }
    let out = child.wait_with_output().expect("wait");
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("figsvg error:"));
}

#[test]
fn cli_help_plot_flags_and_error_cases() {
    // No args and --help both succeed and print usage.
    let no_args = figsvg_bin().output().expect("run figsvg");
    assert!(no_args.status.success());
    assert!(String::from_utf8_lossy(&no_args.stdout).contains("USAGE:"));

    let help = figsvg_bin().arg("--help").output().expect("run figsvg --help");
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("figsvg plot"));

    // Unknown subcommand and missing files fail cleanly.
    let bad_cmd = figsvg_bin().arg("nonexistent").output().expect("run bad cmd");
    assert!(!bad_cmd.status.success());
    assert!(String::from_utf8_lossy(&bad_cmd.stderr).contains("unknown subcommand"));

    let missing_file = figsvg_bin().args(["render", "/no/such/file.json"]).output().expect("run missing");
    assert!(!missing_file.status.success());
    assert!(String::from_utf8_lossy(&missing_file.stderr).contains("cannot read"));

    // Exercise additional `figsvg plot` flags (--title, --labels, --width, --height, --log-x, --log-y, --bg).
    let dir = std::env::temp_dir().join(format!("figsvg_cli_flags_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let csv_path = dir.join("conv.csv");
    std::fs::write(&csv_path, "h,err\n1.0,1.0\n0.5,0.25\n0.25,0.0625\n").expect("write csv");

    let out = figsvg_bin()
        .args([
            "plot",
            csv_path.to_str().expect("path"),
            "--x",
            "h",
            "--y",
            "err",
            "--labels",
            "$O(h^2)$",
            "--width",
            "400",
            "--height",
            "260",
            "--title",
            "Convergence",
            "--log-x",
            "--log-y",
            "--bg",
            "#ffffff",
            "--legend",
            "lower_right",
        ])
        .output()
        .expect("run figsvg plot flags");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let svg = String::from_utf8(out.stdout).expect("utf8");
    assert!(svg.starts_with("<svg ") && svg.contains("Convergence") && svg.contains("#ffffff"));

    // The unset default page is white; `--bg none` and `--bg transparent` clear it.
    let default_bg = figsvg_bin()
        .args(["plot", csv_path.to_str().expect("path"), "--x", "h", "--y", "err"])
        .output()
        .expect("run figsvg plot default bg");
    assert!(default_bg.status.success(), "stderr: {}", String::from_utf8_lossy(&default_bg.stderr));
    assert!(String::from_utf8_lossy(&default_bg.stdout).contains("fill=\"#ffffff\""));

    for mode in ["none", "transparent"] {
        let clear_bg = figsvg_bin()
            .args(["plot", csv_path.to_str().expect("path"), "--x", "h", "--y", "err", "--bg", mode])
            .output()
            .expect("run figsvg plot clear bg");
        assert!(clear_bg.status.success(), "stderr: {}", String::from_utf8_lossy(&clear_bg.stderr));
        assert!(!String::from_utf8_lossy(&clear_bg.stdout).contains("fill=\"#ffffff\""));
    }

    // Auto-ylabel (single y) and auto-legend (multi y) without --ylabel / --legend.
    let csv_multi = dir.join("multi.csv");
    std::fs::write(&csv_multi, "t,a,b\n0,1,2\n1,3,4\n").expect("write multi csv");
    let out_single = figsvg_bin()
        .args(["plot", csv_multi.to_str().expect("p"), "--x", "t", "--y", "a"])
        .output()
        .expect("single y");
    assert!(out_single.status.success());
    let out_multi = figsvg_bin()
        .args(["plot", csv_multi.to_str().expect("p"), "--x", "t", "--y", "a,b"])
        .output()
        .expect("multi y");
    assert!(out_multi.status.success());

    let out_breaks = figsvg_bin()
        .args([
            "plot",
            csv_multi.to_str().expect("p"),
            "--x",
            "t",
            "--y",
            "a,b",
            "--x-break",
            "0,0.4",
            "--y-break",
            "0,0.8",
        ])
        .output()
        .expect("plot with breaks");
    assert!(out_breaks.status.success(), "stderr: {}", String::from_utf8_lossy(&out_breaks.stderr));

    // Error paths in `render` and `plot`.
    for bad_args in [
        vec!["render", "-o"],
        vec!["render", "a.json", "b.json"],
        vec!["plot"],
        vec!["plot", csv_path.to_str().expect("p"), "--unknown-flag"],
        vec!["plot", csv_path.to_str().expect("p"), "--width", "abc"],
        vec!["plot", csv_path.to_str().expect("p"), "--height", "abc"],
        vec!["plot", csv_path.to_str().expect("p"), "--bg", "notacolor"],
        vec!["plot", csv_path.to_str().expect("p"), "--legend", "badpos"],
        vec!["plot", csv_path.to_str().expect("p"), "--x"],
        vec!["plot", csv_path.to_str().expect("p"), "--y-break", "20"],
        vec!["plot", csv_path.to_str().expect("p"), "--y-break", "a,20"],
        vec!["plot", csv_path.to_str().expect("p"), "--x-break", "0,b"],
        vec!["plot", csv_path.to_str().expect("p"), "--y-break", "5,5"],
        vec!["plot", "/no/such/data.csv"],
    ] {
        let res = figsvg_bin().args(&bad_args).output().expect("run bad cli");
        assert!(!res.status.success(), "expected failure for {:?}", bad_args);
    }

    let _ = std::fs::remove_dir_all(&dir);
}
