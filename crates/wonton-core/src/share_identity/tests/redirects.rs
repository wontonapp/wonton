//! 重定向在换主机、换地址、降级之前停下；只给五次跳转。

use super::*;

#[tokio::test]
async fn redirect_rebinding_and_downgrade_stop_before_second_request() {
    for location in [
        "https://home.example/next",
        "http://other.example/next",
        "https://user@other.example/next",
    ] {
        let dns = FakeDns::public();
        dns.ips.lock().unwrap().extend([
            vec!["8.8.8.8".parse().unwrap()],
            vec!["127.0.0.1".parse().unwrap()],
        ]);
        let mut redirect = response(302, "");
        redirect.location = Some(location.into());
        let http = FakeHttp::new(vec![redirect]);
        let result = discovery_get(
            dns.as_ref(),
            http.as_ref(),
            url::Url::parse("https://home.example/start").unwrap(),
        )
        .await;
        assert!(matches!(result, Err(ShareIdentityFailure::DiscoveryFailed)));
        assert_eq!(http.hits.load(Ordering::SeqCst), 1);
        assert_eq!(
            http.requests.lock().unwrap()[0].1[0].ip(),
            "8.8.8.8".parse::<IpAddr>().unwrap()
        );
    }
}

#[tokio::test]
async fn redirect_count_accepts_five_hops_not_six() {
    for (redirects, succeeds, hits) in [
        (MAX_REDIRECTS, true, MAX_REDIRECTS + 1),
        (MAX_REDIRECTS + 1, false, MAX_REDIRECTS + 1),
    ] {
        let mut responses = Vec::new();
        for n in 0..redirects {
            let mut redirect = response(302, "");
            redirect.location = Some(format!("/hop/{n}"));
            responses.push(redirect);
        }
        responses.push(response(200, "{}"));
        let http = FakeHttp::new(responses);
        let result = discovery_get(
            FakeDns::public().as_ref(),
            http.as_ref(),
            url::Url::parse("https://home.example/start").unwrap(),
        )
        .await;
        assert_eq!(result.is_ok(), succeeds);
        assert_eq!(http.hits.load(Ordering::SeqCst), hits);
    }
}
