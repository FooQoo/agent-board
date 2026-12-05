//! The first-run guide's one stored fact: whether this data area has seen it.
//! Every operation takes the guide's lock.

use super::super::FileStore;
use super::super::onboarding_state::{self as state, GuideOutcome, OnboardingFile};
use crate::error::CliError;

impl FileStore {
    /// The guide's state. A file that cannot be read is an error.
    pub fn guide(&self) -> Result<OnboardingFile, CliError> {
        let shared = self.shared_dir();
        if !state::state_file(shared).exists() {
            return Ok(OnboardingFile::fresh());
        }
        state::with_lock(shared, || state::read(shared))
    }

    /// Record how the guide ended. A later call replaces the earlier outcome.
    pub fn guide_seen(&self, outcome: GuideOutcome) -> Result<OnboardingFile, CliError> {
        let shared = self.shared_dir();
        state::with_lock(shared, || {
            state::read(shared)?;
            let file = OnboardingFile::with_status(outcome.into());
            state::write(shared, &file)?;
            Ok(file)
        })
    }
}
