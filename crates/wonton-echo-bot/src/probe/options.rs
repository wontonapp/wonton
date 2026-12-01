//! 解析 `probe` 的命令行参数。

use std::time::Duration;

use anyhow::{Context, bail};

use super::{Options, Reply};

/// 每一轮等回复的默认上限：Bot 要先拿到这台新设备的密钥才解得开消息。
const WAIT: Duration = Duration::from_secs(60);

/// 认得的参数。
const FLAGS: [&str; 18] = [
    "homeserver",
    "proxy",
    "login-token",
    "room",
    "bot",
    "text",
    "reply",
    "match",
    "wait",
    "settle",
    "thread",
    "thread-delay",
    "print-event-id",
    "mention",
    "redacted",
    "token-only",
    "device-id",
    "store",
];

impl Options {
    pub(super) fn parse(args: &[String]) -> anyhow::Result<Self> {
        let mut values: Vec<(String, String)> = Vec::new();
        let mut rest = args.iter();
        while let Some(flag) = rest.next() {
            let name = flag
                .strip_prefix("--")
                .filter(|name| FLAGS.contains(name))
                .with_context(|| format!("不认识的参数 {flag}"))?;
            let value = rest.next().with_context(|| format!("{flag} 后面要有值"))?;
            values.push((name.to_owned(), value.clone()));
        }
        let all = |name: &str| -> Vec<String> {
            values
                .iter()
                .filter(|(n, _)| n == name)
                .map(|(_, v)| v.clone())
                .collect()
        };
        let one = |name: &str| all(name).pop();
        let required = |name: &str| one(name).with_context(|| format!("缺少 --{name}"));
        let mut texts = all("text");
        if texts.is_empty() {
            texts.push("你好，Wonton".to_owned());
        }
        let reply = match one("reply").as_deref() {
            None | Some("echo") => Reply::Echo,
            Some("any") => Reply::Any,
            Some(other) => bail!("--reply 只能是 echo 或 any，不是 {other}"),
        };
        let wait = match one("wait") {
            Some(secs) => Duration::from_secs(secs.parse().context("--wait 要是秒数")?),
            None => WAIT,
        };
        let settle = match one("settle") {
            Some(secs) => Some(Duration::from_secs(
                secs.parse().context("--settle 要是秒数")?,
            )),
            None => None,
        };
        Ok(Self {
            homeserver: required("homeserver")?,
            token: required("login-token")?,
            room: required("room")?
                .parse()
                .context("--room 不是合法的房间 ID")?,
            bot: required("bot")?
                .parse()
                .context("--bot 不是合法的用户 ID")?,
            proxy: one("proxy"),
            texts,
            reply,
            match_text: one("match"),
            wait,
            settle,
            thread: one("thread"),
            thread_delay: Duration::from_secs(
                one("thread-delay")
                    .map(|secs| secs.parse().context("--thread-delay 要是秒数"))
                    .transpose()?
                    .unwrap_or(12),
            ),
            print_event_id: one("print-event-id").is_some(),
            mention: one("mention")
                .map(|mention| mention.parse())
                .transpose()
                .context("--mention 不是合法的用户 ID")?,
            redacted: one("redacted")
                .map(|secs| secs.parse().context("--redacted 要是秒数"))
                .transpose()?
                .map(Duration::from_secs),
            token_only: one("token-only").is_some(),
            device_id: one("device-id"),
            store: one("store"),
        })
    }
}
