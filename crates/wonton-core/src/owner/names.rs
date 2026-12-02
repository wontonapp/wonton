/// Debian、Alpine 基础镜像 `/etc/passwd` 里的名字和 `nogroup`。插件的镜像脚本拿用户名建账号时，和它们重名就成了去改
/// 那个系统用户。
const SYSTEM_NAMES: &[&str] = &[
    "adm",
    "at",
    "backup",
    "bin",
    "cron",
    "cyrus",
    "daemon",
    "ftp",
    "games",
    "gnats",
    "guest",
    "halt",
    "irc",
    "list",
    "lp",
    "mail",
    "man",
    "news",
    "nobody",
    "nogroup",
    "ntp",
    "operator",
    "postmaster",
    "proxy",
    "root",
    "shutdown",
    "smmsp",
    "squid",
    "sshd",
    "sync",
    "sys",
    "uucp",
    "vpopmail",
    "www-data",
    "xfs",
];

/// 用户名固定且不复用，内部地址因此不受真实邮箱修改影响（ADR-0056）。
pub fn internal_email(username: &str) -> String {
    format!("{username}@wonton.internal")
}

/// 好友的内部邮箱：只认人不收信，按固定的本机用户名派生，删好友再加回也不变、不给人重复用。
pub fn friend_email(username: &str) -> String {
    internal_email(username)
}

/// 可移植的 POSIX 用户名（`^[a-z][a-z0-9_-]{0,31}$`），同时是合法的 Matrix localpart。
pub fn check_username(name: &str) -> Result<(), String> {
    let mut bytes = name.bytes();
    let starts_with_letter = bytes.next().is_some_and(|b| b.is_ascii_lowercase());
    let valid = starts_with_letter
        && name.len() <= 32
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
    if !valid {
        return Err("只能有小写字母、数字、_ 和 -，以字母开头，最长 32 个字符".to_owned());
    }
    Ok(())
}

/// 保留名单只在第一次记下用户名时查：名单以后会加名字，加了不能让已有的主机起不来，用户名又改不了。
pub fn check_not_reserved(name: &str) -> Result<(), String> {
    if SYSTEM_NAMES.contains(&name) {
        return Err(format!(
            "{name} 是系统用户名，插件拿它建账号时会改到那个系统用户：换一个名字"
        ));
    }
    if name == crate::matrix::ADMIN_LOCALPART || name == crate::matrix::SERVER_USER_LOCALPART {
        return Err(format!(
            "{name} 是 Matrix 服务器自用的账号，登录会进到那个账号：换一个名字"
        ));
    }
    Ok(())
}
