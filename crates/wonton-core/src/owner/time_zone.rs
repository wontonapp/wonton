/// 只接受 IANA 时区名。POSIX 写法（`CST-8`）和 `:/etc/localtime` 让用严格时区库的插件起不来。时区库内嵌在核心里：
/// 镜像里不一定有 `/usr/share/zoneinfo`。
pub fn check_time_zone(tz: &str) -> Result<(), String> {
    // `get` 不分大小写，名字要和时区库里的完全一致。
    match jiff_tzdb::get(tz) {
        Some((name, _)) if name == tz => Ok(()),
        _ => Err("要是 IANA 时区名，如 Asia/Shanghai、UTC".to_owned()),
    }
}
