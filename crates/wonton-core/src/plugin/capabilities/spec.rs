use crate::plugin::manifest::Runtime;

/// 一项核心定义的能力：名字加接口约定。
pub struct Capability {
    /// 能力名：小写字母和下划线。清单 `requires`/`wants` 和 `provides` 的键里写的就是它。
    pub name: &'static str,
    /// 接口约定：使用方能期待提供方支持什么。
    pub interface: &'static str,
    /// 提供方要不要声明凭据命令（ADR-0053）。
    pub credentials: Credentials,
    /// 是不是高权限能力（ADR-0053 的“高权限能力”）：使用方连上它要主人确认。第三方能力不在这张表里，
    /// 按提供方算——提供方申请了 ADR-0036 的任一级高权限，或者它是 Agent 插件，就算高权限。
    pub high_privilege: bool,
    /// 托管形态（ADR-0080）：核心不执行，交给提供方。要挂目录的，提供方在 `provides.<名字>.mount`
    /// 写挂载点；不是托管能力的写了 `mount` 不合法。
    pub hosted: Option<HostedForm>,
}

/// 托管能力交给提供方的目录（`<核心数据目录>/hosted/<能力名>/`，每个插件一个子目录）怎么挂。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostedForm {
    /// 能写在清单 `runtime` 里的形态；只能被 `requires`/`wants` 的为空。
    pub runtime: Option<Runtime>,
    /// 包里交给提供方的目录取自哪个清单字段；没有包内目录的为空。
    pub package_dir: Option<&'static str>,
    /// 交给提供方的目录怎么挂；不挂目录的托管形态（提供方只靠清单字段干活）为空，这时提供方不写 `mount`。
    pub mount: Option<HostedMount>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostedMount {
    ReadOnly,
    ReadWrite,
}

/// 提供方要不要声明签发和吊销凭据的命令（ADR-0053）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Credentials {
    /// 不用凭据：提供方只认经核心转发来的请求，声明了反而是错的。
    None,
    /// 可以声明，声明了就给每个使用方注入 `WONTON_<名字>_KEY`。
    Optional,
    /// 必须声明，没有它使用方进不去。
    Required,
}
