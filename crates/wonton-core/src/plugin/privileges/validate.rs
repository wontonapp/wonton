//! Compose 高权限字段与清单权限的逐项校验。

mod capabilities;
mod checks;
mod devices;
mod manifest;
mod namespaces;
mod network;
mod services;
mod socket;

pub use manifest::{validate_manifest, validate_optional};
pub use services::validate_services;
