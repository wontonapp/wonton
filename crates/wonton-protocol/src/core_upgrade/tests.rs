use serde_json::json;

use super::*;

fn version(version: &str, digest: &str) -> CoreVersion {
    CoreVersion {
        version: Some(version.into()),
        digest: Some(digest.into()),
    }
}

fn problem(reason: CoreUpgradeFailure) -> CoreUpgradeProblem {
    CoreUpgradeProblem {
        reason,
        message: "说明".into(),
    }
}

/// 接口的线上格式：核心和 App 版本不同步，改了这里两边就对不上。
#[test]
fn the_status_has_a_stable_wire_format() {
    let status = CoreUpgradeStatus {
        current: version("0.3.0", "sha256:old"),
        channel: Some("stable".into()),
        check: CoreUpgradeCheck::Ready {
            offer: CoreUpgradeOffer {
                digest: "sha256:new".into(),
                version: Some("0.4.0".into()),
                migrates: vec!["tuwunel".into()],
                compat: CoreUpgradeCompat::Unavailable,
            },
        },
        run: Some(CoreUpgradeRun {
            id: "u1".into(),
            from: version("0.2.0", "sha256:older"),
            to: CoreUpgradeTarget {
                digest: "sha256:old".into(),
                version: Some("0.3.0".into()),
            },
            state: CoreUpgradeRunState::InProgress {
                phase: CoreUpgradePhase::BackingUp,
                remaining_secs: 4680,
            },
        }),
    };
    let wire = json!({
        "current": {"version": "0.3.0", "digest": "sha256:old"},
        "channel": "stable",
        "check": {
            "state": "ready",
            "offer": {"digest": "sha256:new", "version": "0.4.0", "migrates": ["tuwunel"],
                      "compat": {"state": "unavailable"}},
        },
        "run": {
            "id": "u1",
            "from": {"version": "0.2.0", "digest": "sha256:older"},
            "to": {"digest": "sha256:old", "version": "0.3.0"},
            "state": {"state": "in_progress", "phase": "backing_up", "remaining_secs": 4680},
        },
    });
    assert_eq!(serde_json::to_value(&status).unwrap(), wire);
    assert_eq!(
        serde_json::from_value::<CoreUpgradeStatus>(wire).unwrap(),
        status
    );
}

#[test]
fn every_result_round_trips_under_its_adr_name() {
    let cases = [
        (CoreUpgradeRunState::Completed, "completed"),
        (CoreUpgradeRunState::Canceled, "canceled"),
        (
            CoreUpgradeRunState::RolledBack {
                problem: problem(CoreUpgradeFailure::Unhealthy),
            },
            "rolled_back",
        ),
        (
            CoreUpgradeRunState::Failed {
                problem: problem(CoreUpgradeFailure::RegistryUnavailable),
            },
            "failed",
        ),
        (
            CoreUpgradeRunState::RollbackFailed {
                problem: problem(CoreUpgradeFailure::TimedOut),
            },
            "rollback_failed",
        ),
        (
            CoreUpgradeRunState::Unresolved {
                problem: problem(CoreUpgradeFailure::Crashed),
            },
            "unresolved",
        ),
        (
            CoreUpgradeRunState::Unknown {
                problem: problem(CoreUpgradeFailure::UpdaterFailed),
            },
            "unknown",
        ),
    ];
    for (state, name) in cases {
        let value = serde_json::to_value(&state).unwrap();
        assert_eq!(value["state"], name);
        assert_eq!(
            serde_json::from_value::<CoreUpgradeRunState>(value).unwrap(),
            state
        );
    }
}

