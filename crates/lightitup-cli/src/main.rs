use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use clap::{Parser, Subcommand, ValueEnum};
use lightitup_protocol::{SourceSpec, WidgetManifest};
use lightitup_render::{D2dHeadlessRenderer, compute_layout};
use lightitup_runtime::{JsRenderConfig, render_js_widget};
use lightitup_sources::{BuiltinCollector, TopicBus, list_builtin_topics};
use lightitup_win::{build_doctor_report, list_monitors};
use serde::Serialize;
use serde_json::Value;

#[derive(Parser)]
#[command(name = "lightitup", version, about = "LightItUp native Windows desktop widget engine")]
struct Cli {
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
    /// Inspect and read built-in OS telemetry datasources
    Sensor {
        #[command(subcommand)]
        cmd: SensorCmd,
    },
    /// Preview, inspect, and manage widget bundles
    Widget {
        #[command(subcommand)]
        cmd: WidgetCmd,
    },
    /// Print agent SDK type definitions and authoring guide
    Sdk {
        #[command(subcommand)]
        cmd: SdkCmd,
    },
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
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum SdkCmd {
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

    match cli.command {
        Commands::Doctor { json } => {
            let gpu = D2dHeadlessRenderer::probe_gpu();
            let report = build_doctor_report(gpu)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!(
                    "Platform: {}\nDesktop Host: {:?} ({}) hwnd={} def_view={}\nMonitors: {}\nGPU Ready: {} ({}, {})",
                    report.platform,
                    report.desktop_host.kind,
                    report.desktop_host.class_name,
                    report.desktop_host.host_hwnd,
                    report.desktop_host.def_view_hwnd,
                    report.monitors.len(),
                    report.gpu.ready,
                    report.gpu.driver_kind,
                    report.gpu.adapter_name.as_deref().unwrap_or("unknown")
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
        },
        Commands::Widget { cmd } => match cmd {
            WidgetCmd::Preview {
                dir,
                out,
                tree,
                mocks,
                json,
            } => {
                let manifest_path = dir.join("widget.toml");
                let manifest_str = fs::read_to_string(&manifest_path)?;
                let manifest = WidgetManifest::from_toml_str(&manifest_str)?;

                let entry_path = dir.join(&manifest.entry);
                let source_code = fs::read_to_string(&entry_path)?;

                let mut bus = TopicBus::new();
                let mut collector = BuiltinCollector::new();

                for src in &manifest.sources {
                    if let SourceSpec::Builtin { topic, .. } = src {
                        bus.publish(collector.read(topic));
                    }
                }
                for perm_topic in &manifest.permissions.sources {
                    if bus.get_data(perm_topic).is_none() && perm_topic.starts_with("system.") {
                        bus.publish(collector.read(perm_topic));
                    }
                }

                for raw_mock in mocks {
                    let (topic, val_str) = raw_mock
                        .split_once('=')
                        .ok_or("invalid --mock format, expected topic=json")?;
                    let val: Value = serde_json::from_str(val_str)?;
                    bus.set_mock(topic.trim(), val);
                }

                let js_out = render_js_widget(
                    &source_code,
                    &bus.snapshot_data_map(),
                    &serde_json::json!({}),
                    &serde_json::json!({}),
                    &JsRenderConfig {
                        entry_name: manifest.entry.clone(),
                        ..Default::default()
                    },
                )?;

                let render_start = Instant::now();
                let renderer = D2dHeadlessRenderer::new()?;
                let layout = compute_layout(
                    &js_out.tree,
                    manifest.window.width,
                    manifest.window.height,
                    &renderer,
                )?;
                let width = layout.width.ceil().max(1.0) as u32;
                let height = layout.height.ceil().max(1.0) as u32;
                let png_bytes = renderer.render_to_png(&layout)?;
                let render_ms = render_start.elapsed().as_secs_f64() * 1000.0;

                if let Some(parent) = out.parent()
                    && !parent.as_os_str().is_empty()
                {
                    fs::create_dir_all(parent)?;
                }
                fs::write(&out, &png_bytes)?;

                let tree_path_str = if let Some(tree_path) = &tree {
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

                let report = PreviewReport {
                    widget_id: manifest.id,
                    png_path: out.display().to_string(),
                    tree_path: tree_path_str,
                    width,
                    height,
                    js_eval_ms: js_out.eval_ms,
                    render_ms,
                    js_memory_bytes: js_out.js_memory_bytes,
                    clipped_nodes: layout.report.clipped_nodes,
                    zero_sized_nodes: layout.report.zero_sized_nodes,
                    warnings: layout.report.warnings,
                    console_logs: js_out.console_logs,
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
        },
        Commands::Sdk { cmd } => match cmd {
            SdkCmd::Types { kind } => match kind {
                SdkKind::Widget => print!("{}", lightitup_agent::widget_sdk_dts()),
                SdkKind::Codemode => print!("{}", lightitup_agent::codemode_sdk_dts()),
                SdkKind::Guide => print!("{}", lightitup_agent::agent_guide_md()),
            },
        },
    }

    Ok(())
}
