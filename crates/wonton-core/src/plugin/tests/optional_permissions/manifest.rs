//! 清单校验：只有四种权限可以可选、off_loss 要两种语言、不能既必需又可选、可选也得有服务写那个卷、Agent 不能拿最高权限、可选 GPU 不能是必需的。

use super::super::super::package::PluginPackage;
use super::super::package;
use super::common::*;

#[test]
fn only_the_four_permissions_may_be_optional() {
    let full = "off_loss: {zh: 少, en: Less}";
    for good in [
        "docker.socket",
        "devices.gpu",
        "devices.serial",
        "devices.usb",
    ] {
        let extra = match good {
            "devices.gpu" => "\n  gpu: {services: [db]}",
            "devices.serial" => "\n  devices:\n    serial:\n      - {service: db, target: /dev/x}",
            "devices.usb" => "\n  devices:\n    usb:\n      - {service: db}",
            _ => "",
        };
        let compose = app(
            "",
            &format!("  optional_permissions:\n    {good}:\n      {full}{extra}"),
        );
        assert!(
            PluginPackage::parse(&compose, &super::langs()).is_ok(),
            "{good}"
        );
    }
    let bad = app(
        "",
        "  optional_permissions:\n    network.host:\n      off_loss: {en: Less}",
    );
    assert!(PluginPackage::parse(&bad, &super::langs()).is_err());
}

#[test]
fn off_loss_needs_both_languages() {
    let compose = app(
        "",
        "  optional_permissions:\n    docker.socket:\n      off_loss: {zh: 少了容器}",
    );
    assert!(PluginPackage::parse(&compose, &super::langs()).is_err());
}

#[test]
fn the_same_permission_cannot_be_required_and_optional() {
    let compose = app("docker.socket", OFF_LOSS);
    assert!(PluginPackage::parse(&compose, &super::langs()).is_err());
}

#[test]
fn an_optional_permission_still_needs_its_field() {
    let compose = package(
        "  web:\n    image: nginx",
        &format!("{OFF_LOSS}\n  permissions: []"),
    );
    let package = PluginPackage::parse(&compose, &super::langs()).unwrap();
    assert!(
        super::super::super::render::dry_run(&package, &super::langs()).is_err(),
        "没有服务写那个卷"
    );
}

#[test]
fn agents_cannot_take_a_highest_permission_even_as_optional() {
    let compose = app("", OFF_LOSS).replace("kind: app", "kind: agent");
    assert!(PluginPackage::parse(&compose, &super::langs()).is_err());
}

#[tokio::test]
async fn the_optional_gpu_cannot_be_required() {
    let compose = app(
        "",
        "  optional_permissions:\n    devices.gpu:\n      off_loss: {zh: 慢一些, en: Slower}\n  \
         gpu: {services: [db]}\n  requirements: {gpu: {need: required}}",
    );
    assert!(PluginPackage::parse(&compose, &super::langs()).is_err());
    let optional_gpu = compose.replace("{need: required}", "{need: optional}");
    assert!(
        PluginPackage::parse(&optional_gpu, &super::langs()).is_ok(),
        "{:?}",
        PluginPackage::parse(&optional_gpu, &super::langs()).err()
    );
}
