//! Reading and writing `QA.md`: YAML frontmatter, then the Markdown body.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_yaml_ng::Value;

use super::kind::QuestionKind;
use super::model::{AnswerVia, Message, Question, Reply, Request};
use super::note::{Delivery, DeliveryWay};
use crate::domain::Actor;
use crate::file_store::frontmatter::{Split, read_yaml, split};
use crate::file_store::model::Choice;
use crate::file_store::validate::Defect;

fn defect(field: &str, reason: impl Into<String>) -> Defect {
    Defect {
        field: field.into(),
        reason: reason.into(),
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ReplyFront {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    choice: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    images: Vec<String>,
    via: AnswerVia,
    #[serde(with = "crate::clock::serde_utc")]
    at: DateTime<Utc>,
    #[serde(
        default,
        with = "crate::clock::serde_opt_utc",
        skip_serializing_if = "Option::is_none"
    )]
    accepted_at: Option<DateTime<Utc>>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct QuestionFront {
    from: Actor,
    to: Actor,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tasks: Vec<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    choices: Vec<Choice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recommended: Option<String>,
    /// Read and dropped: files an earlier version wrote carry it, and `deny_unknown_fields`
    /// would refuse them without it.
    #[serde(default, rename = "askedBy", skip_serializing)]
    _asked_by: Option<String>,
    /// Read and dropped: questions saved while brainstorm mode existed carry it.
    #[serde(default, rename = "brainstorm", skip_serializing)]
    _brainstorm: Option<serde_yaml_ng::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    urgent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    approval: Option<super::approval::Approval>,
    #[serde(default, skip_serializing_if = "QuestionKind::is_decision")]
    kind: QuestionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    request: Option<String>,
    #[serde(default)]
    reply: Option<ReplyFront>,
    #[serde(default, with = "crate::clock::serde_opt_utc")]
    withdrawn_at: Option<DateTime<Utc>>,
    #[serde(
        default,
        with = "crate::clock::serde_opt_utc",
        skip_serializing_if = "Option::is_none"
    )]
    held_at: Option<DateTime<Utc>>,
    #[serde(with = "crate::clock::serde_utc")]
    created_at: DateTime<Utc>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct RequestFront {
    from: Actor,
    to: Actor,
    #[serde(default, with = "crate::clock::serde_opt_utc")]
    accepted_at: Option<DateTime<Utc>>,
    #[serde(default, with = "crate::clock::serde_opt_utc")]
    withdrawn_at: Option<DateTime<Utc>>,
    #[serde(with = "crate::clock::serde_utc")]
    created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    target: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delivery_way: Option<DeliveryWay>,
    #[serde(
        default,
        with = "crate::clock::serde_opt_utc",
        skip_serializing_if = "Option::is_none"
    )]
    delivered_at: Option<DateTime<Utc>>,
    #[serde(
        default,
        with = "crate::clock::serde_opt_utc",
        skip_serializing_if = "Option::is_none"
    )]
    acknowledged_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    plan: Option<super::plan::PlanFront>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    agent_id: Option<String>,
}

fn invalid(error: impl std::fmt::Display) -> Defect {
    defect(
        "frontmatter",
        format!("The frontmatter is not valid: {error}."),
    )
}

/// Read a `QA.md` whose folder is `id`. Only the shape is checked here; the rules are in
/// `check_message`.
pub fn parse_message(id: &str, text: &str) -> Result<Message, Defect> {
    let text = text.replace("\r\n", "\n");
    let Split::Found { yaml, body } = split(&text) else {
        return Err(defect(
            "frontmatter",
            "QA.md starts with a frontmatter between two --- lines.",
        ));
    };
    let value = read_yaml(yaml)?;
    let from = match &value {
        Value::Mapping(map) => map.get("from").and_then(Value::as_str),
        _ => None,
    };
    let body = body.trim().to_string();
    match from {
        Some("ai") => {
            let f: QuestionFront = serde_yaml_ng::from_value(value).map_err(invalid)?;
            if f.to != Actor::Human {
                return Err(defect("to", "A question is sent to a person."));
            }
            Ok(Message::Question(Question {
                id: id.to_string(),
                body,
                tasks: f.tasks,
                choices: f.choices,
                recommended: f.recommended,
                reply: f.reply.map(|r| Reply {
                    choice: r.choice,
                    text: r.text,
                    images: r.images,
                    via: r.via,
                    at: r.at,
                    accepted_at: r.accepted_at,
                }),
                withdrawn_at: f.withdrawn_at,
                held_at: f.held_at,
                created_at: f.created_at,
                urgent: f.urgent,
                approval: f.approval,
                kind: f.kind,
                request_id: f.request,
            }))
        }
        Some("human") => {
            let f: RequestFront = serde_yaml_ng::from_value(value).map_err(invalid)?;
            if f.to != Actor::Ai {
                return Err(defect("to", "A request is sent to an agent."));
            }
            Ok(Message::Request(Request {
                id: id.to_string(),
                body,
                accepted_at: f.accepted_at,
                withdrawn_at: f.withdrawn_at,
                created_at: f.created_at,
                target: f.target,
                delivery: Delivery {
                    way: f.delivery_way,
                    delivered_at: f.delivered_at,
                    acknowledged_at: f.acknowledged_at,
                },
                plan: f.plan.map(Into::into),
                agent_id: f.agent_id,
            }))
        }
        _ => Err(defect(
            "from",
            "from is ai (a question) or human (a request).",
        )),
    }
}

