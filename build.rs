//! Stops the build when the web UI has not been built, because the server
//! embeds `web/dist/`. Passes the names in `brand.toml` to the compiler as
//! `BRAND_*` variables (see `src/brand.rs`). Writes the tables of embedded web files:
//!
//! - `web_assets.rs`: the board's scripts and stylesheets, as the gzip files
//!   the web build writes beside them, with a build ID for the page. Files are
//!   named by their content.
//!
//! The script uses the standard library only: the tests compile it alone.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

#[path = "src/brand_file.rs"]
mod brand_file;
#[path = "src/server/dist.rs"]
mod dist;
#[path = "src/plugin_hash.rs"]
mod plugin_hash;

fn main() {
    let manifest_dir = PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").expect("Cargo sets CARGO_MANIFEST_DIR"),
    );
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let dist_dir = manifest_dir.join("web/dist");
    let missing = dist::missing_files(&dist_dir);
    if !missing.is_empty() {
        fail(&dist::error_message(&missing));
    }

    let brand = read_brand(&manifest_dir);
    let plugin = brand
        .iter()
        .find(|(key, _)| key == "plugin")
        .map(|(_, value)| value.as_str())
        .expect("the brand holds `plugin`");
    write_plugin_table(&manifest_dir, &out_dir, plugin);

    let mut blobs = Blobs::default();
    let app = Page::read(&dist_dir, "assets", "app", &mut blobs);
    let sandbox = read_sandbox(&dist_dir, &mut blobs);

    let mut source = String::new();
    blobs.write_statics(&mut source);
    app.write_table(&mut source, "APP");
    write_asset_table(&mut source, "SANDBOX", &sandbox);
    std::fs::write(out_dir.join("web_assets.rs"), source)
        .expect("the build script can write to OUT_DIR");

    // Rerun when a folder gains or loses a file; every listed file is also
    // watched, so the tables never outlive the files they name.
    for folder in ["", "/assets", "/sandbox"] {
        println!("cargo:rerun-if-changed=web/dist{folder}");
    }
}

/// The names of `brand.toml`, each handed to the compiler as `BRAND_<KEY>`.
fn read_brand(manifest_dir: &Path) -> Vec<(String, String)> {
    let path = manifest_dir.join("brand.toml");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| fail(&format!("{} cannot be read: {error}", path.display())));
    let values = brand_file::parse(&text).unwrap_or_else(|problem| fail(&problem));
    for (key, value) in &values {
        println!("cargo:rustc-env=BRAND_{}={value}", key.to_uppercase());
    }
    println!("cargo:rerun-if-changed=brand.toml");
    values
}

/// `plugin_files.rs`: the files of the plugin folder and their content hash,
/// which the hook compares with the installed plugin.
fn write_plugin_table(manifest_dir: &Path, out_dir: &Path, plugin: &str) {
    let folder = format!("plugins/{plugin}");
    let root = manifest_dir.join(&folder);
    let files =
        plugin_hash::list_files(&root).unwrap_or_else(|| fail(&format!("{folder} cannot be read")));
    let hash = plugin_hash::hash_files(&root, &files)
        .unwrap_or_else(|| fail(&format!("a file of {folder} cannot be read")));
    let mut source = String::new();
    writeln!(source, "pub const PLUGIN_HASH: &str = {hash:?};").unwrap();
    writeln!(source, "pub const PLUGIN_FILES: &[&str] = &[").unwrap();
    for file in &files {
        writeln!(source, "    {file:?},").unwrap();
    }
    writeln!(source, "];").unwrap();
    std::fs::write(out_dir.join("plugin_files.rs"), source)
        .expect("the build script can write to OUT_DIR");
    // A folder is watched recursively: a changed, added, or removed file reruns.
    println!("cargo:rerun-if-changed={folder}");
}

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(1);
}

/// The script of the Docs sandbox page: every `sandbox-*` script in `web/dist/sandbox` with its
/// `.gz`, as the name of the static that holds its bytes. The page has no HTML template: the
/// server writes it around the script's name.
fn read_sandbox(dist: &Path, blobs: &mut Blobs) -> BTreeMap<String, String> {
    let dir = dist.join("sandbox");
    let mut files = BTreeMap::new();
    let names: Vec<String> = std::fs::read_dir(&dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|item| item.file_name().to_string_lossy().into_owned())
                .filter(|name| name.starts_with("sandbox-") && mime_of(name).is_some())
                .collect()
        })
        .unwrap_or_default();
    if names.len() != 1 {
        fail(&dist::namespace_error_message(
            "sandbox",
            &["sandbox-<hash>.js"],
        ));
    }
    for name in names {
        let gz = dir.join(format!("{name}.gz"));
        let Ok(bytes) = std::fs::read(&gz) else {
            fail(&format!(
                "error: {} is missing.\nRun \"pnpm --dir web build\" first.",
                gz.display()
            ));
        };
        println!("cargo:rerun-if-changed={}", gz.display());
        files.insert(name, blobs.add(&gz, bytes));
    }
    files
}

fn write_asset_table(source: &mut String, prefix: &str, files: &BTreeMap<String, String>) {
    writeln!(source, "pub static {prefix}_ASSETS: &[EmbeddedAsset] = &[").unwrap();
    for (name, blob) in files {
        let mime = mime_of(name).expect("only scripts and stylesheets are listed");
        writeln!(
            source,
            "    EmbeddedAsset {{ name: {name:?}, mime: {mime:?}, gzip: {blob} }},"
        )
        .unwrap();
    }
    source.push_str("];\n");
}

