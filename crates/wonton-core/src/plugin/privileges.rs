//! 插件 Compose 高权限字段与清单权限的映射和兑现。

mod apply;
mod errors;
mod fields;
mod validate;

pub use apply::apply;
pub use errors::ServiceError;
pub use fields::{
    CapabilityRisk, DOCKER_SOCKET, SecurityOpt, capability_permission, capability_risk,
    is_fixed_device, may_be_optional, normalize_capability, parse_security_opt, permission_var,
    risk,
};
pub use validate::{validate_manifest, validate_optional, validate_services};
