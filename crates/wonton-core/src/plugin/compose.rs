//! 核心接受的 Compose 子集。字段是白名单：不在这里的字段一律报错，而不是悄悄忽略。
//!
//! 端口和网络由核心管理；宿主能力必须声明对应权限。显卡由核心按 `gpu.services` 和宿主实际设备分配。

mod config_refs;
mod depends;
mod devices;
mod extensions;
mod forbidden;
mod healthcheck;
mod network_mode;
mod service;
mod units;
mod user;
mod values;
mod volumes;

pub use self::config_refs::{ConfigRef, LongConfigRef};
pub use self::depends::{DependCondition, DependSpec, DependsOn};
pub use self::devices::{DeviceEntry, LongDevice};
pub use self::extensions::strip_extensions;
pub use self::forbidden::{
    forbidden_config_key_reason, forbidden_service_key_reason, forbidden_top_key_reason,
    network_mode_refusal,
};
pub use self::healthcheck::Healthcheck;
pub use self::network_mode::NetworkMode;
pub use self::service::{PullPolicy, Service};
pub use self::units::{parse_bytes, parse_duration};
pub use self::user::UserSpec;
pub use self::values::{KeyValues, Scalar, StringOrList};
pub use self::volumes::{LongVolume, VolumeEntry, VolumeType};
