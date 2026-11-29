use super::*;

fn assert_no_install(bed: &Bed) {
    assert!(bed.manager.installed(&langs()).plugins.is_empty());
    assert!(bed.docker.containers().is_empty());
    assert_eq!(bed.docker.networks(), ["bridge"]);
    assert!(bed.docker.volumes().is_empty());
    assert!(bed.docker.writes().is_empty());
    assert!(bed.docker.execs().is_empty());
    assert!(bed.keys.lock().unwrap().is_empty());
    for plugin in ["app.test", "app.search", "app.ledger", "app.catalog"] {
        assert_eq!(stored_secrets(bed, plugin), None, "{plugin}");
        assert!(
            !bed.data
                .path()
                .join("apps")
                .join(id(plugin).slug())
                .exists()
        );
    }
    assert_eq!(connections(bed)["connections"], json!([]));
}

#[derive(Clone, Copy, Debug)]
enum InvalidDecision {
    UnknownInput,
    MissingGrant,
    UndeclaredGrant,
    UndeclaredOption,
    UnknownDevice,
    UnknownScope,
    Digest,
    InnerPlan,
    OuterPlan,
    NestedInstall,
    NestedConnection,
}

fn invalidate(outer: &mut InstallRequest, decision: InvalidDecision) {
    let duplicate = outer.install_together[0].clone();
    let inner = &mut outer.install_together.last_mut().unwrap().request;
    match decision {
        InvalidDecision::UnknownInput => {
            inner
                .secrets
                .insert("unknown".into(), SecretString::new("not-declared"));
        }
        InvalidDecision::MissingGrant => inner.grant.clear(),
        InvalidDecision::UndeclaredGrant => inner.grant.push("host.pid".into()),
        InvalidDecision::UndeclaredOption => inner.enabled_permissions.push("host.pid".into()),
        InvalidDecision::UnknownDevice => inner.devices.push("not-a-device".into()),
        InvalidDecision::UnknownScope => inner.scope = Some(PluginScope::Other),
        InvalidDecision::Digest => inner.digest = format!("sha256:{}", "0".repeat(64)),
        InvalidDecision::InnerPlan => inner.plan = "stale".into(),
        InvalidDecision::OuterPlan => outer.plan = "stale".into(),
        InvalidDecision::NestedInstall => inner.install_together.push(duplicate),
        InvalidDecision::NestedConnection => inner.connect_plugins.push("app.test".into()),
    }
}

#[tokio::test]
async fn every_nested_decision_is_validated_before_any_provider_or_secret_is_installed() {
    for decision in [
        InvalidDecision::UnknownInput,
        InvalidDecision::MissingGrant,
        InvalidDecision::UndeclaredGrant,
        InvalidDecision::UndeclaredOption,
        InvalidDecision::UnknownDevice,
        InvalidDecision::UnknownScope,
        InvalidDecision::Digest,
        InvalidDecision::InnerPlan,
        InvalidDecision::OuterPlan,
        InvalidDecision::NestedInstall,
        InvalidDecision::NestedConnection,
    ] {
        let bed = bed().await;
        let mut outer = transaction(&bed, "app.test", &["x-acme.search", "x-acme.ledger"]).await;
        assert_eq!(
            outer
                .install_together
                .iter()
                .map(|p| p.id.as_str())
                .collect::<Vec<_>>(),
            ["app.search", "app.ledger"]
        );
        invalidate(&mut outer, decision);
        let error = bed.manager.install_source(&outer).await.unwrap_err();
        match decision {
            InvalidDecision::Digest | InvalidDecision::InnerPlan | InvalidDecision::OuterPlan => {
                assert_eq!(error.kind(), "changed", "{decision:?}: {error}");
            }
            InvalidDecision::MissingGrant => {
                assert!(
                    matches!(error, InstallError::PermissionNotGranted(_)),
                    "{decision:?}: {error}"
                );
            }
            // 设备选择现在按设备校验：认不出的 ID 是输入错误，不再整体不支持（ADR-0036）。
            InvalidDecision::UnknownDevice => {
                assert_eq!(error.kind(), "invalid_input", "{decision:?}: {error}");
            }
            InvalidDecision::UnknownScope => {
                assert_eq!(error.kind(), "unsupported", "{decision:?}: {error}");
            }
            _ => assert_eq!(error.kind(), "invalid_input", "{decision:?}: {error}"),
        }
        assert_no_install(&bed);
    }
}

#[tokio::test]
async fn a_changed_provider_default_rejects_the_outer_plan_without_install_side_effects() {
    let bed = bed().await;
    install_existing_search(&bed).await;
    let alternate = provider("app.alternate", "x-acme.search", bed.web_port);
    let preview = bed
        .manager
        .preview_upload(
            PluginPackage::parse(&alternate, &langs()).unwrap(),
            &langs(),
        )
        .await
        .unwrap();
    bed.manager
        .install_source(&request(preview, "alternate-token"))
        .await
        .unwrap();
    let outer = transaction(&bed, "app.test", &["x-acme.search", "x-acme.ledger"]).await;
    bed.manager
        .set_capability_default("x-acme.search", &id("app.alternate"), &langs())
        .await
        .unwrap();
    let before = connections(&bed);
    let writes = bed.docker.writes();
    let secrets = stored_secrets(&bed, "app.search");
    let keys = bed.keys.lock().unwrap().clone();
    let error = bed.manager.install_source(&outer).await.unwrap_err();
    assert_eq!(error.kind(), "changed");
    assert!(!bed.manager.is_installed(&id("app.test")));
    assert!(!bed.manager.is_installed(&id("app.ledger")));
    assert_eq!(stored_secrets(&bed, "app.test"), None);
    assert_eq!(stored_secrets(&bed, "app.ledger"), None);
    assert_eq!(stored_secrets(&bed, "app.search"), secrets);
    assert_eq!(bed.docker.writes(), writes);
    assert_eq!(*bed.keys.lock().unwrap(), keys);
    assert_eq!(connections(&bed), before);
}
