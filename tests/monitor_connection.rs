//! The remote connection: command line, saved settings, the PC-only API
//! and the start/stop supervision, over real HTTP on loopback.
//!
//! No test connects to Tailscale: the endpoint is opened by a mock connector, so a
//! "ready" status here proves the supervision, not a real tunnel.

#[path = "support/mobile_monitor.rs"]
mod support;

use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use assert_cmd::Command;
use board_core::cli::args::{Command as CliCommand, Parsed, parse, validate_monitor_args};
use board_core::foundation::database::documents;
use board_core::server::monitor_connection::config::ConfigStore;
use board_core::server::monitor_connection::contracts::ConnectionConfig;
use serde_json::{Value, json};

/// A project with one AI card that already has an acceptance condition, so it may sit in Todo.
fn home() -> tempfile::TempDir {
    use board_core::business::store::FileStore;
    use board_core::domain::{Actor, Assignee, NewTask};
    let home = tempfile::tempdir().unwrap();
    let files = FileStore::open(&home.path().join("shared"));
    let id = files
        .create_project("monitor", chrono::Utc::now())
        .unwrap()
        .id;
    files
        .create_task(
            &id,
            NewTask {
                title: "Sample".into(),
                description: "---\nacceptance:\n  - id: AC-1\n    text: Verify\n    done: false\n---\n\n## 作業内容\n\nRead-only fixture\n".into(),
                assignee: Assignee::Ai,
                actor: Actor::Human,
                draft: None,
            },
            chrono::Utc::now(),
        )
        .unwrap();
    home
}

// ------------------------------------------------------------- command line

fn run_cli(home: &Path) -> Command {
    let mut cmd = Command::cargo_bin("agboard").unwrap();
    cmd.env("AGBOARD_AUTOSTART", "0")
        .env("AGBOARD_OPEN_BROWSER", "0");
    cmd.env("AGBOARD_WATCH", "poll")
        .env("AGBOARD_HOME", home)
        .env("TZ", "UTC")
        .env_remove("AGBOARD_GOOGLE_CLIENT_ID")
        .env_remove("AGBOARD_GOOGLE_CLIENT_SECRET")
        .current_dir(home);
    cmd
}

fn exit_of(args: &[&str], envs: &[(&str, &str)]) -> (i32, String) {
    let home = tempfile::tempdir().unwrap();
    let mut cmd = run_cli(home.path());
    // The OS picks the port if parsing wrongly succeeds; never 7420.
    cmd.args(["serve", "--port", "0"]).args(args);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let out = cmd.timeout(Duration::from_secs(20)).output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code().unwrap_or(-1), text)
}

#[test]
fn bad_command_lines_exit_with_2() {
    let cases: Vec<Vec<&str>> = vec![
        vec!["--monitor", "lan"],
        vec!["--monitor", "both"],
        vec!["--monitor", "tailscale", "--lan-port", "8812"],
    ];
    for case in cases {
        let (code, text) = exit_of(&case, &[]);
        assert_eq!(code, 2, "{case:?}: {text}");
    }
}

#[test]
fn a_valid_tailscale_command_line_is_accepted() {
    let check = |extra: &[&str]| {
        let mut argv: Vec<std::ffi::OsString> =
            ["agboard", "serve"].iter().map(Into::into).collect();
        argv.extend(extra.iter().map(Into::into));
        let Ok(Parsed::Run(cli)) = parse(&argv) else {
            panic!("the command line must parse: {extra:?}");
        };
        let CliCommand::Serve(args) = &cli.command else {
            panic!("serve expected");
        };
        validate_monitor_args(args)
    };
    assert!(check(&["--monitor", "tailscale"]).unwrap());
    // Without --monitor, plain serve has no monitor request.
    assert!(!check(&[]).unwrap());
}

#[path = "support/remote_harness.rs"]
mod harness;
use harness::*;

// ------------------------------------------------------------- the local API

