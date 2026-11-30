use std::fs;
use std::path::Path;

use crate::paths::{MANAGED_PATHS, dconf_dump_path, get_home, last_session_path};

pub fn run_status() -> Result<(), String> {
    let home = get_home()?;
    let state_path = last_session_path(&home);

    let last_session = match fs::read_to_string(&state_path) {
        Ok(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                "none".to_string()
            } else {
                trimmed.to_string()
            }
        }
        Err(_) => "none".to_string(),
    };

    println!("Last session: {last_session}");

    let dconf_path = dconf_dump_path(&home);
    println!(
        "dconf-org-gnome.ini: {}",
        if dconf_path.exists() {
            "exists"
        } else {
            "missing"
        }
    );

    println!("\nManaged paths:");
    for item in MANAGED_PATHS {
        let home_path = item.home_path(&home);
        let state = match fs::symlink_metadata(&home_path) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    match fs::read_link(&home_path) {
                        Ok(target) => format!("symlink -> {}", target.display()),
                        Err(e) => format!("symlink (unreadable target: {e})"),
                    }
                } else if meta.is_dir() {
                    "real directory".to_string()
                } else {
                    "real file".to_string()
                }
            }
            Err(_) => "missing".to_string(),
        };
        println!("  {}: {state}", item.home_rel);
    }

    Ok(())
}

pub fn run_hide(desktop_file: &str, de_raw: &str) -> Result<(), String> {
    let de = match de_raw.to_ascii_uppercase().as_str() {
        "GNOME" => "GNOME",
        "KDE" | "PLASMA" => "KDE",
        _ => {
            return Err(format!(
                "Unsupported desktop environment '{de_raw}'. Expected GNOME or KDE."
            ));
        }
    };

    let home = get_home()?;
    let candidates = [
        Path::new("/usr/share/applications").join(desktop_file),
        Path::new("/var/lib/flatpak/exports/share/applications").join(desktop_file),
        home.join(".local/share/flatpak/exports/share/applications")
            .join(desktop_file),
    ];
    let src = candidates
        .into_iter()
        .find(|p| p.exists())
        .ok_or_else(|| format!("Desktop file '{desktop_file}' not found in system or Flatpak application directories"))?;

    let content = fs::read_to_string(&src)
        .map_err(|e| format!("Failed to read {}: {e}", src.display()))?;

    let updated = set_not_show_in(&content, de);

    let dest_dir = home.join(".local/share/applications");
    fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Failed to create {}: {e}", dest_dir.display()))?;

    let dest = dest_dir.join(desktop_file);
    fs::write(&dest, updated).map_err(|e| format!("Failed to write {}: {e}", dest.display()))?;

    println!("Hidden {desktop_file} in {de} -> {}", dest.display());
    Ok(())
}

fn set_not_show_in(content: &str, de: &str) -> String {
    let mut lines: Vec<String> = content.lines().map(String::from).collect();
    let mut in_desktop_entry = false;
    let mut desktop_entry_idx = None;
    let mut not_show_in_idx = None;

    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_desktop_entry = trimmed == "[Desktop Entry]";
            if in_desktop_entry {
                desktop_entry_idx = Some(i);
            }
            continue;
        }
        if in_desktop_entry && trimmed.starts_with("NotShowIn=") {
            not_show_in_idx = Some(i);
            break;
        }
    }

    if let Some(idx) = not_show_in_idx {
        let existing = lines[idx].trim_start_matches("NotShowIn=").trim();
        let mut entries: Vec<&str> = existing.split(';').filter(|s| !s.is_empty()).collect();
        if !entries.contains(&de) {
            entries.push(de);
        }
        lines[idx] = format!("NotShowIn={};", entries.join(";"));
    } else if let Some(idx) = desktop_entry_idx {
        lines.insert(idx + 1, format!("NotShowIn={de};"));
    } else {
        lines.push("[Desktop Entry]".to_string());
        lines.push(format!("NotShowIn={de};"));
    }

    let mut out = lines.join("\n");
    out.push('\n');
    out
}
