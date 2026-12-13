use crate::error::{ErrorCode, MyEnvError, MyEnvResult};
use qrcode::{Color, EcLevel, QrCode};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Maximum UTF-8 byte length permitted for QR SVG payloads (`phase4_ipc_contract.md`).
pub const MAX_QR_CONTENT_BYTES: usize = 2048;

/// Minimum white quiet-zone border width in QR modules (`design/tokens.css` print-safe QR rule).
pub const MIN_QR_QUIET_ZONE_MODULES: usize = 4;

/// Default quiet-zone width in modules.
pub const DEFAULT_QR_QUIET_ZONE_MODULES: usize = 4;

/// Canonical dark module ink color (`#0F1729` on `#FFFFFF`).
pub const QR_DARK_COLOR: &str = "#0F1729";

/// Canonical light quiet-zone background color (`#FFFFFF`).
pub const QR_LIGHT_COLOR: &str = "#FFFFFF";

/// Deterministic monochrome SVG QR code payload (`phase4_ipc_contract.md §2.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrSvgResult {
    pub content: String,
    pub svg_markup: String,
    pub module_count: usize,
    pub quiet_zone_modules: usize,
}

/// Generates a crisp, deterministic monochrome SVG QR code (`#0F1729` modules on `#FFFFFF`
/// background with a 4-module quiet zone).
pub fn generate_qr_svg(content: &str) -> MyEnvResult<QrSvgResult> {
    generate_qr_svg_with_quiet_zone(content, DEFAULT_QR_QUIET_ZONE_MODULES)
}

/// Generates a deterministic monochrome SVG QR code enforcing a quiet zone of at least
/// [`MIN_QR_QUIET_ZONE_MODULES`] modules and payload length `1..=2048` bytes.
pub fn generate_qr_svg_with_quiet_zone(
    content: &str,
    quiet_zone_modules: usize,
) -> MyEnvResult<QrSvgResult> {
    if content.trim().is_empty() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "QR code content must not be empty",
        )
        .with_hint("Provide a local URL, tunnel URL, or text payload to encode."));
    }

    if content.len() > MAX_QR_CONTENT_BYTES {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "QR code content length ({} bytes) exceeds maximum allowed {} bytes",
                content.len(),
                MAX_QR_CONTENT_BYTES
            ),
        )
        .with_detail("byteLength", Value::from(content.len()))
        .with_detail("maxBytes", Value::from(MAX_QR_CONTENT_BYTES)));
    }

    if content.contains('\0') {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "QR code content must not contain NUL bytes",
        ));
    }

    let code = QrCode::with_error_correction_level(content.as_bytes(), EcLevel::M)
        .or_else(|_| QrCode::with_error_correction_level(content.as_bytes(), EcLevel::L))
        .map_err(|e| {
            MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Failed encoding QR payload: {e}"),
            )
        })?;

    let module_count = code.width();
    let quiet_zone = quiet_zone_modules.max(MIN_QR_QUIET_ZONE_MODULES);
    let total_dim = module_count + quiet_zone * 2;
    let colors = code.to_colors();

    let mut path_data = String::with_capacity(module_count * module_count * 4);
    for y in 0..module_count {
        let row_offset = y * module_count;
        let mut x = 0usize;
        while x < module_count {
            if colors[row_offset + x] == Color::Dark {
                let start_x = x;
                while x < module_count && colors[row_offset + x] == Color::Dark {
                    x += 1;
                }
                let run_len = x - start_x;
                let svg_x = start_x + quiet_zone;
                let svg_y = y + quiet_zone;
                use std::fmt::Write as _;
                let _ = write!(path_data, "M{svg_x} {svg_y}h{run_len}v1h-{run_len}z");
            } else {
                x += 1;
            }
        }
    }

    let svg_markup = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {total_dim} {total_dim}\" shape-rendering=\"crispEdges\" role=\"img\" aria-label=\"QR code\">\
<rect width=\"100%\" height=\"100%\" fill=\"{QR_LIGHT_COLOR}\"/>\
<path d=\"{path_data}\" fill=\"{QR_DARK_COLOR}\"/>\
</svg>"
    );

    Ok(QrSvgResult {
        content: content.to_string(),
        svg_markup,
        module_count,
        quiet_zone_modules: quiet_zone,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_deterministic_monochrome_svg_with_quiet_zone() {
        let url = "https://amber-tiger.trycloudflare.com";
        let first = generate_qr_svg(url).expect("QR generation should succeed");
        let second = generate_qr_svg(url).expect("QR generation should be deterministic");

        assert_eq!(first, second);
        assert_eq!(first.content, url);
        assert!(first.module_count >= 21);
        assert_eq!(first.quiet_zone_modules, 4);
        assert!(first.svg_markup.contains("fill=\"#FFFFFF\""));
        assert!(first.svg_markup.contains("fill=\"#0F1729\""));
        assert!(first.svg_markup.contains("shape-rendering=\"crispEdges\""));

        let expected_dim = first.module_count + first.quiet_zone_modules * 2;
        assert!(first
            .svg_markup
            .contains(&format!("viewBox=\"0 0 {expected_dim} {expected_dim}\"")));

        // Clamping quiet zone below minimum enforces >= 4 modules
        let clamped = generate_qr_svg_with_quiet_zone(url, 0).unwrap();
        assert_eq!(clamped.quiet_zone_modules, 4);

        // Verify camelCase JSON schema
        let json = serde_json::to_value(&first).unwrap();
        assert_eq!(json["content"], url);
        assert!(json["svgMarkup"].as_str().unwrap().starts_with("<svg "));
        assert_eq!(json["moduleCount"], first.module_count);
        assert_eq!(json["quietZoneModules"], 4);
    }

    #[test]
    fn rejects_empty_whitespace_nul_and_oversized_payloads() {
        assert_eq!(
            generate_qr_svg("").unwrap_err().code,
            ErrorCode::ErrConfigSyntaxInvalid
        );
        assert_eq!(
            generate_qr_svg("   \t\r\n ").unwrap_err().code,
            ErrorCode::ErrConfigSyntaxInvalid
        );
        assert_eq!(
            generate_qr_svg("https://shop.test/\0bad").unwrap_err().code,
            ErrorCode::ErrConfigSyntaxInvalid
        );

        let exact_max = "a".repeat(MAX_QR_CONTENT_BYTES);
        assert!(generate_qr_svg(&exact_max).is_ok());

        let too_large = "a".repeat(MAX_QR_CONTENT_BYTES + 1);
        assert_eq!(
            generate_qr_svg(&too_large).unwrap_err().code,
            ErrorCode::ErrConfigSyntaxInvalid
        );
    }
}