#[test]
fn get_returns_only_non_secret_state_and_only_to_the_local_page() {
    let home = home();
    let s = Server::start(home.path(), Opts::default());
    let v = s.get();
    let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "activeProvider",
            "failure",
            "revision",
            "settings",
            "status",
            "url"
        ]
    );
    assert_eq!(v["status"], "disabled");
    assert_eq!(v["settings"]["enabled"], false);
    let path = "/api/monitor-connections";
    assert_eq!(
        request(s.local, "GET", path, &[("Host", "evil.example")], "").status,
        403
    );
    assert_eq!(
        request(
            s.local,
            "GET",
            path,
            &[("Sec-Fetch-Site", "cross-site")],
            ""
        )
        .status,
        403
    );
    assert_eq!(
        request(
            s.local,
            "GET",
            path,
            &[("Origin", "http://evil.example")],
            ""
        )
        .status,
        403
    );
    // A write without the page's token is refused before anything is looked at.
    let bare = request(
        s.local,
        "PUT",
        "/api/monitor-connections/settings",
        &[],
        "{}",
    );
    assert_eq!(bare.status, 403);
    let bare = request(s.local, "POST", "/api/monitor-connections/start", &[], "{}");
    assert_eq!(bare.status, 403);
    assert_eq!(s.mock.opens.load(Ordering::SeqCst), 0);
}

#[test]
fn settings_use_revisions_validate_input_and_are_saved_privately() {
    let home = home();
    let s = Server::start(home.path(), Opts::default());
    let r = s.put(true, 0);
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.json()["revision"], 1);
    assert_eq!(
        r.json()["settings"],
        json!({"enabled": true, "provider": "tailscale"})
    );
    assert_eq!(r.json()["status"], "disabled");
    // a stale revision conflicts and changes nothing
    let r = s.put(false, 0);
    assert_eq!(r.status, 409);
    assert_eq!(r.json()["error"]["code"], "revision_conflict");
    assert_eq!(s.get()["settings"]["enabled"], true);
    // no email is needed to enable, and an equal save is still a new revision
    let r = s.put(true, 1);
    assert_eq!(r.status, 200, "{}", r.body);
    // The Google settings are no longer part of the contract.
    for extra in [
        json!({"allowEmails": ["me@example.com"]}),
        json!({"oauthApp": "managed"}),
    ] {
        let mut body = json!({"enabled": true, "revision": 2});
        body.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let r = s.write("PUT", "/api/monitor-connections/settings", &body);
        assert_eq!(r.status, 422, "{body}");
    }
    let settings = s.get()["settings"].clone();
    assert_eq!(settings.as_object().unwrap().len(), 2);
    assert_eq!(s.get()["revision"], 2);
    let saved = ConfigStore::new(home.path()).load().unwrap();
    assert_eq!(saved.revision, 2);
    assert!(saved.enabled);
}

#[cfg(unix)]
#[test]
fn a_failed_save_changes_nothing_and_starts_nothing() {
    let home = home();
    let s = Server::start(home.path(), Opts { ..Opts::default() });
    assert_eq!(s.put(false, 0).status, 200);
    let database =
        rusqlite::Connection::open(home.path().join(board_core::brand::DB_FILE)).unwrap();
    database
        .execute_batch(
            "CREATE TRIGGER no_insert BEFORE INSERT ON app_documents
             WHEN NEW.id = 'monitor_connection' BEGIN SELECT RAISE(ABORT, 'blocked'); END;
             CREATE TRIGGER no_update BEFORE UPDATE ON app_documents
             WHEN NEW.id = 'monitor_connection' BEGIN SELECT RAISE(ABORT, 'blocked'); END;",
        )
        .unwrap();
    let r = s.put(true, 1);
    database
        .execute_batch("DROP TRIGGER no_insert; DROP TRIGGER no_update;")
        .unwrap();
    assert_eq!(r.status, 500, "{}", r.body);
    assert_eq!(r.json()["error"]["code"], "save_failed");
    let v = s.get();
    assert_eq!(v["revision"], 1);
    assert_eq!(v["settings"]["enabled"], false);
    assert_eq!(v["status"], "disabled");
    assert_eq!(s.mock.opens.load(Ordering::SeqCst), 0);
    assert!(!ConfigStore::new(home.path()).load().unwrap().enabled);
}

// ------------------------------------------------------- start, stop, secrets

