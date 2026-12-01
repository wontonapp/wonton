//! 入口插件清单：普通入口和公网 allow 规则。

pub(super) const ENTRY_APP: &str = r#"
services:
  app:
    image: example/app:1
x-wonton:
  spec: '0.4'
  id: io.wonton.test.entry
  version: 1.0.0
  kind: app
  title: { zh: 入口示例, en: Entry example }
  description:
    zh: 客户端入口的行为测试用
    en: For client entry behaviour tests
  permissions: [network.clients]
  clients:
    http:
      service: app
      port: 8080
      auth:
        app:
          setup_done: [sh, /wonton/setup-done.sh]
      public:
        deny: [/admin]
      auth_failures:
        - { path: /auth/login, status: [401] }
        - { path: /auth/deny, status: [403] }
  webui:
    service: app
    port: 8080
    sso: proxy
    proxy:
      headers:
        X-Remote-User: "{user}"
"#;

pub(super) const HOOK_APP: &str = r#"
services:
  app:
    image: example/hook:1
x-wonton:
  spec: '0.4'
  id: io.wonton.test.hook
  version: 1.0.0
  kind: app
  title: { zh: 回调示例, en: Hook example }
  description:
    zh: 公网 allow 规则的行为测试用
    en: For public allow rule behaviour tests
  permissions: [network.clients]
  clients:
    http:
      service: app
      port: 8080
      auth:
        app:
          setup_done: [sh, /wonton/setup-done.sh]
      public:
        allow: [/webhook]
"#;
