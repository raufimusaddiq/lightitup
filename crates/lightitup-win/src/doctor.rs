use lightitup_protocol::{DesktopHostInfo, DoctorReport, GpuCheckReport, MonitorInfo};

use crate::{WinError, discover_desktop_icons_host, list_monitors};

/// Probes active monitors and the Windows desktop icons host (`Progman` vs `WorkerW`).
pub fn probe_windows_env() -> Result<(Vec<MonitorInfo>, DesktopHostInfo), WinError> {
    let monitors = list_monitors()?;
    let desktop_host = discover_desktop_icons_host();
    Ok((monitors, desktop_host))
}

/// Builds a full `DoctorReport` combining Windows shell/display discovery with GPU readiness.
pub fn build_doctor_report(gpu: GpuCheckReport) -> Result<DoctorReport, WinError> {
    let (monitors, desktop_host) = probe_windows_env()?;
    Ok(DoctorReport {
        platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        desktop_host,
        monitors,
        gpu,
    })
}
