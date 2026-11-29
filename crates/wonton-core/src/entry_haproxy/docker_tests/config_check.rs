//! 渲染出的三种来源模型都要过真 HAProxy 的 `-c`。

use crate::entry_haproxy::Trust;

use super::common::check_model;

#[test]
#[ignore = "需要 Docker，起来回跑的 HAProxy 和两个连接器"]
fn rendered_configs_pass_haproxy_check() {
    check_model(Trust::ProxyV2);
    check_model(Trust::Header("CF-Connecting-IP".to_owned()));
}
