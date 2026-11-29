/// 状态头像、静态头像的边长上限（像素）。必须是方形。
pub const MAX_AVATAR_EDGE: u32 = 640;
/// 每个头像文件的大小上限。
pub const MAX_AVATAR_BYTES: u64 = 2 * 1024 * 1024;
/// 动图和视频的时长上限。
pub const MAX_AVATAR_DURATION_MS: u32 = 6_000;
/// 名字最多几个字符（Unicode 标量）。
pub const MAX_BOT_NAME_CHARS: usize = 32;
