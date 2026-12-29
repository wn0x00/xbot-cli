//! Command grammar. Runtime work lives in dispatch and plan.
use clap::{Args, Parser, Subcommand};

/// Every wait is bounded; reject overflow before any backend action.
pub(crate) const MAX_TIMEOUT_SECS: u64 = 86_400;

#[derive(Parser)]
#[command(
    name = "xbot-cli",
    version,
    disable_help_subcommand = true,
    about = "影刀 RPA CLI：应用与指令集开发维护、流程运行和 Web/Windows 自动化",
    long_about = "面向 AI Agent 的影刀（ShadowBot）RPA 命令行工具。\n支持应用与指令集开发维护、流程运行、Web/Windows 自动化，提供 JSON 输出和离线 help/schema。\n内置 xbot-cli、xbot-activity-dev、xbot-activity-fix 三份 Skill，分别负责 CLI 用法、指令开发和指令维护。",
    after_help = "示例:\n  xbot-cli info\n  xbot-cli app open <app-id>\n  xbot-cli flow verify <flow-id>\n  xbot-cli schema flow verify\n  xbot-cli skills list\n  xbot-cli skills install --dry-run"
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub group: Option<Group>,
    /// 结果格式:auto=终端文本/管道JSON（snapshot 始终文本）,text=文本,json=紧凑JSON,pretty=缩进JSON
    #[arg(long, global = true, value_parser = ["auto", "text", "json", "pretty"], default_value = "auto")]
    pub format: String,
    /// 强制输出 JSON,等价于 --format json
    #[arg(long, global = true, conflicts_with = "format")]
    pub json: bool,
    /// 只预览副作用,不调用后端写入
    #[arg(long, global = true)]
    pub dry_run: bool,
    /// 明确确认高风险操作
    #[arg(long, global = true)]
    pub yes: bool,
    /// 仅用于 schema.requires_studio=true 的命令；断言当前 Studio 应用 ID
    #[arg(long, global = true)]
    pub expect_app: Option<String>,
}

#[derive(Subcommand)]
pub(crate) enum Group {
    /// 创建、打开、保存、退出编辑器和发布应用
    #[command(subcommand)]
    App(AppSub),
    /// 查询、打开、保存、退出编辑器和发布我开发的指令
    #[command(subcommand)]
    Activity(ActivitySub),
    /// 读取、编辑、检查与运行应用/指令的流程
    #[command(subcommand)]
    Flow(FlowSub),
    /// 管理当前应用/指令的 Python 依赖
    #[command(subcommand)]
    Python(PythonSub),
    /// 已发布应用的运行任务,默认使用客户端通道
    #[command(subcommand)]
    Task(TaskSub),
    /// 当前打开应用的元素库：新增、修改、删除及按分组搜索
    Selector(crate::selector::Selector),
    /// 网页操作:打开、快照、点击、填写与导航
    #[command(name = "web", visible_alias = "browser")]
    Browser {
        /// 指定 web browser list 中的浏览器 ID；不自动回退到其他浏览器
        #[arg(long, global = true)]
        browser: Option<String>,
        #[command(subcommand)]
        command: BrowserSub,
    },
    /// Windows 元素树激活、快照及 UIA 控件操作
    #[command(subcommand)]
    Win32(Win32Sub),
    /// 底层工具的发现、schema 与调用
    #[command(subcommand)]
    Tool(ToolChannel),
    /// 影刀开放平台 Open API:授权、应用、机器人、调度与日志
    #[command(
        name = "oapi",
        alias = "platform",
        subcommand,
        long_about = "影刀开放平台 Open API,独立于本机客户端。\n先用 oapi auth login --ak <AccessKeyId> --sk-stdin 从 stdin 读取密钥并加密保存;普通命令失败不会自动切换到此通道。\nplatform 是兼容别名,新脚本请使用 oapi。"
    )]
    Oapi(crate::oapi::cli::OapiSub),
    /// 查看 CLI 自身的命令与参数 schema
    Schema {
        #[arg(num_args = 0..)]
        path: Vec<String>,
    },
    /// 离线查看内置 Skill，检查、安装和更新本地副本
    #[command(subcommand)]
    Skills(SkillsSub),
    /// 兼容入口，install --skills 等价于 skills install
    Install {
        /// 安装 xbot-cli、xbot-activity-dev 和 xbot-activity-fix
        #[arg(long)]
        skills: bool,
        #[command(flatten)]
        options: SkillInstallArgs,
    },
    /// 汇总当前账号、客户端、运行状态与通道健康信息
    Info,
    /// 输出 CLI 版本
    Version,
    /// 升级 xbot-cli 到最新版本(由 npm 启动器执行)
    Update {
        /// 只检查是否有新版本,不执行升级
        #[arg(long)]
        check: bool,
    },
    /// 查看命令帮助,例如 help app 或 help flow code write
    Help {
        #[arg(num_args = 0..)]
        path: Vec<String>,
    },
    /// CodeFlow 源码操作
    #[command(subcommand)]
    #[command(hide = true)]
    Code(CodeSub),
    /// VisualFlow 块、变量和快照操作
    #[command(subcommand)]
    #[command(hide = true)]
    Visual(VisualSub),
    /// 原始 studio-mcp:tools/schema/call
    #[command(hide = true)]
    Mcp {
        action: String,
        #[arg(num_args = 0..=2)]
        args: Vec<String>,
        #[arg(long, default_value_t = 130, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
        timeout: u64,
        /// tools 同时返回长描述;默认只返回工具名
        #[arg(long)]
        full: bool,
    },
    /// 兼容入口:仅静态诊断
    #[command(hide = true)]
    Diag,
    /// 兼容入口:仅客户端全局状态
    #[command(hide = true)]
    State,
}

