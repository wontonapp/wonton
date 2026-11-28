//! 观察新版本：记下各容器的基线，等观察期过去，看有没有容器多崩或换了镜像。
use wonton_protocol::CoreUpgradeFailure as Failure;

use super::super::observe::Baseline;
use super::super::state::Outcome;
use super::fail::Halt;
use super::{POLL, Updater, halt};

impl Updater<'_> {
    pub(super) async fn observing(&mut self) -> Result<(), Halt> {
        let limit = self.state.phase_limit_at();
        if self.resumed {
            let left = limit.saturating_sub(self.host.now());
            if left == 0 {
                return Err(halt(
                    Failure::TimedOut,
                    self.msg("upgrade-observe-timed-out", &[]),
                ));
            }
            self.up(left).await?;
        }
        let baseline = Baseline::of(&self.containers().await?);
        let until = self.host.now() + self.observe.as_secs();
        loop {
            if let Some(found) = baseline.problem(&self.containers().await?, &self.langs) {
                return Err(halt(Failure::Crashed, found));
            }
            if self.host.now() >= until {
                break;
            }
            self.host.sleep(POLL).await;
        }
        self.finish(Outcome::Completed, None)?;
        Ok(())
    }
}
