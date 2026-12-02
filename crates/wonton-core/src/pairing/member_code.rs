use iroh::EndpointId;
use wonton_protocol::{JoinOutcome, RoleDef};
use wonton_tunnel::pair::{PairResponse, RejectReason};

use crate::l10n;
use crate::members::JoinCheck;
use crate::plugin::languages::Languages;

use super::Pairing;
use super::response::{joining, rejected};

impl Pairing {
    pub(super) fn pair_with_member_code(
        &self,
        device: EndpointId,
        secret_hex: &str,
        name: &str,
        langs: &Languages,
    ) -> PairResponse {
        let result = self
            .members
            .request_join(secret_hex, device, name, &self.devices);
        match result {
            Ok(JoinCheck::Unknown) => rejected(
                RejectReason::UnknownCode,
                &l10n::text(langs, "gateway-pair-unknown-code", &[]),
            ),
            Ok(JoinCheck::Expired) => rejected(
                RejectReason::Expired,
                &l10n::text(langs, "gateway-pair-code-expired", &[]),
            ),
            Ok(JoinCheck::Paired) => PairResponse::Paired,
            Ok(JoinCheck::Rejected) => joining(JoinOutcome::Rejected),
            Ok(JoinCheck::CodeUsed) => joining(JoinOutcome::CodeUsed),
            Ok(JoinCheck::Pending {
                role_id,
                invited_by,
            }) => {
                let role = self
                    .roles
                    .read()
                    .expect("配对角色锁中毒")
                    .as_ref()
                    .and_then(|roles| roles.get(&role_id));
                match role {
                    Some(role) => PairResponse::Joining {
                        outcome: JoinOutcome::Pending,
                        invited_by,
                        role: Some(RoleDef {
                            id: role.id,
                            name: role.name,
                            template: role.template,
                            permissions: role.permissions,
                            people: self.role_people(&role_id),
                        }),
                    },
                    None => rejected(
                        RejectReason::ServerError,
                        &l10n::text(langs, "gateway-pair-role-unavailable", &[]),
                    ),
                }
            }
            Err(error) => {
                tracing::error!(%error, "记录成员加入请求失败");
                rejected(
                    RejectReason::ServerError,
                    &l10n::text(
                        langs,
                        "gateway-pair-register-failed",
                        &[("error", error.to_string().into())],
                    ),
                )
            }
        }
    }

    fn role_people(&self, role_id: &str) -> u32 {
        let members = self.members.count_role(role_id);
        let friends = self.friends.read().expect("配对好友锁中毒");
        let friends = friends.as_ref().map_or(0, |friends| {
            friends
                .list_active()
                .iter()
                .filter(|friend| friend.role_id == role_id)
                .count()
        });
        u32::try_from(members + friends).unwrap_or(u32::MAX)
    }
}
