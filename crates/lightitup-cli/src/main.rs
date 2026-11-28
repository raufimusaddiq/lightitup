use std::collections::BTreeMap;
use std::fs;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand, ValueEnum};
use lightitup_agent::{
    CodemodeConfig, McpServerConfig, build_desktop_context, execute_codemode, serve_mcp_http,
    serve_mcp_stdio,
};
use lightitup_daemon::{
    DEFAULT_PIPE_NAME, DaemonConfig, PipeClient, SecurityPolicyMode, default_data_dir,
    export_liup_bundle, import_liup_bundle, run_daemon,
};
use lightitup_protocol::{
    Anchor, BackdropMode, ClickThroughMode, Frame3dInfo, MonitorTarget, NodeKind, Rect,
    RuntimeKind, ScalarOrPx, SensorMockParams, StyleProps, WidgetInspectParams, WidgetManifest,
    WidgetMoveParams, WidgetNode, WidgetRollbackParams, WindowLayer,
};
use lightitup_render::{D2dHeadlessRenderer, compute_layout, probe_3d_gpu, resolve_widget_assets};
use lightitup_runtime::{
    JsRenderConfig, detect_webview2_runtime, render_declarative_widget, render_js_widget,
    render_js_widget_with_frame, render_process_widget,
};
use lightitup_sources::{
    BuiltinCollector, SecretVault, TopicBus, evaluate_source_spec, fetch_http_source,
    is_builtin_topic, list_builtin_topics, read_fs_source, read_shm_source, run_command_source,
    test_stream_source,
};
use lightitup_win::{
    build_doctor_report, disable_autostart, enable_autostart, get_autostart_status,
    get_desktop_wallpaper_path, list_monitors, resolve_widget_rect, select_monitor,
};
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Parser)]
#[command(name = "lightitup", version, about = "LightItUp native Windows desktop widget engine")]
struct Cli {
    /// Custom Named Pipe path (defaults to \\.\pipe\lightitup)
    #[arg(long, global = true, default_value = DEFAULT_PIPE_NAME)]
    pipe: String,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Verify Win32 desktop host, monitors/DPI, and Direct2D/DirectWrite GPU readiness
    Doctor {
        #[arg(long)]
        json: bool,
    },
    /// Inspect display monitors, work areas, and DPI scaling
    Monitor {
        #[command(subcommand)]
        cmd: MonitorCmd,
    },
    /// Inspect, read, and mock OS telemetry datasources
    Sensor {
        #[command(subcommand)]
        cmd: SensorCmd,
    },
    /// Test custom datasources (`fs`, `http`, `shm`, `command`) standalone
    Source {
        #[command(subcommand)]
        cmd: SourceCmd,
    },
    /// Push TTL-scoped payloads onto named daemon datasource topics
    Data {
        #[command(subcommand)]
        cmd: DataCmd,
    },
    /// List, show, hide, toggle, or reload widget groups atomically
    Group {
        #[command(subcommand)]
        cmd: GroupCmd,
    },
    /// Control the native LightItUp background desktop daemon
    Daemon {
        #[command(subcommand)]
        cmd: DaemonCmd,
    },
    /// Preview, deploy, move, inspect, and roll back widget bundles
    Widget {
        #[command(subcommand)]
        cmd: WidgetCmd,
    },
    /// Print agent SDK authoring guide (`widget.toml` schema, 2D/3D/WGSL) and TypeScript definitions
    Sdk {
        #[command(subcommand)]
        cmd: Option<SdkCmd>,
    },
    /// Run the native Model Context Protocol (MCP) server (stdio or localhost HTTP)
    Mcp {
        /// Optional loopback HTTP bind address (e.g. 127.0.0.1:7777); omit for stdio
        #[arg(long)]
        http: Option<SocketAddr>,
        /// Required bearer token when --http is enabled
        #[arg(long)]
        token: Option<String>,
    },
    /// Execute a confined QuickJS-NG Codemode script (`engine.*` Proxy sandbox)
    Exec {
        /// Script file path, or inline JS code when --inline is passed
        script: String,
        #[arg(long)]
        inline: bool,
        #[arg(long)]
        json: bool,
    },
    /// Manage Windows DPAPI encrypted secrets (`${secret:KEY}`)
    Secret {
        #[arg(long)]
        data_dir: Option<PathBuf>,
        #[command(subcommand)]
        cmd: SecretCmd,
    },
    /// Get or set shared workspace theme tokens (`useTheme()`) on the live daemon
    Theme {
        #[command(subcommand)]
        cmd: ThemeCmd,
    },
    /// Inspect or configure daemon security policy mode (`balanced`, `strict`, `dev`) and capability grants
    Policy {
        #[command(subcommand)]
        cmd: PolicyCmd,
    },
    /// Query Windows desktop monitors, wallpaper path, and WCAG wallpaper palette
    Desktop {
        #[command(subcommand)]
        cmd: DesktopCmd,
    },
    /// Manage global Windows desktop hotkeys registered on the daemon
    Hotkey {
        #[command(subcommand)]
        cmd: HotkeyCmd,
    },
    /// Query or open the interactive HTML Widget Showcase dashboard served by the daemon
    Showcase {
        #[arg(long)]
        port: Option<u16>,
        #[arg(long)]
        open: bool,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum DesktopCmd {
    Context {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum HotkeyCmd {
    List {
        #[arg(long)]
        json: bool,
    },
    Register {
        chord: String,
        command: String,
        #[arg(long)]
        json: bool,
    },
    Unregister {
        chord: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum PolicyCmd {
    Get {
        #[arg(long)]
        json: bool,
    },
    Set {
        #[arg(value_enum)]
        mode: PolicyModeArg,
        #[arg(long)]
        json: bool,
    },
    Approve {
        id: String,
        capability: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Copy, Clone, ValueEnum)]
enum PolicyModeArg {
    Balanced,
    Strict,
    Dev,
}

impl From<PolicyModeArg> for SecurityPolicyMode {
    fn from(v: PolicyModeArg) -> Self {
        match v {
            PolicyModeArg::Balanced => SecurityPolicyMode::Balanced,
            PolicyModeArg::Strict => SecurityPolicyMode::Strict,
            PolicyModeArg::Dev => SecurityPolicyMode::Dev,
        }
    }
}

#[derive(Subcommand)]
enum SecretCmd {
    Set { key: String, value: String },
    Get { key: String },
    List { #[arg(long)] json: bool },
    Delete { key: String },
}

#[derive(Subcommand)]
enum ThemeCmd {
    Get { #[arg(long)] json: bool },
    /// Set a single theme token key=value (value parsed as JSON if valid, else string)
    Set { key: String, value: String, #[arg(long)] json: bool },
}

#[derive(Subcommand)]
enum MonitorCmd {
    List {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum SensorCmd {
    List {
        #[arg(long)]
        json: bool,
    },
    Read {
        topic: String,
        #[arg(long)]
        json: bool,
    },
    /// Override or clear a datasource topic on the live daemon
    Mock {
        topic: String,
        /// JSON payload (omit with --clear to restore live data)
        #[arg(long)]
        data: Option<String>,
        #[arg(long)]
        clear: bool,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum SourceCmd {
    /// Evaluate a custom `fs` or `http` datasource standalone
    Test {
        #[command(subcommand)]
        kind: SourceTestKind,
    },
}

#[derive(Subcommand)]
enum SourceTestKind {
    Fs {
        path: String,
        #[arg(long, default_value = "raw")]
        parser: String,
        #[arg(long, default_value = "fs-test")]
        topic: String,
        #[arg(long)]
        json: bool,
    },
    Http {
        url: String,
        #[arg(long, default_value = "GET")]
        method: String,
        #[arg(long)]
        parser: Option<String>,
        #[arg(long, default_value = "http-test")]
        topic: String,
        #[arg(long)]
        json: bool,
    },
    /// Inspect a Windows named shared-memory section (`OpenFileMappingW`)
    Shm {
        name: String,
        #[arg(long)]
        max_bytes: Option<usize>,
        #[arg(long, default_value = "shm-test")]
        topic: String,
        #[arg(long)]
        json: bool,
    },
    /// Run a structured `argv` command datasource (pass command after `--`)
    Command {
        #[arg(long, default_value = "raw")]
        parser: String,
        #[arg(long, default_value = "cmd-test")]
        topic: String,
        #[arg(long)]
        json: bool,
        #[arg(last = true, required = true)]
        argv: Vec<String>,
    },
    /// Probe a live WebSocket (`ws`/`wss`) or Server-Sent Events (`sse`) stream endpoint
    Stream {
        url: String,
        #[arg(long, default_value = "ws")]
        protocol: String,
        #[arg(long)]
        parser: Option<String>,
        #[arg(long, default_value_t = 2500)]
        timeout_ms: u64,
        #[arg(long, default_value = "stream-test")]
        topic: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum GroupCmd {
    List { #[arg(long)] json: bool },
    Show { group: String, #[arg(long)] json: bool },
    Hide { group: String, #[arg(long)] json: bool },
    Toggle { group: String, #[arg(long)] json: bool },
    Reload { group: String, #[arg(long)] json: bool },
}

#[derive(Subcommand)]
enum DataCmd {
    /// Push a JSON payload to a named topic on the live daemon (with optional TTL expiry)
    Push {
        topic: String,
        #[arg(long)]
        data: String,
        #[arg(long)]
        ttl_ms: Option<u64>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum AutostartCmd {
    Status { #[arg(long)] json: bool },
    Enable { #[arg(long)] json: bool },
    Disable { #[arg(long)] json: bool },
}

#[derive(Subcommand)]
enum DaemonCmd {
    /// Run the desktop daemon in the foreground
    Run {
        #[arg(long)]
        data_dir: Option<PathBuf>,
        #[arg(long)]
        no_tray: bool,
        #[arg(long)]
        no_restore: bool,
        #[arg(long, value_enum)]
        policy: Option<PolicyModeArg>,
        /// Optional loopback HTTP webhook bind address (e.g. 127.0.0.1:7788)
        #[arg(long)]
        webhook: Option<SocketAddr>,
        /// Bearer token required for POST /push/<topic> when --webhook is set
        #[arg(long)]
        webhook_token: Option<String>,
        /// Loopback HTTP Widget Showcase bind address (defaults to 127.0.0.1:7780)
        #[arg(long)]
        showcase: Option<SocketAddr>,
        /// Disable the built-in loopback HTTP Widget Showcase server
        #[arg(long)]
        no_showcase: bool,
    },
    /// Launch the desktop daemon in the background and wait until its Named Pipe is ready
    Start {
        #[arg(long)]
        data_dir: Option<PathBuf>,
        #[arg(long)]
        no_tray: bool,
        #[arg(long, value_enum)]
        policy: Option<PolicyModeArg>,
        /// Optional loopback HTTP webhook bind address (e.g. 127.0.0.1:7788)
        #[arg(long)]
        webhook: Option<SocketAddr>,
        /// Bearer token required for POST /push/<topic> when --webhook is set
        #[arg(long)]
        webhook_token: Option<String>,
        /// Loopback HTTP Widget Showcase bind address (defaults to 127.0.0.1:7780)
        #[arg(long)]
        showcase: Option<SocketAddr>,
        /// Disable the built-in loopback HTTP Widget Showcase server
        #[arg(long)]
        no_showcase: bool,
        #[arg(long)]
        json: bool,
    },
    /// Manage per-user Windows login auto-start (`HKCU\...\Run\LightItUp`)
    Autostart {
        #[command(subcommand)]
        cmd: AutostartCmd,
    },
    /// Query live daemon status, PID, RAM usage, and active widget count
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Gracefully shut down the running daemon
    Stop {
        #[arg(long)]
        json: bool,
    },
    /// Toggle or set global drag Edit Mode on live desktop widgets
    EditMode {
        #[arg(long)]
        enabled: Option<bool>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum WidgetCmd {
    /// Headless render a widget bundle to PNG (and optional layout tree JSON)
    Preview {
        dir: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        tree: Option<PathBuf>,
        /// Override a datasource payload: --mock system.cpu='{"usage":99}'
        #[arg(long = "mock")]
        mocks: Vec<String>,
        /// Composite the real Windows desktop wallpaper behind the rendered widget
        #[arg(long)]
        wallpaper: bool,
        /// Number of frames to render and stitch into a horizontal filmstrip PNG (1..=32)
        #[arg(long, default_value_t = 1)]
        frames: u32,
        /// Time step in seconds between filmstrip frames when `--frames > 1`
        #[arg(long, default_value_t = 0.25)]
        dt: f32,
        #[arg(long)]
        json: bool,
    },
    /// Load or hot-update a widget bundle onto the live desktop daemon
    Upsert {
        dir: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Stage a widget bundle onto the daemon in hidden state for pre-promotion inspection
    Stage {
        dir: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Promote a previously staged widget onto the live Windows desktop
    Promote {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// List active widgets running on the live daemon
    List {
        #[arg(long)]
        json: bool,
    },
    /// Move, re-anchor, or update window properties of a live widget
    Move {
        id: String,
        #[arg(long)]
        x: Option<i32>,
        #[arg(long)]
        y: Option<i32>,
        #[arg(long)]
        monitor: Option<String>,
        #[arg(long, value_enum)]
        anchor: Option<AnchorArg>,
        #[arg(long, value_enum)]
        layer: Option<LayerArg>,
        #[arg(long, value_enum)]
        click_through: Option<ClickThroughArg>,
        #[arg(long, value_enum)]
        backdrop: Option<BackdropArg>,
        #[arg(long)]
        json: bool,
    },
    /// Force reload a live widget from disk
    Reload {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Roll back a live widget to its previous (or specified) revision snapshot
    Rollback {
        id: String,
        #[arg(long)]
        rev: Option<u64>,
        #[arg(long)]
        json: bool,
    },
    /// Inspect live bounds, layout tree, errors, and optionally capture a PNG screenshot
    Inspect {
        id: String,
        #[arg(long)]
        screenshot: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Close and remove a widget from the live desktop daemon
    Remove {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Package a widget bundle directory into a portable `.liup` archive
    Export {
        dir: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Extract a `.liup` archive safely into a destination directory
    Import {
        file: PathBuf,
        #[arg(long)]
        out_dir: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Invoke a declared custom action (`builtin`, `fs`, `http`, `command`, `emit`) on a live widget
    Action {
        id: String,
        action: String,
        #[arg(long, default_value = "{}")]
        args: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Copy, Clone, ValueEnum)]
enum AnchorArg {
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl From<AnchorArg> for Anchor {
    fn from(v: AnchorArg) -> Self {
        match v {
            AnchorArg::TopLeft => Anchor::TopLeft,
            AnchorArg::Top => Anchor::Top,
            AnchorArg::TopRight => Anchor::TopRight,
            AnchorArg::Left => Anchor::Left,
            AnchorArg::Center => Anchor::Center,
            AnchorArg::Right => Anchor::Right,
            AnchorArg::BottomLeft => Anchor::BottomLeft,
            AnchorArg::Bottom => Anchor::Bottom,
            AnchorArg::BottomRight => Anchor::BottomRight,
        }
    }
}

#[derive(Copy, Clone, ValueEnum)]
enum LayerArg {
    Desktop,
    Normal,
    Topmost,
    StayTopmost,
}

impl From<LayerArg> for WindowLayer {
    fn from(v: LayerArg) -> Self {
        match v {
            LayerArg::Desktop => WindowLayer::Desktop,
            LayerArg::Normal => WindowLayer::Normal,
            LayerArg::Topmost => WindowLayer::Topmost,
            LayerArg::StayTopmost => WindowLayer::StayTopmost,
        }
    }
}

#[derive(Copy, Clone, ValueEnum)]
enum ClickThroughArg {
    Never,
    Always,
    Transparent,
}

impl From<ClickThroughArg> for ClickThroughMode {
    fn from(v: ClickThroughArg) -> Self {
        match v {
            ClickThroughArg::Never => ClickThroughMode::Never,
            ClickThroughArg::Always => ClickThroughMode::Always,
            ClickThroughArg::Transparent => ClickThroughMode::Transparent,
        }
    }
}

#[derive(Copy, Clone, ValueEnum)]
enum BackdropArg {
    None,
    Acrylic,
    Mica,
    Frosted,
}

impl From<BackdropArg> for BackdropMode {
    fn from(v: BackdropArg) -> Self {
        match v {
            BackdropArg::None => BackdropMode::None,
            BackdropArg::Acrylic => BackdropMode::Acrylic,
            BackdropArg::Mica => BackdropMode::Mica,
            BackdropArg::Frosted => BackdropMode::Frosted,
        }
    }
}

#[derive(Subcommand)]
enum SdkCmd {
    /// Print the complete authoring guide (`widget.toml` schema, 2D/3D/WGSL contracts, diagnostics)
    Guide,
    /// Print `widget.d.ts` (JSX elements, StyleProps, 2D/3D canvas API, and all 15 sensor payloads)
    Widget,
    /// Print `codemode.d.ts` (`engine.*` sandbox API)
    Codemode,
    /// Print exact JSON argument schemas for all 16 built-in `[[actions]]` ops
    Actions,
    /// Print guide.md + widget.d.ts + codemode.d.ts + builtin action schemas in one output
    All,
    /// Legacy alias: print SDK docs by --kind (widget | codemode | guide | actions | all)
    Types {
        #[arg(long, value_enum, default_value_t = SdkKind::Widget)]
        kind: SdkKind,
    },
}

#[derive(Copy, Clone, ValueEnum)]
enum SdkKind {
    Widget,
    Codemode,
    Guide,
    Actions,
    All,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PreviewReport {
    widget_id: String,
    png_path: String,
    tree_path: Option<String>,
    width: u32,
    height: u32,
    js_eval_ms: f64,
    render_ms: f64,
    js_memory_bytes: usize,
    clipped_nodes: Vec<String>,
    zero_sized_nodes: Vec<String>,
    warnings: Vec<String>,
    diagnostics: Vec<lightitup_protocol::Diagnostic>,
    stats3d: Option<lightitup_protocol::Render3dStats>,
    console_logs: Vec<String>,
}

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let pipe = cli.pipe;

    match cli.command {
        Commands::Doctor { json } => {
            let gpu = D2dHeadlessRenderer::probe_gpu();
            let gpu3d = probe_3d_gpu();
            let report = build_doctor_report(gpu)?;
            let webview2 = detect_webview2_runtime();
            if json {
                let mut val = serde_json::to_value(&report)?;
                if let Some(obj) = val.as_object_mut() {
                    obj.insert("gpu3d".into(), serde_json::to_value(&gpu3d)?);
                    obj.insert("webview2".into(), serde_json::to_value(&webview2)?);
                }
                println!("{}", serde_json::to_string_pretty(&val)?);
            } else {
                println!(
                    "Platform: {}\nDesktop Host: {:?} ({}) hwnd={} def_view={}\nMonitors: {}\nGPU 2D: {} ({}, {})\nGPU 3D (wgpu): available={} backend={} adapter={}\nWebView2: available={} version={} loader_dll={}",
                    report.platform,
                    report.desktop_host.kind,
                    report.desktop_host.class_name,
                    report.desktop_host.host_hwnd,
                    report.desktop_host.def_view_hwnd,
                    report.monitors.len(),
                    report.gpu.ready,
                    report.gpu.driver_kind,
                    report.gpu.adapter_name.as_deref().unwrap_or("unknown"),
                    gpu3d.available,
                    gpu3d.backend,
                    gpu3d.adapter_name.as_deref().unwrap_or("none"),
                    webview2.available,
                    webview2.runtime_version.as_deref().unwrap_or("none"),
                    webview2.loader_dll_found,
                );
            }
        }
        Commands::Monitor { cmd } => match cmd {
            MonitorCmd::List { json } => {
                let monitors = list_monitors()?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&monitors)?);
                } else {
                    for m in monitors {
                        println!(
                            "[{}] {} {}x{} @ ({},{}) scale={:.2}x primary={}",
                            m.index,
                            m.name,
                            m.bounds.width,
                            m.bounds.height,
                            m.bounds.x,
                            m.bounds.y,
                            m.scale_factor,
                            m.is_primary
                        );
                    }
                }
            }
        },
        Commands::Sensor { cmd } => match cmd {
            SensorCmd::List { json } => {
                let topics = list_builtin_topics();
                if json {
                    println!("{}", serde_json::to_string_pretty(&topics)?);
                } else {
                    for t in topics {
                        println!("{:<18} {}", t.topic, t.description);
                    }
                }
            }
            SensorCmd::Read { topic, json } => {
                let mut collector = BuiltinCollector::new();
                let env = collector.read(&topic);
                if json {
                    println!("{}", serde_json::to_string_pretty(&env)?);
                } else {
                    println!("{} [{:?}] -> {}", env.topic, env.status, env.data);
                }
            }
            SensorCmd::Mock {
                topic,
                data,
                clear,
                json,
            } => {
                let payload = if clear {
                    None
                } else if let Some(raw) = data {
                    Some(serde_json::from_str::<Value>(&raw)?)
                } else {
                    return Err("provide --data '<json>' or --clear".into());
                };
                let client = PipeClient::new(&pipe);
                let res = client.call_blocking(
                    "sensor.mock",
                    serde_json::to_value(SensorMockParams {
                        topic,
                        data: payload,
                    })?,
                )?;
                print_value(&res, json)?;
            }
        },
        Commands::Source { cmd } => match cmd {
            SourceCmd::Test { kind } => match kind {
                SourceTestKind::Fs {
                    path,
                    parser,
                    topic,
                    json,
                } => {
                    let env = read_fs_source(&topic, &path, &parser, None);
                    if json {
                        println!("{}", serde_json::to_string_pretty(&env)?);
                    } else {
                        println!(
                            "{} [{:?}] ({}ms) -> {}",
                            env.topic, env.status, env.latency_ms, env.data
                        );
                    }
                }
                SourceTestKind::Http {
                    url,
                    method,
                    parser,
                    topic,
                    json,
                } => {
                    let env = fetch_http_source(
                        &topic,
                        &url,
                        &method,
                        &BTreeMap::new(),
                        parser.as_deref(),
                    );
                    if json {
                        println!("{}", serde_json::to_string_pretty(&env)?);
                    } else {
                        println!(
                            "{} [{:?}] ({}ms) -> {}",
                            env.topic, env.status, env.latency_ms, env.data
                        );
                    }
                }
                SourceTestKind::Shm {
                    name,
                    max_bytes,
                    topic,
                    json,
                } => {
                    let env = read_shm_source(&topic, &name, max_bytes);
                    if json {
                        println!("{}", serde_json::to_string_pretty(&env)?);
                    } else {
                        println!(
                            "{} [{:?}] ({}ms) -> {}",
                            env.topic, env.status, env.latency_ms, env.data
                        );
                    }
                }
                SourceTestKind::Command {
                    parser,
                    topic,
                    json,
                    argv,
                } => {
                    let env = run_command_source(&topic, &argv, &parser, None, 4000);
                    if json {
                        println!("{}", serde_json::to_string_pretty(&env)?);
                    } else {
                        println!(
                            "{} [{:?}] ({}ms) -> {}",
                            env.topic, env.status, env.latency_ms, env.data
                        );
                    }
                }
                SourceTestKind::Stream {
                    url,
                    protocol,
                    parser,
                    timeout_ms,
                    topic,
                    json,
                } => {
                    let env = test_stream_source(
                        &topic,
                        &url,
                        &protocol,
                        parser.as_deref(),
                        timeout_ms,
                        None,
                    );
                    if json {
                        println!("{}", serde_json::to_string_pretty(&env)?);
                    } else {
                        println!(
                            "{} [{:?}] ({}ms) -> {}",
                            env.topic, env.status, env.latency_ms, env.data
                        );
                    }
                }
            },
        },
        Commands::Group { cmd } => match cmd {
            GroupCmd::List { json } => {
                let res = PipeClient::new(&pipe).call_blocking("group.list", json!({}))?;
                print_value(&res, json)?;
            }
            GroupCmd::Show { group, json } => {
                let res = PipeClient::new(&pipe)
                    .call_blocking("group.show", json!({ "group": group }))?;
                print_value(&res, json)?;
            }
            GroupCmd::Hide { group, json } => {
                let res = PipeClient::new(&pipe)
                    .call_blocking("group.hide", json!({ "group": group }))?;
                print_value(&res, json)?;
            }
            GroupCmd::Toggle { group, json } => {
                let res = PipeClient::new(&pipe)
                    .call_blocking("group.toggle", json!({ "group": group }))?;
                print_value(&res, json)?;
            }
            GroupCmd::Reload { group, json } => {
                let res = PipeClient::new(&pipe)
                    .call_blocking("group.reload", json!({ "group": group }))?;
                print_value(&res, json)?;
            }
        },
        Commands::Data { cmd } => match cmd {
            DataCmd::Push {
                topic,
                data,
                ttl_ms,
                json,
            } => {
                let parsed: Value = serde_json::from_str(&data)?;
                let client = PipeClient::new(&pipe);
                let res = client.call_blocking(
                    "data.push",
                    json!({ "topic": topic, "data": parsed, "ttlMs": ttl_ms }),
                )?;
                print_value(&res, json)?;
            }
        },
        Commands::Daemon { cmd } => match cmd {
            DaemonCmd::Run {
                data_dir,
                no_tray,
                no_restore,
                policy,
                webhook,
                webhook_token,
                showcase,
                no_showcase,
            } => {
                if webhook.is_some() && webhook_token.is_none() {
                    return Err("--webhook-token is required when --webhook is enabled".into());
                }
                let showcase_addr = if no_showcase {
                    None
                } else {
                    Some(
                        showcase
                            .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 7780))),
                    )
                };
                let _ = tracing_subscriber::fmt()
                    .with_env_filter(
                        tracing_subscriber::EnvFilter::try_from_default_env()
                            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
                    )
                    .try_init();
                let cfg = DaemonConfig {
                    pipe_name: pipe,
                    data_dir: data_dir.unwrap_or_else(default_data_dir),
                    enable_tray: !no_tray,
                    restore_state: !no_restore,
                    enforce_single_instance: true,
                    policy_mode: policy.map(Into::into),
                    interactive_prompts: true,
                    webhook_addr: webhook,
                    webhook_token,
                    showcase_addr,
                };
                let rt = tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()?;
                rt.block_on(run_daemon(cfg))?;
            }
            DaemonCmd::Start {
                data_dir,
                no_tray,
                policy,
                webhook,
                webhook_token,
                showcase,
                no_showcase,
                json,
            } => {
                if webhook.is_some() && webhook_token.is_none() {
                    return Err("--webhook-token is required when --webhook is enabled".into());
                }
                let client = PipeClient::new(&pipe);
                if let Ok(status) = client.call_blocking("daemon.status", json!({})) {
                    print_value(&status, json)?;
                    return Ok(());
                }
                let exe = std::env::current_exe()?;
                let mut cmd = Command::new(exe);
                cmd.arg("--pipe").arg(&pipe).arg("daemon").arg("run");
                if let Some(dir) = data_dir {
                    cmd.arg("--data-dir").arg(dir);
                }
                if no_tray {
                    cmd.arg("--no-tray");
                }
                if let Some(pol) = policy {
                    let s = match pol {
                        PolicyModeArg::Balanced => "balanced",
                        PolicyModeArg::Strict => "strict",
                        PolicyModeArg::Dev => "dev",
                    };
                    cmd.arg("--policy").arg(s);
                }
                if let Some(addr) = webhook {
                    cmd.arg("--webhook").arg(addr.to_string());
                }
                if let Some(tok) = webhook_token {
                    cmd.arg("--webhook-token").arg(tok);
                }
                if no_showcase {
                    cmd.arg("--no-showcase");
                } else if let Some(addr) = showcase {
                    cmd.arg("--showcase").arg(addr.to_string());
                }
                cmd.stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                let _child = cmd.spawn()?;

                for _ in 0..40 {
                    if let Ok(status) = client.call_blocking("daemon.status", json!({})) {
                        print_value(&status, json)?;
                        return Ok(());
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                return Err("timed out waiting for LightItUp daemon Named Pipe".into());
            }
            DaemonCmd::Autostart { cmd } => match cmd {
                AutostartCmd::Status { json } => {
                    let cmd_str = get_autostart_status()?;
                    let val = json!({
                        "enabled": cmd_str.is_some(),
                        "command": cmd_str,
                    });
                    print_value(&val, json)?;
                }
                AutostartCmd::Enable { json } => {
                    let exe = std::env::current_exe()?;
                    let cmd_str = enable_autostart(&exe)?;
                    let val = json!({ "enabled": true, "command": cmd_str });
                    print_value(&val, json)?;
                }
                AutostartCmd::Disable { json } => {
                    let removed = disable_autostart()?;
                    let val = json!({ "enabled": false, "removed": removed });
                    print_value(&val, json)?;
                }
            },
            DaemonCmd::Status { json } => {
                let client = PipeClient::new(&pipe);
                match client.call_blocking("daemon.status", json!({})) {
                    Ok(val) => print_value(&val, json)?,
                    Err(_) => {
                        let offline = json!({
                            "running": false,
                            "pipeName": pipe,
                        });
                        print_value(&offline, json)?;
                    }
                }
            }
            DaemonCmd::Stop { json } => {
                let client = PipeClient::new(&pipe);
                let res = client.call_blocking("daemon.stop", json!({}))?;
                print_value(&res, json)?;
            }
            DaemonCmd::EditMode { enabled, json } => {
                let client = PipeClient::new(&pipe);
                let params = match enabled {
                    Some(v) => json!({ "enabled": v }),
                    None => json!({}),
                };
                let res = client.call_blocking("daemon.edit_mode", params)?;
                print_value(&res, json)?;
            }
        },
        Commands::Widget { cmd } => match cmd {
            WidgetCmd::Preview {
                dir,
                out,
                tree: tree_file,
                mocks,
                wallpaper,
                frames,
                dt,
                json,
            } => {
                let manifest_path = dir.join("widget.toml");
                let manifest_str = fs::read_to_string(&manifest_path).map_err(|e| {
                    format!(
                        "Missing or unreadable widget manifest at '{}' ({e}). Every widget bundle needs a `widget.toml` file (run `lightitup sdk guide` for the schema).",
                        manifest_path.display()
                    )
                })?;
                let manifest = WidgetManifest::from_toml_str(&manifest_str).map_err(|e| {
                    format!(
                        "Invalid widget manifest '{}': {e} (run `lightitup sdk guide` for the widget.toml schema).",
                        manifest_path.display()
                    )
                })?;

                let entry_path = dir.join(&manifest.entry);
                let source_code = fs::read_to_string(&entry_path).map_err(|e| {
                    format!(
                        "Missing widget entry file '{}' declared as `entry = \"{}\"` in '{}' ({e}).",
                        entry_path.display(),
                        manifest.entry,
                        manifest_path.display()
                    )
                })?;

                let mut bus = TopicBus::new();
                let mut collector = BuiltinCollector::new();

                for src in &manifest.sources {
                    bus.publish(evaluate_source_spec(src, &mut collector, Some(&dir)));
                }
                for perm_topic in &manifest.permissions.sources {
                    if bus.get_data(perm_topic).is_none() && is_builtin_topic(perm_topic) {
                        bus.publish(collector.read(perm_topic));
                    }
                }

                for raw_mock in mocks {
                    apply_cli_mock(&mut bus, &raw_mock)?;
                }

                let frame_count = frames.clamp(1, 32);
                let frame_dt = if dt.is_finite() && dt >= 0.0 { dt } else { 0.25 };
                let data_map = bus.snapshot_data_map();
                let renderer = D2dHeadlessRenderer::new()?;
                let wp_info = if wallpaper
                    && let Some(wp_path) = get_desktop_wallpaper_path()
                {
                    let monitors = list_monitors().unwrap_or_default();
                    let mon_bounds = select_monitor(&manifest.window.monitor, &monitors)
                        .map(|m| m.bounds.clone())
                        .unwrap_or(Rect {
                            x: 0,
                            y: 0,
                            width: 1920,
                            height: 1080,
                        });
                    Some((wp_path, monitors, mon_bounds))
                } else {
                    None
                };

                let mut all_diagnostics = Vec::new();
                let mut total_js_eval_ms = 0.0;
                let mut total_render_ms = 0.0;
                let mut js_memory_bytes = 0usize;
                let mut console_logs = Vec::new();
                let mut last_layout = None;
                let mut last_stats3d = None;
                let mut frame_rgba: Vec<Vec<u8>> = Vec::new();
                let mut frame_dims = (1u32, 1u32);
                let mut single_png = Vec::new();

                for frame_idx in 0..frame_count {
                    let t = frame_idx as f32 * frame_dt;
                    let eval_start = Instant::now();
                    let (mut tree, js_eval_ms, mem, logs) = match manifest.runtime {
                        RuntimeKind::Js => {
                            let cfg = JsRenderConfig {
                                entry_name: manifest.entry.clone(),
                                ..Default::default()
                            };
                            let js_out = if frame_count > 1 {
                                render_js_widget_with_frame(
                                    &source_code,
                                    &data_map,
                                    &json!({}),
                                    &json!({}),
                                    Some(Frame3dInfo {
                                        time: t,
                                        dt: frame_dt,
                                        index: frame_idx as u64,
                                    }),
                                    &cfg,
                                )?
                            } else {
                                render_js_widget(
                                    &source_code,
                                    &data_map,
                                    &json!({}),
                                    &json!({}),
                                    &cfg,
                                )?
                            };
                            (
                                js_out.tree,
                                js_out.eval_ms,
                                js_out.js_memory_bytes,
                                js_out.console_logs,
                            )
                        }
                        RuntimeKind::Declarative => {
                            let t_node = render_declarative_widget(
                                &source_code,
                                &manifest.entry,
                                &data_map,
                                &json!({}),
                                &json!({}),
                            )?;
                            (t_node, eval_start.elapsed().as_secs_f64() * 1000.0, 0, Vec::new())
                        }
                        RuntimeKind::Process => {
                            let t_node = render_process_widget(
                                &manifest.id,
                                &entry_path,
                                Some(&dir),
                                &data_map,
                                &json!({}),
                                Rect {
                                    x: 0,
                                    y: 0,
                                    width: manifest.window.width.ceil().max(1.0) as i32,
                                    height: manifest.window.height.ceil().max(1.0) as i32,
                                },
                                3000,
                            )?;
                            (t_node, eval_start.elapsed().as_secs_f64() * 1000.0, 0, Vec::new())
                        }
                        RuntimeKind::Webview => {
                            let probe = detect_webview2_runtime();
                            let t_node = WidgetNode {
                                kind: NodeKind::Box,
                                class_name: Some("p-4 rounded-xl bg-black/75 border border-white/15 flex flex-col gap-2".into()),
                                style: StyleProps {
                                    width: Some(ScalarOrPx::Px(manifest.window.width)),
                                    height: Some(ScalarOrPx::Px(manifest.window.height)),
                                    ..Default::default()
                                },
                                children: vec![WidgetNode {
                                    kind: NodeKind::Text,
                                    style: StyleProps {
                                        font_size: Some(13.0),
                                        color: Some("#ffffff".into()),
                                        ..Default::default()
                                    },
                                    text: Some(format!(
                                        "WebView2 ({}) loader={}",
                                        probe.runtime_version.as_deref().unwrap_or("unavailable"),
                                        probe.loader_dll_found
                                    )),
                                    ..Default::default()
                                }],
                                ..Default::default()
                            };
                            (t_node, eval_start.elapsed().as_secs_f64() * 1000.0, 0, Vec::new())
                        }
                    };
                    if frame_count > 1 {
                        advance_scene3d_time(&mut tree, t);
                    }
                    total_js_eval_ms += js_eval_ms;
                    js_memory_bytes = mem;
                    if frame_idx == 0 {
                        console_logs = logs;
                    }

                    let diags = resolve_widget_assets(&mut tree, Some(&dir));
                    if frame_idx == 0 {
                        all_diagnostics.extend(diags);
                    }
                    let render_start = Instant::now();
                    let layout = compute_layout(
                        &tree,
                        manifest.window.width,
                        manifest.window.height,
                        &renderer,
                    )?;
                    let w = layout.width.ceil().max(1.0) as u32;
                    let h = layout.height.ceil().max(1.0) as u32;
                    let png_bytes = if let Some((wp_path, monitors, mon_bounds)) = &wp_info {
                        let target_rect = resolve_widget_rect(
                            &manifest.window,
                            w as i32,
                            h as i32,
                            monitors,
                        );
                        renderer
                            .render_to_png_over_wallpaper(
                                &layout,
                                wp_path,
                                &target_rect,
                                mon_bounds,
                                true,
                            )
                            .unwrap_or_else(|_| renderer.render_to_png(&layout).unwrap_or_default())
                    } else {
                        renderer.render_to_png(&layout)?
                    };
                    total_render_ms += render_start.elapsed().as_secs_f64() * 1000.0;
                    if frame_idx == 0 {
                        all_diagnostics.extend(renderer.take_diagnostics());
                    } else {
                        let _ = renderer.take_diagnostics();
                    }
                    if let Some(s) = renderer.take_stats3d() {
                        last_stats3d = Some(s);
                    }
                    if frame_count == 1 {
                        frame_dims = (w, h);
                        single_png = png_bytes;
                    } else {
                        if frame_idx == 0 {
                            frame_dims = (w, h);
                        }
                        let mut dec = png::Decoder::new(std::io::Cursor::new(&png_bytes))
                            .read_info()?;
                        let mut buf = vec![0u8; dec.output_buffer_size().unwrap_or(0)];
                        dec.next_frame(&mut buf)?;
                        frame_rgba.push(buf);
                    }
                    last_layout = Some(layout);
                }

                let final_png = if frame_count == 1 {
                    single_png
                } else {
                    stitch_rgba_filmstrip(&frame_rgba, frame_dims.0, frame_dims.1)?
                };
                if let Some(parent) = out.parent()
                    && !parent.as_os_str().is_empty()
                {
                    fs::create_dir_all(parent)?;
                }
                fs::write(&out, &final_png)?;

                let layout = last_layout.expect("at least one preview frame rendered");
                let width = frame_dims.0 * frame_count;
                let height = frame_dims.1;
                let js_eval_ms = total_js_eval_ms / frame_count as f64;
                let render_ms = total_render_ms / frame_count as f64;
                let diagnostics = all_diagnostics;

                let tree_path_str = if let Some(tree_path) = &tree_file {
                    if let Some(parent) = tree_path.parent()
                        && !parent.as_os_str().is_empty()
                    {
                        fs::create_dir_all(parent)?;
                    }
                    fs::write(tree_path, serde_json::to_string_pretty(&layout.report)?)?;
                    Some(tree_path.display().to_string())
                } else {
                    None
                };

                let mut warnings = layout.report.warnings;
                if js_eval_ms > 40.0 {
                    warnings.push(format!(
                        "jsEvalMs ({js_eval_ms:.1} ms) is high — omit Geometry3D.normals so native Rust computes smooth normals, or use ctx.lathe/loft/tube/extrude"
                    ));
                }

                let report = PreviewReport {
                    widget_id: manifest.id,
                    png_path: out.display().to_string(),
                    tree_path: tree_path_str,
                    width,
                    height,
                    js_eval_ms,
                    render_ms,
                    js_memory_bytes,
                    clipped_nodes: layout.report.clipped_nodes,
                    zero_sized_nodes: layout.report.zero_sized_nodes,
                    warnings,
                    diagnostics,
                    stats3d: last_stats3d,
                    console_logs,
                };

                if json {
                    println!("{}", serde_json::to_string_pretty(&report)?);
                } else {
                    println!(
                        "Rendered `{}` ({}x{}) -> {} (js {:.2}ms, d2d {:.2}ms, mem {}B)",
                        report.widget_id,
                        report.width,
                        report.height,
                        report.png_path,
                        report.js_eval_ms,
                        report.render_ms,
                        report.js_memory_bytes
                    );
                }
            }
            WidgetCmd::Upsert { dir, json } => {
                let abs = fs::canonicalize(&dir).unwrap_or(dir);
                let client = PipeClient::new(&pipe);
                let res = client.call_blocking(
                    "widget.upsert",
                    json!({ "dir": abs.to_string_lossy() }),
                )?;
                print_value(&res, json)?;
            }
            WidgetCmd::Stage { dir, json } => {
                let abs = fs::canonicalize(&dir).unwrap_or(dir);
                let client = PipeClient::new(&pipe);
                let res = client.call_blocking(
                    "widget.stage",
                    json!({ "dir": abs.to_string_lossy() }),
                )?;
                print_value(&res, json)?;
            }
            WidgetCmd::Promote { id, json } => {
                let client = PipeClient::new(&pipe);
                let res = client.call_blocking("widget.promote", json!({ "id": id }))?;
                print_value(&res, json)?;
            }
            WidgetCmd::List { json } => {
                let client = PipeClient::new(&pipe);
                let res = client.call_blocking("widget.list", json!({}))?;
                print_value(&res, json)?;
            }
            WidgetCmd::Move {
                id,
                x,
                y,
                monitor,
                anchor,
                layer,
                click_through,
                backdrop,
                json,
            } => {
                let monitor_target = monitor.map(|m| {
                    if let Ok(idx) = m.parse::<usize>() {
                        MonitorTarget::Index(idx)
                    } else {
                        MonitorTarget::Name(m)
                    }
                });
                let params = WidgetMoveParams {
                    id,
                    x,
                    y,
                    monitor: monitor_target,
                    anchor: anchor.map(Into::into),
                    layer: layer.map(Into::into),
                    click_through: click_through.map(Into::into),
                    backdrop: backdrop.map(Into::into),
                };
                let client = PipeClient::new(&pipe);
                let res =
                    client.call_blocking("widget.move", serde_json::to_value(params)?)?;
                print_value(&res, json)?;
            }
            WidgetCmd::Reload { id, json } => {
                let client = PipeClient::new(&pipe);
                let res = client.call_blocking("widget.reload", json!({ "id": id }))?;
                print_value(&res, json)?;
            }
            WidgetCmd::Rollback { id, rev, json } => {
                let client = PipeClient::new(&pipe);
                let res = client.call_blocking(
                    "widget.rollback",
                    serde_json::to_value(WidgetRollbackParams { id, revision: rev })?,
                )?;
                print_value(&res, json)?;
            }
            WidgetCmd::Inspect {
                id,
                screenshot,
                json,
            } => {
                let client = PipeClient::new(&pipe);
                let res = client.call_blocking(
                    "widget.inspect",
                    serde_json::to_value(WidgetInspectParams {
                        id,
                        screenshot_path: screenshot.map(|p| p.to_string_lossy().into_owned()),
                    })?,
                )?;
                print_value(&res, json)?;
            }
            WidgetCmd::Remove { id, json } => {
                let client = PipeClient::new(&pipe);
                let res = client.call_blocking("widget.remove", json!({ "id": id }))?;
                print_value(&res, json)?;
            }
            WidgetCmd::Export { dir, out, json } => {
                let report = export_liup_bundle(&dir, &out)?;
                print_value(&serde_json::to_value(report)?, json)?;
            }
            WidgetCmd::Import {
                file,
                out_dir,
                json,
            } => {
                let report = import_liup_bundle(&file, &out_dir)?;
                print_value(&serde_json::to_value(report)?, json)?;
            }
            WidgetCmd::Action {
                id,
                action,
                args,
                json,
            } => {
                let parsed_args: Value = serde_json::from_str(&args)?;
                let res = PipeClient::new(&pipe).call_blocking(
                    "widget.action",
                    json!({ "id": id, "action": action, "args": parsed_args }),
                )?;
                print_value(&res, json)?;
            }
        },
        Commands::Sdk { cmd } => match cmd {
            None => {
                print!("{}", lightitup_agent::agent_guide_md());
                println!(
                    "\n---\nMore SDK docs: `lightitup sdk widget` (widget.d.ts) | `lightitup sdk actions` (builtin action arg schemas) | `lightitup sdk codemode` (codemode.d.ts) | `lightitup sdk all`"
                );
            }
            Some(SdkCmd::Guide) => print!("{}", lightitup_agent::agent_guide_md()),
            Some(SdkCmd::Widget) => print!("{}", lightitup_agent::widget_sdk_dts()),
            Some(SdkCmd::Codemode) => print!("{}", lightitup_agent::codemode_sdk_dts()),
            Some(SdkCmd::Actions) => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&lightitup_agent::builtin_action_schemas())?
                );
            }
            Some(SdkCmd::All) => {
                println!("{}", lightitup_agent::agent_guide_md());
                println!("\n// ===== widget.d.ts =====\n{}", lightitup_agent::widget_sdk_dts());
                println!("\n// ===== codemode.d.ts =====\n{}", lightitup_agent::codemode_sdk_dts());
                println!(
                    "\n// ===== builtin actions =====\n{}",
                    serde_json::to_string_pretty(&lightitup_agent::builtin_action_schemas())?
                );
            }
            Some(SdkCmd::Types { kind }) => match kind {
                SdkKind::Widget => print!("{}", lightitup_agent::widget_sdk_dts()),
                SdkKind::Codemode => print!("{}", lightitup_agent::codemode_sdk_dts()),
                SdkKind::Guide => print!("{}", lightitup_agent::agent_guide_md()),
                SdkKind::Actions => {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&lightitup_agent::builtin_action_schemas())?
                    );
                }
                SdkKind::All => {
                    println!("{}", lightitup_agent::agent_guide_md());
                    println!("\n// ===== widget.d.ts =====\n{}", lightitup_agent::widget_sdk_dts());
                    println!("\n// ===== codemode.d.ts =====\n{}", lightitup_agent::codemode_sdk_dts());
                    println!(
                        "\n// ===== builtin actions =====\n{}",
                        serde_json::to_string_pretty(&lightitup_agent::builtin_action_schemas())?
                    );
                }
            },
        },
        Commands::Mcp { http, token } => {
            let cfg = McpServerConfig { pipe_name: pipe };
            if let Some(addr) = http {
                let tok = token.ok_or("--token is required when running MCP over --http")?;
                let rt = tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()?;
                rt.block_on(serve_mcp_http(addr, tok, cfg))
                    .map_err(|e| format!("MCP HTTP error: {e}"))?;
            } else {
                serve_mcp_stdio(cfg)?;
            }
        }
        Commands::Exec {
            script,
            inline,
            json,
        } => {
            let code = if inline {
                script
            } else {
                fs::read_to_string(&script)?
            };
            let out = execute_codemode(
                &code,
                &CodemodeConfig {
                    pipe_name: pipe,
                    ..Default::default()
                },
            )
            .map_err(|e| format!("codemode error: {e}"))?;
            if json {
                println!("{}", serde_json::to_string_pretty(&out)?);
            } else {
                for l in &out.logs {
                    println!("{l}");
                }
                println!("{}", serde_json::to_string_pretty(&out.result)?);
            }
        }
        Commands::Secret { data_dir, cmd } => {
            let vault = SecretVault::in_dir(&data_dir.unwrap_or_else(default_data_dir));
            match cmd {
                SecretCmd::Set { key, value } => {
                    vault.set(&key, &value)?;
                    println!("Stored DPAPI secret `{key}`");
                }
                SecretCmd::Get { key } => match vault.get(&key)? {
                    Some(v) => println!("{v}"),
                    None => return Err(format!("secret `{key}` not found").into()),
                },
                SecretCmd::List { json } => {
                    let keys = vault.list_keys()?;
                    if json {
                        println!("{}", serde_json::to_string_pretty(&keys)?);
                    } else {
                        for k in keys {
                            println!("{k}");
                        }
                    }
                }
                SecretCmd::Delete { key } => {
                    let removed = vault.delete(&key)?;
                    println!("{}", json!({ "key": key, "removed": removed }));
                }
            }
        }
        Commands::Theme { cmd } => match cmd {
            ThemeCmd::Get { json } => {
                let res = PipeClient::new(&pipe).call_blocking("theme.get", json!({}))?;
                print_value(&res, json)?;
            }
            ThemeCmd::Set { key, value, json } => {
                let parsed = serde_json::from_str::<Value>(&value)
                    .unwrap_or_else(|_| Value::String(value));
                let mut map = serde_json::Map::new();
                map.insert(key, parsed);
                let res = PipeClient::new(&pipe).call_blocking("theme.set", Value::Object(map))?;
                print_value(&res, json)?;
            }
        },
        Commands::Policy { cmd } => match cmd {
            PolicyCmd::Get { json } => {
                let res = PipeClient::new(&pipe).call_blocking("policy.get", json!({}))?;
                print_value(&res, json)?;
            }
            PolicyCmd::Set { mode, json } => {
                let m: SecurityPolicyMode = mode.into();
                let res = PipeClient::new(&pipe)
                    .call_blocking("policy.set", json!({ "mode": m }))?;
                print_value(&res, json)?;
            }
            PolicyCmd::Approve {
                id,
                capability,
                json,
            } => {
                let res = PipeClient::new(&pipe).call_blocking(
                    "policy.approve",
                    json!({ "id": id, "capability": capability }),
                )?;
                print_value(&res, json)?;
            }
        },
        Commands::Desktop { cmd } => match cmd {
            DesktopCmd::Context { json } => {
                let ctx = build_desktop_context(&pipe);
                print_value(&ctx, json)?;
            }
        },
        Commands::Hotkey { cmd } => match cmd {
            HotkeyCmd::List { json } => {
                let res = PipeClient::new(&pipe).call_blocking("hotkey.list", json!({}))?;
                print_value(&res, json)?;
            }
            HotkeyCmd::Register {
                chord,
                command,
                json,
            } => {
                let res = PipeClient::new(&pipe).call_blocking(
                    "hotkey.register",
                    json!({ "chord": chord, "command": command }),
                )?;
                print_value(&res, json)?;
            }
            HotkeyCmd::Unregister { chord, json } => {
                let res = PipeClient::new(&pipe)
                    .call_blocking("hotkey.unregister", json!({ "chord": chord }))?;
                print_value(&res, json)?;
            }
        },
        Commands::Showcase { port, open, json } => {
            let client = PipeClient::new(&pipe);
            let status = match client.call_blocking("daemon.status", json!({})) {
                Ok(v) => v,
                Err(_) => {
                    let exe = std::env::current_exe()?;
                    let addr = SocketAddr::from(([127, 0, 0, 1], port.unwrap_or(7780)));
                    let mut cmd = Command::new(exe);
                    cmd.arg("--pipe")
                        .arg(&pipe)
                        .arg("daemon")
                        .arg("run")
                        .arg("--showcase")
                        .arg(addr.to_string())
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null());
                    let _child = cmd.spawn()?;
                    let mut found = None;
                    for _ in 0..40 {
                        if let Ok(st) = client.call_blocking("daemon.status", json!({})) {
                            found = Some(st);
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    found.ok_or("timed out waiting for daemon showcase server")?
                }
            };
            let url = status
                .get("showcaseUrl")
                .and_then(|v| v.as_str())
                .map(ToString::to_string)
                .ok_or("daemon is running with showcase disabled (`--no-showcase`)")?;
            if open {
                let _ = Command::new("cmd").args(["/C", "start", "", &url]).spawn();
            }
            if json {
                println!("{}", serde_json::to_string_pretty(&json!({ "showcaseUrl": url, "opened": open }))?);
            } else {
                println!("{url}");
            }
        }
    }

    Ok(())
}

fn read_text_strip_bom(file_path: &str) -> Result<String, String> {
    let bytes = fs::read(file_path)
        .map_err(|e| format!("failed to read --mock file '{file_path}': {e}"))?;
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16(&units)
            .map_err(|e| format!("invalid UTF-16LE in --mock file '{file_path}': {e}"));
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16(&units)
            .map_err(|e| format!("invalid UTF-16BE in --mock file '{file_path}': {e}"));
    }
    let slice = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    let text = std::str::from_utf8(slice)
        .map_err(|e| format!("invalid UTF-8 in --mock file '{file_path}': {e}"))?;
    Ok(text.trim_start_matches('\u{feff}').to_string())
}

fn apply_cli_mock(bus: &mut TopicBus, raw_mock: &str) -> Result<(), Box<dyn std::error::Error>> {
    let trimmed = raw_mock.trim();
    if let Some(file_path) = trimmed.strip_prefix('@') {
        let content = read_text_strip_bom(file_path)?;
        let val: Value = serde_json::from_str(&content)
            .map_err(|e| format!("invalid JSON in --mock file '{file_path}': {e}"))?;
        let obj = val
            .as_object()
            .ok_or_else(|| format!("--mock @{file_path} must contain a JSON object mapping topic -> payload"))?;
        for (topic, payload) in obj {
            bus.set_mock(topic.trim(), payload.clone());
        }
        return Ok(());
    }
    let (topic, val_str) = trimmed
        .split_once('=')
        .ok_or("invalid --mock format: expected `topic={...}`, `topic=@payload.json`, or `@mocks.json`")?;
    let val_str = val_str.trim();
    let val: Value = if let Some(file_path) = val_str.strip_prefix('@') {
        let content = read_text_strip_bom(file_path)?;
        serde_json::from_str(&content)
            .map_err(|e| format!("invalid JSON in --mock payload file '{file_path}': {e}"))?
    } else {
        serde_json::from_str(val_str).map_err(|e| {
            format!(
                "invalid JSON in --mock for topic '{}': {e} (tip: on PowerShell use `--mock @mocks.json` or `--mock {}=@payload.json` to avoid shell quoting issues)",
                topic.trim(),
                topic.trim()
            )
        })?
    };
    bus.set_mock(topic.trim(), val);
    Ok(())
}

fn advance_scene3d_time(node: &mut WidgetNode, t: f32) {
    if let Some(scene) = node.scene3d.as_mut() {
        if scene.time.is_none() {
            scene.time = Some(t);
        }
        if let Some(sh) = scene.shader.as_mut()
            && sh.time == 0.0
        {
            sh.time = t;
        }
    }
    for child in &mut node.children {
        advance_scene3d_time(child, t);
    }
}

fn stitch_rgba_filmstrip(
    frames: &[Vec<u8>],
    frame_w: u32,
    frame_h: u32,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let w = frame_w.max(1) as usize;
    let h = frame_h.max(1) as usize;
    let count = frames.len().max(1);
    let total_w = w * count;
    let mut strip = vec![0u8; total_w * h * 4];
    for (fi, frame) in frames.iter().enumerate() {
        for y in 0..h {
            let src_start = y * w * 4;
            let src_end = (y + 1) * w * 4;
            if src_end > frame.len() {
                break;
            }
            let dst_start = (y * total_w + fi * w) * 4;
            strip[dst_start..dst_start + w * 4].copy_from_slice(&frame[src_start..src_end]);
        }
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, total_w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header()?;
        writer.write_image_data(&strip)?;
    }
    Ok(out)
}

fn print_value(val: &Value, json_flag: bool) -> Result<(), Box<dyn std::error::Error>> {
    if json_flag {
        println!("{}", serde_json::to_string_pretty(val)?);
    } else {
        println!("{}", serde_json::to_string_pretty(val)?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_cli_mock_supports_inline_file_and_topic_file() {
        let dir = std::env::temp_dir().join(format!("lightitup_mock_test_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let all_path = dir.join("mocks.json");
        let cpu_path = dir.join("cpu.json");
        fs::write(
            &all_path,
            "\u{feff}{\"system.time\":{\"timeHm\":\"08:30\"},\"system.memory\":{\"usagePercent\":42}}",
        )
        .unwrap();
        let utf16_json = r#"{"usage":77}"#;
        let mut utf16_bytes = vec![0xFFu8, 0xFEu8];
        for u in utf16_json.encode_utf16() {
            utf16_bytes.extend_from_slice(&u.to_le_bytes());
        }
        fs::write(&cpu_path, utf16_bytes).unwrap();

        let mut bus = TopicBus::new();
        apply_cli_mock(&mut bus, &format!("@{}", all_path.display())).unwrap();
        apply_cli_mock(&mut bus, &format!("system.cpu=@{}", cpu_path.display())).unwrap();
        apply_cli_mock(&mut bus, r#"audio.volume={"volume":65,"muted":false}"#).unwrap();

        let snap = bus.snapshot_data_map();
        assert_eq!(snap["system.time"]["timeHm"], "08:30");
        assert_eq!(snap["system.memory"]["usagePercent"], 42);
        assert_eq!(snap["system.cpu"]["usage"], 77);
        assert_eq!(snap["audio.volume"]["volume"], 65);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stitch_rgba_filmstrip_places_frames_side_by_side() {
        let f0 = vec![255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255];
        let f1 = vec![0, 255, 0, 255, 0, 255, 0, 255, 0, 255, 0, 255, 0, 255, 0, 255];
        let strip_png = stitch_rgba_filmstrip(&[f0, f1], 2, 2).expect("stitch filmstrip");
        let mut dec = png::Decoder::new(std::io::Cursor::new(&strip_png))
            .read_info()
            .unwrap();
        let info = dec.info();
        assert_eq!((info.width, info.height), (4, 2));
        let mut buf = vec![0u8; dec.output_buffer_size().unwrap()];
        dec.next_frame(&mut buf).unwrap();
        // Left half red, right half green
        assert_eq!(&buf[0..4], &[255, 0, 0, 255]);
        assert_eq!(&buf[8..12], &[0, 255, 0, 255]);
    }
}
