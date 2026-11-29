//! 私网地址段的占位：候选被占时换下一个，全被占时报出所有试过的段。

use super::*;

#[tokio::test]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn private_pool_claim_retries_after_the_first_candidate_is_taken() {
    let mut names = test_docker::Names::new();
    let occupied = occupied_subnets().await;
    let candidates = free_candidate_octets(candidate_start(names.name()), &occupied, 16);
    assert!(candidates.len() >= 2, "需要至少两个未占用的测试候选段");
    let first: Ipv4Net = format!("10.{}.0.0/16", candidates[0]).parse().unwrap();
    let first_claim = first.subnets(26).unwrap().last().unwrap();
    let taken = names.oneshot_network("claim-taken");
    match docker()
        .create_network(placeholder_request(taken, first_claim))
        .await
    {
        Ok(_) => {}
        Err(error) if docker_subnet_taken(&error) => {}
        Err(error) => panic!("预占第一个测试候选 {first} 失败：{error}"),
    }

    let claim = claim_private_pool_from(&mut names, candidates.clone(), &occupied).await;
    assert_ne!(claim.pool.subnet(), first);
    assert!(
        candidates
            .iter()
            .any(|&octet| claim.pool.subnet() == format!("10.{octet}.0.0/16").parse().unwrap())
    );
    let placeholder = inspect(&claim.network).await;
    let expected_claim = claim.pool.subnet().subnets(26).unwrap().last().unwrap();
    assert_eq!(subnet_of(&claim.network).await, expected_claim);
    assert_eq!(placeholder.internal, Some(true));
    assert!(placeholder.containers.unwrap_or_default().is_empty());
}

#[tokio::test]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn private_pool_claim_reports_all_exhausted_candidates() {
    let mut names = test_docker::Names::new();
    let occupied = occupied_subnets().await;
    let candidates = free_candidate_octets(candidate_start(names.name()), &occupied, 2);
    assert_eq!(candidates.len(), 2, "需要两个未占用的测试候选段");
    for (index, &octet) in candidates.iter().enumerate() {
        let pool: Ipv4Net = format!("10.{octet}.0.0/16").parse().unwrap();
        let subnet = pool.subnets(26).unwrap().last().unwrap();
        let name = names.oneshot_network(&format!("claim-exhausted-{index}"));
        match docker()
            .create_network(placeholder_request(name, subnet))
            .await
        {
            Ok(_) => {}
            Err(error) if docker_subnet_taken(&error) => {}
            Err(error) => panic!("预占测试候选 {pool} 失败：{error}"),
        }
    }

    let panic = std::panic::AssertUnwindSafe(claim_private_pool_from(
        &mut names,
        candidates.clone(),
        &occupied,
    ))
    .catch_unwind()
    .await
    .unwrap_err();
    let message = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or_default();
    assert!(message.contains("2 个候选 /16 都被占了"), "{message}");
    for octet in candidates {
        assert!(message.contains(&format!("10.{octet}.0.0/16")), "{message}");
    }
}