#[test]
fn stopping_while_connecting_never_publishes_the_old_tunnel() {
    let home = home();
    let s = Server::start(home.path(), Opts { ..Opts::default() });
    assert_eq!(s.put(true, 0).status, 200);
    let (release, hold) = mpsc::channel();
    *s.mock.hold.lock().unwrap() = Some(hold);
    assert_eq!(s.start_connection().status, 202);
    s.wait_status("starting");
    let backend = backend_addr(s.mock.calls.lock().unwrap().last().unwrap());
    assert_eq!(s.stop_connection().json()["status"], "disabled");
    let _ = release.send(());
    std::thread::sleep(Duration::from_millis(300));
    let v = s.get();
    assert_eq!(v["status"], "disabled");
    assert_eq!(v["url"], Value::Null);
    assert!(std::net::TcpStream::connect_timeout(&backend, Duration::from_millis(500)).is_err());
}

#[test]
fn a_failed_start_is_reported_without_a_secret_and_can_be_retried() {
    let home = home();
    let s = Server::start(home.path(), Opts { ..Opts::default() });
    assert_eq!(s.put(true, 0).status, 200);
    *s.mock.fail.lock().unwrap() = true;
    assert_eq!(s.start_connection().status, 202);
    let v = s.wait_status("failed");
    assert_eq!(v["failure"], "tailscale_serve_failed");
    assert_eq!(v["url"], Value::Null);
    // A connection that did not come up has no passcode to show.
    assert!(v.get("passcode").is_none(), "{v}");
    // the PC entrance still works
    assert_eq!(
        request(s.local, "GET", "/api/projects", &[], "").status,
        200
    );
    *s.mock.fail.lock().unwrap() = false;
    assert_eq!(s.start_connection().status, 202);
    assert_eq!(s.wait_status("ready")["url"], PUBLIC);
}

// ------------------------------------------------------- startup and restore

#[test]
fn an_unreadable_settings_row_keeps_the_pc_entrance_and_can_be_replaced() {
    let home = home();
    documents::put_for_test(
        &documents::database_in(home.path()),
        "monitor_connection",
        "{ not json",
    );
    let s = Server::start(home.path(), Opts { ..Opts::default() });
    let v = s.get();
    assert_eq!(v["status"], "failed");
    assert_eq!(v["failure"], "config_unreadable");
    assert_eq!(s.mock.opens.load(Ordering::SeqCst), 0);
    assert_eq!(
        request(s.local, "GET", "/api/projects", &[], "").status,
        200
    );
    assert_eq!(s.start_connection().status, 409);
    assert_eq!(s.put(false, 0).status, 200);
    assert_eq!(s.get()["status"], "disabled");
}

#[test]
fn settings_saved_from_the_command_line_show_in_a_running_board_without_a_reload() {
    use board_core::server::monitor_connection::settings::{Change, apply};

    let home = home();
    let s = Server::start(home.path(), Opts::default());
    let before = s.get();
    assert_eq!(before["settings"]["enabled"], false);
    let saved = apply(
        home.path(),
        Change {
            enabled: Some(true),
        },
    )
    .unwrap();
    let after = s.get();
    assert_eq!(after["settings"]["enabled"], true);
    assert_eq!(after["revision"], saved.revision);
    // Saving does not start or replace a connection.
    assert_ne!(after["status"], "ready");
    assert_eq!(s.mock.opens.load(Ordering::SeqCst), 0);
    // The board's own save then works on top of what the command line wrote.
    assert_eq!(s.put(false, saved.revision).status, 200);
    assert_eq!(s.get()["settings"]["enabled"], false);
}

#[test]
fn a_start_on_a_disabled_setting_saves_it_as_enabled_first() {
    let home = home();
    let s = Server::start(home.path(), Opts { ..Opts::default() });
    assert_eq!(s.put(false, 0).status, 200);
    assert!(!ConfigStore::new(home.path()).load().unwrap().enabled);
    // The start saves enabled under the next revision.
    let r = s.start_connection();
    assert_eq!(r.status, 202, "{}", r.body);
    assert_eq!(r.json()["revision"], 2);
    s.wait_status("ready");
    let saved = ConfigStore::new(home.path()).load().unwrap();
    assert!(saved.enabled);
    assert_eq!(saved.revision, 2);
    // The enabled setting survives a restart and the connection is restored.
    drop(s);
    let s = Server::start(home.path(), Opts { ..Opts::default() });
    assert_eq!(s.wait_status("ready")["url"], PUBLIC);
}

