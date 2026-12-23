use crate::shell::run_direct;

const KNOWN_ALIASES: &[(&str, &str)] = &[
    ("youtube", "com.google.android.youtube"),
    ("yt", "com.google.android.youtube"),
    ("whatsapp", "com.whatsapp"),
    ("wa", "com.whatsapp"),
    ("chrome", "com.android.chrome"),
    ("browser", "com.android.chrome"),
    ("settings", "com.android.settings"),
    ("setting", "com.android.settings"),
    ("termux", "com.termux"),
    ("linux", "com.termux"),
    ("magisk", "com.topjohnwu.magisk"),
    ("maps", "com.google.android.apps.maps"),
    ("google maps", "com.google.android.apps.maps"),
    ("gmail", "com.google.android.gm"),
    ("camera", "com.sec.android.app.camera"),
    ("gallery", "com.sec.android.gallery3d"),
    ("files", "com.sec.android.app.myfiles"),
    ("phone", "com.samsung.android.contacts"),
    ("dialer", "com.samsung.android.contacts"),
    ("contacts", "com.samsung.android.contacts"),
    ("messages", "com.samsung.android.messaging"),
    ("sms", "com.samsung.android.messaging"),
    ("clock", "com.sec.android.app.clockpackage"),
    ("alarm", "com.sec.android.app.clockpackage"),
    ("calculator", "com.sec.android.app.popupcalculator"),
    ("play store", "com.android.vending"),
    ("playstore", "com.android.vending"),
    ("spotify", "com.spotify.music"),
    ("telegram", "org.telegram.messenger"),
    ("instagram", "com.instagram.android"),
];

pub fn list_packages(filter: Option<&str>) -> Result<Vec<String>, String> {
    let out = run_direct("pm", &["list", "packages"], 8_000)?;
    if !out.ok() {
        return Err(format!("pm list packages failed: {}", out.combined()));
    }
    let needle = filter.map(|f| f.trim().to_ascii_lowercase());
    let mut pkgs: Vec<String> = out
        .stdout
        .lines()
        .filter_map(|line| line.strip_prefix("package:").map(str::trim))
        .filter(|pkg| {
            needle
                .as_deref()
                .map(|n| pkg.to_ascii_lowercase().contains(n))
                .unwrap_or(true)
        })
        .map(ToOwned::to_owned)
        .collect();
    pkgs.sort();
    Ok(pkgs)
}

/// Resolves an app name or package ID against installed packages using exact alias -> substring match.
pub fn resolve_package(query: &str, installed: &[String]) -> Option<String> {
    let clean = query.trim().to_ascii_lowercase();
    if clean.is_empty() {
        return None;
    }

    // Direct package match.
    if let Some(exact) = installed.iter().find(|p| p.eq_ignore_ascii_case(&clean)) {
        return Some(exact.clone());
    }

    // Alias table check against installed packages.
    for (alias, pkg) in KNOWN_ALIASES {
        if clean == *alias && (installed.is_empty() || installed.iter().any(|p| p == pkg)) {
            return Some((*pkg).to_string());
        }
    }

    // Substring match (prefer shorter package names for specificity).
    let compact = clean.replace(' ', "");
    let mut matches: Vec<&String> = installed
        .iter()
        .filter(|p| {
            let pl = p.to_ascii_lowercase();
            pl.contains(&clean) || pl.contains(&compact)
        })
        .collect();
    matches.sort_by_key(|p| p.len());
    matches.first().map(|s| (*s).clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_aliases_and_substrings() {
        let installed = vec![
            "com.google.android.youtube".to_string(),
            "com.termux".to_string(),
            "com.whatsapp".to_string(),
        ];
        assert_eq!(
            resolve_package("yt", &installed).as_deref(),
            Some("com.google.android.youtube")
        );
        assert_eq!(
            resolve_package("linux", &installed).as_deref(),
            Some("com.termux")
        );
        assert_eq!(
            resolve_package("whats", &installed).as_deref(),
            Some("com.whatsapp")
        );
        assert_eq!(resolve_package("nonexistent_app_xyz", &installed), None);
    }
}
