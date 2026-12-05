//! NVIDIA PRIME render offload support (Open31 v0.3).
//!
//! This is a Linux-integration feature, not a behaviour recovered from the
//! Windows 3.11 binaries — so instead of RE evidence it follows NVIDIA's
//! documented PRIME render offload environment:
//!
//! ```text
//! __NV_PRIME_RENDER_OFFLOAD=1
//! __GLX_VENDOR_LIBRARY_NAME=nvidia
//! __VK_LAYER_NV_optimus=NVIDIA_only
//! ```
//!
//! (These are exactly the three variables the distro `prime-run` wrapper
//! sets; we set them with `env(1)` so any Run-dialog command line keeps its
//! own quoting, because `glib::spawn_command_line_async` splits argv itself
//! and never invokes a shell.)
//!
//! Project-owner requirement (v0.3): the "Run with NVIDIA GPU" entry must
//! only be shown when `nvidia-smi` is found on the system. Detection result
//! is cached for the whole process lifetime.

use std::sync::OnceLock;

static NVIDIA_AVAILABLE: OnceLock<bool> = OnceLock::new();

/// `true` when `nvidia-smi` exists in `$PATH` — i.e. an NVIDIA driver (and
/// therefore usable NVIDIA GLX/Vulkan offload) is installed.
pub fn available() -> bool {
    *NVIDIA_AVAILABLE.get_or_init(|| {
        std::process::Command::new("which")
            .arg("nvidia-smi")
            .output()
            .map(|o| o.status.success() && !o.stdout.is_empty())
            .unwrap_or(false)
    })
}

/// Prefix `cmd` with the PRIME render offload environment.
///
/// `env` sets the variables and `exec`s the rest of the line unchanged, so
/// the command keeps working whether it is a bare binary or a quoted path.
pub fn wrap_command(cmd: &str) -> String {
    format!(
        "env __NV_PRIME_RENDER_OFFLOAD=1 __GLX_VENDOR_LIBRARY_NAME=nvidia \
__VK_LAYER_NV_optimus=NVIDIA_only {}",
        cmd
    )
}

/// Menu label used everywhere (Run dialog + File Manager).
pub const MENU_LABEL: &str = "Run with NVIDIA GPU";

/// Program Manager File-menu label (project-owner wording, v0.3): the entry
/// acts on the **icon currently selected** in a program group window.
pub const FILE_MENU_LABEL: &str = "Run Application with NVIDIA GPU";