#[derive(Subcommand)]
pub(crate) enum SkillsSub {
    /// 列出当前 CLI 内置的 Skill
    List,
    /// 读取内置 Skill 的 SKILL.md 或指定资源，不读取用户修改的副本
    Read {
        /// 内置 Skill 名称，可用 skills list 查看
        name: String,
        /// 相对于该 Skill 目录的文件路径，默认 SKILL.md
        #[arg(value_name = "RELATIVE_PATH")]
        path: Option<String>,
    },
    /// 对比内置版本和本地副本，检查缺失、过期和本地修改
    Check {
        /// 检查用户目录 ~/.agents/skills，默认检查工作区 .agents/skills
        #[arg(long)]
        global: bool,
    },
    /// 安装缺失的 Skill 并更新未修改的旧版，遇到冲突整批停止
    Install(SkillInstallArgs),
    /// 更新未修改的旧版并补齐缺失的 Skill，遇到冲突整批停止
    Update(SkillInstallArgs),
}

#[derive(Args)]
pub(crate) struct SkillInstallArgs {
    /// 安装到用户目录 ~/.agents/skills，默认安装到工作区 .agents/skills
    #[arg(long)]
    pub global: bool,
    /// 先备份再覆盖本地修改或未托管的同名目录，--yes 无法替代此选项
    #[arg(long)]
    pub force: bool,
}

#[derive(Subcommand)]
pub(crate) enum PythonSub {
    /// 查看、安装与卸载应用依赖；自动适配两版 MCP
    #[command(subcommand)]
    Package(PythonPackageSub),
}

#[derive(Args)]
pub(crate) struct PythonPackageOptions {
    /// 客户端 pip 日志详细度，0–4
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u8).range(0..=4))]
    pub verbosity: u8,
    /// MCP 等待秒数；超时不会终止客户端 pip，不自动重试
    #[arg(long, default_value_t = 390, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
    pub timeout: u64,
}

#[derive(Subcommand)]
pub(crate) enum PythonPackageSub {
    /// 列出当前应用工作区可用的 Python 包
    List {
        #[command(flatten)]
        options: PythonPackageOptions,
    },
    /// 安装包并更新应用依赖；包名或 NAME==VERSION，一次最多 50 个
    Install {
        #[arg(required = true, num_args = 1..=50)]
        packages: Vec<String>,
        /// 本次安装使用的 HTTP(S) 包索引；省略使用客户端配置
        #[arg(long)]
        index_url: Option<String>,
        #[command(flatten)]
        options: PythonPackageOptions,
    },
    /// 卸载包并更新应用依赖；仅传包名，一次最多 50 个
    Uninstall {
        #[arg(required = true, num_args = 1..=50)]
        packages: Vec<String>,
        #[command(flatten)]
        options: PythonPackageOptions,
    },
}

