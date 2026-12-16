//! Lite: an account's default color, from its provider. Accounts of one
//! provider share a color family — Gmail red, QQ orange, Outlook blue —
//! and within a family the first account is the deepest shade, each next
//! one lighter, so two QQ accounts read as QQ at a glance and still tell
//! apart. A color the user picks for an account always wins over this
//! default (see `AccountPresentationSettings::marker_color`); nothing
//! here is saved, the shade follows the account order.

use std::collections::HashMap;

/// The provider family an account belongs to, for coloring: a stable key
/// (accounts sharing it shade together) and the family's deepest color.
/// `provider` is the account's provider string ("gmail", "microsoft",
/// "generic"); the address's domain decides the rest, so a domestic
/// preset account colors by its domain and a custom domain forms a
/// family of its own.
pub(crate) fn family(email: &str, provider: &str) -> (String, (u8, u8, u8)) {
    let domain = email
        .rsplit_once('@')
        .map(|(_, domain)| domain.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let known: Option<(&str, (u8, u8, u8))> = match domain.as_str() {
        "gmail.com" | "googlemail.com" => Some(("gmail", (0xc5, 0x22, 0x1f))),
        "qq.com" | "foxmail.com" => Some(("qq", (0xd9, 0x6c, 0x00))),
        "outlook.com" | "hotmail.com" | "live.com" | "msn.com" | "outlook.cn" | "hotmail.co.uk" => {
            Some(("outlook", (0x0f, 0x6c, 0xbd)))
        }
        "163.com" | "vip.163.com" => Some(("163", (0xa6, 0x1c, 0x1c))),
        "126.com" | "yeah.net" => Some(("126", (0x0e, 0x7c, 0x66))),
        "sina.com" | "sina.cn" | "vip.sina.com" => Some(("sina", (0x7c, 0x3a, 0xed))),
        "2925.com" => Some(("2925", (0x15, 0x8a, 0x3d))),
        "yahoo.com" | "yahoo.co.jp" | "ymail.com" => Some(("yahoo", (0x60, 0x01, 0xd2))),
        "icloud.com" | "me.com" | "mac.com" => Some(("icloud", (0x3a, 0x6e, 0xa5))),
        "proton.me" | "protonmail.com" | "pm.me" => Some(("proton", (0x6d, 0x4a, 0xff))),
        _ => None,
    };
    if let Some((key, color)) = known {
        return (key.to_owned(), color);
    }
    // OAuth accounts keep their provider's color whatever domain the
    // address carries (a work or school Microsoft account, a Workspace
    // Gmail account).
    match provider {
        "gmail" => return ("gmail".to_owned(), (0xc5, 0x22, 0x1f)),
        "microsoft" => return ("outlook".to_owned(), (0x0f, 0x6c, 0xbd)),
        _ => {}
    }
    // A custom domain: one family per domain, its color picked from a
    // small palette by the domain, so it stays put across launches.
    const PALETTE: [(u8, u8, u8); 8] = [
        (0x0d, 0x94, 0x88),
        (0xdb, 0x27, 0x77),
        (0x65, 0xa3, 0x0d),
        (0x08, 0x91, 0xb2),
        (0x93, 0x33, 0xea),
        (0xb4, 0x53, 0x09),
        (0x1d, 0x4e, 0xd8),
        (0xbe, 0x12, 0x3c),
    ];
    let mut hash = 0x811c_9dc5_u32;
    for byte in domain.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    (
        format!("domain:{domain}"),
        PALETTE[hash as usize % PALETTE.len()],
    )
}

/// `base` lightened toward white for the `index`-th account of a family:
/// the first account keeps the deepest color, each next one a step
/// lighter, capped so white initials stay readable on the avatar.
fn shade(base: (u8, u8, u8), index: usize) -> (u8, u8, u8) {
    let step = (index.min(4) as f32) * 0.09;
    let lighten =
        |channel: u8| (f32::from(channel) + (255.0 - f32::from(channel)) * step).round() as u8;
    (lighten(base.0), lighten(base.1), lighten(base.2))
}

/// The default color of each account, in the order given (the sidebar
/// order): within a provider family, earlier accounts are deeper.
pub(crate) fn default_colors<'a>(
    accounts: impl IntoIterator<Item = (i64, &'a str, &'a str)>,
) -> HashMap<i64, (u8, u8, u8)> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    accounts
        .into_iter()
        .map(|(id, email, provider)| {
            let (key, base) = family(email, provider);
            let index = seen.entry(key).or_insert(0);
            let color = shade(base, *index);
            *index += 1;
            (id, color)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_provider_accounts_shade_from_deep_to_light() {
        let colors = default_colors([
            (1, "a@qq.com", "generic"),
            (2, "b@gmail.com", "generic"),
            (3, "c@qq.com", "generic"),
            (4, "d@2925.com", "generic"),
            (5, "e@qq.com", "generic"),
        ]);
        // QQ orange, deepest first, then lighter each time.
        assert_eq!(colors[&1], (0xd9, 0x6c, 0x00));
        assert!(colors[&3].0 > colors[&1].0 && colors[&3].1 > colors[&1].1);
        assert!(colors[&5].0 > colors[&3].0 && colors[&5].1 > colors[&3].1);
        // Gmail red and 2925 green keep their own families.
        assert_eq!(colors[&2], (0xc5, 0x22, 0x1f));
        assert_eq!(colors[&4], (0x15, 0x8a, 0x3d));
    }

    #[test]
    fn oauth_and_custom_domains_color_by_provider_and_domain() {
        let colors = default_colors([
            (1, "a@company.example", "microsoft"),
            (2, "b@company.example", "microsoft"),
            (3, "c@my.example", "generic"),
            (4, "d@my.example", "generic"),
            (5, "e@other.example", "generic"),
        ]);
        // Outlook blue even on a company domain, shading within it.
        assert_eq!(colors[&1], (0x0f, 0x6c, 0xbd));
        assert!(colors[&2].2 > colors[&1].2);
        // One custom domain is one family; another domain differs.
        assert_ne!(colors[&3], colors[&4]);
        assert_ne!(colors[&3], colors[&5]);

        // Same custom domain (aff@v.cd, djcf@v.cd): same family color,
        // first deepest, second a lighter shade of the same hue.
        let colors = default_colors([
            (1, "aff@v.cd", "generic"),
            (2, "djcf@v.cd", "generic"),
        ]);
        let (deep, light) = (colors[&1], colors[&2]);
        assert!(light.0 >= deep.0 && light.1 >= deep.1 && light.2 >= deep.2);
        assert!(light != deep);
        // Same hue: the dominant channel stays dominant.
        let dominant = |c: (u8, u8, u8)| {
            [c.0, c.1, c.2]
                .iter()
                .enumerate()
                .max_by_key(|(_, v)| *v)
                .map(|(i, _)| i)
                .unwrap()
        };
        assert_eq!(dominant(deep), dominant(light));
    }
}
