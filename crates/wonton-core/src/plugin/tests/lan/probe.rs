//! 宿主端口探测容器：非特权、宿主网络、跑完就删。

use super::*;

#[tokio::test]
async fn the_probe_runs_unprivileged_in_the_host_network_and_is_always_removed() {
    let (docker, engine) = FakeDocker::start().await;
    add_default_bridge(&docker);
    docker.add_image_container("wonton-core", "sha256:core");
    let dir = tempfile::tempdir().unwrap();
    let m = Arc::new(manager_in_container(engine, &dir));
    let probe = "wonton-lan-probe";
    docker.set_output(probe, 0, &serde_json::to_string(&office()).unwrap(), "");
    let settings = m.lan_settings(&Languages::default()).await.unwrap();
    assert_eq!(settings.addresses[0].address, "192.168.0.10");
    let body = docker.created(probe).unwrap();
    assert_eq!(body["Image"], "sha256:core");
    assert_eq!(body["Cmd"], json!(["lan-probe"]));
    assert_eq!(body["User"], "65534:65534");
    let host = &body["HostConfig"];
    assert_eq!(host["NetworkMode"], "host");
    assert_eq!(host["CapDrop"], json!(["ALL"]));
    assert_eq!(host["ReadonlyRootfs"], json!(true));
    assert_eq!(host["SecurityOpt"], json!(["no-new-privileges"]));
    assert_eq!(host["Mounts"], Value::Null);
    assert!(!docker.containers().contains(&probe.to_owned()), "跑完就删");

    docker.set_output(probe, 1, "", "读 /proc/net/route 失败");
    let settings = m.lan_settings(&Languages::default()).await.unwrap();
    let problem = settings.problem.expect("检测失败");
    assert_eq!(problem.reason, LanFailure::DetectionFailed);
    assert!(
        problem.message.contains("/proc/net/route"),
        "{}",
        problem.message
    );
    assert!(
        !docker.containers().contains(&probe.to_owned()),
        "失败了也删"
    );
}
