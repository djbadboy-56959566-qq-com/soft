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

/// Lite's own online-update channel (src/lite.rs): the public GitHub
/// Release of the soft repository, latest only. The official update
/// check stays off: it only runs in builds marked
/// FLECTAR_UPDATE_CHECKS=github, which Lite builds never set.
pub(crate) mod update {
    /// Where new Flectar Mail Lite packages are looked for.
    pub(crate) const CHANNEL_KIND: &str = "github-release";
    /// The release list page, opened for manual downloads. Never
    /// hardcode credentials here.
    pub(crate) const CHANNEL_URL: &str =
        "https://github.com/djbadboy-56959566-qq-com/soft/releases";
    /// GitHub API listing of that repository's releases.
    pub(crate) const RELEASES_API_URL: &str =
        "https://api.github.com/repos/djbadboy-56959566-qq-com/soft/releases?per_page=10";
    /// Only releases whose tag starts with this are Lite releases; the
    /// soft repository holds other projects too.
    pub(crate) const TAG_PREFIX: &str = "flectar-mail-lite-";
    /// The Windows portable ZIP inside a release, by name fragment.
    pub(crate) const WINDOWS_ASSET_HINT: &str = "windows";
    /// Master switch for update checks.
    pub(crate) const ENABLED: bool = true;
    /// When this build was made, in Unix milliseconds, injected by the
    /// release workflow (`FLECTAR_LITE_BUILD_STAMP`). The version stays
    /// 0.1.0-beta.1 across Lite rebuilds, so a release whose ZIP was
    /// uploaded after this stamp is the update signal; 0 in builds
    /// without the stamp.
    pub(crate) const BUILD_STAMP_MS: i64 = match option_env!("FLECTAR_LITE_BUILD_STAMP") {
        Some(stamp) => parse_stamp(stamp),
        None => 0,
    };

    const fn parse_stamp(stamp: &str) -> i64 {
        let bytes = stamp.as_bytes();
        let mut value: i64 = 0;
        let mut index = 0;
        while index < bytes.len() {
            let byte = bytes[index];
            if byte.is_ascii_digit() {
                value = value * 10 + (byte - b'0') as i64;
            }
            index += 1;
        }
        value
    }
}
