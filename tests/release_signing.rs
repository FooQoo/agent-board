//! Fixture tests for the signing, notarization and release-gate scripts. The
//! real `codesign`, `security`, `xcrun` and `ditto` are replaced by fakes that
//! record their arguments and return fixed results, so these tests check the
//! gate's decisions and exit codes only. They do NOT prove that Developer ID
//! signing or Apple notarization works. Everything runs in temporary
//! directories; no keychain, network, or real HOME is touched.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const ID: &str = "io.github.FooQoo.agent-board.agboard";
const TEAM: &str = "TEAM123456";
const T_ARM: &str = "aarch64-apple-darwin";
const T_X86: &str = "x86_64-apple-darwin";
// Obviously fake values; none is a real credential.
const FAKE_P12: &str = "ZmFrZS1wMTI=";
const FAKE_CERT_PW: &str = "fixture-cert-pw-not-real";
const FAKE_KEY_BODY: &str = "FIXTURE-API-KEY-BODY-NOT-REAL";
const FAKE_API_KEY: &str =
    "-----BEGIN PRIVATE KEY-----\nFIXTURE-API-KEY-BODY-NOT-REAL\n-----END PRIVATE KEY-----";
const FAKE_KEY_ID: &str = "FIXTUREKEY";
const FAKE_ISSUER: &str = "00000000-0000-0000-0000-000000000000";

fn repo(name: &str) -> PathBuf {
    Path::new(ROOT).join(name)
}

fn script(name: &str) -> PathBuf {
    repo(&format!("scripts/release/{name}"))
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn write_exe(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/bash\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A temporary world with fake tools first on PATH.
struct World {
    dir: tempfile::TempDir,
}

impl World {
    fn new() -> World {
        let w = World {
            dir: tempfile::tempdir().unwrap(),
        };
        for d in ["bin", "state", "runner"] {
            fs::create_dir_all(w.dir.path().join(d)).unwrap();
        }
        let bin = w.dir.path().join("bin");
        write_exe(
            &bin.join("security"),
            r#"echo "security $*" >> "$FAKE_LOG"
case "$1" in
  list-keychains)
    if [ "${2:-}" = "-d" ] && [ "${3:-}" = "user" ] && [ "${4:-}" = "-s" ]; then
      shift 4; printf '%s\n' "$@" > "$FAKE_STATE/list"
    else cat "$FAKE_STATE/list" 2>/dev/null || echo '    "/fake/login.keychain-db"'; fi ;;
  find-identity) cat "$FAKE_IDENTITIES" ;;
  import)
    # Record the file, the passphrase after -P, and whether the PEM is gone.
    f="$2"; shift 2; pw=""
    while [ $# -gt 0 ]; do [ "$1" = "-P" ] && pw="$2"; shift; done
    printf '%s' "$pw" > "$FAKE_STATE/import_pw"
    cp "$f" "$FAKE_STATE/import_file" 2>/dev/null || true
    if [ -e "$(cat "$FAKE_STATE/pem_path" 2>/dev/null)" ]; then echo yes; else echo no; fi > "$FAKE_STATE/pem_at_import"
    [ "$(cat "$f" 2>/dev/null)" = "REWRAPPED:$pw" ] || exit 1
    exit "${FAKE_IMPORT_EXIT:-0}" ;;
  delete-keychain) touch "$FAKE_STATE/deleted" ;;
esac
exit 0"#,
        );
        write_exe(
            &bin.join("codesign"),
            r#"echo "codesign $*" >> "$FAKE_LOG"
case "$1" in
  --force) [ "${FAKE_SIGN_EXIT:-0}" = 0 ] || exit "$FAKE_SIGN_EXIT"; eval "last=\${$#}"; printf SIGNED >> "$last" ;;
  --verify) exit "${FAKE_VERIFY_EXIT:-0}" ;;
  -dv)
    {
      echo "Identifier=${FAKE_IDENT:-io.github.FooQoo.agent-board.agboard}"
      echo "CodeDirectory v=20500 size=1 flags=${FAKE_FLAGS:-0x10000(runtime)} hashes=1 location=embedded"
      echo "Signature=${FAKE_SIGNATURE:-size=9000}"
      echo "Authority=${FAKE_AUTH:-Developer ID Application: Fixture (TEAM123456)}"
      echo "Authority=Developer ID Certification Authority"
      [ -n "${FAKE_NO_TIMESTAMP:-}" ] || echo "Timestamp=Oct 24, 2026 at 12:00:00"
      echo "TeamIdentifier=${FAKE_TEAM:-TEAM123456}"
    } >&2 ;;
  -dr) echo "designated => identifier \"x\" and anchor apple generic and certificate leaf[subject.OU] = ${FAKE_REQ_TEAM:-TEAM123456}${FAKE_REQ_EXTRA:-}" ;;
esac
exit 0"#,
        );
        write_exe(
            &bin.join("xcrun"),
            r#"echo "xcrun $*" >> "$FAKE_LOG"
# Remember the API key file the way notarytool would read it.
key=""; kid=""; prev=""
for a in "$@"; do
  [ "$prev" = "--key" ] && key="$a"; [ "$prev" = "--key-id" ] && kid="$a"; prev="$a"
done
if [ -n "$key" ]; then
  printf '%s' "$key" > "$FAKE_STATE/key_path"
  cp "$key" "$FAKE_STATE/key_seen" 2>/dev/null || true
  { stat -c %a "$key" 2>/dev/null || stat -f %Lp "$key"; } > "$FAKE_STATE/key_mode"
fi
case "$2" in
  submit|info) printf '%s\n' "${FAKE_NOTARY_JSON:-}"; exit "${FAKE_NOTARY_EXIT:-0}" ;;
  log) eval "last=\${$#}"; printf '{"issues":["leaked %s and %s"]}\n' "$(cat "$key")" "$kid" > "$last" ;;
