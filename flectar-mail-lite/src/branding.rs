//! Lite branding in one place: "Flectar Mail Lite", a streamlined
//! derivative of Flectar Mail. Changing these constants (name, app id,
//! icon, update channel) rebrands the build.
//!
//! Not yet centralized (stage 2 packaging): resources/*.desktop, platform/
//! manifests, packaging/ scripts, app icon assets, autostart file names,
//! default-email-app ids, agents endpoint names.

/// Display name shown in window titles and About.
#[allow(dead_code)] // read by packaging/title code paths per platform
pub(crate) const APP_NAME: &str = "Flectar Mail Lite";
/// Reverse-DNS app id. Kept distinct from the official app so both can be
/// installed side by side and data folders never mix.
#[allow(dead_code)] // XDG id on Linux only
pub(crate) const APP_ID: &str = "com.flectar.mail.lite";
/// Short name for folders and file names.
#[allow(dead_code)]
pub(crate) const APP_SLUG: &str = "flectar-mail-lite";

/// Lite's own online-update channel (stage 2 implements checking,
/// downloading and replacing the portable package). The official update
/// check stays off: it only runs in builds marked
/// FLECTAR_UPDATE_CHECKS=github, which Lite builds never set, and its
/// logic in updates.rs is kept for reuse here.
#[allow(dead_code)] // stage 2 online update reads these
pub(crate) mod update {
    /// Where new Flectar Mail Lite packages are looked for: the public
    /// GitHub Release of the soft repository (latest only).
    pub(crate) const CHANNEL_KIND: &str = "github-release";
    /// Update source address. Never hardcode credentials here.
    pub(crate) const CHANNEL_URL: &str =
        "https://github.com/djbadboy-56959566-qq-com/soft/releases";
    /// Master switch for update checks.
    pub(crate) const ENABLED: bool = false;
}
