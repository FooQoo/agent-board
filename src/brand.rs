//! The product's names, from `brand.toml`.
//!
//! `build.rs` hands each value to the compiler as `BRAND_<KEY>`, so these are
//! compile-time constants. Production code takes a name from here instead of
//! writing it out. Names inside prose, such as an example in a help text, are
//! kept in step by the brand check (`python3 scripts/brand/check.py`).

/// The product name as people read it.
pub const NAME: &str = env!("BRAND_NAME");
/// The name under the app icon on a phone's Home Screen.
pub const SHORT_NAME: &str = env!("BRAND_SHORT_NAME");
/// The command and the binary.
pub const COMMAND: &str = env!("BRAND_COMMAND");
/// A lowercase identifier for names inside the product.
pub const ID: &str = env!("BRAND_ID");
/// The data folder under the home folder.
pub const DATA_DIR: &str = env!("BRAND_DATA_DIR");
/// The database file in the data folder.
pub const DB_FILE: &str = env!("BRAND_DB_FILE");
/// The `format` of workspace.json.
pub const STORAGE_FORMAT: &str = env!("BRAND_STORAGE_FORMAT");
/// The mark of generated blocks in release documents.
pub const MARKER: &str = env!("BRAND_MARKER");
/// The agent plugin.
pub const PLUGIN: &str = env!("BRAND_PLUGIN");
/// The plugin marketplace.
pub const MARKETPLACE: &str = env!("BRAND_MARKETPLACE");
/// The plugin as `plugin@marketplace`.
pub const PLUGIN_ID: &str = concat!(env!("BRAND_PLUGIN"), "@", env!("BRAND_MARKETPLACE"));
/// The GitHub repository as `owner/name`.
pub const REPOSITORY: &str = env!("BRAND_REPOSITORY");
/// The service name of the OS keychain entry.
pub const KEYCHAIN_SERVICE: &str = env!("BRAND_KEYCHAIN_SERVICE");

/// The name of an environment variable: the brand's prefix and `$suffix`.
/// `env_name!("HOME")` is `RAP_HOME` while the prefix is `RAP_`.
#[macro_export]
macro_rules! env_name {
    ($suffix:literal) => {
        concat!(env!("BRAND_ENV_PREFIX"), $suffix)
    };
}

/// The name of an HTTP header the product defines, in lower case:
/// `header_name!("token")` is `x-rap-token` while the prefix is `x-rap-`.
#[macro_export]
macro_rules! header_name {
    ($suffix:literal) => {
        concat!(env!("BRAND_HEADER_PREFIX"), $suffix)
    };
}

/// A name built from the identifier: `id_name!("-token")` is `rap-token`
/// while the identifier is `rap`.
#[macro_export]
macro_rules! id_name {
    ($suffix:literal) => {
        concat!(env!("BRAND_ID"), $suffix)
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_macros_join_the_brand_prefix_and_the_suffix() {
        assert_eq!(
            crate::env_name!("HOME"),
            format!("{}HOME", env!("BRAND_ENV_PREFIX"))
        );
        assert!(crate::header_name!("token").ends_with("token"));
        assert!(crate::id_name!("-build").starts_with(super::ID));
    }

    #[test]
    fn the_plugin_id_names_the_plugin_and_its_marketplace() {
        assert_eq!(
            super::PLUGIN_ID,
            format!("{}@{}", super::PLUGIN, super::MARKETPLACE)
        );
    }
}