esac
exit 0"#,
        );
        // OpenSSL: `rand -hex N`, and `pkcs12` decrypt / re-wrap. Passwords are
        // read from the environment variable named by `env:`; the fake records
        // the resolved values in state files, never in the argument log.
        write_exe(
            &bin.join("openssl"),
            r#"echo "openssl $*" >> "$FAKE_LOG"
resolve() { case "$1" in env:*) v="${1#env:}"; printf '%s' "${!v}" ;; *) printf '%s' "$1" ;; esac; }
case "$1" in
  rand) head -c 24 /dev/urandom | od -An -tx1 | tr -d ' \n'; echo ;;
  pkcs12)
    shift; in=""; out=""; passin=""; passout=""; export_mode=0
    while [ $# -gt 0 ]; do
      case "$1" in
        -in) in="$2"; shift ;; -out) out="$2"; shift ;;
        -passin) passin=$(resolve "$2"); shift ;; -passout) passout=$(resolve "$2"); shift ;;
        -export) export_mode=1 ;;
      esac; shift
    done
    if [ "$export_mode" = 0 ]; then
      [ "$passin" = "fixture-cert-pw-not-real" ] || { echo "wrong password" >&2; exit 1; }
      printf '%s' "$out" > "$FAKE_STATE/pem_path"
      printf 'PEM-FIXTURE' > "$out"
      { stat -c %a "$out" 2>/dev/null || stat -f %Lp "$out"; } > "$FAKE_STATE/pem_mode"
    else
      printf '%s' "$passout" > "$FAKE_STATE/passout"
      [ -n "$passout" ] || exit 1
      [ "$(cat "$in")" = PEM-FIXTURE ] || exit 1
      printf 'REWRAPPED:%s' "$passout" > "$out"
    fi ;;
esac
exit 0"#,
        );
        // `ditto -c -k <src> <zip>`: the fake only copies, enough to hash.
        write_exe(
            &bin.join("ditto"),
            r#"echo "ditto $*" >> "$FAKE_LOG"; cp "$3" "$4""#,
        );
        fs::write(
            w.path("identities"),
            format!(
                "  1) AAAA1111 \"Developer ID Application: Fixture ({TEAM})\"\n     1 valid identities found\n"
            ),
        )
        .unwrap();
        w
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn log(&self) -> String {
        fs::read_to_string(self.path("log")).unwrap_or_default()
    }

    fn cmd(&self, script_name: &str, args: &[&str]) -> Command {
        let mut c = Command::new("bash");
        c.arg(script(script_name)).args(args);
        let old = std::env::var("PATH").unwrap_or_default();
        c.env("PATH", format!("{}:{old}", self.path("bin").display()))
            .env("TZ", "UTC")
            .env("FAKE_LOG", self.path("log"))
            .env("FAKE_STATE", self.path("state"))
            .env("FAKE_IDENTITIES", self.path("identities"))
            .env("RUNNER_TEMP", self.path("runner"))
            .env("GITHUB_ENV", self.path("github_env"))
            .env_remove("APPLE_TEAM_ID")
            .env_remove("APPLE_ID")
            .env_remove("APPLE_APP_PASSWORD")
            .env_remove("APP_STORE_CONNECT_API_KEY")
            .env_remove("APP_STORE_CONNECT_KEY_ID")
            .env_remove("APP_STORE_CONNECT_ISSUER_ID")
            .env_remove("NOTARY_RESUME_ID");
        c
    }

    fn secrets(&self, c: &mut Command) {
        c.env("MACOS_CERT_P12", FAKE_P12)
            .env("MACOS_CERT_PASSWORD", FAKE_CERT_PW)
            .env("APPLE_TEAM_ID", TEAM);
    }

    fn prepare(&self, with_secrets: bool) -> Output {
        let mut c = self.cmd("sign-macos.sh", &["prepare"]);
        if with_secrets {
            self.secrets(&mut c);
        } else {
            c.env("APPLE_TEAM_ID", TEAM);
        }
        c.output().unwrap()
    }

    fn binary(&self) -> PathBuf {
        let p = self.path("agboard");
        fs::write(&p, b"unsigned-bytes").unwrap();
        p
    }
}

fn assert_no_secrets(output: &str) {
    for secret in [FAKE_P12, FAKE_CERT_PW, FAKE_KEY_BODY] {
        assert!(
            !output.contains(secret),
            "a secret value reached the output"
        );
    }
}

// ---- sign-macos.sh -------------------------------------------------------

/// The certificate password must reach OpenSSL only through the environment,
/// and `security import -P` may carry only the random one-time passphrase.
fn assert_password_never_on_a_command_line(w: &World) {
    let log = w.log();
    assert!(
        !log.contains(FAKE_CERT_PW),
        "the password is on a command line"
    );
    assert!(
        !log.contains(FAKE_P12),
        "the certificate is on a command line"
    );
    assert!(
        log.contains("-passin env:MACOS_CERT_PASSWORD"),
        "the decrypt must read the password from the environment: {log}"
    );
    assert!(log.contains("-passout env:"), "{log}");
    let onetime = fs::read_to_string(w.path("state/passout")).unwrap();
    assert!(!onetime.is_empty());
    assert_ne!(
        onetime, FAKE_CERT_PW,
        "the one-time passphrase equals the password"
    );
    assert_eq!(
        fs::read_to_string(w.path("state/import_pw")).unwrap(),
        onetime,
        "security import must use the one-time passphrase"
    );
    assert!(log.contains(&format!("-P {onetime}")), "{log}");
    assert_eq!(
        fs::read_to_string(w.path("state/pem_at_import"))
            .unwrap()
            .trim(),
        "no"
    );
    assert_eq!(
        fs::read_to_string(w.path("state/pem_mode")).unwrap().trim(),
        "600"
    );
    let pem = fs::read_to_string(w.path("state/pem_path")).unwrap();
    assert!(
        !Path::new(&pem).exists(),
        "the decrypted PEM was left behind"
    );
}

