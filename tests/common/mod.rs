//! Shared SVG structural validation and determinism assertions for integration tests.

/// Asserts that `svg` is a well-formed, finite, non-empty `figsvg` SVG document.
pub fn assert_valid_svg(svg: &str) {
    assert!(svg.starts_with("<svg "), "SVG must start with `<svg `");
    assert!(svg.ends_with("</svg>\n"), "SVG must end with `</svg>\\n`");
    assert!(!svg.contains("NaN"), "SVG must never contain NaN");
    assert!(!svg.contains("inf\""), "SVG must never contain inf");
    assert!(!svg.contains("Infinity"), "SVG must never contain Infinity");

    // Verify balanced open/close tags for container elements emitted by figsvg.
    for tag in ["svg", "defs", "g", "clipPath", "text", "tspan"] {
        let open_sp = svg.matches(&format!("<{tag} ")).count();
        let open_gt = svg.matches(&format!("<{tag}>")).count();
        let close = svg.matches(&format!("</{tag}>")).count();
        assert_eq!(
            open_sp + open_gt,
            close,
            "unbalanced <{tag}> tags: opened {}, closed {}",
            open_sp + open_gt,
            close
        );
    }
}

/// Asserts that calling `render` twice produces byte-identical, structurally valid SVG.
pub fn assert_deterministic(render: impl Fn() -> String) -> String {
    let first = render();
    let second = render();
    assert_valid_svg(&first);
    assert_eq!(first, second, "SVG output must be byte-for-byte deterministic");
    first
}
