//! Which tracked files a spec scope includes. Decided from mode, path, and size alone: no file
//! content is fetched to decide.

use serde::Serialize;

/// The largest file a scope includes: 1 MiB.
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;

/// Why a tracked file is left out, in the order the rules are checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Exclusion {
    Symlink,
    Submodule,
    Secret,
    Dependency,
    Generated,
    Binary,
    TooLarge,
}

impl Exclusion {
    pub const ALL: [Exclusion; 7] = [
        Exclusion::Symlink,
        Exclusion::Submodule,
        Exclusion::Secret,
        Exclusion::Dependency,
        Exclusion::Generated,
        Exclusion::Binary,
        Exclusion::TooLarge,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Exclusion::Symlink => "symlink",
            Exclusion::Submodule => "submodule",
            Exclusion::Secret => "secret",
            Exclusion::Dependency => "dependency",
            Exclusion::Generated => "generated",
            Exclusion::Binary => "binary",
            Exclusion::TooLarge => "too_large",
        }
    }
}

const SECRET_EXTENSIONS: &[&str] = &[
    "pem", "key", "p12", "p8", "pfx", "jks", "keystore", "ppk", "kdbx", "env", "tfstate",
];
const SECRET_PREFIXES: &[&str] = &["id_rsa", "id_dsa", "id_ecdsa", "id_ed25519"];
const SECRET_NAMES: &[&str] = &[
    ".npmrc",
    ".pypirc",
    ".netrc",
    ".git-credentials",
    ".htpasswd",
];
const SECRET_DIRS: &[&str] = &[".ssh", ".aws"];
const SECRET_WORDS: &[&str] = &["secret", "credential", "password"];
const DATA_EXTENSIONS: &[&str] = &[
    "json",
    "yml",
    "yaml",
    "toml",
    "ini",
    "conf",
    "cfg",
    "txt",
    "env",
    "properties",
    "xml",
];
const TEMPLATE_SUFFIXES: &[&str] = &[".example", ".sample", ".template"];

const DEPENDENCY_DIRS: &[&str] = &[
    "node_modules",
    "vendor",
    "bower_components",
    ".pnpm-store",
    ".venv",
    "venv",
    "site-packages",
    "Pods",
    "Carthage",
];
const LOCKFILES: &[&str] = &[
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "Cargo.lock",
    "Gemfile.lock",
    "poetry.lock",
    "composer.lock",
    "go.sum",
    "bun.lockb",
    "Pipfile.lock",
];

const GENERATED_DIRS: &[&str] = &[
    "dist",
    "build",
    "target",
    "out",
    ".next",
    ".nuxt",
    "coverage",
    "__generated__",
    "generated",
    ".cache",
    "storybook-static",
];

const BINARY_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "ico", "bmp", "tiff", "psd", "pdf", "zip", "gz", "tgz",
    "tar", "bz2", "xz", "7z", "rar", "mp3", "mp4", "mov", "wav", "ogg", "webm", "avi", "woff",
    "woff2", "ttf", "otf", "eot", "wasm", "so", "dylib", "dll", "exe", "bin", "o", "a", "class",
    "jar", "pyc", "sqlite", "db", "pen",
];

/// The extension of a file name, lower-case; `None` when the name has no dot after its first
/// character (`.env` and `Makefile` have none).
fn extension(name: &str) -> Option<&str> {
    name.rfind('.')
        .filter(|at| *at > 0)
        .map(|at| &name[at + 1..])
}

fn is_secret(dirs: &[&str], name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if dirs.iter().any(|dir| SECRET_DIRS.contains(dir)) {
        return true;
    }
    if lower == ".env" || lower.starts_with(".env.") {
        return !TEMPLATE_SUFFIXES.iter().any(|s| lower.ends_with(s));
    }
    let ext = extension(&lower);
    if ext.is_some_and(|e| SECRET_EXTENSIONS.contains(&e))
        || SECRET_PREFIXES.iter().any(|p| lower.starts_with(p))
        || SECRET_NAMES.contains(&lower.as_str())
    {
        return true;
    }
    SECRET_WORDS.iter().any(|w| lower.contains(w))
        && ext.is_none_or(|e| DATA_EXTENSIONS.contains(&e))
}

