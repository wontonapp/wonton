//! 健康样本：批里的同步时刻、重传去重、不认识的睡眠阶段落 `Other`、新类型原样收。

use super::*;

/// 收样本：批里的同步时刻记下来，同一个来源重传只留一份；不认识的睡眠阶段落 `Other`。
pub(super) async fn health(
    client: &PersonalDataClient,
    http: &reqwest::Client,
    endpoint: &Endpoint,
    now: u64,
) {
    let samples = batch(
        vec![
            steps(now - 60 * DAY_MS, "steps-old"),
            steps(now - 5 * DAY_MS, "steps-new"),
        ],
        Some(now - 1000),
    );
    assert_eq!(
        client.write_health(ALICE, &samples).await.unwrap().accepted,
        2
    );
    assert_eq!(
        client
            .write_health(
                ALICE,
                &batch(vec![steps(now - 5 * DAY_MS, "steps-new")], Some(now - 1000))
            )
            .await
            .unwrap()
            .accepted,
        1
    );
    let (samples, synced) = healthy(client.query(ALICE, "steps", now - 90 * DAY_MS, now).await);
    assert_eq!(samples.len(), 2);
    assert_eq!(synced, Some(now - 1000));

    let (status, _) = raw(
        http,
        endpoint,
        Method::POST,
        HEALTH_PATH,
        Some(ALICE),
        Some(json!({
            "samples": [{
                "type_name": "sleep",
                "start_ms": now - 3 * DAY_MS,
                "end_ms": now - 3 * DAY_MS + HOUR_MS,
                "value": {"kind": "sleep", "stage": "awake_asleep"},
                "source_id": "sleep-novel",
            }],
            "synced_through_ms": now - 3 * DAY_MS,
        })),
    )
    .await;
    assert_eq!(status, reqwest::StatusCode::OK);
    let (samples, _) = healthy(client.query(ALICE, "sleep", now - 4 * DAY_MS, now).await);
    assert_eq!(
        samples[0].value,
        HealthValue::Sleep {
            stage: SleepStage::Other
        }
    );

    // 比核心新的类型照健康类型收下、原样回查。
    assert_eq!(
        client
            .write_health(
                ALICE,
                &batch(vec![sample("gait_speed", now, "gait-1")], Some(now))
            )
            .await
            .unwrap()
            .accepted,
        1
    );
    let (samples, _) = healthy(
        client
            .query(ALICE, "gait_speed", now - HOUR_MS, now + HOUR_MS)
            .await,
    );
    assert_eq!(samples.len(), 1);
    assert_eq!(samples[0].type_name, "gait_speed");

    // 一条心率样本留着和清理对照。
    client
        .write_health(
            ALICE,
            &batch(vec![sample("heart_rate", now, "heart-1")], Some(now)),
        )
        .await
        .unwrap();
}
