use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;

use bollard::models::NetworkCreateRequest;
use ipnet::Ipv4Net;

use super::super::docker::{Engine, EngineError, GATEWAY_MODES};
use super::super::languages::Languages;
use super::address::reserved_ipam;
use crate::l10n;

/// 别的核心或程序可能同时选中同一段。沿用 #474 的重试次数与间隔，不把并发碰撞当地址池耗尽。
pub(super) const CREATE_ATTEMPTS: u32 = 10;

/// 重试前等 50 到 500 毫秒。一起撞上的调用如果马上重来，又会一起选中同一段。
fn retry_delay() -> Duration {
    let mut bytes = [0; 2];
    getrandom::fill(&mut bytes).expect("操作系统随机数源不可用");
    Duration::from_millis(50 + u64::from(u16::from_le_bytes(bytes)) % 451)
}

fn pool_exhausted_error(
    langs: &Languages,
    name: &str,
    pool: super::super::network_pool::NetworkPool,
) -> EngineError {
    let count = 1u32 << (26 - pool.subnet().prefix_len());
    EngineError::Rejected {
        context: l10n::text(
            langs,
            "plugin-install-coreaddr-pool-exhausted-context",
            &[
                ("name", name.into()),
                ("var", super::super::network_pool::VAR.into()),
            ],
        ),
        message: l10n::text(
            langs,
            "plugin-install-coreaddr-pool-exhausted",
            &[
                ("subnet", pool.subnet().to_string().into()),
                ("count", count.into()),
            ],
        ),
    }
}

/// 别的网络先拿走了这个网段。Docker 正在建那个网络时，报的是分配不了网关（实测）。
pub(super) fn subnet_taken(error: &EngineError) -> bool {
    matches!(error, EngineError::Rejected { message, .. }
        if message.contains("overlap") || message.contains("already in use"))
}

/// 试满次数还是撞：仍是 Docker 的拒绝，原话不动，前面写明重试过。
fn kept_taken(langs: &Languages, error: EngineError) -> EngineError {
    match error {
        EngineError::Rejected { context, message } => EngineError::Rejected {
            context: l10n::text(
                langs,
                "plugin-install-coreaddr-kept-taken",
                &[
                    ("context", context.into()),
                    ("attempts", CREATE_ATTEMPTS.into()),
                ],
            ),
            message,
        },
        other => other,
    }
}

/// 渲染前预留的网段：同进程其他建网络会跳过它们。丢弃 [`Reservation`] 就放掉（渲染失败时旧
/// 网络和容器一个没动）；网络建好后也丢弃（Docker 的网络列表里已经看得见）。
#[derive(Debug)]
pub(in crate::plugin) struct Reservation {
    /// 还没发给调用方的网段。
    pending: Vec<Ipv4Net>,
    /// 预留的全量：Drop 按它放掉，`next` 取走的不影响释放。
    reserved: Vec<Ipv4Net>,
    held: Arc<std::sync::Mutex<Vec<Ipv4Net>>>,
}

impl Reservation {
    /// 按预留顺序取网段：第一个给主网络，往后依次是局域网、出口。
    pub(in crate::plugin) fn next(&mut self) -> Option<Ipv4Net> {
        if self.pending.is_empty() {
            None
        } else {
            Some(self.pending.remove(0))
        }
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
        held.retain(|subnet| !self.reserved.contains(subnet));
    }
}

impl Engine {
    /// 宿主路由只查一次（一次建网络的过程里不会变），Docker 网段每轮重查；Docker 报重叠时换下一段，
    /// 保留这轮已撞的网段。整个挑选加创建在 [`Engine::reserved_creation`] 锁内进行，本进程的
    /// 并发建网络排队挨个挑段；锁外的并发（外部程序）才靠重试。
    pub(in crate::plugin) async fn create_reserved(
        &self,
        request: NetworkCreateRequest,
    ) -> Result<(), EngineError> {
        let _serial = self.reserved_creation.lock().await;
        let host = self.host_subnets(&request.name).await?;
        let mut taken = Vec::new();
        for attempt in 1..=CREATE_ATTEMPTS {
            let mut used = self.docker_subnets(&request.name).await?;
            used.extend(host.iter().copied());
            used.extend_from_slice(&taken);
            used.extend(
                self.held_subnets
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .iter()
                    .copied(),
            );
            let subnet = self.network_pool.available(&used).ok_or_else(|| {
                pool_exhausted_error(&self.owner_languages(), &request.name, self.network_pool)
            })?;
            let isolated = request
                .options
                .as_ref()
                .and_then(|options| options.get(GATEWAY_MODES[0]))
                .is_some_and(|mode| mode == "isolated");
            let gateway =
                (!isolated).then(|| Ipv4Addr::from(subnet.network().to_bits() + 1).to_string());
            let ipam = reserved_ipam(subnet, gateway).expect("/26 能给核心留地址");
            match self
                .create_raw(NetworkCreateRequest {
                    ipam: Some(ipam),
                    ..request.clone()
                })
                .await
            {
                Err(error) if subnet_taken(&error) && attempt < CREATE_ATTEMPTS => {
                    taken.push(subnet);
                    tokio::time::sleep(retry_delay()).await;
                }
                Err(error) if subnet_taken(&error) => {
                    return Err(kept_taken(&self.owner_languages(), error));
                }
                other => return other,
            }
        }
        unreachable!("最后一次创建的结果直接返回")
    }

