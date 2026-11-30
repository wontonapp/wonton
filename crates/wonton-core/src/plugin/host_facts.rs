//! 主机实际有什么：内存、系统、架构、显卡，给判断插件的“要求”用。读不出来的如实是 [`Known::Unknown`] 并写明原因，
//! 不猜，也不当成有。
//!
//! 内存读 `/proc/meminfo`：容器里看到的也是宿主的，不受容器的内存限制影响。显卡读 sysfs，理由见 [`super::gpu`]。
//! 实测（2026-11，Linux 6.11.0-29-generic 和 7.2.5-3-omarchy）：
//! - 一台机器可能有好几张“显示设备”：带 BMC 的服务器有 ASPEED 管理显卡（`0x1a03`，有 `card0`、没有渲染节点），算不了
//!   东西，要和真正的显卡分开。
//! - `/usr/bin/nvidia-smi` 装了不代表有驱动，只看内核驱动绑定到了哪张卡。
//! - 型号只有 NVIDIA 驱动在 `/proc` 里写明；AMD 有的代有 `product_name`，其余只有设备 ID，要 `pci.ids` 才翻得出名字，
//!   核心不带它。显存 AMD、Intel 独显在 sysfs 里有，NVIDIA 没有，见 [`NvidiaMemory`]。
//! - AMD 集成显卡的 `mem_info_vram_total` 是划给它的那部分内存，不是上限（实测有的 APU 报 64 GiB，有的只报
//!   512 MB）；独显有 `mem_info_vram_vendor`，集显没有。

mod gpu;
mod nvidia;
mod read;

pub use self::nvidia::NvidiaMemory;
pub use self::read::read;

use serde::Serialize;

use super::languages::Languages;
use super::requirements;
use crate::l10n::text;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Known<T> {
    Known(T),
    Unknown(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HostFacts {
    /// Docker 报的 `OSType`，如 `linux`。
    pub os: Known<String>,
    /// Docker 报的架构，如 `x86_64`。
    pub arch: Known<String>,
    /// 字节。
    pub memory_total: Known<u64>,
    /// 字节，内核估计的不用换页就能拿到的内存（`MemAvailable`）。
    pub memory_available: Known<u64>,
    pub gpus: Known<Vec<Gpu>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    /// 其他厂商的 PCI ID，如 `0x1a03`。
    Other(String),
}

impl GpuVendor {
    pub fn is(&self, wanted: requirements::GpuVendor) -> bool {
        matches!(
            (self, wanted),
            (Self::Nvidia, requirements::GpuVendor::Nvidia)
                | (Self::Amd, requirements::GpuVendor::Amd)
                | (Self::Intel, requirements::GpuVendor::Intel)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Gpu {
    /// PCI 地址，如 `0000:c7:00.0`。
    pub address: String,
    pub vendor: GpuVendor,
    /// PCI 设备 ID，如 `0x2b85`。
    pub device: String,
    /// 绑定的内核驱动。
    pub driver: Option<String>,
    pub model: Known<String>,
    /// 显存，字节。
    pub vram: Known<u64>,
    /// AMD 集成显卡：`vram` 是划给它的那部分内存，不是上限。
    pub shared_memory: bool,
    /// 插件的容器能不能用上这张卡。
    pub in_containers: ContainerAccess,
}

impl Gpu {
    /// 给人看的名字：有型号写型号，没有就是厂商和设备 ID。
    pub fn name(&self, langs: &Languages) -> String {
        if let Known::Known(model) = &self.model {
            return model.clone();
        }
        match &self.vendor {
            GpuVendor::Nvidia => text(
                langs,
                "plugin-install-facts-gpu-nvidia",
                &[("device", self.device.as_str().into())],
            ),
            GpuVendor::Amd => text(
                langs,
                "plugin-install-facts-gpu-amd",
                &[("device", self.device.as_str().into())],
            ),
            GpuVendor::Intel => text(
                langs,
                "plugin-install-facts-gpu-intel",
                &[("device", self.device.as_str().into())],
            ),
            GpuVendor::Other(vendor) => text(
                langs,
                "plugin-install-facts-gpu-other",
                &[
                    ("vendor", vendor.as_str().into()),
                    ("device", self.device.as_str().into()),
                ],
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContainerAccess {
    /// 能用，这些是交给容器的设备节点（NVIDIA 由运行时给，为空）。
    Usable {
        devices: Vec<String>,
    },
    /// 用不了，写明缺什么。
    Unusable(String),
    Unknown(String),
}
