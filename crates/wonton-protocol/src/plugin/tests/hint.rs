//! 轻提示的线格式：类别落在字段上，壳按类别写文字（ADR-0043），不认识的类别落到 `Other`。

use serde_json::json;

use super::*;
use crate::plugin::hint::{PluginHint, PluginHintCategory};

/// 契约：模型网关没接上的轻提示。类别落在字段上，壳按类别写文字（ADR-0043）；核心写的只有 `detail`。
#[test]
fn the_models_not_connected_hint_keeps_its_wire_format() {
    let hint = PluginHint {
        category: PluginHintCategory::ModelsNotConnected,
        detail: Some("网关拒绝了凭据命令（issue，退出码 1）".into()),
        provider: None,
        capability: None,
    };
    assert_eq!(
        json!(hint),
        json!({
            "category": "models_not_connected",
            "detail": "网关拒绝了凭据命令（issue，退出码 1）",
            "provider": null, "capability": null,
        })
    );
    assert_eq!(round_trip(&hint), hint);

    let quiet = PluginHint {
        category: PluginHintCategory::ModelsNotConnected,
        detail: None,
        provider: None,
        capability: None,
    };
    assert_eq!(
        json!(quiet),
        json!({"category": "models_not_connected", "detail": null, "provider": null, "capability": null})
    );

    let mut shown = serde_json::to_value(detail()).unwrap();
    shown["hints"] = json!([{"category": "models_not_connected"}]);
    let shown: PluginDetail = serde_json::from_value(shown).unwrap();
    assert_eq!(
        shown.hints,
        vec![PluginHint {
            category: PluginHintCategory::ModelsNotConnected,
            detail: None,
            provider: None,
            capability: None,
        }]
    );

    // 网关接上了、但默认路由里没有模型；服务商出错时 detail 带核心写的出错原因。
    let no_default = PluginHint {
        category: PluginHintCategory::ModelsNoDefaultModel,
        detail: None,
        provider: None,
        capability: None,
    };
    let provider_error = PluginHint {
        category: PluginHintCategory::ModelsProviderError,
        detail: Some("服务商 DeepSeek 拒绝了 key（401）".into()),
        provider: None,
        capability: None,
    };
    assert_eq!(
        json!(no_default),
        json!({"category": "models_no_default_model", "detail": null, "provider": null, "capability": null})
    );
    assert_eq!(
        json!(provider_error),
        json!({
            "category": "models_provider_error",
            "detail": "服务商 DeepSeek 拒绝了 key（401）",
            "provider": null, "capability": null,
        })
    );
    assert_eq!(round_trip(&no_default), no_default);
    assert_eq!(round_trip(&provider_error), provider_error);

    let newer: PluginHintCategory = serde_json::from_value(json!("model_pool_drained")).unwrap();
    assert_eq!(newer, PluginHintCategory::Other);
}
