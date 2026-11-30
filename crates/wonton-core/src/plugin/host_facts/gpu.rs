use std::fs;
use std::path::Path;

use super::super::gpu::{HostPaths, read_trimmed};
use super::super::languages::Languages;
use super::{ContainerAccess, Gpu, GpuVendor, Known};
use crate::l10n::text;

pub(super) fn read_gpus(
    paths: &HostPaths,
    runtimes: &Known<Vec<String>>,
    langs: &Languages,
) -> Known<Vec<Gpu>> {
    let pci = paths.sys.join("bus/pci/devices");
    let addresses = match fs::read_dir(&pci) {
        Ok(read) => read,
        Err(e) => {
            return Known::Unknown(text(
                langs,
                "plugin-install-facts-pci-unreadable",
                &[
                    ("path", pci.display().to_string().into()),
                    ("error", e.to_string().into()),
                ],
            ));
        }
    };
    let mut addresses: Vec<String> = addresses
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    addresses.sort();
    Known::Known(
        addresses
            .iter()
            .filter(|address| read_trimmed(&pci.join(address).join("class")).starts_with("0x03"))
            .map(|address| read_gpu(paths, address, runtimes, langs))
            .collect(),
    )
}

fn read_gpu(
    paths: &HostPaths,
    address: &str,
    runtimes: &Known<Vec<String>>,
    langs: &Languages,
) -> Gpu {
    let device = paths.sys.join("bus/pci/devices").join(address);
    let vendor = match read_trimmed(&device.join("vendor")).as_str() {
        "0x10de" => GpuVendor::Nvidia,
        "0x1002" => GpuVendor::Amd,
        "0x8086" => GpuVendor::Intel,
        other => GpuVendor::Other(other.to_owned()),
    };
    let driver = fs::read_link(device.join("driver"))
        .ok()
        .and_then(|link| link.file_name().map(|n| n.to_string_lossy().into_owned()));
    let in_containers = match vendor {
        GpuVendor::Nvidia => nvidia_access(driver.as_deref(), runtimes, langs),
        _ => render_access(paths, &device, driver.as_deref(), langs),
    };
    Gpu {
        address: address.to_owned(),
        model: model(paths, address, &vendor, &device, langs),
        vram: vram(&vendor, &device, langs),
        shared_memory: vendor == GpuVendor::Amd && !device.join("mem_info_vram_vendor").exists(),
        device: read_trimmed(&device.join("device")),
        vendor,
        driver,
        in_containers,
    }
}

fn nvidia_access(
    driver: Option<&str>,
    runtimes: &Known<Vec<String>>,
    langs: &Languages,
) -> ContainerAccess {
    match driver {
        Some("nvidia") => {}
        Some("nouveau") => {
            let reason = text(langs, "plugin-install-facts-driver-nouveau", &[]);
            return ContainerAccess::Unusable(reason);
        }
        Some(other) => {
            let reason = text(
                langs,
                "plugin-install-facts-driver-bound",
                &[("driver", other.into())],
            );
            return ContainerAccess::Unusable(reason);
        }
        None => {
            return ContainerAccess::Unusable(text(langs, "plugin-install-facts-driver-none", &[]));
        }
    }
    match runtimes {
        Known::Known(list) if list.iter().any(|r| r == "nvidia") => ContainerAccess::Usable {
            devices: Vec::new(),
        },
        Known::Known(_) => {
            ContainerAccess::Unusable(text(langs, "plugin-install-facts-runtime-missing", &[]))
        }
        Known::Unknown(reason) => ContainerAccess::Unknown(text(
            langs,
            "plugin-install-facts-runtime-unknown",
            &[("reason", reason.as_str().into())],
        )),
    }
}

fn render_access(
    paths: &HostPaths,
    device: &Path,
    driver: Option<&str>,
    langs: &Languages,
) -> ContainerAccess {
    let Some(driver) = driver else {
        return ContainerAccess::Unusable(text(langs, "plugin-install-facts-driver-none", &[]));
    };
    let render = fs::read_dir(device.join("drm")).ok().and_then(|read| {
        read.filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .find(|name| name.starts_with("renderD"))
    });
    let Some(render) = render else {
        return ContainerAccess::Unusable(text(
            langs,
            "plugin-install-facts-driver-no-render",
            &[("driver", driver.into())],
        ));
    };
    let Some(dev) = &paths.dev else {
        return ContainerAccess::Unknown(text(langs, "plugin-install-facts-no-host-dev", &[]));
    };
    if !dev.join("dri").join(&render).exists() {
        return ContainerAccess::Unusable(text(
            langs,
            "plugin-install-facts-dri-missing",
            &[("render", render.as_str().into())],
        ));
    }
    let mut devices = vec![format!("/dev/dri/{render}")];
    if driver == "amdgpu" && dev.join("kfd").exists() {
        devices.push("/dev/kfd".to_owned());
    }
    ContainerAccess::Usable { devices }
}

fn model(
    paths: &HostPaths,
    address: &str,
    vendor: &GpuVendor,
    device: &Path,
    langs: &Languages,
) -> Known<String> {
    let found = match vendor {
        GpuVendor::Nvidia => {
            let information = paths
                .proc
                .join("driver/nvidia/gpus")
                .join(address)
                .join("information");
            fs::read_to_string(information).ok().and_then(|text| {
                text.lines()
                    .find_map(|line| line.strip_prefix("Model:"))
                    .map(|model| model.trim().to_owned())
            })
        }
        _ => Some(read_trimmed(&device.join("product_name"))),
    };
    match found.filter(|model| !model.is_empty()) {
        Some(model) => Known::Known(model),
        None => Known::Unknown(text(langs, "plugin-install-facts-model-unknown", &[])),
    }
}

fn vram(vendor: &GpuVendor, device: &Path, langs: &Languages) -> Known<u64> {
    let found = match vendor {
        GpuVendor::Amd => read_trimmed(&device.join("mem_info_vram_total"))
            .parse()
            .ok(),
        GpuVendor::Intel => local_memory(device),
        GpuVendor::Nvidia => {
            return Known::Unknown(text(langs, "plugin-install-facts-vram-not-in-sysfs", &[]));
        }
        GpuVendor::Other(_) => None,
    };
    found.map_or_else(
        || Known::Unknown(text(langs, "plugin-install-facts-vram-unknown", &[])),
        Known::Known,
    )
}

/// Intel 独显的显存在 `drm/cardN/lmem_total_bytes`，集显没有这个文件。
fn local_memory(device: &Path) -> Option<u64> {
    let cards = fs::read_dir(device.join("drm")).ok()?;
    cards.filter_map(Result::ok).find_map(|entry| {
        read_trimmed(&entry.path().join("lmem_total_bytes"))
            .parse()
            .ok()
    })
}
