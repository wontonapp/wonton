//! 响应读取：读服务端在流上回的状态字节。

use iroh::endpoint::RecvStream;

use super::TunnelClient;
use crate::{
    error::{TunnelError, from_read_exact_error},
    wire::Status,
};

impl TunnelClient {
    /// 读服务端在流上回的状态字节。服务端回了状态，说明它接受了这台设备。
    pub(crate) async fn read_status(
        &self,
        recv: &mut RecvStream,
        conn_id: usize,
    ) -> Result<(), TunnelError> {
        let mut byte = [0u8; 1];
        recv.read_exact(&mut byte)
            .await
            .map_err(|err| from_read_exact_error(&err))?;
        let status = Status::from_byte(byte[0])
            .ok_or_else(|| TunnelError::protocol(format!("未知的状态字节 {}", byte[0])))?;
        self.inner.streams.note_received(1);
        self.inner.confirm(conn_id);
        match status {
            Status::Ok => Ok(()),
            Status::UpstreamUnavailable => Err(TunnelError::UpstreamUnavailable),
            Status::UnsupportedRequest => Err(TunnelError::protocol("服务端不支持这个请求类型")),
            Status::PluginNotInstalled => Err(TunnelError::protocol("请求指定的插件没有安装")),
            Status::PortNotDeclared => Err(TunnelError::protocol("插件没有声明请求的端口和协议")),
            Status::PluginNotRunning => Err(TunnelError::protocol("请求指定的插件没有运行")),
        }
    }
}
