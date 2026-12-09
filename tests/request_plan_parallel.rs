//! Planning sessions of several requests that run side by side in one project each keep the
//! cards and epics they made: the request's detail, the outcome recorded when the plan ends, and
//! the card a request that goes on to implementation starts never take a card another request's
//! session or a person made in the meantime. The stand-in `claude` changes the process
//! environment, so this binary holds one test.

mod common;

use std::fs;
use std::num::NonZeroU32;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use board_core::business::store::FileStore;
use common::{Running, demo_project, json_ok};
use serde_json::{Value, json};

/// The stand-in: each planning session tells its request by the request's text in its first
/// message. ALPHA makes one Todo card, BETA an epic with two Backlog cards; both then wait for
/// their `go-*` file so the plans overlap. GAMMA asks a question and ends; the answer resumes it
/// (its first message repeats the request, so the answer is told first), and it then makes one
/// Backlog card. Any other session is an implementation run.
fn write_stand_in(bin: &Path, out: &Path, home: &Path) {
    let script = bin.join("claude");
    fs::write(
        out.join("desc.md"),
        "---\nacceptance:\n  - id: AC-1\n    text: The file exists.\n    done: false\n---\n",
    )
    .unwrap();
    let question = r#"{"questions":[{"body":"CSV or JSON?","choices":[{"id":"csv","label":"CSV"},{"id":"json","label":"JSON"}]}]}"#;
    fs::write(
        &script,
        format!(
            "#!/bin/sh\n\
             IFS= read -r first\n\
             echo '{{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"s1\"}}'\n\
             export AGBOARD_HOME=\"{home}\" AGBOARD_AUTOSTART=0 AGBOARD_WATCH=poll\n\
             A=\"{agboard} --project Demo\"\n\
             wait_for() {{ while [ ! -f \"{out}/$1\" ]; do sleep 0.1; done; }}\n\
             case \"$*\" in\n\
             *'permission-mode plan'*)\n\
               case \"$first\" in\n\
               *ALPHA-REQ*)\n\
                 $A add Alpha --assignee ai --actor ai --desc-file \"{out}/desc.md\" >> \"{out}/cmd.txt\" 2>&1\n\
                 touch \"{out}/a-made\"; wait_for go-a;;\n\
               *BETA-REQ*)\n\
                 $A epic add BETA --name Beta --actor ai >> \"{out}/cmd.txt\" 2>&1\n\
                 $A add Beta1 --assignee ai --actor ai --backlog --epic BETA >> \"{out}/cmd.txt\" 2>&1\n\
                 $A add Beta2 --assignee ai --actor ai --backlog --epic BETA >> \"{out}/cmd.txt\" 2>&1\n\
                 touch \"{out}/b-made\"; wait_for go-b;;\n\
               *'answers to your questions'*)\n\
                 $A add Gamma --assignee ai --actor ai --backlog >> \"{out}/cmd.txt\" 2>&1;;\n\
               *GAMMA-REQ*)\n\
                 $A message ask --actor ai --no-wait --kind decision --questions-json '{question}' >> \"{out}/cmd.txt\" 2>&1;;\n\
               esac;;\n\
             *) printf 'RUN %s\\n' \"$*\" >> \"{out}/run.txt\";;\n\
             esac\n\
             echo '{{\"type\":\"result\",\"subtype\":\"success\",\"session_id\":\"s1\",\"result\":\"ok\",\"permission_denials\":[]}}'\n\
             cat > /dev/null\n",
            out = out.display(),
            home = home.display(),
            agboard = env!("CARGO_BIN_EXE_agboard"),
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
}

fn send(server: &Running, project: &str, text: &str, implement: bool) -> String {
    let mut parts = vec![("text", text), ("plan", "true")];
    if implement {
        parts.push(("implement", "true"));
    }
    let body = common::multipart("b0und", &parts, &[]);
    let reply = server.write_multipart(
        "POST",
        &format!("/api/projects/{project}/messages/requests"),
        body,
        "b0und",
    );
    assert_eq!(reply.status, 201, "{}", reply.body);
    reply.json()["request"]["id"].as_str().unwrap().to_owned()
}

fn wait_for(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(90);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The titles of the tasks and the IDs of the epics in a request's `plan.created`.
fn created(detail: &Value) -> (Vec<String>, Vec<String>) {
    let titles = |key: &str, field: &str| -> Vec<String> {
        let mut list: Vec<String> = detail["plan"]["created"][key]
            .as_array()
            .unwrap_or_else(|| panic!("{detail}"))
            .iter()
            .map(|item| item[field].as_str().unwrap().to_owned())
            .collect();
        list.sort();
        list
    };
    (titles("tasks", "title"), titles("epics", "id"))
}

#[test]
fn parallel_plans_keep_their_own_cards() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let bin = root.path().join("bin");
    let out = root.path().join("out");
    for dir in [&home, &bin, &out] {
        fs::create_dir(dir).unwrap();
    }
    demo_project(&home);
    let store = FileStore::open(&home.join("shared"));
    let project = store.project_by_name("Demo").unwrap().id;
    let pid = project.to_string();
    let agent = store.list_agents(&project).unwrap().remove(0);
    store
        .update_agent(
            &project,
            &agent.id,
            None,
            None,
            Some("claude-code"),
            NonZeroU32::new(4),
        )
        .unwrap();
    write_stand_in(&bin, &out, &home);
    let path = std::env::var("PATH").unwrap_or_default();
    // SAFETY: this binary holds one test, so nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("PATH", format!("{}:{path}", bin.display())) };
    unsafe { std::env::set_var("AGBOARD_ACP_SELF", env!("CARGO_BIN_EXE_agboard")) };
    let server = Running::start(&home);
    let detail = |id: &str| {
        server
            .get(&format!("/api/projects/{pid}/messages/{id}"))
            .json()
    };
    let made = |name: &str| out.join(name).exists();

    // Two plans overlap, and a person adds a card while both run.
    let alpha = send(&server, &pid, "ALPHA-REQ: add a hello file.", true);
    wait_for("alpha's card", || made("a-made"));
    let beta = send(&server, &pid, "BETA-REQ: build the export.", false);
    wait_for("beta's cards", || made("b-made"));
    json_ok(
        &home,
        &[
            "--project",
            "Demo",
            "add",
            "Manual",
            "--assignee",
            "human",
            "--actor",
            "human",
            "--json",
        ],
    );

    // While both run, each request shows only what its own session made.
    assert_eq!(created(&detail(&alpha)), (vec!["Alpha".to_owned()], vec![]));
    assert_eq!(
        created(&detail(&beta)),
        (
            vec!["Beta1".to_owned(), "Beta2".to_owned()],
            vec!["BETA".to_owned()]
        )
    );

    // The later plan ends first: its outcome holds only its own cards and epic.
    fs::write(out.join("go-b"), "").unwrap();
    wait_for("beta to end", || {
        detail(&beta)["request"]["plan"]["state"] == "done"
    });
    let shown = detail(&beta);
    assert_eq!(shown["request"]["plan"]["epicId"], "BETA", "{shown}");
    assert_eq!(
        shown["request"]["plan"]["cards"].as_array().unwrap().len(),
        2,
        "{shown}"
    );

    // A plan that only asks waits for its answer: it has made nothing, whatever else exists.
    let gamma = send(&server, &pid, "GAMMA-REQ: choose a format.", false);
    wait_for("gamma to wait for its answer", || {
        detail(&gamma)["request"]["plan"]["state"] == "awaiting"
    });
    let shown = detail(&gamma);
    assert_eq!(created(&shown), (vec![], vec![]), "{shown}");
    let asked = shown["plan"]["questions"][0]["id"]
        .as_str()
        .unwrap_or_else(|| panic!("{shown}"))
        .to_owned();

    // The first plan ends: the one Todo card it made is the one the board starts, though more
    // cards were made meanwhile.
    fs::write(out.join("go-a"), "").unwrap();
    wait_for("alpha's card to start", || {
        detail(&alpha)["plan"]["implementation"]["state"] == "ended"
    });
    let shown = detail(&alpha);
    assert_eq!(shown["plan"]["followUp"], Value::Null, "{shown}");
    assert_eq!(created(&shown), (vec!["Alpha".to_owned()], vec![]));
    assert_eq!(
        shown["plan"]["implementation"]["taskId"],
        shown["plan"]["created"]["tasks"][0]["id"]
    );
    assert_eq!(
        shown["request"]["plan"]["cards"].as_array().unwrap().len(),
        1
    );

    // The answer resumes the waiting plan; what the resumed session makes is that request's.
    let body = json!({"answers": [{"questionId": asked, "choiceId": "json"}]}).to_string();
    let answered = server.write(
        "POST",
        &format!("/api/projects/{pid}/messages/answers"),
        Some(&body),
    );
    assert_eq!(answered.status, 200, "{}", answered.body);
    wait_for("gamma to end", || {
        let state = detail(&gamma)["request"]["plan"]["state"].clone();
        assert_ne!(state, "failed", "{}", detail(&gamma));
        state == "done"
    });
    let shown = detail(&gamma);
    assert_eq!(
        created(&shown),
        (vec!["Gamma".to_owned()], vec![]),
        "{shown}"
    );
    assert_eq!(
        shown["request"]["plan"]["cards"].as_array().unwrap().len(),
        1,
        "{shown}"
    );

    // The files name the request whose session made each item; the person's card names none.
    let board = store.board(&project).unwrap();
    let by_title = |title: &str| {
        board
            .tasks
            .iter()
            .find(|task| task.title == title)
            .unwrap()
            .plan_request_id
            .clone()
    };
    assert_eq!(by_title("Alpha").as_deref(), Some(alpha.as_str()));
    assert_eq!(by_title("Beta1").as_deref(), Some(beta.as_str()));
    assert_eq!(by_title("Gamma").as_deref(), Some(gamma.as_str()));
    assert_eq!(by_title("Manual"), None);
    let epic = board
        .epics
        .iter()
        .find(|e| e.id.as_str() == "BETA")
        .unwrap();
    assert_eq!(epic.plan_request_id.as_deref(), Some(beta.as_str()));

    server.stop();
}
