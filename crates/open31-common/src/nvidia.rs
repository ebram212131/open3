//! NVIDIA PRIME render offload support ("Run with NVIDIA GPU").
//!
//! Linux-integration feature, not a Windows 3.1 behaviour: the three
//! environment variables are exactly what the distro `prime-run` wrapper
//! sets. The menu entry is only shown when `nvidia-smi` exists in $PATH
//! (project-owner requirement); the detection result is cached for the
//! process lifetime.

use std::sync::OnceLock;

static NVIDIA_AVAILABLE: OnceLock<bool> = OnceLock::new();

/// `true` when `nvidia-smi` exists in `$PATH`.
pub fn available() -> bool {
    *NVIDIA_AVAILABLE.get_or_init(|| {
        std::process::Command::new("which")
            .arg("nvidia-smi")
            .output()
            .map(|o| o.status.success() && !o.stdout.is_empty())
            .unwrap_or(false)
    })
}

/// Prefix `cmd` with the PRIME render offload environment. `env` sets the
/// variables and execs the rest of the line unchanged.
pub fn wrap_command(cmd: &str) -> String {
    format!(
        "env __NV_PRIME_RENDER_OFFLOAD=1 __GLX_VENDOR_LIBRARY_NAME=nvidia \
__VK_LAYER_NV_optimus=NVIDIA_only {}",
        cmd
    )
}

/// Menu label used everywhere (Run dialog + File Manager).
pub const MENU_LABEL: &str = "Run with NVIDIA GPU";

/// Program Manager File-menu label: acts on the icon currently selected
/// in a program group window.
pub const FILE_MENU_LABEL: &str = "Run Application with NVIDIA GPU";
