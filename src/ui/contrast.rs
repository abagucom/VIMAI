use ratatui::style::Color;

/// Strips ASCII control characters from terminal notification payloads to avoid breaking OSC sequences.
pub fn sanitize_osc_text(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Returns true if a status message represents an error or warning requiring assertive alert styling.
pub fn is_alert_message(message: &str) -> bool {
    let lower = message.to_lowercase();
    lower.contains("failed")
        || lower.contains("error")
        || lower.contains("cannot")
        || lower.contains("invalid")
        || lower.contains("must ")
}

/// Maps standard ratatui `Color` variants into approximate sRGB `(r, g, b)` triples for WCAG contrast checks.
pub fn color_to_rgb(color: Color) -> Option<(u8, u8, u8)> {
    match color {
        Color::Black => Some((0, 0, 0)),
        Color::Red => Some((180, 40, 40)),
        Color::Green => Some((40, 165, 80)),
        Color::Yellow => Some((235, 200, 45)),
        Color::Blue => Some((45, 75, 200)),
        Color::Magenta => Some((180, 65, 180)),
        Color::Cyan => Some((40, 175, 195)),
        Color::Gray => Some((175, 175, 175)),
        Color::DarkGray => Some((90, 90, 90)),
        Color::LightRed => Some((255, 110, 110)),
        Color::LightGreen => Some((115, 240, 145)),
        Color::LightYellow => Some((255, 245, 130)),
        Color::LightBlue => Some((125, 175, 255)),
        Color::LightMagenta => Some((245, 140, 245)),
        Color::LightCyan => Some((125, 240, 255)),
        Color::White => Some((255, 255, 255)),
        Color::Rgb(r, g, b) => Some((r, g, b)),
        Color::Reset | Color::Indexed(_) => None,
    }
}

fn linearize_channel(c: u8) -> f64 {
    let s = (c as f64) / 255.0;
    if s <= 0.03928 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// Computes WCAG 2.1 relative luminance for an sRGB color in `[0.0, 1.0]`.
pub fn relative_luminance(rgb: (u8, u8, u8)) -> f64 {
    0.2126 * linearize_channel(rgb.0)
        + 0.7152 * linearize_channel(rgb.1)
        + 0.0722 * linearize_channel(rgb.2)
}

/// Computes WCAG 2.1 contrast ratio between two sRGB colors (`1.0` to `21.0`).
pub fn wcag_contrast_ratio(fg: (u8, u8, u8), bg: (u8, u8, u8)) -> f64 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

/// Upgrades low-contrast foreground colors to meet WCAG AAA (>= 7:1) against a black background.
pub fn upgrade_fg_for_high_contrast(fg: Color) -> Color {
    match fg {
        Color::DarkGray | Color::Gray => Color::White,
        Color::Blue => Color::LightCyan,
        Color::Red => Color::LightRed,
        Color::Green => Color::LightGreen,
        Color::Magenta => Color::LightMagenta,
        Color::Cyan => Color::LightCyan,
        Color::Rgb(r, g, b) => {
            if wcag_contrast_ratio((r, g, b), (0, 0, 0)) < 7.0 {
                Color::White
            } else {
                fg
            }
        }
        other => other,
    }
}
