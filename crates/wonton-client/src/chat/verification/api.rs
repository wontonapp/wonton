//! 壳调进来的入口：开始、操作、重置前取消，以及登录后跟着的任务。

use std::sync::Arc;

use tokio::sync::mpsc;
use wonton_matrix::MatrixSession;
use wonton_protocol::{ChatAccount, ChatAction, CoreError, DeviceVerification, VerificationStage};

use super::super::ChatLink;
use super::super::handoff;
use super::super::invalid;
use super::super::lock;
use super::flow::run;
use super::session::{active, attempt_id, unavailable};
use super::state::{Command, Control, Operation};
use super::watch::watch_availability;

impl ChatLink {
    /// 重置恢复前取消进行中的确认（ADR-0076）：取消发不出去（没在跑、任务没了）就什么都不做，重置照常。
    /// 流程还在它自己的任务里收尾，对端随后收到“对方取消”。
    pub(in crate::chat) fn cancel_active_verification(&self) {
        let flow = self.view.borrow().encryption.verification_flow.clone();
        if let Some(flow) = flow
            && active(&flow.stage)
            && let Some(control) = lock(&self.verification).as_mut()
        {
            let _ = control
                .commands
                .send(Command::Operate(flow.flow_id, Operation::Cancel));
        }
    }

    /// 设备确认的几个 `ChatAction`。
    pub(in crate::chat) fn verification_action(&self, action: ChatAction) -> Result<(), CoreError> {
        let (flow_id, operation) = match action {
            ChatAction::StartDeviceVerification => return self.start_verification(),
            ChatAction::AcceptDeviceVerification { flow_id } => (flow_id, Operation::Accept),
            ChatAction::ConfirmVerification { flow_id } => (flow_id, Operation::Confirm),
            ChatAction::DenyVerification { flow_id } => (flow_id, Operation::Mismatch),
            ChatAction::CancelDeviceVerification { flow_id } => (flow_id, Operation::Cancel),
            _ => unreachable!("dispatch only routes device-verification actions here"),
        };
        self.verification_operation(flow_id, operation)
    }

    /// 登录后跟着设备确认请求和“能不能用另一台设备确认”的任务。
    pub(in crate::chat) fn verification_tasks(
        self: &Arc<Self>,
        session: &Arc<MatrixSession>,
    ) -> [tokio::task::JoinHandle<()>; 3] {
        let handoff = handoff::prepare(self);
        [
            self.observe_verification(session.clone()),
            self.runtime
                .spawn(watch_availability(Arc::downgrade(self), session.clone())),
            self.runtime.spawn(handoff::begin(
                Arc::downgrade(self),
                session.clone(),
                handoff,
            )),
        ]
    }

    /// 交接期间（ADR-0087）本设备没验证就能发起，不看 `can_verify_with_other_device`；请求还没人接时“再试一次”
    /// 换一个新请求，旧的先取消。
    pub(in crate::chat) fn start_verification(&self) -> Result<(), CoreError> {
        self.current()?;
        let mut control = lock(&self.verification);
        let control = control.as_mut().ok_or_else(unavailable)?;
        let snapshot = self.view.borrow();
        let encryption = &snapshot.encryption;
        if !matches!(snapshot.account, ChatAccount::SignedIn { .. }) {
            return Err(unavailable());
        }
        let busy = encryption
            .verification_flow
            .as_ref()
            .is_some_and(|flow| active(&flow.stage));
        let allowed = if handoff::receiving(encryption) == Some(true) {
            let unanswered = encryption.verification_flow.as_ref().is_some_and(|flow| {
                flow.started_here && flow.stage == VerificationStage::Requested
            });
            encryption.verification != DeviceVerification::Verified && (!busy || unanswered)
        } else {
            encryption.verification == DeviceVerification::Unverified
                && encryption.can_verify_with_other_device
                && !busy
        };
        if !allowed || control.starting {
            return Err(unavailable());
        }
        let attempt = attempt_id()?;
        control.starting = true;
        if control.commands.send(Command::Start(attempt)).is_err() {
            control.starting = false;
            return Err(unavailable());
        }
        Ok(())
    }

    fn verification_operation(
        &self,
        flow_id: String,
        operation: Operation,
    ) -> Result<(), CoreError> {
        self.current()?;
        let mut control = lock(&self.verification);
        let control = control.as_mut().ok_or_else(unavailable)?;
        let snapshot = self.view.borrow();
        let encryption = &snapshot.encryption;
        if !matches!(snapshot.account, ChatAccount::SignedIn { .. }) {
            return Err(unavailable());
        }
        let flow = encryption
            .verification_flow
            .as_ref()
            .ok_or_else(unavailable)?;
        if flow.flow_id != flow_id {
            return Err(invalid("Verification flow ID does not match"));
        }
        let allowed = match operation {
            Operation::Accept => flow.stage == VerificationStage::Incoming,
            // 两台设备几乎同时点“相同/不一样”时，后到的一次落在已经结束的流程上：不算错误，快照里已经是对方的结论。
            Operation::Confirm | Operation::Mismatch => {
                matches!(flow.stage, VerificationStage::Compare { .. }) || !active(&flow.stage)
            }
            Operation::Cancel => true,
        };
        if !allowed || control.starting || control.operating {
            return Err(unavailable());
        }
        control.operating = true;
        if control
            .commands
            .send(Command::Operate(flow_id, operation))
            .is_err()
        {
            control.operating = false;
            return Err(unavailable());
        }
        Ok(())
    }

    fn observe_verification(
        self: &Arc<Self>,
        session: Arc<MatrixSession>,
    ) -> tokio::task::JoinHandle<()> {
        // 先注册处理器再启动同步，首批 to-device 请求不能丢。
        let incoming = session.incoming_verifications();
        let (commands, receiver) = mpsc::unbounded_channel();
        *lock(&self.verification) = Some(Control {
            commands,
            starting: false,
            operating: false,
        });
        self.runtime.spawn(run(
            Arc::downgrade(self),
            session,
            receiver,
            Box::pin(incoming),
        ))
    }
}