#[derive(Subcommand)]
pub(crate) enum Win32Sub {
    /// 列出顶层窗口，按标题搜索并返回 PID/HWND；终端默认表格
    List {
        /// 窗口标题关键词，按字面包含匹配，不区分大小写
        #[arg(long)]
        title: Option<String>,
        /// 完整标题匹配（不区分大小写），须同时指定 --title
        #[arg(long, requires = "title")]
        exact: bool,
        /// 仅列出指定进程的窗口
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
        pid: Option<u32>,
        /// 包含隐藏窗口和无标题窗口
        #[arg(long)]
        all: bool,
    },
    /// 激活目标元素树；自动适配企业微信或本机影刀原生组件
    Activate {
        /// 窗口句柄,十进制或 0x 十六进制
        #[arg(long)]
        hwnd: String,
        /// 预期窗口所属进程 ID（Windows x64）
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
        pid: u32,
        /// auto 自动适配；shadowbot 使用影刀组件；wework 使用企微消息入口适配
        #[arg(long, default_value = "auto", value_parser = ["auto", "shadowbot", "wework"])]
        provider: String,
        /// 激活时间预算；内置适配会先结束短暂写入事务再返回，超时后核对状态
        #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u64).range(1..=60))]
        timeout: u64,
    },
    /// 有界读取指定 HWND/PID 的 UIA 树，保存供动作使用的快照
    Snapshot {
        /// 窗口句柄,十进制或 0x 十六进制;不自动选择活动窗口
        #[arg(long)]
        hwnd: String,
        /// 预期窗口所属进程 ID
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
        pid: u32,
        #[arg(long, default_value_t = 1000, value_parser = clap::value_parser!(u32).range(1..=5000))]
        max_nodes: u32,
        #[arg(long, default_value_t = 12, value_parser = clap::value_parser!(u32).range(0..=64))]
        max_depth: u32,
        /// 元素展示：acctree 无障碍树（默认）、tree 连接线树形、compact 紧凑层级、table 表格、jsonl 逐行 JSON
        #[arg(long, value_parser = ["acctree", "tree", "compact", "table", "jsonl"], default_value = "acctree")]
        snapshot_view: String,
        /// 整个提供器子进程的时间上限,包含启动和导入
        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u64).range(1..=60))]
        timeout: u64,
    },
    /// 截取指定窗口（含边框）；不激活或还原窗口
    Screenshot {
        #[arg(long)]
        hwnd: String,
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
        pid: u32,
        /// 保存截图的新文件路径；不覆盖已有文件
        #[arg(long, visible_alias = "filename")]
        output: Option<String>,
        #[arg(long = "image-format", value_parser = ["png", "jpeg"], default_value = "png")]
        image_format: String,
        /// JPEG 质量 0-100，仅 JPEG 格式可用
        #[arg(long, value_parser = clap::value_parser!(u8).range(0..=100))]
        quality: Option<u8>,
        /// 包含子进程启动、截图和编码的时间上限
        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u64).range(1..=60))]
        timeout: u64,
    },
    /// 读取 ref 的实时属性和支持的动作，不改变界面
    Inspect(Win32Target),
    /// 点击控件；默认物理点击控件中心，可选 InvokePattern
    Click {
        #[command(flatten)]
        target: Win32Target,
        /// physical 物理点击；invoke 调用 InvokePattern，不发送鼠标
        #[arg(long, default_value = "physical", value_parser = ["physical", "invoke"])]
        method: String,
    },
    /// 物理双击控件，执行前核对前台和实时命中对象
    Dblclick(Win32Target),
    /// 使用 ValuePattern 替换输入框内容
    Fill {
        #[command(flatten)]
        target: Win32Target,
        /// 字面文本，不解析按键；也可用 --file
        #[arg(required_unless_present = "file", conflicts_with = "file")]
        text: Option<String>,
        /// 从 UTF-8 文件或 - 标准输入读取文本
        #[arg(long)]
        file: Option<String>,
    },
    /// 向已校验的焦点控件输入字面文本
    Type {
        #[command(flatten)]
        target: Win32Target,
        #[arg(required_unless_present = "file", conflicts_with = "file")]
        text: Option<String>,
        /// 从 UTF-8 文件或 - 标准输入读取文本
        #[arg(long)]
        file: Option<String>,
    },
    /// 向指定控件发送单键或组合键，例如 Enter、Ctrl+A
    Press {
        #[command(flatten)]
        target: Win32Target,
        keys: String,
    },
    /// 使用 TogglePattern 勾选；已勾选时不重复切换
    Check(Win32Target),
    /// 使用 TogglePattern 取消勾选
    Uncheck(Win32Target),
    /// 使用 SelectionItemPattern 选择项目
    Select(Win32Target),
    /// 展开控件
    Expand(Win32Target),
    /// 折叠控件
    Collapse(Win32Target),
    /// 使用 ScrollPattern 滚动一个步长
    Scroll {
        #[command(flatten)]
        target: Win32Target,
        #[arg(value_parser = ["up", "down", "left", "right"])]
        direction: String,
        /// 使用大步长，默认小步长
        #[arg(long)]
        large: bool,
    },
    /// 将焦点设到控件
    Focus(Win32Target),
    /// 移动鼠标到控件中心
    Hover(Win32Target),
}

