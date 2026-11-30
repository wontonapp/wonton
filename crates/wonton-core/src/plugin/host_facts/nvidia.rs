use std::collections::HashMap;
use std::time::{Duration, Instant};

use bollard::models::{ContainerCreateBody, DeviceRequest, HostConfig};

use super::super::docker::Engine;
use super::super::languages::Languages;
use super::super::names::Instance;
use super::{ContainerAccess, Gpu, GpuVendor, HostFacts, Known};
use crate::l10n::text;
use crate::plugin::lan::detect::with_replaced_note;

const MIB: u64 = 1024 * 1024;
/// 问失败了隔多久再问：起容器要几秒，商店和预览不能每次都等。问到的不用再问，驱动不重启显存不变。
const ASK_AGAIN: Duration = Duration::from_mins(1);

type NvidiaAnswer = Result<Vec<(String, u64)>, String>;

/// NVIDIA 的显存只有驱动知道：用核心的镜像起一次性容器，用插件拿显卡时一样的 `DeviceRequests`，运行时把 `nvidia-smi`
/// 带进去（`NVIDIA_DRIVER_CAPABILITIES=utility`），问它。问到的卡填上显存；问不到时写明原因，容器里能不能用上也改成
/// 不确定：运行时登记了不等于真能用。容器名是固定的，同时只问一次，其他的等着用它的结果。
#[derive(Default)]
pub struct NvidiaMemory(tokio::sync::Mutex<Option<(NvidiaAnswer, Instant)>>);

impl NvidiaMemory {
    pub async fn fill(
        &self,
        facts: &mut HostFacts,
        engine: &Engine,
        core: Option<&str>,
        instance: &Instance,
        langs: &Languages,
    ) {
        let Known::Known(gpus) = &mut facts.gpus else {
            return;
        };
        let mut nvidia: Vec<&mut Gpu> = gpus
            .iter_mut()
            .filter(|gpu| gpu.vendor == GpuVendor::Nvidia)
            .filter(|gpu| matches!(gpu.in_containers, ContainerAccess::Usable { .. }))
            .collect();
        if nvidia.is_empty() {
            return;
        }
        let Some(core) = core else {
            let reason = text(langs, "plugin-install-facts-core-not-in-container", &[]);
            for gpu in &mut nvidia {
                gpu.vram = Known::Unknown(reason.clone());
            }
            return;
        };
        match self.answer(engine, core, instance, langs).await {
            Ok(cards) => {
                for gpu in &mut nvidia {
                    if let Some((_, memory)) = cards.iter().find(|(a, _)| *a == gpu.address) {
                        gpu.vram = Known::Known(*memory);
                    }
                }
            }
            Err(reason) => {
                for gpu in &mut nvidia {
                    gpu.vram = Known::Unknown(reason.clone());
                    gpu.in_containers = ContainerAccess::Unknown(text(
                        langs,
                        "plugin-install-facts-container-trial-failed",
                        &[("reason", reason.as_str().into())],
                    ));
                }
            }
        }
    }

    async fn answer(
        &self,
        engine: &Engine,
        core: &str,
        instance: &Instance,
        langs: &Languages,
    ) -> NvidiaAnswer {
        let mut asked = self.0.lock().await;
        if let Some((answer, at)) = &*asked
            && (answer.is_ok() || at.elapsed() < ASK_AGAIN)
        {
            return answer.clone();
        }
        let answer = run_nvidia_smi(
            engine,
            core,
            &instance.gpu_probe(),
            instance.core_labels(),
            langs,
        )
        .await;
        *asked = Some((answer.clone(), Instant::now()));
        answer
    }
}

async fn run_nvidia_smi(
    engine: &Engine,
    core: &str,
    name: &str,
    labels: HashMap<String, String>,
    langs: &Languages,
) -> Result<Vec<(String, u64)>, String> {
    let Some(info) = engine
        .inspect_container(core)
        .await
        .map_err(|e| e.to_string())?
    else {
        return Err(text(
            langs,
            "plugin-install-facts-container-image-unknown",
            &[("core", core.into())],
        ));
    };
    let Some(image) = info.image else {
        return Err(text(
            langs,
            "plugin-install-facts-container-image-unknown",
            &[("core", core.into())],
        ));
    };
    let reference = info.config.and_then(|c| c.image);
    let body = ContainerCreateBody {
        image: Some(image),
        entrypoint: Some(vec!["nvidia-smi".to_owned()]),
        cmd: Some(vec![
            "--query-gpu=pci.bus_id,memory.total".to_owned(),
            "--format=csv,noheader,nounits".to_owned(),
        ]),
        env: Some(vec!["NVIDIA_DRIVER_CAPABILITIES=utility".to_owned()]),
        labels: Some(labels),
        host_config: Some(HostConfig {
            network_mode: Some("none".to_owned()),
            cap_drop: Some(vec!["ALL".to_owned()]),
            security_opt: Some(vec!["no-new-privileges".to_owned()]),
            device_requests: Some(vec![DeviceRequest {
                count: Some(-1),
                capabilities: Some(vec![vec!["gpu".to_owned()]]),
                ..Default::default()
            }]),
            ..Default::default()
        }),
        ..Default::default()
    };
    let once = engine
        .run_once(name, body, reference)
        .await
        .map_err(|e| e.to_string())?;
    let once = match once {
        Ok(once) => once,
        // 镜像被换过的说明已经附在原因里。
        Err(failure) => return Err(failure),
    };
    if once.output.code != 0 {
        let reason = String::from_utf8_lossy(&once.output.stderr);
        return Err(with_replaced_note(
            langs,
            once.replaced,
            text(
                langs,
                "plugin-install-facts-nvidia-smi-exit",
                &[
                    ("code", once.output.code.into()),
                    ("reason", reason.trim().into()),
                ],
            ),
        ));
    }
    Ok(parse_nvidia_smi(&String::from_utf8_lossy(
        &once.output.stdout,
    )))
}

/// `00000000:C7:00.0, 32607`：地址换成 sysfs 的写法（四位域、小写），显存是 MiB。读不懂的行不算。
fn parse_nvidia_smi(text: &str) -> Vec<(String, u64)> {
    text.lines()
        .filter_map(|line| {
            let (address, memory) = line.split_once(',')?;
            let (domain, rest) = address.trim().split_once(':')?;
            let domain = u32::from_str_radix(domain, 16).ok()?;
            let memory: u64 = memory.trim().parse().ok()?;
            let address = format!("{domain:04x}:{}", rest.to_lowercase());
            Some((address, memory.checked_mul(MIB)?))
        })
        .collect()
}
