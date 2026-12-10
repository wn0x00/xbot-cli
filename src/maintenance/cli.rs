//! Typed maintenance commands; implementation and resources belong to the CLI.
use clap::{Args, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Args)]
pub(crate) struct Maintenance {
    /// Python 解释器；默认 XBOT_UIA_PYTHON 或 python
    #[arg(long, global = true)]
    pub python: Option<String>,
    /// Node 解释器；默认 XBOT_NODE 或 node
    #[arg(long, global = true)]
    pub node: Option<String>,
    /// 整个维护 worker 的等待秒数；超时终止进程树，不自动重试
    #[arg(long, global = true, default_value_t = 180, value_parser = clap::value_parser!(u64).range(1..=crate::cli::grammar::MAX_TIMEOUT_SECS))]
    pub timeout: u64,
    #[arg(skip)]
    pub expected_app: Option<String>,
    #[command(subcommand)]
    pub command: MaintenanceSub,
}

#[derive(Subcommand)]
pub(crate) enum MaintenanceSub {
    /// 元素库：合并定位和截图；已打开的工程自动保存并 reload
    #[command(subcommand)]
    Selector(SelectorSub),
    /// 只读核对指令元数据、公开注册及保存重开漂移
    #[command(subcommand)]
    Metadata(MetadataSub),
    /// 定位用途分析、单元素诊断和只读修复提议；不会采用补丁或点击
    #[command(subcommand)]
    Web(WebSub),
    /// 单控件离线定位、兼容提议与有界 UIA 维护
    #[command(subcommand)]
    Windows(WindowsSub),
    /// 列出 CLI 内置的模板和应用模块；不依赖已安装 Skill
    Resources,
    /// 导出模板或应用模块到新文件；不会自动接入或运行应用
    Export {
        #[arg(value_enum)]
        resource: Resource,
        #[arg(long)]
        out: PathBuf,
    },
}

#[derive(Subcommand)]
pub(crate) enum SelectorSub {
    /// 新增元素，或按 ID 只更新定位和截图；保留已有名称、分组及未知字段
    Import {
        #[arg(long)]
        file: PathBuf,
        #[arg(long)]
        app_dir: PathBuf,
        #[arg(long)]
        app_id: String,
        /// 新增时指定已有 Web 分组 ID
        #[arg(long, required_unless_present = "id", conflicts_with = "id")]
        group: Option<String>,
        /// 更新已有元素 ID；采集名称必须与原名称一致
        #[arg(long)]
        id: Option<String>,
        #[command(flatten)]
        output: Output,
    },
}

#[derive(Args)]
pub(crate) struct Output {
    /// 工程外新输出文件，禁止覆盖；相对路径以调用目录为准
    #[arg(long)]
    pub out: PathBuf,
}

#[derive(Subcommand)]
pub(crate) enum MetadataSub {
    /// 创建只读基线；快照不含可恢复原文，仍需单独备份
    Snapshot {
        #[arg(long)]
        app_dir: PathBuf,
        /// 磁盘工程的准确应用 ID；不连接 Studio
        #[arg(long)]
        app_id: String,
        #[command(flatten)]
        output: Output,
    },
    /// 检查全量策略及保护字段；离线通过不代表客户端已验收
    Check {
        #[arg(long)]
        app_dir: PathBuf,
        #[arg(long)]
        policy: PathBuf,
        #[arg(long)]
        baseline: Option<PathBuf>,
        #[arg(long)]
        stable_snapshot: Option<PathBuf>,
        #[arg(long, value_parser = ["offline", "after_save", "after_reopen"], default_value = "offline")]
        phase: String,
        #[command(flatten)]
        output: Output,
    },
}