#[derive(Args)]
pub(crate) struct Win32Target {
    /// 快照中的 ref，例如 w4；不能跨快照复用
    pub reference: String,
    /// snapshot 返回的快照编号
    #[arg(long)]
    pub snapshot: String,
    /// 整个动作提供器的时间上限
    #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u64).range(1..=60))]
    pub timeout: u64,
}

#[derive(Subcommand)]
pub(crate) enum AppSub {
    /// 新建应用(编辑模式,Studio 保持打开)
    #[command(alias = "new")]
    Create {
        name: String,
        #[arg(long)]
        desc: Option<String>,
    },
    /// 应用列表(默认精简字段)
    List {
        #[arg(long)]
        search: Option<String>,
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
        page: u32,
        #[arg(long, default_value_t = 20, value_parser = clap::value_parser!(u32).range(1..))]
        page_size: u32,
    },
    /// 打开应用到 Studio 编辑模式
    Open {
        app_id: String,
        #[arg(long, default_value_t = 60, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
        timeout: u64,
        /// 先关闭当前会话;可能丢失未保存改动,需 --yes
        #[arg(long)]
        force: bool,
    },
    /// URL 协议只读查看
    View {
        app_id: String,
        #[arg(long, default_value_t = 60, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
        timeout: u64,
    },
    /// Studio 当前应用完整信息
    Current,
    /// 保存、编译并静态检查
    Save,
    /// 退出编辑器返回主页面
    #[command(
        long_about = "退出编辑器返回主页面。\n需要当前应用处于编辑模式，可用 --expect-app <app-id> 锁定目标。"
    )]
    Exit,
    /// 编辑器退出后发布，核对正式上线状态与日志(需 --yes)
    #[command(
        long_about = "按显式应用 ID 发布；须先保存并退出编辑器，确认客户端不忙。\n只发送一次发布请求，再轮询版本确认 Publish、isOnlineVersion=true 及指定日志。\n支持新版本和已有开发版原 ID 上线；超时不表示后端取消，先查 versions，勿重复发布。\n此命令不接受 --expect-app。"
    )]
    Publish {
        app_id: String,
        /// 更新日志；省略或空串使用客户端默认日志
        #[arg(long)]
        log: Option<String>,
        /// 发布请求返回后等待上线确认的秒数；不取消后端任务
        #[arg(long, default_value_t = 600, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
        timeout: u64,
    },
    /// 版本历史
    Versions { app_id: String },
    /// 应用详情
    Detail { app_id: String },
    /// 运行已发布应用
    #[command(hide = true)]
    Run {
        app_id: String,
        #[arg(long = "input")]
        inputs: Vec<String>,
        #[arg(long)]
        inputs_json: Option<String>,
        #[arg(long)]
        no_wait: bool,
        #[arg(long, default_value_t = 600, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
        timeout: u64,
    },
    /// 停止控制台任务
    #[command(hide = true)]
    Stop {
        task_id: String,
        #[arg(long)]
        reason: Option<String>,
    },
    /// 控制台任务状态
    #[command(hide = true)]
    TaskStatus { task_id: String },
    /// 控制台任务日志
    #[command(hide = true)]
    TaskLogs {
        task_id: String,
        #[arg(long)]
        cursor: Option<i64>,
    },
    /// 移入回收站(需 --yes)
    Recycle { app_id: String },
}

