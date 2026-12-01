//! The board page, the logos and the session token. The board's scripts and
//! stylesheets are in [`super::web_assets`].

use super::web_assets::{APP_BUILD_ID, BUILD_ID_PLACEHOLDER};
use crate::error::CliError;

/// `web/dist/index.html`, with [`TOKEN_PLACEHOLDER`] in the token `<meta>`
/// and [`BUILD_ID_PLACEHOLDER`] in the build `<meta>`.
pub const INDEX_HTML: &str =
    include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/dist/index.html"));

pub const LOGO_PNG: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/dist/logo.png"));

pub const LOGO_WHITE_PNG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/web/dist/logo-white.png"
));

/// The opaque Home Screen icons (white background). iOS fills a transparent icon with black.
pub const HOME_ICON_180_PNG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/web/dist/home-icon-180.png"
));
pub const HOME_ICON_192_PNG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/web/dist/home-icon-192.png"
));
pub const HOME_ICON_512_PNG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/web/dist/home-icon-512.png"
));

/// What the web build leaves in `index.html` for the server to fill in.
pub const TOKEN_PLACEHOLDER: &str = concat!("{{", env!("BRAND_ENV_PREFIX"), "TOKEN}}");

/// Number of random bytes behind a session token (64 hex characters).
const TOKEN_BYTES: usize = 32;

/// `template` with the token placeholder replaced by `token` and the build ID
/// placeholder by the board's build ID.
pub fn render_index(template: &str, token: &str) -> String {
    template
        .replace(TOKEN_PLACEHOLDER, token)
        .replace(BUILD_ID_PLACEHOLDER, APP_BUILD_ID)
}

/// Lowercase hexadecimal text of `bytes`.
pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A new session token: 32 random bytes as 64 lowercase hex characters.
pub fn new_token() -> Result<String, CliError> {
    let mut bytes = [0u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes).map_err(|e| CliError::DatabaseError {
        reason: format!("Cannot create a session token: {e}"),
    })?;
    Ok(to_hex(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_is_lowercase_and_zero_padded() {
        assert_eq!(to_hex(&[0x00, 0x0f, 0xa5, 0xff]), "000fa5ff");
        assert_eq!(to_hex(&[]), "");
    }

    #[test]
    fn render_index_replaces_the_placeholder() {
        let html = format!(r#"<meta name="token" content="{TOKEN_PLACEHOLDER}" />"#);
        assert_eq!(
            render_index(&html, "abc123"),
            r#"<meta name="token" content="abc123" />"#
        );
    }

    #[test]
    fn render_index_leaves_other_text_alone() {
        assert_eq!(render_index("<p>hello</p>", "abc"), "<p>hello</p>");
    }

    #[test]
    fn render_index_fills_in_the_build_id() {
        let html = format!(r#"<meta name="build" content="{BUILD_ID_PLACEHOLDER}" />"#);
        assert_eq!(
            render_index(&html, "abc"),
            format!(r#"<meta name="build" content="{APP_BUILD_ID}" />"#)
        );
    }

    #[test]
    fn the_embedded_index_has_each_placeholder_once_and_loads_embedded_files() {
        assert_eq!(INDEX_HTML.matches(TOKEN_PLACEHOLDER).count(), 1);
        assert_eq!(INDEX_HTML.matches(BUILD_ID_PLACEHOLDER).count(), 1);
        for asset in super::super::web_assets::APP_ASSETS
            .iter()
            .filter(|asset| asset.name.starts_with("app-"))
        {
            assert!(INDEX_HTML.contains(&format!("\"/assets/{}\"", asset.name)));
        }
    }

    #[test]
    fn a_token_is_64_lowercase_hex_characters_and_never_repeats() {
        let a = new_token().unwrap();
        let b = new_token().unwrap();
        for token in [&a, &b] {
            assert_eq!(token.len(), 64);
            assert!(
                token
                    .chars()
                    .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
            );
        }
        assert_ne!(a, b);
    }
}