fn is_generated(dirs: &[&str], name: &str) -> bool {
    if dirs.iter().any(|dir| GENERATED_DIRS.contains(dir)) {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".min.js")
        || lower.ends_with(".min.css")
        || lower.ends_with(".map")
        || lower.ends_with(".pb.go")
        || lower.ends_with("_pb2.py")
        || lower.ends_with(".g.dart")
        || lower.contains(".generated.")
}

/// The reason a tracked file is excluded, or `None` when the scope includes it. `mode` and
/// `kind` are the `git ls-tree` fields, `path` is repository-relative with `/` separators.
/// The folder rules look at the folders of the path, not at the file name itself.
pub fn exclusion(mode: &str, kind: &str, path: &str, size: u64) -> Option<Exclusion> {
    if mode == "120000" {
        return Some(Exclusion::Symlink);
    }
    if kind == "commit" || mode == "160000" {
        return Some(Exclusion::Submodule);
    }
    let mut parts: Vec<&str> = path.split('/').collect();
    let name = parts.pop().unwrap_or_default();
    if is_secret(&parts, name) {
        return Some(Exclusion::Secret);
    }
    if parts.iter().any(|dir| DEPENDENCY_DIRS.contains(dir)) || LOCKFILES.contains(&name) {
        return Some(Exclusion::Dependency);
    }
    if is_generated(&parts, name) {
        return Some(Exclusion::Generated);
    }
    let lower = name.to_ascii_lowercase();
    if extension(&lower).is_some_and(|e| BINARY_EXTENSIONS.contains(&e)) {
        return Some(Exclusion::Binary);
    }
    if size > MAX_FILE_BYTES {
        return Some(Exclusion::TooLarge);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(path: &str) -> Option<Exclusion> {
        exclusion("100644", "blob", path, 10)
    }

    #[test]
    fn secrets_are_recognised_by_name() {
        for path in [
            ".env",
            "app/.env.production",
            "keys/server.pem",
            "deploy/prod.env",
            "infra/terraform.tfstate",
            "AuthKey.p8",
            "public/.htpasswd",
            "id_rsa",
            "id_ed25519.pub",
            ".npmrc",
            "home/.ssh/config",
            "config/credentials.json",
            "db/PASSWORD.txt",
            "secrets",
        ] {
            assert_eq!(of(path), Some(Exclusion::Secret), "{path}");
        }
        for path in [
            ".env.example",
            ".env.local.template",
            "src/session_secret.rs",
            "docs/password_reset.md",
        ] {
            assert_eq!(of(path), None, "{path}");
        }
    }

    #[test]
    fn the_first_matching_rule_names_the_reason() {
        assert_eq!(
            exclusion("120000", "blob", "node_modules/a", 1),
            Some(Exclusion::Symlink)
        );
        assert_eq!(
            exclusion("160000", "commit", "libs/x", 0),
            Some(Exclusion::Submodule)
        );
        assert_eq!(of("node_modules/.env"), Some(Exclusion::Secret));
        assert_eq!(of("vendor/dist/a.js"), Some(Exclusion::Dependency));
        assert_eq!(of("dist/logo.png"), Some(Exclusion::Generated));
        assert_eq!(of("assets/logo.PNG"), Some(Exclusion::Binary));
        assert_eq!(
            exclusion("100644", "blob", "src/big.txt", MAX_FILE_BYTES + 1),
            Some(Exclusion::TooLarge)
        );
        assert_eq!(
            exclusion("100644", "blob", "src/edge.txt", MAX_FILE_BYTES),
            None
        );
    }

    #[test]
    fn folder_rules_do_not_match_a_file_name() {
        assert_eq!(of("scripts/build"), None);
        assert_eq!(of("src/main.rs"), None);
        assert_eq!(of("web/app.min.js"), Some(Exclusion::Generated));
        assert_eq!(of("proto/a.pb.go"), Some(Exclusion::Generated));
        assert_eq!(of("Cargo.lock"), Some(Exclusion::Dependency));
    }
}