/// One page's build: its content-named files and its build ID.
struct Page {
    /// File name to the name of the static that holds its gzip bytes.
    files: BTreeMap<String, String>,
    build_id: String,
}

impl Page {
    /// Reads `web/dist/<folder>`: the page's HTML template (`index.html` at the
    /// top of `web/dist` for the board) and every `<entry>-*` and `chunk-*`
    /// script or stylesheet with its `.gz`. Fails when a `.gz` is missing or
    /// when the HTML loads a file that is not there.
    fn read(dist: &Path, folder: &str, entry: &str, blobs: &mut Blobs) -> Self {
        let (html_path, url_prefix) = (dist.join("index.html"), "/assets/".to_owned());
        let html = std::fs::read_to_string(&html_path).expect("the HTML template is readable");
        let dir = dist.join(folder);
        let mut files = BTreeMap::new();
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .expect("the asset folder is readable")
            .filter_map(Result::ok)
            .filter(|item| item.path().is_file())
            .map(|item| item.file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with(&format!("{entry}-")) || name.starts_with("chunk-"))
            .filter(|name| mime_of(name).is_some())
            .collect();
        names.sort();
        for name in names {
            let gz = dir.join(format!("{name}.gz"));
            let Ok(bytes) = std::fs::read(&gz) else {
                fail(&format!(
                    "error: {} is missing.\nRun \"pnpm --dir web build\" first.",
                    gz.display()
                ));
            };
            println!("cargo:rerun-if-changed={}", gz.display());
            files.insert(name, blobs.add(&gz, bytes));
        }

        let referenced = references(&html, &url_prefix);
        let absent: Vec<&str> = referenced
            .iter()
            .filter(|name| !files.contains_key(**name))
            .copied()
            .collect();
        if referenced.is_empty() || !absent.is_empty() {
            fail(&format!(
                "error: {} loads files that are not built ({}).\nRun \"pnpm --dir web build\" first.",
                html_path.display(),
                absent.join(", ")
            ));
        }

        // The HTML names every entry by its content, and the entries name the
        // chunks, so the template alone identifies the build; the file names
        // are added in case a chunk changes without its importer.
        let mut identity = html.into_bytes();
        for name in files.keys() {
            identity.extend_from_slice(format!("\0{name}").as_bytes());
        }
        let build_id = format!("{:016x}", fnv1a(&identity));
        Self { files, build_id }
    }

    fn write_table(&self, source: &mut String, prefix: &str) {
        writeln!(
            source,
            "pub const {prefix}_BUILD_ID: &str = {:?};",
            self.build_id
        )
        .unwrap();
        writeln!(source, "pub static {prefix}_ASSETS: &[EmbeddedAsset] = &[").unwrap();
        for (name, blob) in &self.files {
            let mime = mime_of(name).expect("only scripts and stylesheets are listed");
            writeln!(
                source,
                "    EmbeddedAsset {{ name: {name:?}, mime: {mime:?}, gzip: {blob} }},"
            )
            .unwrap();
        }
        source.push_str("];\n");
    }
}

/// The distinct gzip files: a file with the same bytes as an earlier one
/// reuses its static, so it is embedded once.
#[derive(Default)]
struct Blobs {
    /// The bytes of each embedded file and its path, by content hash.
    by_hash: BTreeMap<u64, Vec<(Vec<u8>, PathBuf)>>,
}

impl Blobs {
    /// The name of the static holding `bytes`, read from `path`.
    fn add(&mut self, path: &Path, bytes: Vec<u8>) -> String {
        let hash = fnv1a(&bytes);
        let same = self.by_hash.entry(hash).or_default();
        let index = match same.iter().position(|(known, _)| *known == bytes) {
            Some(index) => index,
            None => {
                same.push((bytes, path.to_owned()));
                same.len() - 1
            }
        };
        Self::static_name(hash, index)
    }

    fn static_name(hash: u64, index: usize) -> String {
        format!("GZ_{hash:016X}_{index}")
    }

    fn write_statics(&self, source: &mut String) {
        for (hash, files) in &self.by_hash {
            for (index, (_, path)) in files.iter().enumerate() {
                writeln!(
                    source,
                    "static {}: &[u8] = include_bytes!({:?});",
                    Self::static_name(*hash, index),
                    path.display().to_string()
                )
                .unwrap();
            }
        }
    }
}

/// 64-bit FNV-1a: a stable hash that needs no crate.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The file names the HTML loads from `url_prefix`, e.g. `app-x.js` from
/// `"/assets/app-x.js"`. Names below a further folder are not this page's.
fn references<'a>(html: &'a str, url_prefix: &str) -> Vec<&'a str> {
    let quoted = format!("\"{url_prefix}");
    html.match_indices(&quoted)
        .filter_map(|(at, _)| {
            let rest = &html[at + quoted.len()..];
            let end = rest.find(['"', '?'])?;
            Some(&rest[..end])
        })
        .filter(|name| !name.contains('/'))
        .collect()
}

fn mime_of(name: &str) -> Option<&'static str> {
    match Path::new(name).extension().and_then(|ext| ext.to_str()) {
        Some("js") => Some("text/javascript; charset=utf-8"),
        Some("css") => Some("text/css; charset=utf-8"),
        _ => None,
    }
}
