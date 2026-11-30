use super::*;

#[tokio::test]
async fn a_request_is_urgent_opens_the_project_and_ignores_the_questions_switch() {
    let mut rig = rig();
    // The default settings switch the questions kind off; the request is sent all the same.
    let mut ctx = rig.ctx(true);
    ctx.settings.kinds.questions = false;
    ctx.settings.kinds.results = false;
    rig.dispatcher.deliver_approval(&ctx, PROJECT, "Q-7").await;
    let sent = rig.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].urgency, "high");
    let plain = rig.browser.take().unwrap().open(&sent[0].body);
    let json: serde_json::Value = serde_json::from_slice(&plain).unwrap();
    assert_eq!(
        json["url"],
        format!("https://board.example.dev/?project={PROJECT}&approval=Q-7")
    );
    assert_eq!(
        json["body"],
        "An AI chat is asking for permission to manage the board"
    );
}

#[tokio::test]
async fn a_request_is_sent_once_and_waits_for_the_entrance() {
    let rig = rig();
    // While the entrance is down nothing is sent or recorded.
    rig.dispatcher
        .deliver_approval(&rig.ctx(false), PROJECT, "Q-7")
        .await;
    assert!(rig.sent().is_empty());
    // It is sent when the entrance is back, and not again after that.
    rig.dispatcher
        .deliver_approval(&rig.ctx(true), PROJECT, "Q-7")
        .await;
    rig.dispatcher
        .deliver_approval(&rig.ctx(true), PROJECT, "Q-7")
        .await;
    assert_eq!(rig.sent().len(), 1);
    // Another request is another notification.
    rig.dispatcher
        .deliver_approval(&rig.ctx(true), PROJECT, "Q-8")
        .await;
    assert_eq!(rig.sent().len(), 2);
}
