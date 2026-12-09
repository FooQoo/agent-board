//! The first-run guide's one stored fact: whether this data area has seen it.

use super::super::FileStore;
use super::super::onboarding_state::{self as state, GuideOutcome, OnboardingFile};
use crate::error::CliError;

impl FileStore {
    /// The guide's state. A row that cannot be read is an error.
    pub fn guide(&self) -> Result<OnboardingFile, CliError> {
        state::read(self.shared_dir())
    }

    /// Record how the guide ended. A later call replaces the earlier outcome.
    pub fn guide_seen(&self, outcome: GuideOutcome) -> Result<OnboardingFile, CliError> {
        state::record(self.shared_dir(), outcome.into())
    }
}
