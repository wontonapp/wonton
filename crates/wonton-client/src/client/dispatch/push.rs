//! 推送登记：地址和方法都记进回放输入，其他服务器在后台跟着登记。

use wonton_protocol::PushAction;

use super::super::switch::PushInput;
use super::super::*;

impl ClientCore {
    pub(super) fn push_action(&self, scope: &Scope, action: PushAction) -> Result<(), CoreError> {
        match action {
            PushAction::SetPushEndpoint { endpoint } => {
                scope.push.set_endpoint(endpoint.clone())?;
                self.register_others(scope, endpoint.clone());
                self.replay().push = Some(PushInput::Endpoint(endpoint));
                Ok(())
            }
            PushAction::PushUnavailable { message } => {
                scope.push.unavailable(message.clone());
                self.replay().push = Some(PushInput::Unavailable(message));
                Ok(())
            }
            PushAction::SetPushMethod { method } => scope.push_method.set(method),
        }
    }
}
