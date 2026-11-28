//! WCAG 2.x contrast ratio (SUI-SPEC-CONTRAST). Pure functions over sRGB hex colours.

/// Rendering defaults the renderer relies on; they must match packages/ui/src/render.ts and the
/// gallery body background.
pub const DEFAULT_TEXT: &str = "#000000";
pub const PAGE_BACKGROUND: &str = "#ffffff";
pub const DEFAULT_BUTTON_BACKGROUND: &str = "#e8e8e8";

/// Parse `#rgb` or `#rrggbb`. Other forms (e.g. with alpha) return `None`.
pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.strip_prefix('#')?;
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    match h.len() {
        6 if h.is_ascii() => Some([byte(0)?, byte(2)?, byte(4)?]),
        3 if h.is_ascii() => {
            let d = |i: usize| u8::from_str_radix(&h[i..=i], 16).ok().map(|v| v * 17);
            Some([d(0)?, d(1)?, d(2)?])
        }
        _ => None,
    }
}

fn channel(c: u8) -> f64 {
    let v = f64::from(c) / 255.0;
    if v <= 0.03928 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

pub fn luminance([r, g, b]: [u8; 3]) -> f64 {
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

/// Contrast ratio between two colours, 1.0 to 21.0.
pub fn ratio(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_ratios() {
        // SUI-SPEC-CONTRAST
        let black = parse_hex("#000000").unwrap();
        let white = parse_hex("#fff").unwrap();
        assert!((ratio(black, white) - 21.0).abs() < 1e-9);
        assert!((ratio(white, white) - 1.0).abs() < 1e-9);
        // #767676 on white is the classic 4.54:1 AA boundary; #777777 is 4.48:1.
        let g = |h: &str| ratio(parse_hex(h).unwrap(), white);
        assert!((g("#767676") - 4.54).abs() < 0.01);
        assert!((g("#777777") - 4.48).abs() < 0.01);
    }

    #[test]
    fn parses_only_supported_forms() {
        // SUI-SPEC-CONTRAST
        assert_eq!(parse_hex("#1a73e8"), Some([0x1a, 0x73, 0xe8]));
        assert_eq!(parse_hex("#abc"), Some([0xaa, 0xbb, 0xcc]));
        assert_eq!(parse_hex("#12345678"), None);
        assert_eq!(parse_hex("red"), None);
        assert_eq!(parse_hex("#ggg"), None);
    }
}