#[derive(Subcommand)]
pub(crate) enum WebSub {
    #[command(subcommand)]
    Usage(UsageSub),
    /// 从当前 ref 采集真实基线；仅适配 data-contract-v1 页面
    Capture {
        #[arg(long, value_parser = ["data-contract-v1"])]
        profile: String,
        #[arg(long)]
        r#ref: String,
        #[command(flatten)]
        engine: WebEngine,
    },
    /// 对照可信历史资产只读诊断
    Diagnose {
        #[arg(long)]
        asset: PathBuf,
        #[command(flatten)]
        engine: WebEngine,
    },
    /// 校验单元素用途后生成兼容提议；不写入流程
    Propose {
        #[arg(long)]
        asset: PathBuf,
        #[arg(long)]
        usage_analysis: PathBuf,
        #[command(flatten)]
        engine: WebEngine,
    },
    /// 重读原流程并即时复核已生成的提议；不执行动作
    Revalidate {
        #[arg(long)]
        asset: PathBuf,
        #[arg(long)]
        usage_analysis: PathBuf,
        #[arg(long)]
        plan: PathBuf,
        #[command(flatten)]
        engine: WebEngine,
    },
}

#[derive(Args)]
pub(crate) struct WebEngine {
    /// 本地 ROBULA+ src/index.ts；必须匹配内置固定修订哈希
    #[arg(long)]
    pub robula_source: PathBuf,
    #[command(flatten)]
    pub output: Output,
}

#[derive(Subcommand)]
pub(crate) enum UsageSub {
    /// 采集原流程和 AST 调用点，供 Agent 分析真实消费方式
    Capture {
        #[arg(long)]
        flow: String,
        #[arg(long)]
        locator: String,
        #[arg(long)]
        asset: Option<PathBuf>,
        #[arg(long)]
        callsite: Option<String>,
        #[command(flatten)]
        output: Output,
    },
    /// 离线核对分析原文、调用点和资产绑定，生成用途回执
    Validate {
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        analysis: PathBuf,
        #[command(flatten)]
        output: Output,
    },
}

#[derive(Args)]
pub(crate) struct WindowsInput {
    /// 已规范化的 sky.window2 快照；不可传入 CLI win32 snapshot 格式
    #[arg(long)]
    pub snapshot: PathBuf,
    #[arg(long)]
    pub asset: PathBuf,
    #[command(flatten)]
    pub output: Output,
}

#[derive(Subcommand)]
pub(crate) enum WindowsSub {
    /// 将真实 sky.window2 观察转换为规范化快照，保留不完整标记
    Normalize {
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        observation_id: String,
        #[command(flatten)]
        output: Output,
    },
    /// 从已确认索引采集单控件原身份；不证明实时业务身份
    Capture {
        #[arg(long)]
        snapshot: PathBuf,
        #[arg(long)]
        index: u32,
        #[arg(long)]
        purpose: String,
        #[arg(long)]
        conversation: Option<String>,
        #[command(flatten)]
        output: Output,
    },
    /// 脱敏规范化快照，只保留明确允许的名称
    Redact {
        #[arg(long)]
        snapshot: PathBuf,
        #[arg(long)]
        allow_name: Vec<String>,
        #[command(flatten)]
        output: Output,
    },
    /// 离线按完整原身份解析单控件；零动作
    Query(WindowsInput),
    /// 离线追加唯一原身份的新兼容变体，保留历史；零动作
    Repair(WindowsInput),
    /// 执行可信 UIA request；可能交互时需 --yes，超时先对账
    Uia {
        #[arg(long)]
        request: PathBuf,
        #[command(flatten)]
        output: Output,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum Resource {
    CollectionModule,
    UiaModule,
    ActivityExample,
    ActivityParameters,
    MetadataPolicy,
    UsageAnalysis,
    ElementIdentity,
    RepairPlan,
    LocatorRegistry,
    CollectionAnalysis,
    CollectionContract,
    RepairAcceptance,
    UiaRequest,
}

impl Resource {
    pub fn name(self) -> String {
        self.to_possible_value()
            .expect("resource name")
            .get_name()
            .into()
    }
}
