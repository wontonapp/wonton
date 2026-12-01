//! 子命令分派：一次性命令做完就返回，`serve` 交给启动装配。

use super::boot::serve;
use super::*;

#[tokio::main]
pub(super) async fn run() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    let command = std::env::args().nth(1);
    if command.as_deref() == Some("plugin") {
        return plugin_command::run(&std::env::args().skip(2).collect::<Vec<_>>()).await;
    }
    let result = match command.as_deref() {
        None | Some("serve") => serve().await,
        Some("healthcheck") => lifecycle_commands::healthcheck().await,
        Some("pair") => pair_command::run(std::env::args().skip(2).collect()).await,
        Some("init") => init_command::init(&std::env::args().skip(2).collect::<Vec<_>>()).await,
        Some("federation-block") => {
            init_command::federation_block(&std::env::args().skip(2).collect::<Vec<_>>())
        }
        Some("updater") => {
            lifecycle_commands::run_updater(&std::env::args().skip(2).collect::<Vec<_>>()).await
        }
        Some(wonton_core::plugin::network_pool_command::COMMAND) => {
            wonton_core::plugin::network_pool_command::run().await
        }
        Some("manual-rollback") => {
            lifecycle_commands::manual_rollback(&std::env::args().skip(2).collect::<Vec<_>>()).await
        }
        Some("--version") => {
            println!("wonton-core {} ({BUILD_COMMIT})", build_info::version());
            Ok(())
        }
        Some(other) => Err(anyhow::anyhow!(
            "未知命令 {other}；用法：wonton-core [serve|healthcheck|init|pair|plugin]"
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!("{e:#}");
            ExitCode::FAILURE
        }
    }
}