#[test]
fn an_explicit_start_announces_after_it_is_up_and_overrides_a_saved_off_setting() {
    let home = home();
    ConfigStore::new(home.path())
        .save(&ConnectionConfig {
            enabled: false,
            revision: 2,
        })
        .unwrap();
    let s = Server::start(
        home.path(),
        Opts {
            explicit: true,
            ..Opts::default()
        },
    );
    // The startup announces the URL together with the passcode the PC shows.
    let ready = s.ready.clone().expect("an explicit start announces itself");
    assert_eq!(ready.url, PUBLIC);
    assert_eq!(ready.passcode.expose().len(), 4);
    assert!(ready.passcode.expose().bytes().all(|b| b.is_ascii_digit()));
    assert_eq!(s.get()["passcode"], ready.passcode.expose());
    assert!(!format!("{ready:?}").contains(ready.passcode.expose()));
    let v = s.get();
    assert_eq!(v["status"], "ready");
    assert_eq!(v["settings"]["enabled"], true);
    assert_eq!(v["revision"], 2);
    // the command line is not written back
    assert!(!ConfigStore::new(home.path()).load().unwrap().enabled);
    // and the passcode is not written anywhere
    assert!(
        !all_files_text(home.path())
            .to_lowercase()
            .contains("passcode")
    );
}

#[test]
fn a_failed_explicit_start_ends_the_run_and_leaves_no_serve_file() {
    let home = home();
    let mock = Arc::new(MockConnector::default());
    *mock.fail.lock().unwrap() = true;
    let result = Server::try_start(
        home.path(),
        Opts {
            mock,
            explicit: true,
            ..Opts::default()
        },
    );
    let error = result.err().expect("the run must fail");
    assert_eq!(error.exit_code(), 1);
    assert!(!home.path().join("serve.json").exists());
}

// ------------------------------------------------------- other entrances

#[test]
fn the_local_entrance_serves_no_pairing_or_device_routes() {
    let home = home();
    let s = Server::start(home.path(), Opts::default());
    for path in [
        "/api/pairings",
        "/api/devices",
        "/api/monitor-connections/transports/lan/start",
    ] {
        let r = request(s.local, "GET", path, &[], "");
        assert!(matches!(r.status, 404 | 405), "{path} -> {}", r.status);
    }
    assert_eq!(s.mock.opens.load(Ordering::SeqCst), 0);
}

// ------------------------------------------------- internal area and keychain

#[test]
fn settings_live_in_the_internal_area_and_no_settings_file_is_made() {
    let home = home();
    let s = Server::start(home.path(), Opts::default());
    assert_eq!(s.put(true, 0).status, 200);
    let db = documents::database_in(home.path());
    assert!(
        documents::read(&db, "monitor_connection")
            .unwrap()
            .is_some()
    );
    assert!(!home.path().join("monitor").exists());
    assert!(ConfigStore::new(home.path()).load().unwrap().enabled);
    // the old location is not read: a file there changes nothing
    drop(s);
    let other = self::home();
    std::fs::create_dir_all(other.path().join("monitor")).unwrap();
    std::fs::write(
        other.path().join("monitor/config.json"),
        r#"{"formatVersion":1,"revision":5,"enabled":true}"#,
    )
    .unwrap();
    let s = Server::start(other.path(), Opts::default());
    assert_eq!(s.get()["revision"], 0);
    assert_eq!(s.get()["settings"]["enabled"], false);
}

#[test]
fn a_settings_row_written_for_the_google_sign_in_is_unreadable_and_can_be_replaced() {
    let home = home();
    documents::put_for_test(
        &documents::database_in(home.path()),
        "monitor_connection",
        r#"{"formatVersion":1,"revision":3,"enabled":true,"allowEmails":["a@x.com"],"oauthApp":"managed"}"#,
    );
    let s = Server::start(home.path(), Opts { ..Opts::default() });
    // Not started with half-understood settings; the PC says so and can start over.
    let v = s.get();
    assert_eq!(v["status"], "failed");
    assert_eq!(v["failure"], "config_unreadable");
    assert_eq!(s.mock.opens.load(Ordering::SeqCst), 0);
    assert_eq!(s.put(true, 0).status, 200);
    assert_eq!(s.get()["failure"], Value::Null);
}