#[derive(Subcommand)]
pub(crate) enum ActivitySub {
    /// 通过开放平台查询我开发的指令清单
    #[command(
        long_about = "通过开放平台查询指令清单,先筛选指令再分页。\n\n--page 和 --page-size 以指令数量为准;为填满一页可能读取多页应用列表。\n--all 返回从指定指令页开始的全部结果;每次最多扫描 100 页应用列表。\npage.total/pages 仅在扫描完应用列表后提供,否则为 null;不会混用应用总数。"
    )]
    List {
        /// 指令名称模糊匹配
        #[arg(long)]
        search: Option<String>,
        /// 按所有者账号精确过滤
        #[arg(long)]
        owner: Option<String>,
        /// 指令页码;默认只返回这一页
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
        page: u32,
        /// 每页指令数量,末页可能不足
        #[arg(long, default_value_t = 20, value_parser = clap::value_parser!(u32).range(1..=100))]
        page_size: u32,
        /// 返回从 page 开始的全部指令,最多扫描 100 页应用列表
        #[arg(long)]
        all: bool,
    },
    /// 打开指令到 Studio 编辑模式
    Open {
        activity_id: String,
        #[arg(long, default_value_t = 60, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
        timeout: u64,
        /// 先关闭当前会话;可能丢失未保存改动,需 --yes
        #[arg(long)]
        force: bool,
    },
    /// URL 协议只读查看指令
    View {
        activity_id: String,
        #[arg(long, default_value_t = 60, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
        timeout: u64,
    },
    /// Studio 当前指令完整信息
    Current,
    /// 保存、编译并静态检查当前指令
    Save,
    /// 退出编辑器返回主页面
    #[command(
        long_about = "退出编辑器返回主页面。\n需要当前指令处于编辑模式，可用 --expect-app <activity-id> 锁定目标。"
    )]
    Exit,
    /// 编辑器退出后发布指令，核对正式上线状态与日志(需 --yes)
    #[command(
        long_about = "按显式指令 ID 发布；须先保存并退出编辑器，确认客户端不忙。\n只发送一次发布请求，再轮询版本确认 Publish、isOnlineVersion=true 及指定日志。\n支持新版本和已有开发版原 ID 上线；超时不表示后端取消，先查 versions，勿重复发布。\n此命令不接受 --expect-app。"
    )]
    Publish {
        activity_id: String,
        /// 更新日志；省略或空串使用客户端默认日志
        #[arg(long)]
        log: Option<String>,
        /// 发布请求返回后等待上线确认的秒数；不取消后端任务
        #[arg(long, default_value_t = 600, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
        timeout: u64,
    },
    /// 指令版本历史
    Versions { activity_id: String },
    /// 指令详情
    Detail { activity_id: String },
    /// 指令移入回收站(需 --yes)
    Recycle { activity_id: String },
}

#[derive(Subcommand)]
pub(crate) enum FlowSub {
    /// 写入和编辑流程源码；6.4 支持 VisualFlow 和 CodeFlow，6.3 支持 CodeFlow
    #[command(subcommand)]
    Source(FlowSourceSub),
    /// 写入和编辑 CodeFlow 源码
    #[command(subcommand)]
    Code(CodeSub),
    /// VisualFlow 块、字段和变量
    #[command(subcommand)]
    Visual(VisualSub),
    /// 仅静态检查,不会启动流程
    Check { flow_id: Option<String> },
    /// 继续等待已有运行,不会重新启动
    Wait {
        run_id: String,
        #[arg(long, default_value_t = 600, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
        timeout: u64,
    },
    /// 列出流程
    List,
    /// 新建流程；指令集 CodeFlow 自动初始化业务/测试/main 和 In/Out
    #[command(
        alias = "new",
        long_about = "新建 CodeFlow 或 VisualFlow。\n指令集中新建的 CodeFlow 自动写入带使用提醒的业务函数、开发测试函数和 main(args)，并声明 text(In str)/result(Out str)；创建后按实际业务维护源码、参数及面板。普通应用和 VisualFlow 使用客户端默认内容。\n初始化失败会返回已创建的 flow_id，先回读补齐，不要重复创建。"
    )]
    Create {
        name: String,
        #[arg(long, value_parser = ["code", "visual"], default_value = "code")]
        kind: String,
    },
    /// 自动读取流程源码或旧版 VisualFlow 块
    #[command(alias = "read")]
    Get {
        #[command(flatten)]
        read: FlowReadArgs,
        /// 旧版 VisualFlow 仅返回块摘要，默认返回详情
        #[arg(long, conflicts_with = "block_nos")]
        summary: bool,
    },
    /// 流程 In/Out 参数
    #[command(subcommand)]
    Params(FlowParamsSub),
    /// Studio 内运行并等待终态
    Run {
        flow_id: Option<String>,
        #[arg(long, default_value_t = 600, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
        timeout: u64,
    },
    /// 工作流:静态诊断 + 运行 + Out;失败附日志尾部
    #[command(
        after_help = "示例:\n  xbot-cli flow verify main --timeout 600\n  xbot-cli flow verify main --dry-run"
    )]
    Verify {
        flow_id: Option<String>,
        #[arg(long, default_value_t = 600, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
        timeout: u64,
    },
    /// 停止 Studio 内运行
    Stop,
    /// Studio 日志(默认最多 50 条)
    Logs {
        #[arg(long)]
        cursor: Option<i64>,
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
        limit: Option<i64>,
    },
}

pub(crate) const FLOW_READ_MAX_OFFSET: i64 = i32::MAX as i64;
pub(crate) const FLOW_READ_MAX_LIMIT: i64 = 2000;