/// 枚举都有 `Other` 兜底，改了名字解析不会报错，只会悄悄变成“不认识”。所以逐个固定写法。
#[test]
fn the_phases_and_reasons_keep_their_wire_names() {
    let phases = [
        (CoreUpgradePhase::Pulling, "pulling"),
        (CoreUpgradePhase::BackingUp, "backing_up"),
        (CoreUpgradePhase::Switching, "switching"),
        (CoreUpgradePhase::Starting, "starting"),
        (CoreUpgradePhase::Observing, "observing"),
        (CoreUpgradePhase::RollingBack, "rolling_back"),
    ];
    for (phase, name) in phases {
        assert_eq!(serde_json::to_value(phase).unwrap(), json!(name));
        assert_eq!(
            serde_json::from_value::<CoreUpgradePhase>(json!(name)).unwrap(),
            phase
        );
    }
    let reasons = [
        (
            CoreUpgradeFailure::TransportUnavailable,
            "transport_unavailable",
        ),
        (CoreUpgradeFailure::Unauthorized, "unauthorized"),
        (CoreUpgradeFailure::Changed, "changed"),
        (CoreUpgradeFailure::NotReady, "not_ready"),
        (CoreUpgradeFailure::Busy, "busy"),
        (CoreUpgradeFailure::TooLate, "too_late"),
        (
            CoreUpgradeFailure::RegistryUnavailable,
            "registry_unavailable",
        ),
        (CoreUpgradeFailure::NoSpace, "no_space"),
        (CoreUpgradeFailure::InitFailed, "init_failed"),
        (CoreUpgradeFailure::Unhealthy, "unhealthy"),
        (CoreUpgradeFailure::Crashed, "crashed"),
        (CoreUpgradeFailure::TimedOut, "timed_out"),
        (CoreUpgradeFailure::UpdaterFailed, "updater_failed"),
        (CoreUpgradeFailure::Upstream, "upstream"),
        (CoreUpgradeFailure::Protocol, "protocol"),
    ];
    for (reason, name) in reasons {
        assert_eq!(serde_json::to_value(reason).unwrap(), json!(name));
        assert_eq!(
            serde_json::from_value::<CoreUpgradeFailure>(json!(name)).unwrap(),
            reason
        );
    }
}

#[test]
fn every_check_state_keeps_its_wire_format() {
    let failed = json!({"reason": "no_space", "message": "说明"});
    let cases = [
        (
            CoreUpgradeCheck::NotInstalled,
            json!({"state": "not_installed"}),
        ),
        (CoreUpgradeCheck::Pinned, json!({"state": "pinned"})),
        (
            CoreUpgradeCheck::NotChecked,
            json!({"state": "not_checked"}),
        ),
        (CoreUpgradeCheck::Checking, json!({"state": "checking"})),
        (CoreUpgradeCheck::UpToDate, json!({"state": "up_to_date"})),
        (
            CoreUpgradeCheck::Downloading {
                digest: "sha256:new".into(),
                progress: Some(CoreUpgradeProgress {
                    done_bytes: 1,
                    total_bytes: 2,
                }),
            },
            json!({
                "state": "downloading",
                "digest": "sha256:new",
                "progress": {"done_bytes": 1, "total_bytes": 2},
            }),
        ),
        (
            CoreUpgradeCheck::DownloadFailed {
                digest: "sha256:new".into(),
                problem: problem(CoreUpgradeFailure::NoSpace),
            },
            json!({"state": "download_failed", "digest": "sha256:new", "problem": failed}),
        ),
        (
            CoreUpgradeCheck::Failed {
                problem: problem(CoreUpgradeFailure::NoSpace),
            },
            json!({"state": "failed", "problem": failed}),
        ),
    ];
    for (check, wire) in cases {
        assert_eq!(serde_json::to_value(&check).unwrap(), wire);
        assert_eq!(
            serde_json::from_value::<CoreUpgradeCheck>(wire).unwrap(),
            check
        );
    }
}

/// 比 App 新的核心不能让状态解析失败，新的结果也不能被当成成功。
#[test]
fn values_from_a_newer_core_do_not_break_parsing() {
    let status: CoreUpgradeStatus = serde_json::from_value(json!({
        "current": {"version": null, "digest": null, "built_at": "新字段"},
        "channel": null,
        "check": {"state": "paused_by_owner", "until": "明天"},
        "run": {
            "id": "u1",
            "from": {"version": null, "digest": null},
            "to": {"digest": "sha256:new", "version": null},
            "state": {"state": "half_done", "note": "新结果"},
        },
    }))
    .unwrap();
    assert_eq!(status.check, CoreUpgradeCheck::Other);
    assert_eq!(status.run.unwrap().state, CoreUpgradeRunState::Other);

    let phase = json!({"state": "in_progress", "phase": "new_phase", "remaining_secs": 1});
    assert_eq!(
        serde_json::from_value::<CoreUpgradeRunState>(phase).unwrap(),
        CoreUpgradeRunState::InProgress {
            phase: CoreUpgradePhase::Other,
            remaining_secs: 1,
        }
    );
    assert_eq!(
        serde_json::from_value::<CoreUpgradeFailure>(json!("new_reason")).unwrap(),
        CoreUpgradeFailure::Other
    );
}