#[test]
fn prepare_makes_a_job_keychain_resolves_one_identity_and_cleanup_removes_it() {
    let w = World::new();
    let out = w.prepare(true);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert_no_secrets(&text(&out));
    let env = fs::read_to_string(w.path("github_env")).unwrap();
    assert!(env.contains(&format!(
        "SIGNING_KEYCHAIN_PATH={}/agboard-signing/agboard-signing.keychain-db",
        w.path("runner").display()
    )));
    assert!(env.contains("SIGNING_IDENTITY=AAAA1111"), "{env}");
    assert_no_secrets(&env);
    let log = w.log();
    assert!(log.contains("security create-keychain"));
    assert!(log.contains("-T /usr/bin/codesign"));
    assert!(!w.path("runner/agboard-signing/cert.p12").exists());
    assert_password_never_on_a_command_line(&w);

    let mut clean = w.cmd("sign-macos.sh", &["cleanup"]);
    let out = clean.output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(w.path("state/deleted").exists(), "keychain was not deleted");
    assert!(!w.path("runner/agboard-signing").exists());
    // The original search list came back.
    let list = fs::read_to_string(w.path("state/list")).unwrap();
    assert_eq!(list.trim(), "/fake/login.keychain-db");
    // A second cleanup is harmless.
    assert_eq!(
        w.cmd("sign-macos.sh", &["cleanup"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(0)
    );
}

#[test]
fn prepare_without_the_certificate_secret_stops_with_exit_2_and_makes_no_keychain() {
    let w = World::new();
    let out = w.prepare(false);
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert!(text(&out).contains("MACOS_CERT_P12"));
    assert!(!w.log().contains("create-keychain"));
    assert!(!w.path("runner/agboard-signing").exists());
}

#[test]
fn prepare_stops_with_exit_3_unless_exactly_one_identity_of_the_team_resolves() {
    let cases = [
        ("no identity", "     0 valid identities found\n".to_string()),
        (
            "another team",
            "  1) AAAA1111 \"Developer ID Application: Other (OTHER99999)\"\n".to_string(),
        ),
        (
            "wrong certificate kind",
            format!("  1) AAAA1111 \"Apple Development: Fixture ({TEAM})\"\n"),
        ),
        (
            "two identities",
            format!(
                "  1) AAAA1111 \"Developer ID Application: A ({TEAM})\"\n  2) BBBB2222 \"Developer ID Application: A ({TEAM})\"\n"
            ),
        ),
    ];
    for (name, identities) in cases {
        let w = World::new();
        fs::write(w.path("identities"), identities).unwrap();
        let out = w.prepare(true);
        assert_eq!(out.status.code(), Some(3), "{name}: {}", text(&out));
        assert!(
            w.path("state/deleted").exists(),
            "{name}: the keychain was left behind"
        );
        assert!(!w.path("runner/agboard-signing").exists(), "{name}");
    }
}

#[test]
fn prepare_stops_when_the_certificate_cannot_be_imported() {
    let w = World::new();
    let mut c = w.cmd("sign-macos.sh", &["prepare"]);
    w.secrets(&mut c);
    let out = c.env("FAKE_IMPORT_EXIT", "1").output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert_no_secrets(&text(&out));
    assert!(w.path("state/deleted").exists());
    assert_password_never_on_a_command_line(&w);
    // Nothing decrypted or re-wrapped survives the failure.
    assert!(!w.path("runner/agboard-signing").exists());
}

#[test]
fn prepare_stops_with_exit_2_when_the_certificate_password_is_wrong() {
    let w = World::new();
    let mut c = w.cmd("sign-macos.sh", &["prepare"]);
    w.secrets(&mut c);
    let out = c
        .env("MACOS_CERT_PASSWORD", "wrong-fixture-pw")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert!(!w.log().contains("security import"));
    assert!(!w.path("runner/agboard-signing").exists());
    let pem = fs::read_to_string(w.path("state/pem_path")).unwrap_or_default();
    assert!(pem.is_empty() || !Path::new(&pem).exists());
}

#[test]
fn sign_runs_the_exact_codesign_command_with_the_fixed_identifier() {
    let w = World::new();
    let bin = w.binary();
    let out = w
        .cmd("sign-macos.sh", &["sign", bin.to_str().unwrap()])
        .env("SIGNING_KEYCHAIN_PATH", "/kc/job.keychain-db")
        .env("SIGNING_IDENTITY", "AAAA1111")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let log = w.log();
    let expected = format!(
        "codesign --force --options runtime --timestamp --identifier {ID} --keychain /kc/job.keychain-db --sign AAAA1111 {}",
        bin.display()
    );
    assert!(log.contains(&expected), "{log}");
    assert!(log.contains("codesign --verify --strict --verbose=4"));
    assert!(!log.contains("--entitlements"));
}

#[test]
fn sign_fails_when_codesign_fails_or_the_keychain_is_not_prepared() {
    let w = World::new();
    let bin = w.binary();
    let run = |extra: Option<(&str, &str)>, keychain: bool| {
        let mut c = w.cmd("sign-macos.sh", &["sign", bin.to_str().unwrap()]);
        if keychain {
            c.env("SIGNING_KEYCHAIN_PATH", "/kc")
                .env("SIGNING_IDENTITY", "A");
        }
        if let Some((k, v)) = extra {
            c.env(k, v);
        }
        c.output().unwrap().status.code()
    };
    assert_eq!(run(Some(("FAKE_SIGN_EXIT", "1")), true), Some(1));
    assert_eq!(run(Some(("FAKE_VERIFY_EXIT", "1")), true), Some(1));
    assert_eq!(run(None, false), Some(2));
}

// ---- verify-signature.sh -------------------------------------------------

fn verify_sig(w: &World, env: &[(&str, &str)], team: Option<&str>) -> Output {
    let bin = w.binary();
    let mut c = w.cmd(
        "verify-signature.sh",
        &[
            bin.to_str().unwrap(),
            T_ARM,
            "--json",
            w.path("signature.json").to_str().unwrap(),
        ],
    );
    if let Some(t) = team {
        c.env("APPLE_TEAM_ID", t);
    }
    for (k, v) in env {
        c.env(k, v);
    }
    c.output().unwrap()
}

#[test]
fn signature_check_accepts_the_contract_and_writes_public_facts() {
    let w = World::new();
    let out = verify_sig(&w, &[], Some(TEAM));
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(w.path("signature.json")).unwrap()).unwrap();
    assert_eq!(json["identifier"], ID);
    assert_eq!(json["team_id"], TEAM);
    assert_eq!(json["runtime"], true);
    assert_eq!(json["timestamp"], true);
    assert_eq!(json["binary_sha256"].as_str().unwrap().len(), 64);
}

#[test]
fn signature_check_rejects_each_breach_of_the_contract() {
    let cases: [(&str, &[(&str, &str)]); 9] = [
        ("wrong identifier", &[("FAKE_IDENT", "com.example.other")]),
        ("wrong team", &[("FAKE_TEAM", "OTHER99999")]),
        ("no hardened runtime", &[("FAKE_FLAGS", "0x0(none)")]),
        ("no timestamp", &[("FAKE_NO_TIMESTAMP", "1")]),
        ("ad hoc", &[("FAKE_SIGNATURE", "adhoc")]),
        (
            "wrong authority",
            &[("FAKE_AUTH", "Apple Development: X (TEAM123456)")],
        ),
        ("verify fails", &[("FAKE_VERIFY_EXIT", "1")]),
        (
            "requirement names another team",
            &[("FAKE_REQ_TEAM", "OTHER99999")],
        ),
        (
            "requirement pins a hash",
            &[("FAKE_REQ_EXTRA", " and cdhash H\"abc\"")],
        ),
    ];
    for (name, env) in cases {
        let w = World::new();
        let out = verify_sig(&w, env, Some(TEAM));
        assert_eq!(out.status.code(), Some(1), "{name}: {}", text(&out));
        assert!(!w.path("signature.json").exists(), "{name}: wrote a record");
    }
}

#[test]
fn signature_check_needs_the_expected_team() {
    let w = World::new();
    assert_eq!(verify_sig(&w, &[], None).status.code(), Some(2));
}

// ---- notarize-macos.sh ---------------------------------------------------

fn notarize(w: &World, env: &[(&str, &str)], creds: bool) -> Output {
    let bin = w.binary();
    let mut c = w.cmd(
        "notarize-macos.sh",
        &[
            bin.to_str().unwrap(),
            T_ARM,
            w.path("evidence").to_str().unwrap(),
        ],
    );
    if creds {
        c.env("APP_STORE_CONNECT_API_KEY", FAKE_API_KEY)
            .env("APP_STORE_CONNECT_KEY_ID", FAKE_KEY_ID)
            .env("APP_STORE_CONNECT_ISSUER_ID", FAKE_ISSUER);
    }
    for (k, v) in env {
        c.env(k, v);
    }
    c.output().unwrap()
}

/// The key reaches notarytool only as a 0600 file path, never as an argument,
/// and the file is gone afterwards.
fn assert_key_handled_safely(w: &World) {
    let log = w.log();
    assert!(
        !log.contains(FAKE_KEY_BODY),
        "key contents on a command line"
    );
    assert!(
        !log.contains("--password") && !log.contains("--apple-id"),
        "{log}"
    );
    let path = fs::read_to_string(w.path("state/key_path")).unwrap();
    assert!(
        log.contains(&format!(
            "--key {path} --key-id {FAKE_KEY_ID} --issuer {FAKE_ISSUER}"
        )),
        "{log}"
    );
    assert_eq!(
        fs::read_to_string(w.path("state/key_mode")).unwrap().trim(),
        "600"
    );
    assert_eq!(
        fs::read_to_string(w.path("state/key_seen"))
            .unwrap()
            .trim_end(),
        FAKE_API_KEY
    );
    assert!(!Path::new(&path).exists(), "the key file was left behind");
}

fn notary_record(w: &World) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(w.path("evidence/notary.json")).unwrap()).unwrap()
}