#[derive(Args, Default)]
pub(crate) struct FlowReadArgs {
    pub flow_id: Option<String>,
    /// 起始行或块序号，从 1 开始
    #[arg(long, value_parser = clap::value_parser!(i64).range(1..=FLOW_READ_MAX_OFFSET))]
    pub offset: Option<i64>,
    /// 最多读取的行数或块数，范围 1 到 2000
    #[arg(long, value_parser = clap::value_parser!(i64).range(1..=FLOW_READ_MAX_LIMIT))]
    pub limit: Option<i64>,
    /// 按新版 VisualFlow 指令编号读取，例如 '10:20,25'，最多 100 个，不能与分页混用
    #[arg(long, conflicts_with_all = ["offset", "limit"])]
    pub block_nos: Option<String>,
}

#[derive(Subcommand)]
pub(crate) enum FlowSourceSub {
    /// 分页读取源码，或按 6.4 可视化指令编号读取
    #[command(hide = true)]
    Read(FlowReadArgs),
    /// 整体写入源码，--file - 从标准输入读取
    Write {
        flow_id: Option<String>,
        #[arg(long)]
        file: String,
    },
    /// 精确替换当前源码；6.4 返回 VisualFlow 编译差异
    Edit {
        flow_id: Option<String>,
        #[arg(long)]
        old: String,
        #[arg(long)]
        new: String,
        #[arg(long)]
        replace_all: bool,
    },
}

#[derive(Subcommand)]
pub(crate) enum FlowParamsSub {
    /// 从已安装客户端资源列出真实参数类型 ID 和声明的适用范围
    Types,
    /// 查看流程参数
    List { flow_id: Option<String> },
    /// 添加、更新或删除参数；6.4 使用原生 MCP，6.3 使用本地元数据适配
    Set {
        flow_id: Option<String>,
        /// operations 数组或完整 JSON,@文件 / '-' stdin
        #[arg(long)]
        operations: String,
    },
}

#[derive(Subcommand)]
pub(crate) enum CodeSub {
    /// 读取 CodeFlow 源码
    #[command(hide = true)]
    Read { flow_id: Option<String> },
    /// 全量写 CodeFlow 源码
    Write {
        flow_id: Option<String>,
        #[arg(long)]
        file: String,
    },
    /// 唯一精确替换 CodeFlow 原文
    Edit {
        flow_id: Option<String>,
        #[arg(long)]
        old: String,
        #[arg(long)]
        new: String,
        #[arg(long)]
        replace_all: bool,
    },
}

#[derive(Subcommand)]
pub(crate) enum VisualSub {
    /// 启用指定块
    Enable {
        #[arg(required = true, num_args = 1..)]
        block_ids: Vec<String>,
        #[arg(long = "flow")]
        flow_id: Option<String>,
    },
    /// 禁用指定块
    Disable {
        #[arg(required = true, num_args = 1..)]
        block_ids: Vec<String>,
        #[arg(long = "flow")]
        flow_id: Option<String>,
    },
    /// 分页读取 VisualFlow 块
    #[command(hide = true)]
    List {
        flow_id: Option<String>,
        #[arg(long)]
        detail: bool,
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        offset: Option<i64>,
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
        limit: Option<i64>,
    },
    /// 插入或删除 VisualFlow 块
    Edit {
        flow_id: Option<String>,
        #[arg(long)]
        file: String,
    },
    /// 填充 VisualFlow 块字段
    Fill {
        flow_id: Option<String>,
        #[arg(long)]
        fills: String,
    },
    /// 禁用或启用块:[flow_id] comment|uncomment <block-id...>
    #[command(hide = true)]
    Toggle {
        #[arg(required = true, num_args = 2..)]
        args: Vec<String>,
    },
    /// 查看 VisualFlow 静态变量及作用域
    Variables {
        flow_id: Option<String>,
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        offset: Option<i64>,
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
        limit: Option<i64>,
    },
    /// 查看 VisualFlow 运行后的块级快照
    Snapshots {
        flow_id: Option<String>,
        #[arg(long)]
        block_id: Option<String>,
    },
}