#[test]
fn the_requests_carry_only_what_the_adr_allows() {
    assert_eq!(
        serde_json::to_value(CoreUpgradeRequest {
            digest: "sha256:new".into()
        })
        .unwrap(),
        json!({"digest": "sha256:new"})
    );
    assert_eq!(
        serde_json::to_value(CoreUpgradeCheckRequest { manual: true }).unwrap(),
        json!({"manual": true})
    );
}

fn breaking() -> CoreUpgradeCompat {
    CoreUpgradeCompat::Breaking {
        plugins: vec![CoreUpgradeBreakingPlugin {
            id: "app.immich.photos".into(),
            reasons: vec![CoreUpgradeBreakingReason {
                category: CoreUpgradeCompatCategory::SpecUnsupported,
                raw: "0.13".into(),
            }],
        }],
    }
}

/// ADR-0085 缝二：compat 各状态的线上格式，逐个固定写法。
#[test]
fn every_compat_state_keeps_its_wire_format() {
    let failed = json!({"reason": "upstream", "message": "说明"});
    let cases = [
        (
            CoreUpgradeCompat::Unavailable,
            json!({"state": "unavailable"}),
        ),
        (CoreUpgradeCompat::Ok, json!({"state": "ok"})),
        (
            CoreUpgradeCompat::Breaking {
                plugins: Vec::new(),
            },
            json!({"state": "breaking", "plugins": []}),
        ),
        (
            breaking(),
            json!({
                "state": "breaking",
                "plugins": [{
                    "id": "app.immich.photos",
                    "reasons": [{"category": "spec_unsupported", "raw": "0.13"}],
                }],
            }),
        ),
        (
            CoreUpgradeCompat::Failed {
                problem: problem(CoreUpgradeFailure::Upstream),
            },
            json!({"state": "failed", "problem": failed}),
        ),
    ];
    for (compat, wire) in cases {
        assert_eq!(serde_json::to_value(&compat).unwrap(), wire);
        assert_eq!(
            serde_json::from_value::<CoreUpgradeCompat>(wire).unwrap(),
            compat
        );
    }
}

/// 旧核心没有 compat 字段＝没查过，不等于“没有会坏的”：缺字段按 Unavailable，和 Ok 是两个值。
#[test]
fn a_missing_compat_field_is_unavailable() {
    let offer: CoreUpgradeOffer = serde_json::from_value(json!({
        "digest": "sha256:new",
        "version": "0.4.0",
        "migrates": [],
    }))
    .unwrap();
    assert_eq!(offer.compat, CoreUpgradeCompat::Unavailable);
    assert_ne!(offer.compat, CoreUpgradeCompat::Ok);
}

/// ViewModel 带上客户端核心写好的详情行：线上多字段可忽略，旧数据缺字段按空。
#[test]
fn the_view_model_carries_the_written_details() {
    let view = CoreUpgradeViewModel {
        compat_details: vec![CoreUpgradeCompatDetail {
            id: "app.immich.photos".into(),
            lines: vec!["它按规范 0.13 写成，新版本不支持：升级后会被标为异常。".into()],
        }],
        ..CoreUpgradeViewModel::default()
    };
    let wire = serde_json::to_value(&view).unwrap();
    assert_eq!(
        wire["compat_details"][0]["lines"][0],
        json!("它按规范 0.13 写成，新版本不支持：升级后会被标为异常。")
    );
    let parsed: CoreUpgradeViewModel = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(parsed, view);

    // 比这个 App 旧的核心（或它自己的旧版本）没有这个字段：按空。
    let mut older = wire;
    older.as_object_mut().unwrap().remove("compat_details");
    let parsed: CoreUpgradeViewModel = serde_json::from_value(older).unwrap();
    assert!(parsed.compat_details.is_empty());
}

/// 未来核心加的类别落到 Other，不伪装成认识的原因。
#[test]
fn an_unknown_category_falls_to_other() {
    let compat: CoreUpgradeCompat = serde_json::from_value(json!({
        "state": "breaking",
        "plugins": [{
            "id": "app.immich.photos",
            "reasons": [
                {"category": "revoked_publisher", "raw": "app.immich.photos"},
                {"category": "other", "raw": "WONTON_RETIRED_VAR"},
            ],
        }],
    }))
    .unwrap();
    let CoreUpgradeCompat::Breaking { plugins } = compat else {
        panic!("{compat:?}");
    };
    let categories: Vec<_> = plugins[0]
        .reasons
        .iter()
        .map(|reason| reason.category)
        .collect();
    assert_eq!(
        categories,
        [CoreUpgradeCompatCategory::Other; 2],
        "{categories:?}"
    );
}
