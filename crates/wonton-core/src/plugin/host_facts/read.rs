use std::fs;

use super::super::docker::HostInfo;
use super::super::gpu::HostPaths;
use super::super::languages::Languages;
use super::gpu::read_gpus;
use super::{HostFacts, Known};
use crate::l10n::text;

/// `docker` 是向 Docker 查询的结果，查不到时写明原因。
pub fn read(paths: &HostPaths, docker: Result<HostInfo, String>, langs: &Languages) -> HostFacts {
    let (os, arch, runtimes) = match docker {
        Ok(info) => (
            reported(info.os_type, langs),
            reported(info.arch, langs),
            Known::Known(info.runtimes),
        ),
        Err(reason) => (
            Known::Unknown(reason.clone()),
            Known::Unknown(reason.clone()),
            Known::Unknown(reason),
        ),
    };
    let meminfo = fs::read_to_string(paths.proc.join("meminfo"));
    let memory = |field: &str| match &meminfo {
        Ok(text) => meminfo_bytes(text, field).map_or_else(
            || {
                Known::Unknown(crate::l10n::text(
                    langs,
                    "plugin-install-facts-meminfo-missing",
                    &[("field", field.into())],
                ))
            },
            Known::Known,
        ),
        Err(e) => Known::Unknown(crate::l10n::text(
            langs,
            "plugin-install-facts-meminfo-unreadable",
            &[("error", e.to_string().into())],
        )),
    };
    HostFacts {
        os,
        arch,
        memory_total: memory("MemTotal"),
        memory_available: memory("MemAvailable"),
        gpus: read_gpus(paths, &runtimes, langs),
    }
}

fn reported(value: String, langs: &Languages) -> Known<String> {
    if value.is_empty() {
        Known::Unknown(text(langs, "plugin-install-facts-docker-not-reported", &[]))
    } else {
        Known::Known(value)
    }
}

fn meminfo_bytes(text: &str, field: &str) -> Option<u64> {
    let line = text
        .lines()
        .find_map(|l| l.strip_prefix(field)?.strip_prefix(':'))?;
    let kib: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    kib.checked_mul(1024)
}