#[derive(Args)]
pub(crate) struct SnapshotDisplay {
    /// 展示样式：acctree 无障碍树（默认）、tree 连接线树形、compact 紧凑层级、table 表格、jsonl 逐行 JSON、raw 原文本
    #[arg(long, value_parser = ["acctree", "tree", "compact", "table", "jsonl", "raw"], default_value = "acctree")]
    pub snapshot_view: String,
    /// 显示真实 DOM 标签名，默认 true；false 隐藏标签；raw 原文本不受影响
    #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
    pub show_tag: bool,
    /// 展开最近快照中的指定 iframe，例如 f2；不重新采集
    #[arg(long)]
    pub frame: Option<String>,
    /// 展开最近快照中指定元素的子树，例如 f2e8；不重新采集
    #[arg(long)]
    pub root: Option<String>,
    /// 复用指定快照版本；过期或文档变化时报错，不自动换成新快照
    #[arg(long)]
    pub snapshot: Option<String>,
    /// 完整展开所选范围，并取消默认文本截断和字符预算
    #[arg(long)]
    pub full: bool,
    /// 文本输出字符预算，默认 10000；JSON 保留完整数据
    #[arg(long, value_parser = clap::value_parser!(u32).range(1024..=1_000_000))]
    pub max_chars: Option<u32>,
    /// 限制显示的元素/框架行数；分页复用最近快照
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
    pub limit: Option<u32>,
    #[arg(long, default_value_t = 0)]
    pub offset: u32,
    /// 按 ref、名称、角色或 DOM 标签名筛选，保留匹配元素的祖先层级
    #[arg(long)]
    pub filter: Option<String>,
    /// 按 ARIA 角色筛选，例如 textbox、button、link
    #[arg(long)]
    pub role: Option<String>,
}

#[derive(Args)]
pub(crate) struct WebOptions {
    /// 兼容旧参数；操作现在始终不获取页面快照
    #[arg(long, hide = true)]
    pub no_snapshot: bool,
    /// 不附加影刀 Python 代码
    #[arg(long)]
    pub no_python: bool,
}

#[derive(Args)]
pub(crate) struct WebElement {
    /// 最近页面快照中的元素编号，例如 e4
    pub refid: String,
    /// 为元素暂存指定的选择器名称；省略时生成唯一临时名称
    #[arg(long)]
    pub name: Option<String>,
}

