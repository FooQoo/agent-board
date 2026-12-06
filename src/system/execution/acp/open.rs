//! How a session is opened: a new one, or the one the work item saved. A provider that
//! advertises `session/resume` is resumed, else one that advertises `session/load` is loaded,
//! else a new session carries on from the first message. A provider registered with a `resume`
//! setting overrides what it advertises.

use crate::system::providers::ResumeMode;

/// The request that opens the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    Resume,
    Load,
    New,
}

/// Choose how to open a session. `saved` says the work item has a session to reopen;
/// `can_resume` and `can_load` are what the provider advertised in `initialize`.
pub(super) fn way(saved: bool, preference: ResumeMode, can_resume: bool, can_load: bool) -> Way {
    if !saved {
        return Way::New;
    }
    match preference {
        ResumeMode::Resume => Way::Resume,
        ResumeMode::Load => Way::Load,
        ResumeMode::Never => Way::New,
        ResumeMode::Advertised if can_resume => Way::Resume,
        ResumeMode::Advertised if can_load => Way::Load,
        ResumeMode::Advertised => Way::New,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_reopened_as_the_provider_advertises_unless_the_registry_says_otherwise() {
        let pick = |saved, preference, resume, load| way(saved, preference, resume, load);
        let advertised = ResumeMode::Advertised;
        assert_eq!(pick(false, advertised, true, true), Way::New);
        assert_eq!(pick(true, advertised, true, true), Way::Resume);
        assert_eq!(pick(true, advertised, false, true), Way::Load);
        assert_eq!(pick(true, advertised, false, false), Way::New);
        assert_eq!(pick(true, ResumeMode::Load, true, false), Way::Load);
        assert_eq!(pick(true, ResumeMode::Resume, false, false), Way::Resume);
        assert_eq!(pick(true, ResumeMode::Never, true, true), Way::New);
    }
}
