/// `browser_login` 回跳 App 的地址：App 按它的 scheme 等回跳，插件拿它拼授权网址。不是 [`crate::AppLink`]。
pub const MODEL_LOGIN_REDIRECT_URI: &str = "wonton://model-login";

/// 命令的退出码：输入不合法，标准输出是 [`ModelsInvalidInput`](super::command::ModelsInvalidInput)。
pub const EXIT_INVALID_INPUT: i32 = 2;
/// 命令的退出码：插件不认识这个服务商或登录会话（会话过期也算）。
pub const EXIT_UNKNOWN_TARGET: i32 = 3;
/// 命令的退出码：Agent 自己还没起来，接口不通。其余非 0 退出码一律是上游出错。
pub const EXIT_NOT_READY: i32 = 4;

/// `test` 最多等多久（秒）；它要真发一条请求。
pub const MODELS_TEST_TIMEOUT_SECS: u64 = 60;
/// 其余操作最多等多久（秒）。
pub const MODELS_TIMEOUT_SECS: u64 = 30;
/// 命令一次标准输出的上限（字节）：不超过它的照常解析，超过的整份算上游出错。核心执行命令时按它收。
pub const MAX_MODELS_OUTPUT_BYTES: usize = 1024 * 1024;
/// 一份目录最多几家服务商、一家最多几个模型。
pub const MAX_MODEL_PROVIDERS: usize = 500;
pub const MAX_PROVIDER_MODELS: usize = 5000;
/// 插件给的 ID、名字、一句话说明的长度上限（Unicode 标量）。
pub const MAX_MODELS_ID_CHARS: usize = 200;
pub const MAX_MODELS_TEXT_CHARS: usize = 500;
/// 登录轮询的间隔下限和上限（秒）：插件给的值落到这个范围里。
pub const MIN_LOGIN_POLL_SECS: u32 = 1;
pub const MAX_LOGIN_POLL_SECS: u32 = 30;