#[derive(Subcommand)]
pub(crate) enum BrowserSub {
    /// 后台采集元素库配置与红框截图；直接入库用 selector create/update
    Selector {
        /// 单个 ref 采集单元素，多个 ref 采集相似元素组（同一文档）
        #[arg(required = true, num_args = 1..=20)]
        refs: Vec<String>,
        #[arg(long)]
        name: String,
        /// regular 保留常规节点；xpath 另启用 XPath 分段定位
        #[arg(long, value_parser = ["regular", "xpath"], default_value = "regular")]
        locator_mode: String,
        /// 新 JSON 文件；旁边同时保存同名 PNG 截图
        #[arg(long)]
        output: String,
    },
    /// 查询本机影刀浏览器插件和自定义浏览器注册信息
    #[command(subcommand)]
    Browser(BrowserInventorySub),
    /// 打开 URL，必要时启动浏览器并观察页面信息；缺省 about:blank
    Open {
        url: Option<String>,
        /// 兼容参数；推荐所有网页命令统一使用 --browser
        #[arg(long)]
        mode: Option<String>,
        #[command(flatten)]
        options: WebOptions,
    },
    /// 附着到当前活动浏览器页
    #[command(visible_alias = "attach")]
    Active {
        #[command(flatten)]
        options: WebOptions,
    },
    /// 获取页面概览与 iframe 目录；按需展开或显式全量，可保存原始快照
    Snapshot {
        #[arg(long, visible_alias = "filename")]
        output: Option<String>,
        #[command(flatten)]
        display: SnapshotDisplay,
    },
    /// 截取当前标签页可视区域截图；会先激活目标标签页
    Screenshot {
        /// 保存截图的文件路径；必须是新文件，不覆盖已有文件
        #[arg(long, visible_alias = "filename")]
        output: Option<String>,
        /// 截图格式（与全局 --format 输出格式无关）
        #[arg(long = "image-format", value_parser = ["png", "jpeg"], default_value = "png")]
        image_format: String,
        /// JPEG 质量 0-100，仅 --image-format jpeg 时生效
        #[arg(long, value_parser = clap::value_parser!(u8).range(0..=100))]
        quality: Option<u8>,
    },
    /// 单元素返回最多 5 条 XPath；多元素生成相似元素集合 XPath
    Xpath {
        #[arg(required = true, num_args = 1..=20)]
        refs: Vec<String>,
    },
    /// 点击快照中的元素
    Click {
        #[command(flatten)]
        element: WebElement,
        #[arg(long, value_parser = ["left", "right", "middle"], default_value = "left")]
        button: String,
        #[command(flatten)]
        options: WebOptions,
    },
    /// 双击元素
    Dblclick {
        #[command(flatten)]
        element: WebElement,
        #[command(flatten)]
        options: WebOptions,
    },
    /// 清空并填写输入框
    Fill {
        #[command(flatten)]
        element: WebElement,
        text: String,
        #[command(flatten)]
        options: WebOptions,
    },
    /// 向当前焦点输入文字
    Type {
        text: String,
        #[command(flatten)]
        options: WebOptions,
    },
    /// 按键，例如 Enter、Tab 或 Control+A
    Press {
        key: String,
        #[arg(long = "ref")]
        refid: Option<String>,
        #[arg(long, requires = "refid")]
        name: Option<String>,
        #[command(flatten)]
        options: WebOptions,
    },
    /// 将鼠标悬停在元素上
    Hover {
        #[command(flatten)]
        element: WebElement,
        #[command(flatten)]
        options: WebOptions,
    },
    /// 勾选复选框
    Check {
        #[command(flatten)]
        element: WebElement,
        #[command(flatten)]
        options: WebOptions,
    },
    /// 取消勾选复选框
    Uncheck {
        #[command(flatten)]
        element: WebElement,
        #[command(flatten)]
        options: WebOptions,
    },
    /// 按 option value 选择下拉选项
    Select {
        #[command(flatten)]
        element: WebElement,
        #[arg(required = true, num_args = 1..)]
        values: Vec<String>,
        #[command(flatten)]
        options: WebOptions,
    },
    /// 当前页面跳转到 URL
    Goto {
        url: String,
        #[command(flatten)]
        options: WebOptions,
    },
    /// 刷新当前页面
    Reload {
        #[command(flatten)]
        options: WebOptions,
    },
    /// 返回上一页
    #[command(visible_alias = "back")]
    GoBack {
        #[command(flatten)]
        options: WebOptions,
    },
    /// 前进到下一页
    #[command(visible_alias = "forward")]
    GoForward {
        #[command(flatten)]
        options: WebOptions,
    },
    /// 关闭当前受控页面
    Close,
    /// 使用 JSON 执行底层交互（高级兼容入口）
    #[command(hide = true)]
    Act { args_json: String },
    /// 页面内执行只读 Playwright 代码
    Eval { code: String },
    /// 列出浏览器工具(默认只返回名字)
    #[command(hide = true)]
    Tools {
        #[arg(long)]
        full: bool,
    },
    /// 查看浏览器工具 inputSchema
    #[command(hide = true)]
    Schema { tool: String },
    /// 原始 Chrome Bridge 兼容调用
    #[command(hide = true)]
    Call {
        tool: String,
        args_json: Option<String>,
        #[arg(long, default_value_t = 60, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
        timeout: u64,
    },
}

#[derive(Subcommand)]
pub(crate) enum BrowserInventorySub {
    /// 通过影刀 DLL 列出已安装插件的浏览器及已注册自定义浏览器
    List {
        /// 同时显示 DLL 判定未安装插件但有程序路径的浏览器
        #[arg(long)]
        all: bool,
    },
}

#[derive(Subcommand)]
pub(crate) enum TaskSub {
    /// 运行已发布应用
    Run {
        app_id: String,
        #[arg(long = "input")]
        inputs: Vec<String>,
        #[arg(long)]
        inputs_json: Option<String>,
        #[arg(long)]
        no_wait: bool,
        #[arg(long, default_value_t = 600, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
        timeout: u64,
    },
    /// 停止控制台任务
    Stop {
        task_id: String,
        #[arg(long)]
        reason: Option<String>,
    },
    /// 查看任务状态
    Status { task_id: String },
    /// 查看任务日志
    Logs {
        task_id: String,
        #[arg(long)]
        cursor: Option<i64>,
    },
}

#[derive(Subcommand)]
pub(crate) enum ToolChannel {
    /// Studio MCP 工具
    #[command(subcommand)]
    Studio(ToolSub),
    /// 浏览器 MCP 工具
    #[command(subcommand)]
    Browser(ToolSub),
}

#[derive(Subcommand)]
pub(crate) enum ToolSub {
    /// 列出工具;缺省只输出名字
    #[command(alias = "tools")]
    List {
        #[arg(long)]
        full: bool,
        #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
        timeout: u64,
    },
    /// 获取工具的实时输入 schema
    Schema {
        tool: String,
        #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
        timeout: u64,
    },
    /// 调用工具;JSON 支持 @file 或 - stdin
    Call {
        tool: String,
        args_json: Option<String>,
        #[arg(long, default_value_t = 130, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
        timeout: u64,
    },
}
