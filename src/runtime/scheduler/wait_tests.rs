//! The waits a stopped session leaves behind, for the provider that needs a sign-in.

use super::{ExternalId, Provider, SchedulerStore};
use super::{ProcessIdentity, StoppedOutcome};
use crate::runtime::{NewWork, RuntimeStore, WorkKind};

#[test]
fn a_session_that_needs_a_sign_in_waits_for_a_person_and_is_never_retried() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("ws");
    std::fs::create_dir(&workspace).unwrap();
    let store = RuntimeStore::open(&root.path().join(crate::brand::DB_FILE)).unwrap();
    let scheduler = SchedulerStore::new(store.clone());
    let work = store
        .create_work(NewWork {
            project_id: "demo",
            workspace: &workspace,
            kind: WorkKind::Task,
            parent_epic_id: None,
            title: "Needs a sign-in",
            rank: 1,
        })
        .unwrap()
        .id;
    let provider = Provider::External(ExternalId::new("example-agent"));
    scheduler.configure_work(work, provider, false).unwrap();
    store
        .authorize_direct_execution(work, b"brief", "human", 10)
        .unwrap();
    let claim = scheduler.claim_next(11, &[provider]).unwrap().unwrap();
    assert_eq!(claim.provider, provider);
    assert!(scheduler.begin_launch(&claim).unwrap());
    let process = ProcessIdentity {
        pid: 4242,
        fingerprint: "fake".into(),
    };
    scheduler.record_process(&claim, &process, None).unwrap();
    scheduler
        .confirm_stopped(&claim, StoppedOutcome::AuthRequired)
        .unwrap();

    // The wait has its own reason, kept apart from exhausted retries: no retry time, and nothing
    // is due however late it is.
    assert_eq!(
        scheduler.waiting_reason(work).unwrap(),
        Some(("auth_required".to_owned(), None))
    );
    assert!(scheduler.due_retries(i64::MAX / 2).unwrap().is_empty());
    // A person's run clears the wait.
    scheduler.resume_work(work).unwrap();
    assert_eq!(scheduler.waiting_reason(work).unwrap(), None);
}
