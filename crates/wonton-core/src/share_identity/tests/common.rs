//! 各行为子模块共用的假 DNS、HTTP 交换和时钟，以及拼装好的校验器。

use super::*;

pub(super) type DnsAnswer = Result<Option<Vec<SrvRecord>>, ShareIdentityFailure>;
pub(super) struct FakeDns {
    pub(super) ips: Mutex<VecDeque<Vec<IpAddr>>>,
    pub(super) srv: Mutex<VecDeque<DnsAnswer>>,
    pub(super) queries: Mutex<Vec<String>>,
}
impl FakeDns {
    pub(super) fn public() -> Arc<Self> {
        Arc::new(Self {
            ips: Mutex::new(VecDeque::new()),
            srv: Mutex::new(VecDeque::new()),
            queries: Mutex::new(Vec::new()),
        })
    }
}
impl IdentityDns for FakeDns {
    fn addresses<'a>(
        &'a self,
        host: &'a str,
    ) -> IdentityFuture<'a, Result<Vec<IpAddr>, ShareIdentityFailure>> {
        Box::pin(async move {
            self.queries.lock().unwrap().push(host.into());
            Ok(self
                .ips
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or_else(|| vec!["8.8.8.8".parse().unwrap()]))
        })
    }
    fn srv<'a>(&'a self, query: &'a str) -> IdentityFuture<'a, DnsAnswer> {
        Box::pin(async move {
            self.queries.lock().unwrap().push(query.into());
            self.srv.lock().unwrap().pop_front().unwrap_or(Ok(None))
        })
    }
}
pub(super) struct FakeHttp {
    responses: Mutex<VecDeque<Result<HttpResponse, ShareIdentityFailure>>>,
    pub(super) hits: AtomicUsize,
    pub(super) requests: Mutex<Vec<(String, Vec<std::net::SocketAddr>)>>,
}
impl FakeHttp {
    pub(super) fn new(responses: Vec<HttpResponse>) -> Arc<Self> {
        Arc::new(Self {
            responses: Mutex::new(responses.into_iter().map(Ok).collect()),
            hits: AtomicUsize::new(0),
            requests: Mutex::new(Vec::new()),
        })
    }
}
impl Exchange for FakeHttp {
    fn get(
        &self,
        request: ExchangeRequest,
    ) -> IdentityFuture<'_, Result<HttpResponse, ShareIdentityFailure>> {
        Box::pin(async move {
            self.hits.fetch_add(1, Ordering::SeqCst);
            // Test recorder deliberately retains only the public path, not token-bearing URL.
            self.requests.lock().unwrap().push((
                format!(
                    "{}:{}{}",
                    request.url.host_str().unwrap(),
                    request.url.port_or_known_default().unwrap(),
                    request.url.path()
                ),
                request.addresses,
            ));
            self.responses
                .lock()
                .unwrap()
                .pop_front()
                .expect("unexpected HTTP exchange")
        })
    }
}
#[derive(Default)]
pub(super) struct Clock(pub(super) AtomicU64);
impl DiscoveryClock for Clock {
    fn now(&self) -> Duration {
        Duration::from_secs(self.0.load(Ordering::SeqCst))
    }
}
pub(super) fn verifier(
    dns: Arc<FakeDns>,
    http: Arc<FakeHttp>,
    clock: Arc<Clock>,
) -> IdentityVerifier {
    let mut verifier = IdentityVerifier::with_dns(dns, Arc::new(|_| None), clock);
    verifier.http = http;
    verifier
}
pub(super) fn response(status: u16, body: &str) -> HttpResponse {
    HttpResponse {
        status: StatusCode::from_u16(status).unwrap(),
        location: None,
        body: body.as_bytes().to_vec(),
    }
}
pub(super) fn token(server: &str) -> MatrixOpenIdToken {
    MatrixOpenIdToken {
        access_token: SecretString::new("opaque-secret-for-one-call"),
        matrix_server_name: server.into(),
        expires_in: 3600,
    }
}
pub(super) fn srv(target: &str, port: u16) -> SrvRecord {
    SrvRecord {
        priority: 0,
        weight: 1,
        port,
        target: target.into(),
    }
}
