//! 助手操作的分发：停止轮次只动本机，其余交给 `agent_chains::actions`。

use crate::agent_chains::actions::Effect;
use wonton_protocol::AgentAction;

use super::super::*;

impl ClientCore {
    pub(super) fn agent_action(&self, scope: &Scope, action: AgentAction) -> Result<(), CoreError> {
        if let AgentAction::StopTurns { target } = action {
            self.stop_turns(scope, target);
            return Ok(());
        }
        let (core_url, proxy) = super::agent_chains::connection(scope)?;
        let view = self.views().agent_chains.clone();
        view.send_if_modified(|model| model.action_failure.take().is_some());
        scope.spawn(async move {
            match crate::agent_chains::actions::perform(&core_url, &proxy, &action).await {
                Ok(Effect::Stopped(row)) => {
                    view.send_modify(|model| crate::agent_chains::apply_row(model, row))
                }
                Ok(Effect::Done) => {}
                Err(error) => view.send_modify(|model| {
                    model.action_failure =
                        Some(wonton_protocol::AgentActionFailure { action, error });
                }),
            }
        });
        Ok(())
    }
}