    /// 网络的网段是否不在这套核心的地址段里。旧版核心让 Docker 从默认地址池分插件网络的网段，主人升级
    /// 核心后，下一次为这个插件重建容器时把它删掉在段内重建（卷和数据不动）；网络不存在时不迁，新建走
    /// [`Self::create_reserved`]。没写 IPAM 网段的网络不归这套判断管，不迁。
    pub(in crate::plugin) async fn network_outside_pool(
        &self,
        name: &str,
    ) -> Result<bool, EngineError> {
        let Some(found) = self.inspect_network(name).await? else {
            return Ok(false);
        };
        let subnets: Vec<Ipv4Net> = found
            .ipam
            .and_then(|ipam| ipam.config)
            .unwrap_or_default()
            .iter()
            .filter_map(|config| config.subnet.as_deref().and_then(|text| text.parse().ok()))
            .collect();
        Ok(!subnets.is_empty() && !subnets.iter().all(|s| self.network_pool.covers(*s)))
    }

    /// 给 `count` 个网络各挑一个空闲网段并预留：同进程并发的 [`Self::create_reserved`] 会跳过
    /// 这些段，外部程序同时建的仍可能在创建时撞上（那时按失败即停报错）。渲染失败丢弃返回的
    /// [`Reservation`] 就放掉了，什么都没动。
    pub(in crate::plugin) async fn reserve_subnets(
        &self,
        count: usize,
        name: &str,
    ) -> Result<Reservation, EngineError> {
        let _serial = self.reserved_creation.lock().await;
        let mut used = self.docker_subnets(name).await?;
        used.extend(self.host_subnets(name).await?.iter().copied());
        used.extend(
            self.held_subnets
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .copied(),
        );
        let langs = self.owner_languages();
        let mut pending = Vec::with_capacity(count);
        for _ in 0..count {
            let subnet = self
                .network_pool
                .available(&used)
                .ok_or_else(|| pool_exhausted_error(&langs, name, self.network_pool))?;
            pending.push(subnet);
            used.push(subnet);
        }
        self.held_subnets
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend(pending.iter().copied());
        let reserved = pending.clone();
        Ok(Reservation {
            pending,
            reserved,
            held: Arc::clone(&self.held_subnets),
        })
    }

    /// 在预留的网段上建网络。别的程序刚好同时占了这一段时按失败即停报错：变量已经按这段算了，
    /// 不能悄悄换段（换段要重新渲染）。调用方负责丢弃预留。
    pub(in crate::plugin) async fn create_network_at_reserved(
        &self,
        request: NetworkCreateRequest,
        subnet: Ipv4Net,
    ) -> Result<(), EngineError> {
        let isolated = request
            .options
            .as_ref()
            .and_then(|options| options.get(GATEWAY_MODES[0]))
            .is_some_and(|mode| mode == "isolated");
        let gateway =
            (!isolated).then(|| Ipv4Addr::from(subnet.network().to_bits() + 1).to_string());
        let langs = self.owner_languages();
        let ipam = reserved_ipam(subnet, gateway).expect("/26 能给核心留地址");
        let name = request.name.clone();
        match self
            .create_raw(NetworkCreateRequest {
                ipam: Some(ipam),
                ..request
            })
            .await
        {
            Ok(()) => Ok(()),
            Err(error) if subnet_taken(&error) => Err(EngineError::Rejected {
                context: l10n::text(
                    &langs,
                    "plugin-install-coreaddr-context-create-network",
                    &[("name", name.into())],
                ),
                message: l10n::text(
                    &langs,
                    "plugin-install-coreaddr-reserved-taken",
                    &[("subnet", subnet.to_string().into())],
                ),
            }),
            Err(error) => Err(error),
        }
    }
}