#[test]
fn notarization_submits_a_zip_and_passes_only_on_accepted() {
    let w = World::new();
    let out = notarize(
        &w,
        &[("FAKE_NOTARY_JSON", r#"{"id":"sub-1","status":"Accepted"}"#)],
        true,
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert_no_secrets(&text(&out));
    let rec = notary_record(&w);
    assert_eq!(rec["status"], "Accepted");
    assert_eq!(rec["submission_id"], "sub-1");
    assert_eq!(rec["binary_sha256"].as_str().unwrap().len(), 64);
    let log = w.log();
    assert!(log.contains("notarytool submit"));
    assert!(log.contains(".zip"), "{log}");
    assert!(!log.contains(".tar.gz"));
    assert!(log.contains("--wait") && log.contains("--output-format json"));
    assert!(!log.contains("stapler"));
    assert_key_handled_safely(&w);
    assert_no_secrets(&fs::read_to_string(w.path("evidence/notary.json")).unwrap());
}

#[test]
fn notarization_that_is_not_accepted_stops_with_a_distinct_code_and_a_redacted_log() {
    let cases: [(&str, &str, &str, &str, i32); 5] = [
        (
            "invalid",
            r#"{"id":"sub-2","status":"Invalid"}"#,
            "0",
            "",
            4,
        ),
        (
            "rejected",
            r#"{"id":"sub-3","status":"Rejected"}"#,
            "1",
            "",
            4,
        ),
        (
            "still in progress",
            r#"{"id":"sub-4","status":"In Progress"}"#,
            "0",
            "",
            5,
        ),
        (
            "timeout",
            r#"{"id":"sub-5","status":"In Progress"}"#,
            "69",
            "",
            5,
        ),
        (
            "accepted but tool failed",
            r#"{"id":"sub-6","status":"Accepted"}"#,
            "1",
            "",
            5,
        ),
    ];
    for (name, json, exit, _, code) in cases {
        let w = World::new();
        let out = notarize(
            &w,
            &[("FAKE_NOTARY_JSON", json), ("FAKE_NOTARY_EXIT", exit)],
            true,
        );
        assert_eq!(out.status.code(), Some(code), "{name}: {}", text(&out));
        assert_no_secrets(&text(&out));
        assert_ne!(notary_record(&w)["status"], "Accepted", "{name}");
        let log = fs::read_to_string(w.path("evidence/notary-log.json")).unwrap();
        assert_no_secrets(&log);
        assert!(log.contains("[redacted]"), "{name}: {log}");
        assert!(!log.contains(FAKE_KEY_ID), "{name}: key id left in the log");
        assert_key_handled_safely(&w);
        assert!(!w.path("evidence/notary-log.raw.json").exists());
    }
}

#[test]
fn notarization_with_unreadable_output_fails_and_never_succeeds() {
    let w = World::new();
    let out = notarize(&w, &[("FAKE_NOTARY_JSON", "not json")], true);
    assert_eq!(out.status.code(), Some(5), "{}", text(&out));
}

#[test]
fn notarization_needs_the_key_the_key_id_and_the_issuer() {
    let w = World::new();
    let out = notarize(&w, &[], false);
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert!(!w.log().contains("notarytool submit"));
    for missing in [
        "APP_STORE_CONNECT_API_KEY",
        "APP_STORE_CONNECT_KEY_ID",
        "APP_STORE_CONNECT_ISSUER_ID",
    ] {
        let w = World::new();
        let out = notarize(&w, &[(missing, "")], true);
        assert_eq!(out.status.code(), Some(2), "{missing}: {}", text(&out));
        assert!(text(&out).contains(missing));
        assert!(!w.log().contains("notarytool"));
    }
}

#[test]
fn notarization_can_resume_an_earlier_submission_without_submitting_again() {
    let w = World::new();
    let out = notarize(
        &w,
        &[
            ("NOTARY_RESUME_ID", "sub-9"),
            ("FAKE_NOTARY_JSON", r#"{"id":"sub-9","status":"Accepted"}"#),
        ],
        true,
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let log = w.log();
    assert!(log.contains("notarytool info sub-9"));
    assert!(!log.contains("notarytool submit"));
    assert_key_handled_safely(&w);
}

// ---- release-gate.py -----------------------------------------------------

struct Evidence {
    dir: tempfile::TempDir,
}

fn sha256(bytes: &[u8]) -> String {
    let mut child = Command::new("shasum")
        .args(["-a", "256"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    child.stdin.take().unwrap().write_all(bytes).unwrap();
    let out = child.wait_with_output().unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string()
}

impl Evidence {
    /// Good evidence for both CPUs; each test then breaks one thing.
    fn new() -> Evidence {
        let e = Evidence {
            dir: tempfile::tempdir().unwrap(),
        };
        for target in [T_ARM, T_X86] {
            e.write_target(target, format!("signed-bytes-{target}").as_bytes());
        }
        e
    }

    fn target(&self, target: &str) -> PathBuf {
        self.dir.path().join("evidence").join(target)
    }

    fn write_target(&self, target: &str, binary: &[u8]) {
        let dir = self.target(target);
        fs::create_dir_all(&dir).unwrap();
        let stage = self.dir.path().join(format!("stage-{target}"));
        fs::create_dir_all(&stage).unwrap();
        fs::write(stage.join("agboard"), binary).unwrap();
        fs::write(stage.join("LICENSE"), "license").unwrap();
        fs::write(stage.join("THIRD_PARTY_NOTICES.txt"), "notices").unwrap();
        let status = Command::new("tar")
            .env("COPYFILE_DISABLE", "1")
            .args(["-czf"])
            .arg(dir.join(format!("agboard-1.0.0-{target}.tar.gz")))
            .arg("-C")
            .arg(&stage)
            .args(["agboard", "LICENSE", "THIRD_PARTY_NOTICES.txt"])
            .status()
            .unwrap();
        assert!(status.success());
        let hash = sha256(binary);
        fs::write(
            dir.join("signature.json"),
            serde_json::json!({
                "target": target, "identifier": ID, "team_id": TEAM,
                "authority": "Developer ID Application: Fixture (TEAM123456)",
                "runtime": true, "timestamp": true, "binary_sha256": hash, "sha": "abc123"
            })
            .to_string(),
        )
        .unwrap();
        fs::write(
            dir.join("notary.json"),
            serde_json::json!({
                "target": target, "submission_id": "sub", "status": "Accepted",
                "binary_sha256": hash, "zip_sha256": "z"
            })
            .to_string(),
        )
        .unwrap();
    }

    fn edit(&self, target: &str, file: &str, key: &str, value: serde_json::Value) {
        let path = self.target(target).join(file);
        let mut json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        json[key] = value;
        fs::write(path, json.to_string()).unwrap();
    }

    fn gate(&self, extra: &[&str]) -> Output {
        Command::new("python3")
            .arg("-I")
            .arg(script("release-gate.py"))
            .args(["--evidence"])
            .arg(self.dir.path().join("evidence"))
            .args(["--version", "1.0.0", "--out"])
            .arg(self.dir.path().join("out"))
            .args(extra)
            .env("TZ", "UTC")
            .output()
            .unwrap()
    }

    fn produced(&self) -> bool {
        self.dir.path().join("out").exists()
    }
}

#[test]
fn gate_passes_when_both_cpus_are_signed_and_accepted_and_writes_checksums() {
    let e = Evidence::new();
    let out = e.gate(&["--sha", "abc123", "--team-id", TEAM]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let sums = fs::read_to_string(e.dir.path().join("out/assets/SHA256SUMS")).unwrap();
    let mut lines = sums.lines();
    for target in [T_ARM, T_X86] {
        let name = format!("agboard-1.0.0-{target}.tar.gz");
        let bytes = fs::read(e.target(target).join(&name)).unwrap();
        assert_eq!(lines.next().unwrap(), format!("{}  {name}", sha256(&bytes)));
        assert!(e.dir.path().join("out/assets").join(&name).is_file());
    }
    assert!(lines.next().is_none());
}

#[test]
fn gate_fails_when_one_cpu_has_no_evidence() {
    for missing in [T_ARM, T_X86] {
        let e = Evidence::new();
        fs::remove_dir_all(e.target(missing)).unwrap();
        let out = e.gate(&[]);
        assert_eq!(out.status.code(), Some(1), "{}", text(&out));
        assert!(text(&out).contains(missing) && text(&out).contains("FAILED"));
        assert!(!e.produced(), "assets were produced for a failed gate");
    }
}

#[test]
fn gate_fails_when_a_cpu_is_missing_its_archive_or_records() {
    for file in [
        "agboard-1.0.0-x86_64-apple-darwin.tar.gz",
        "signature.json",
        "notary.json",
    ] {
        let e = Evidence::new();
        fs::remove_file(e.target(T_X86).join(file)).unwrap();
        let out = e.gate(&[]);
        assert_eq!(out.status.code(), Some(1), "{file}: {}", text(&out));
        assert!(!e.produced());
    }
}

#[test]
fn gate_fails_unless_notarization_is_accepted_on_both_cpus() {
    for status in ["Invalid", "Rejected", "In Progress", "Unknown", ""] {
        let e = Evidence::new();
        e.edit(T_ARM, "notary.json", "status", status.into());
        let out = e.gate(&[]);
        assert_eq!(out.status.code(), Some(1), "{status}: {}", text(&out));
        assert!(text(&out).contains("not Accepted"));
        assert!(!e.produced());
    }
}

#[test]
fn gate_checks_identifier_team_runtime_timestamp_and_authority() {
    let cases: [(&str, &str, serde_json::Value); 5] = [
        ("identifier", "identifier", "com.example.other".into()),
        ("runtime", "runtime", false.into()),
        ("timestamp", "timestamp", false.into()),
        ("authority", "authority", "Apple Development: X (T)".into()),
        ("team", "team_id", "OTHER99999".into()),
    ];
    for (name, key, value) in cases {
        let e = Evidence::new();
        e.edit(T_X86, "signature.json", key, value);
        let out = e.gate(&[]);
        assert_eq!(out.status.code(), Some(1), "{name}: {}", text(&out));
        assert!(!e.produced(), "{name}");
    }
}

#[test]
fn gate_rejects_a_team_that_is_not_the_expected_one_even_when_both_cpus_agree() {
    let e = Evidence::new();
    let out = e.gate(&["--team-id", "OTHER99999"]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(text(&out).contains("Team ID"));
}

#[test]
fn gate_rejects_a_binary_that_changed_after_signing_or_after_notarization() {
    // The archive holds other bytes than the ones that were signed.
    let e = Evidence::new();
    e.write_target(T_ARM, b"bytes changed after signing");
    let sig = e.target(T_ARM).join("signature.json");
    let notary = e.target(T_ARM).join("notary.json");
    let original = Evidence::new();
    fs::copy(original.target(T_ARM).join("signature.json"), &sig).unwrap();
    fs::copy(original.target(T_ARM).join("notary.json"), &notary).unwrap();
    let out = e.gate(&[]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(text(&out).contains("not the same bytes"));

    // The notarized bytes differ from the signed bytes.
    let e = Evidence::new();
    e.edit(T_X86, "notary.json", "binary_sha256", "0".repeat(64).into());
    let out = e.gate(&[]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(text(&out).contains("not the same bytes"));
    assert!(!e.produced());
}

#[test]
fn gate_rejects_a_signature_made_for_another_commit() {
    let e = Evidence::new();
    let out = e.gate(&["--sha", "different"]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
}

#[test]
fn gate_rejects_an_archive_with_unexpected_members() {
    let e = Evidence::new();
    let dir = e.target(T_ARM);
    let stage = e.dir.path().join("extra");
    fs::create_dir_all(&stage).unwrap();
    fs::write(stage.join("agboard"), format!("signed-bytes-{T_ARM}")).unwrap();
    fs::write(stage.join("stray"), "x").unwrap();
    let status = Command::new("tar")
        .env("COPYFILE_DISABLE", "1")
        .arg("-czf")
        .arg(dir.join(format!("agboard-1.0.0-{T_ARM}.tar.gz")))
        .arg("-C")
        .arg(&stage)
        .args(["agboard", "stray"])
        .status()
        .unwrap();
    assert!(status.success());
    let out = e.gate(&[]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
}

// ---- workflow ------------------------------------------------------------

/// The text of one top-level job of the workflow.
fn job(workflow: &str, name: &str) -> String {
    let header = format!("\n  {name}:\n");
    let start = workflow
        .find(&header)
        .unwrap_or_else(|| panic!("no job {name}"))
        + 1;
    let rest = &workflow[start + header.len() - 1..];
    let end = rest
        .lines()
        .scan(0usize, |pos, line| {
            let at = *pos;
            *pos += line.len() + 1;
            Some((at, line))
        })
        .find(|(_, l)| {
            l.starts_with("  ")
                && !l.starts_with("   ")
                && l.trim_end().ends_with(':')
                && !l.trim().starts_with('#')
        })
        .map(|(at, _)| at)
        .unwrap_or(rest.len());
    rest[..end].to_string()
}

#[test]
fn candidate_jobs_have_no_secrets_no_signing_and_no_write_access() {
    let wf = fs::read_to_string(repo(".github/workflows/release.yml")).unwrap();
    for name in ["version", "build", "candidates"] {
        let j = job(&wf, name);
        assert!(!j.contains("secrets."), "{name} touches secrets");
        assert!(
            !j.contains("notarytool") && !j.contains("sign-macos"),
            "{name}"
        );
        assert!(
            !j.contains("contents: write") && !j.contains("environment:"),
            "{name}"
        );
    }
    assert!(job(&wf, "build").contains("\"signed\":false"));
}

#[test]
fn secrets_and_write_access_live_only_in_the_formal_path() {
    let wf = fs::read_to_string(repo(".github/workflows/release.yml")).unwrap();
    let sign = job(&wf, "sign");
    assert!(sign.contains("environment: release-signing"));
    assert!(sign.contains("github.event_name != 'pull_request'"));
    assert!(sign.contains("github.ref_type == 'tag'"));
    assert!(sign.contains("needs: [version, build, candidates]"));
    for secret in [
        "MACOS_CERT_P12",
        "MACOS_CERT_PASSWORD",
        "APPLE_TEAM_ID",
        "APP_STORE_CONNECT_API_KEY",
        "APP_STORE_CONNECT_KEY_ID",
        "APP_STORE_CONNECT_ISSUER_ID",
    ] {
        assert!(
            sign.contains(&format!("secrets.{secret}")),
            "sign lacks {secret}"
        );
    }
    assert!(!wf.contains("APPLE_ID") && !wf.contains("APPLE_APP_PASSWORD"));
    // No secret value is written into the YAML and `set -x` is never used.
    assert!(!wf.contains("set -x") && !wf.contains("-x\n"));
    // Cleanup always runs, after everything else in the job.
    let cleanup_at = sign.find("sign-macos.sh cleanup").unwrap();
    let step = sign[..cleanup_at].rsplit("- name:").next().unwrap();
    assert!(step.contains("if: always()"), "cleanup must always run");
    assert_eq!(
        sign[cleanup_at..].matches("- name:").count(),
        0,
        "last step"
    );
    assert!(sign.rfind("if: always()").unwrap() < cleanup_at);
    // No other job reads a secret, and only the draft job can write contents.
    for name in [
        "release-gate",
        "release-draft",
        "version",
        "build",
        "candidates",
    ] {
        assert!(!job(&wf, name).contains("secrets."), "{name}");
    }
    assert!(
        !wf.contains("contents: write") || job(&wf, "release-draft").contains("contents: write")
    );
    assert_eq!(wf.matches("contents: write").count(), 1);
    // The draft depends on the gate, which depends on every signing job.
    let gate = job(&wf, "release-gate");
    assert!(gate.contains("needs: [version, candidates, linux-clean, windows-clean, sign]"));
    assert!(gate.contains("--extra extra") && gate.contains("check-candidates.py"));
    // Every target's clean-machine check and the full candidate set come before signing.
    assert!(job(&wf, "candidates").contains("needs: [version, build, linux-clean, windows-clean]"));
    assert!(job(&wf, "release-draft").contains("needs: [version, release-gate]"));
    assert!(job(&wf, "release-draft").contains("--draft"));
    assert!(
        !wf.contains("if: always() && needs"),
        "a gate that ignores failure"
    );
    // Signing happens before the pack, and the pack before the gate's inputs.
    let (s, n, p) = (
        sign.find("sign-macos.sh sign").unwrap(),
        sign.find("notarize-macos.sh").unwrap(),
        sign.find("package.sh").unwrap(),
    );
    assert!(s < n && n < p, "order must be sign, notarize, pack");
    assert!(!sign.contains("stapler"));
}

#[test]
fn every_action_is_pinned_to_a_full_commit_sha_with_the_version_as_a_comment() {
    let wf = fs::read_to_string(repo(".github/workflows/release.yml")).unwrap();
    let mut count = 0;
    for line in wf.lines().filter(|l| l.contains("uses:")) {
        if line.trim_start().starts_with('#') {
            continue;
        }
        count += 1;
        let rest = line.split("uses:").nth(1).unwrap().trim();
        let (spec, comment) = rest
            .split_once(" # ")
            .unwrap_or_else(|| panic!("no version comment: {line}"));
        let (_, sha) = spec
            .split_once('@')
            .unwrap_or_else(|| panic!("no ref: {line}"));
        assert!(
            sha.len() == 40 && sha.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
            "not a full commit SHA: {line}"
        );
        assert!(comment.trim().starts_with('v'), "version comment: {line}");
    }
    assert!(count >= 10, "found only {count} uses: lines");
}

#[test]
fn workflow_is_valid_yaml() {
    let ok = Command::new("python3")
        .args(["-c", "import sys,yaml;yaml.safe_load(open(sys.argv[1]))"])
        .arg(repo(".github/workflows/release.yml"))
        .output()
        .unwrap();
    if text(&ok).contains("No module named") {
        eprintln!("PyYAML is not installed; the YAML parse is skipped");
        return;
    }
    assert!(ok.status.success(), "{}", text(&ok));
}

#[test]
fn the_scripts_parse() {
    for name in [
        "sign-macos.sh",
        "verify-signature.sh",
        "notarize-macos.sh",
        "package.sh",
    ] {
        let out = Command::new("bash")
            .arg("-n")
            .arg(script(name))
            .output()
            .unwrap();
        assert!(out.status.success(), "{name}: {}", text(&out));
    }
}

// ---- check-candidates.py and the extra assets of the gate -----------------

const T_LINUX: &str = "x86_64-unknown-linux-gnu";
const T_WIN: &str = "x86_64-pc-windows-msvc";
const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const RUN: &str = "424242";

struct Candidates {
    dir: tempfile::TempDir,
}

impl Candidates {
    /// A complete, matching set of four candidates.
    fn new() -> Candidates {
        let c = Candidates {
            dir: tempfile::tempdir().unwrap(),
        };
        for target in [T_ARM, T_X86, T_LINUX, T_WIN] {
            c.write(target);
        }
        c
    }

    fn target(&self, target: &str) -> PathBuf {
        self.dir
            .path()
            .join("candidates")
            .join(format!("candidate-{target}"))
    }

    fn archive_name(target: &str) -> String {
        let ext = if target == T_WIN { "zip" } else { "tar.gz" };
        format!("agboard-1.0.0-{target}.{ext}")
    }

    fn write(&self, target: &str) {
        let dir = self.target(target);
        fs::create_dir_all(&dir).unwrap();
        let binary = if target == T_WIN {
            "agboard.exe"
        } else {
            "agboard"
        };
        let stage = self.dir.path().join(format!("stage-{target}"));
        fs::create_dir_all(&stage).unwrap();
        for name in [binary, "LICENSE", "THIRD_PARTY_NOTICES.txt"] {
            fs::write(stage.join(name), name).unwrap();
        }
        let archive = dir.join(Self::archive_name(target));
        let status = if target == T_WIN {
            Command::new("python3")
                .arg("-c")
                .arg("import sys,zipfile,os\nz=zipfile.ZipFile(sys.argv[1],'w')\n[z.write(os.path.join(sys.argv[2],n),n) for n in sys.argv[3:]]\nz.close()")
                .arg(&archive)
                .arg(&stage)
                .args([binary, "LICENSE", "THIRD_PARTY_NOTICES.txt"])
                .status()
                .unwrap()
        } else {
            Command::new("tar")
                .env("COPYFILE_DISABLE", "1")
                .arg("-czf")
                .arg(&archive)
                .arg("-C")
                .arg(&stage)
                .args([binary, "LICENSE", "THIRD_PARTY_NOTICES.txt"])
                .status()
                .unwrap()
        };
        assert!(status.success());
        fs::write(
            dir.join("candidate.json"),
            serde_json::json!({
                "version": "1.0.0", "target": target, "sha": SHA, "run_id": RUN, "signed": false
            })
            .to_string(),
        )
        .unwrap();
    }

    fn edit(&self, target: &str, key: &str, value: serde_json::Value) {
        let path = self.target(target).join("candidate.json");
        let mut json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        json[key] = value;
        fs::write(path, json.to_string()).unwrap();
    }

    fn check(&self, extra: &[&str]) -> Output {
        Command::new("python3")
            .arg("-I")
            .arg(script("check-candidates.py"))
            .arg("--candidates")
            .arg(self.dir.path().join("candidates"))
            .args(["--version", "1.0.0", "--sha", SHA, "--run-id", RUN, "--out"])
            .arg(self.dir.path().join("assets"))
            .args(extra)
            .output()
            .unwrap()
    }

    fn produced(&self) -> bool {
        self.dir.path().join("assets").exists()
    }
}

#[test]
fn candidates_pass_for_the_full_set_and_copy_every_archive() {
    let c = Candidates::new();
    let out = c.check(&[]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    for target in [T_ARM, T_X86, T_LINUX, T_WIN] {
        assert!(
            c.dir
                .path()
                .join("assets")
                .join(Candidates::archive_name(target))
                .is_file()
        );
    }
    let fine = Command::new("python3")
        .arg("-I")
        .arg(script("check-version.py"))
        .args(["--tag", "v1.0.0", "--assets"])
        .arg(c.dir.path().join("assets"))
        .output()
        .unwrap();
    // The version script also reads Cargo.toml, which is at another version; only the
    // asset check is of interest, so it must not complain about the assets.
    assert!(!text(&fine).contains("assets in"), "{}", text(&fine));
}

#[test]
fn candidates_fail_when_a_target_is_missing() {
    for missing in [T_ARM, T_X86, T_LINUX, T_WIN] {
        let c = Candidates::new();
        fs::remove_dir_all(c.target(missing)).unwrap();
        let out = c.check(&[]);
        assert_eq!(out.status.code(), Some(1), "{}", text(&out));
        assert!(text(&out).contains(missing) && text(&out).contains("FAILED"));
        assert!(!c.produced(), "assets were copied for a failed check");
    }
}

#[test]
fn candidates_fail_when_an_archive_or_record_is_missing_or_extra() {
    for target in [T_LINUX, T_WIN] {
        let c = Candidates::new();
        fs::remove_file(c.target(target).join(Candidates::archive_name(target))).unwrap();
        assert_eq!(c.check(&[]).status.code(), Some(1));
        let c = Candidates::new();
        fs::remove_file(c.target(target).join("candidate.json")).unwrap();
        assert_eq!(c.check(&[]).status.code(), Some(1));
        let c = Candidates::new();
        fs::write(c.target(target).join("stray"), "x").unwrap();
        assert_eq!(c.check(&[]).status.code(), Some(1));
    }
    let c = Candidates::new();
    fs::create_dir_all(c.dir.path().join("candidates/candidate-riscv64")).unwrap();
    assert_eq!(c.check(&[]).status.code(), Some(1));
}

#[test]
fn candidates_fail_on_a_different_version_commit_run_target_or_signed_state() {
    for (key, value) in [
        ("version", serde_json::json!("1.0.1")),
        ("sha", serde_json::json!("deadbeef")),
        ("run_id", serde_json::json!("1")),
        ("target", serde_json::json!("riscv64-unknown-linux-gnu")),
        ("signed", serde_json::json!(true)),
    ] {
        for target in [T_ARM, T_LINUX, T_WIN] {
            let c = Candidates::new();
            c.edit(target, key, value.clone());
            let out = c.check(&[]);
            assert_eq!(out.status.code(), Some(1), "{key} {target}: {}", text(&out));
            assert!(!c.produced());
        }
    }
}

#[test]
fn candidates_fail_on_an_archive_with_the_wrong_members() {
    let c = Candidates::new();
    let dir = c.target(T_WIN);
    let archive = dir.join(Candidates::archive_name(T_WIN));
    fs::remove_file(&archive).unwrap();
    let ok = Command::new("python3")
        .arg("-c")
        .arg("import sys,zipfile\nz=zipfile.ZipFile(sys.argv[1],'w')\nz.writestr('agboard.exe','x')\nz.close()")
        .arg(&archive)
        .status()
        .unwrap();
    assert!(ok.success());
    let out = c.check(&[]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    fs::write(&archive, "not a zip").unwrap();
    assert_eq!(c.check(&[]).status.code(), Some(1));
}

#[test]
fn candidates_check_only_the_targets_asked_for() {
    let c = Candidates::new();
    fs::remove_dir_all(c.target(T_ARM)).unwrap();
    fs::remove_dir_all(c.target(T_X86)).unwrap();
    let out = c.check(&["--target", T_LINUX, "--target", T_WIN]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
}

#[test]
fn gate_adds_the_linux_and_windows_assets_to_the_release_and_the_checksums() {
    let e = Evidence::new();
    let c = Candidates::new();
    let extra = c.dir.path().join("extra");
    fs::create_dir_all(&extra).unwrap();
    for target in [T_LINUX, T_WIN] {
        let name = Candidates::archive_name(target);
        fs::copy(c.target(target).join(&name), extra.join(&name)).unwrap();
    }
    let out = e.gate(&["--extra", extra.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let sums = fs::read_to_string(e.dir.path().join("out/assets/SHA256SUMS")).unwrap();
    assert_eq!(sums.lines().count(), 4, "{sums}");
    for target in [T_LINUX, T_WIN] {
        let name = Candidates::archive_name(target);
        let bytes = fs::read(e.dir.path().join("out/assets").join(&name)).unwrap();
        assert!(sums.contains(&format!("{}  {name}", sha256(&bytes))));
    }
    // Homebrew still renders from the same SHA256SUMS: only the macOS archives are used.
    let rendered = Command::new("python3")
        .arg("-I")
        .arg(script("render-formula.py"))
        .args(["--tag", "v1.0.0", "--sums"])
        .arg(e.dir.path().join("out/assets/SHA256SUMS"))
        .arg("--assets")
        .arg(e.dir.path().join("out/assets"))
        .output()
        .unwrap();
    assert_eq!(rendered.status.code(), Some(0), "{}", text(&rendered));
    let formula = String::from_utf8_lossy(&rendered.stdout);
    assert!(!formula.contains("linux") && !formula.contains("windows"));
}

#[test]
fn gate_fails_when_an_extra_asset_is_missing_or_stray() {
    for stray in [false, true] {
        let e = Evidence::new();
        let c = Candidates::new();
        let extra = c.dir.path().join("extra");
        fs::create_dir_all(&extra).unwrap();
        let name = Candidates::archive_name(T_LINUX);
        fs::copy(c.target(T_LINUX).join(&name), extra.join(&name)).unwrap();
        if stray {
            let win = Candidates::archive_name(T_WIN);
            fs::copy(c.target(T_WIN).join(&win), extra.join(&win)).unwrap();
            fs::write(extra.join("stray"), "x").unwrap();
        }
        let out = e.gate(&["--extra", extra.to_str().unwrap()]);
        assert_eq!(out.status.code(), Some(1), "{}", text(&out));
        assert!(!e.produced());
    }
}