/// The text of a message's `QA.md`.
pub fn render_message(message: &Message) -> Result<String, Defect> {
    let (yaml, body) = match message {
        Message::Question(q) => (
            serde_yaml_ng::to_string(&QuestionFront {
                from: Actor::Ai,
                to: Actor::Human,
                tasks: q.tasks.clone(),
                choices: q.choices.clone(),
                recommended: q.recommended.clone(),
                _asked_by: None,
                _brainstorm: None,
                urgent: q.urgent.clone(),
                approval: q.approval.clone(),
                kind: q.kind,
                request: q.request_id.clone(),
                reply: q.reply.as_ref().map(|r| ReplyFront {
                    choice: r.choice.clone(),
                    text: r.text.clone(),
                    images: r.images.clone(),
                    via: r.via,
                    at: r.at,
                    accepted_at: r.accepted_at,
                }),
                withdrawn_at: q.withdrawn_at,
                held_at: q.held_at,
                created_at: q.created_at,
            }),
            &q.body,
        ),
        Message::Request(r) => (
            serde_yaml_ng::to_string(&RequestFront {
                from: Actor::Human,
                to: Actor::Ai,
                accepted_at: r.accepted_at,
                withdrawn_at: r.withdrawn_at,
                created_at: r.created_at,
                target: r.target,
                delivery_way: r.delivery.way,
                delivered_at: r.delivery.delivered_at,
                acknowledged_at: r.delivery.acknowledged_at,
                plan: r.plan.as_ref().map(Into::into),
                agent_id: r.agent_id.clone(),
            }),
            &r.body,
        ),
    };
    let yaml = yaml.map_err(|e| defect("frontmatter", format!("It cannot be written: {e}.")))?;
    Ok(format!("---\n{yaml}---\n\n{}\n", body.trim_end()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::parse_utc;

    #[test]
    fn a_question_round_trips() {
        let text = "---\nfrom: ai\nto: human\ntasks: [21, 22]\nchoices:\n  - { id: keep, label: 残す }\n  - { id: delete, label: 消す }\nrecommended: keep\nreply: null\nwithdrawnAt: null\ncreatedAt: 2026-11-17T09:00:00Z\n---\n既存のデータを残しますか。\n\n![いまの画面](attachments/current.png)\n";
        let Message::Question(q) = parse_message("Q-7", text).unwrap() else {
            panic!("a question");
        };
        assert_eq!(q.tasks, vec![21, 22]);
        assert_eq!(q.choices.len(), 2);
        assert_eq!(q.recommended.as_deref(), Some("keep"));
        assert!(q.reply.is_none() && q.withdrawn_at.is_none());
        assert_eq!(q.created_at, parse_utc("2026-11-17T09:00:00Z").unwrap());
        assert!(q.body.starts_with("既存のデータ") && q.body.ends_with("current.png)"));
        let written = render_message(&Message::Question(q.clone())).unwrap();
        assert!(written.contains("reply: null"));
        assert!(written.contains("withdrawnAt: null"));
        assert_eq!(
            parse_message("Q-7", &written).unwrap(),
            Message::Question(q)
        );
    }

    #[test]
    fn an_urgent_question_keeps_its_reason() {
        let text = "---\nfrom: ai\nto: human\nurgent: Deletes data for good.\nreply: null\nwithdrawnAt: null\ncreatedAt: 2026-11-17T09:00:00Z\n---\nDelete?\n";
        let Message::Question(q) = parse_message("Q-1", text).unwrap() else {
            panic!("a question");
        };
        assert_eq!(q.urgent.as_deref(), Some("Deletes data for good."));
        let written = render_message(&Message::Question(q.clone())).unwrap();
        assert!(
            written.contains("urgent: Deletes data for good."),
            "{written}"
        );
        assert_eq!(
            parse_message("Q-1", &written).unwrap(),
            Message::Question(q)
        );
        // An ordinary question writes no `urgent` field.
        let plain = text.replace("urgent: Deletes data for good.\n", "");
        let Message::Question(q) = parse_message("Q-1", &plain).unwrap() else {
            panic!("a question");
        };
        assert!(q.urgent.is_none());
        assert!(
            !render_message(&Message::Question(q))
                .unwrap()
                .contains("urgent")
        );
    }

    #[test]
    fn a_reply_and_a_request_round_trip() {
        let at = parse_utc("2026-11-17T10:00:00Z").unwrap();
        let q = Question {
            id: "Q-1".into(),
            body: "Which?".into(),
            tasks: vec![],
            choices: vec![
                crate::file_store::model::Choice {
                    id: "big".into(),
                    label: "The bigger one".into(),
                },
                crate::file_store::validate::other_choice(crate::nudge::Lang::En),
            ],
            recommended: None,
            reply: Some(Reply {
                images: Vec::new(),
                choice: Some("other".into()),
                text: Some("The smaller one.".into()),
                via: AnswerVia::Cli,
                at,
                accepted_at: Some(at),
            }),
            withdrawn_at: None,
            held_at: None,
            created_at: at,
            urgent: None,
            approval: None,
            kind: QuestionKind::Decision,
            request_id: None,
        };
        let written = render_message(&Message::Question(q.clone())).unwrap();
        assert!(written.contains("via: cli") && written.contains("choice: other"));
        assert!(!written.contains("request:"), "{written}");
        assert_eq!(
            parse_message("Q-1", &written).unwrap(),
            Message::Question(q.clone())
        );
        // The question of a request's planning session keeps its request.
        let asked = Question {
            request_id: Some("Q-7".into()),
            ..q
        };
        let written = render_message(&Message::Question(asked.clone())).unwrap();
        assert!(written.contains("request: Q-7"), "{written}");
        assert_eq!(
            parse_message("Q-1", &written).unwrap(),
            Message::Question(asked.clone())
        );
        assert!(
            crate::file_store::qa::check_message(&Message::Question(asked.clone()), "Q-1")
                .is_none()
        );
        let wrong = Question {
            request_id: Some("seven".into()),
            ..asked
        };
        assert!(crate::file_store::qa::check_message(&Message::Question(wrong), "Q-1").is_some());

        let r = Request {
            id: "Q-2".into(),
            body: "Add a link.".into(),
            accepted_at: Some(at),
            withdrawn_at: None,
            created_at: at,
            target: None,
            delivery: Delivery::default(),
            plan: None,
            agent_id: None,
        };
        let written = render_message(&Message::Request(r.clone())).unwrap();
        assert!(!written.contains("target"));
        assert!(!written.contains("plan"));
        assert!(!written.contains("agentId"));
        assert_eq!(
            parse_message("Q-2", &written).unwrap(),
            Message::Request(r.clone())
        );

        let chosen = Request {
            agent_id: Some("A-2".into()),
            ..r
        };
        let written = render_message(&Message::Request(chosen.clone())).unwrap();
        assert!(written.contains("agentId: A-2"), "{written}");
        assert_eq!(
            parse_message("Q-2", &written).unwrap(),
            Message::Request(chosen)
        );
    }

    #[test]
    fn a_note_names_no_agent() {
        use crate::file_store::qa::check_message;
        let at = parse_utc("2026-11-17T10:00:00Z").unwrap();
        let note = Request {
            id: "Q-5".into(),
            body: "Use the new API.".into(),
            accepted_at: None,
            withdrawn_at: None,
            created_at: at,
            target: Some(3),
            delivery: Delivery::default(),
            plan: None,
            agent_id: Some("A-2".into()),
        };
        let defect = check_message(&Message::Request(note), "Q-5").expect("a defect");
        assert_eq!(defect.field, "agentId");
    }

    #[test]
    fn a_note_round_trips_and_its_fields_are_checked() {
        use crate::file_store::qa::check_message;
        let text = "---\nfrom: human\nto: ai\nacceptedAt: null\nwithdrawnAt: null\ncreatedAt: 2026-11-17T09:00:00Z\ntarget: 12\ndeliveryWay: hook\ndeliveredAt: 2026-11-17T09:05:00Z\n---\nUse the new API.\n";
        let Message::Request(r) = parse_message("Q-3", text).unwrap() else {
            panic!("a request");
        };
        assert_eq!(r.target, Some(12));
        assert_eq!(r.delivery.way, Some(DeliveryWay::Hook));
        assert_eq!(
            r.delivery.delivered_at,
            Some(parse_utc("2026-11-17T09:05:00Z").unwrap())
        );
        assert!(check_message(&Message::Request(r.clone()), "Q-3").is_none());
        let written = render_message(&Message::Request(r.clone())).unwrap();
        assert!(!written.contains("acknowledgedAt"));
        assert_eq!(
            parse_message("Q-3", &written).unwrap(),
            Message::Request(r.clone())
        );

        // A delivery without a target, or an acknowledgement without a delivery, is a defect.
        let mut orphan = r.clone();
        orphan.target = None;
        assert!(check_message(&Message::Request(orphan), "Q-3").is_some());
        let mut early = r;
        early.delivery.delivered_at = None;
        assert!(check_message(&Message::Request(early.clone()), "Q-3").is_some());
        early.delivery.way = None;
        early.delivery.acknowledged_at = Some(parse_utc("2026-11-17T09:06:00Z").unwrap());
        assert!(check_message(&Message::Request(early), "Q-3").is_some());
    }

    #[test]
    fn a_plan_round_trips_and_is_checked() {
        use crate::file_store::qa::{Plan, PlanFailure, PlanState, check_message};
        let at = parse_utc("2026-11-17T10:00:00Z").unwrap();
        let mut r = Request {
            id: "Q-4".into(),
            body: "Plan it.".into(),
            accepted_at: Some(at),
            withdrawn_at: None,
            created_at: at,
            target: None,
            delivery: Delivery::default(),
            plan: Some(Plan::started()),
            agent_id: None,
        };
        assert!(check_message(&Message::Request(r.clone()), "Q-4").is_none());
        let written = render_message(&Message::Request(r.clone())).unwrap();
        assert!(written.contains("state: planning"), "{written}");
        assert_eq!(
            parse_message("Q-4", &written).unwrap(),
            Message::Request(r.clone())
        );
        r.plan = Some(Plan {
            state: PlanState::Done,
            ended_at: Some(at),
            cards: vec![12, 13],
            epic_id: Some("E-2".into()),
            failure: None,
        });
        assert!(check_message(&Message::Request(r.clone()), "Q-4").is_none());
        let written = render_message(&Message::Request(r.clone())).unwrap();
        assert_eq!(
            parse_message("Q-4", &written).unwrap(),
            Message::Request(r.clone())
        );
        r.plan = Some(Plan {
            state: PlanState::Failed,
            ended_at: Some(at),
            cards: Vec::new(),
            epic_id: None,
            failure: Some(PlanFailure::Error),
        });
        assert!(check_message(&Message::Request(r.clone()), "Q-4").is_none());
        let waiting = Plan {
            state: PlanState::Awaiting,
            ended_at: Some(at),
            cards: Vec::new(),
            epic_id: None,
            failure: None,
        };
        r.plan = Some(waiting.clone());
        assert!(check_message(&Message::Request(r.clone()), "Q-4").is_none());
        let written = render_message(&Message::Request(r.clone())).unwrap();
        assert!(written.contains("state: awaiting"), "{written}");
        assert_eq!(
            parse_message("Q-4", &written).unwrap(),
            Message::Request(r.clone())
        );
        // A plan that waits for answers has ended and has not failed.
        r.plan = Some(Plan {
            ended_at: None,
            ..waiting.clone()
        });
        assert!(check_message(&Message::Request(r.clone()), "Q-4").is_some());
        r.plan = Some(Plan {
            failure: Some(PlanFailure::Empty),
            ..waiting
        });
        assert!(check_message(&Message::Request(r.clone()), "Q-4").is_some());
        r.plan = Some(Plan {
            state: PlanState::Failed,
            ended_at: Some(at),
            cards: Vec::new(),
            epic_id: None,
            failure: Some(PlanFailure::Error),
        });
        // A plan that is over without an end time, or on a request with a card, is a defect.
        r.plan.as_mut().unwrap().ended_at = None;
        assert!(check_message(&Message::Request(r.clone()), "Q-4").is_some());
        r.plan = Some(Plan::started());
        r.target = Some(3);
        assert!(check_message(&Message::Request(r), "Q-4").is_some());
    }

    #[test]
    fn unknown_keys_and_missing_frontmatter_are_defects() {
        assert!(parse_message("Q-1", "Just text").is_err());
        let text =
            "---\nfrom: ai\nto: human\nkind: plan\ncreatedAt: 2026-11-17T09:00:00Z\n---\nX\n";
        assert!(parse_message("Q-1", text).is_err());
    }
}
