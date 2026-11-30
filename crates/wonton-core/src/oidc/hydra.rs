use std::time::Duration;

use hyper::{Method, StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::time::{Instant, sleep};

use super::{
    CLIENT_SCOPES, ClientSpec, ConsentRequest, DISCOVERY_PATH, Discovery, LoginRequest, OidcError,
    rewrite_discovery,
};
use crate::config::OidcProviderConfig;
use crate::http::HttpClient;

const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Deserialize)]
struct Redirect {
    redirect_to: String,
}

#[derive(Clone)]
pub struct Hydra {
    http: HttpClient,
    admin: String,
    public: String,
}

impl Hydra {
    pub fn new(http: HttpClient, config: &OidcProviderConfig) -> Self {
        Self {
            http,
            admin: config.admin_url.clone(),
            public: config.public_url.clone(),
        }
    }

    /// 等待 Hydra 就绪；核心和 Hydra 同时启动时 Hydra 往往晚几秒。
    pub async fn wait_ready(&self, timeout: Duration) -> Result<(), OidcError> {
        let deadline = Instant::now() + timeout;
        let url = format!("{}/health/ready", self.admin);
        loop {
            let last = match self.http.get_status(&url, TIMEOUT).await {
                Ok(200) => return Ok(()),
                Ok(status) => OidcError::Rejected {
                    context: "就绪检查".into(),
                    status,
                    body: String::new(),
                },
                Err(e) => OidcError::Unavailable(e),
            };
            if Instant::now() >= deadline {
                return Err(last);
            }
            sleep(Duration::from_millis(500)).await;
        }
    }

    /// 身份提供方的原始发现文档。
    pub async fn discovery(&self) -> Result<Value, OidcError> {
        let url = format!("{}{DISCOVERY_PATH}", self.public);
        self.call(Method::GET, &url, None, "读取发现文档").await
    }

    /// 按谁访问改写端点后的发现文档（[`rewrite_discovery`]）。
    pub async fn resolved_discovery(
        &self,
        browser_origin: &str,
        backend_origin: &str,
    ) -> Result<Discovery, OidcError> {
        let mut document = self.discovery().await?;
        rewrite_discovery(&mut document, browser_origin, backend_origin)?;
        serde_json::from_value(document).map_err(|e| OidcError::Protocol(e.to_string()))
    }

    /// 登记或更新客户端（幂等），核心重启时用它把记录同步到 Hydra。
    pub async fn upsert_client(&self, spec: &ClientSpec) -> Result<(), OidcError> {
        let body = json!({
            "client_id": spec.id,
            "client_secret": spec.secret,
            "client_name": spec.name,
            "redirect_uris": spec.redirect_uris,
            "post_logout_redirect_uris": spec.post_logout_redirect_uris,
            "grant_types": ["authorization_code", "refresh_token"],
            "response_types": ["code"],
            "scope": CLIENT_SCOPES.join(" "),
            "token_endpoint_auth_method": spec.token_endpoint_auth_method,
            "skip_consent": true,
        });
        let url = format!("{}/admin/clients/{}", self.admin, spec.id);
        let (status, value) = self
            .http
            .json(Method::PUT, &url, Some(&body), TIMEOUT)
            .await?;
        match status {
            s if s.is_success() => Ok(()),
            StatusCode::NOT_FOUND => {
                let url = format!("{}/admin/clients", self.admin);
                self.call(Method::POST, &url, Some(&body), "登记客户端")
                    .await
                    .map(|_| ())
            }
            s => Err(rejected("更新客户端", s, &value)),
        }
    }

    /// 删除客户端；不存在视为成功。
    pub async fn delete_client(&self, id: &str) -> Result<(), OidcError> {
        let url = format!("{}/admin/clients/{id}", self.admin);
        let (status, value) = self.http.json(Method::DELETE, &url, None, TIMEOUT).await?;
        if status.is_success() || status == StatusCode::NOT_FOUND {
            Ok(())
        } else {
            Err(rejected("删除客户端", status, &value))
        }
    }

    /// 客户端是否存在（卸载后用来确认已清理）。
    pub async fn client_exists(&self, id: &str) -> Result<bool, OidcError> {
        let url = format!("{}/admin/clients/{id}", self.admin);
        let (status, value) = self.http.json(Method::GET, &url, None, TIMEOUT).await?;
        match status {
            s if s.is_success() => Ok(true),
            StatusCode::NOT_FOUND => Ok(false),
            s => Err(rejected("查询客户端", s, &value)),
        }
    }

    pub async fn login_request(&self, challenge: &str) -> Result<LoginRequest, OidcError> {
        let url = self.challenge_url("login", "", "login_challenge", challenge);
        let value = self.call(Method::GET, &url, None, "读取登录请求").await?;
        serde_json::from_value(value).map_err(|e| OidcError::Protocol(e.to_string()))
    }

    /// 以 `subject` 的身份接受登录。Hydra 不记住会话：每次授权都回到核心检查会话。
    pub async fn accept_login(&self, challenge: &str, subject: &str) -> Result<String, OidcError> {
        let url = self.challenge_url("login", "/accept", "login_challenge", challenge);
        let body = json!({"subject": subject, "remember": false});
        self.redirect(Method::PUT, &url, &body, "接受登录").await
    }

    pub async fn consent_request(&self, challenge: &str) -> Result<ConsentRequest, OidcError> {
        let url = self.challenge_url("consent", "", "consent_challenge", challenge);
        let value = self.call(Method::GET, &url, None, "读取授权请求").await?;
        serde_json::from_value(value).map_err(|e| OidcError::Protocol(e.to_string()))
    }

    pub async fn accept_consent(
        &self,
        challenge: &str,
        grant_scope: &[String],
        id_token: Value,
    ) -> Result<String, OidcError> {
        let url = self.challenge_url("consent", "/accept", "consent_challenge", challenge);
        let body = json!({
            "grant_scope": grant_scope,
            "remember": false,
            "session": {"id_token": id_token},
        });
        self.redirect(Method::PUT, &url, &body, "接受授权").await
    }

    fn challenge_url(&self, kind: &str, action: &str, param: &str, challenge: &str) -> String {
        let query: String = url::form_urlencoded::Serializer::new(String::new())
            .append_pair(param, challenge)
            .finish();
        format!(
            "{}/admin/oauth2/auth/requests/{kind}{action}?{query}",
            self.admin
        )
    }

    async fn redirect(
        &self,
        method: Method,
        url: &str,
        body: &Value,
        context: &str,
    ) -> Result<String, OidcError> {
        let value = self.call(method, url, Some(body), context).await?;
        let redirect: Redirect =
            serde_json::from_value(value).map_err(|e| OidcError::Protocol(e.to_string()))?;
        Ok(redirect.redirect_to)
    }

    async fn call(
        &self,
        method: Method,
        url: &str,
        body: Option<&Value>,
        context: &str,
    ) -> Result<Value, OidcError> {
        let (status, value) = self.http.json(method, url, body, TIMEOUT).await?;
        if status.is_success() {
            Ok(value)
        } else {
            Err(rejected(context, status, &value))
        }
    }
}

fn rejected(context: &str, status: StatusCode, body: &Value) -> OidcError {
    OidcError::Rejected {
        context: context.to_owned(),
        status: status.as_u16(),
        body: body.to_string(),
    }
}
