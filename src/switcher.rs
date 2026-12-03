use std::fs;
use std::io::Write;
use std::os::unix::fs::symlink;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::paths::{
    MANAGED_PATHS, PathKind, dconf_dump_path, get_home, last_session_path, profiles_root,
};

pub fn normalize_profile(input: &str) -> Result<&'static str, String> {
    match input.to_ascii_lowercase().as_str() {
        "gnome" => Ok("gnome"),
        "kde" | "plasma" => Ok("plasma"),
        _ => Err(format!(
            "Unsupported desktop environment '{input}'. Expected GNOME or KDE."
        )),
    }
}

pub fn run_switch(target_raw: &str, cmd: &str, args: &[String]) -> Result<(), String> {
    let target = normalize_profile(target_raw)?;
    let home = get_home()?;
    let profiles_dir = profiles_root(&home);

    // Step 1: Initialize Base Directories & portals.conf
    init_base_dirs(&profiles_dir)?;

    // Step 2: Reclaim Overwritten Files from the Previous Session
    reclaim_previous_session(&home, &profiles_dir, target)?;

    // Step 3: Initial Migration & Symlink Switching for target
    switch_symlinks(&home, &profiles_dir, target)?;

    // Step 4: dconf Synchronization for GNOME
    if target == "gnome" {
        sync_dconf_gnome(&home);
    }

    // Step 5: Save State & Replace Process (exec)
    let state_path = last_session_path(&home);
    fs::write(&state_path, target)
        .map_err(|e| format!("Failed to write {}: {e}", state_path.display()))?;

    let err = Command::new(cmd).args(args).exec();
    Err(format!("Failed to exec '{cmd}': {err}"))
}

fn init_base_dirs(profiles_dir: &Path) -> Result<(), String> {
    for profile in ["gnome", "plasma"] {
        let base = profiles_dir.join(profile);
        for sub in ["gtk-3.0", "gtk-4.0", "xdg-desktop-portal"] {
            let dir = base.join(sub);
            fs::create_dir_all(&dir)
                .map_err(|e| format!("Failed to create {}: {e}", dir.display()))?;
        }
    }

    let gnome_portals = profiles_dir.join("gnome/xdg-desktop-portal/portals.conf");
    if !gnome_portals.exists() {
        fs::write(&gnome_portals, "[preferred]\ndefault=gnome\n")
            .map_err(|e| format!("Failed to write {}: {e}", gnome_portals.display()))?;
    }

    let plasma_portals = profiles_dir.join("plasma/xdg-desktop-portal/portals.conf");
    if !plasma_portals.exists() {
        fs::write(&plasma_portals, "[preferred]\ndefault=kde\n")
            .map_err(|e| format!("Failed to write {}: {e}", plasma_portals.display()))?;
    }

    Ok(())
}

pub fn run_save() -> Result<(), String> {
    let home = get_home()?;
    let profiles_dir = profiles_root(&home);
    let state_path = last_session_path(&home);

    let raw = fs::read_to_string(&state_path)
        .map_err(|_| "No active isolated session recorded in .last_session".to_string())?;
    let current = match raw.trim() {
        "gnome" => "gnome",
        "plasma" => "plasma",
        _ => return Err("No active isolated session recorded in .last_session".to_string()),
    };

    reclaim_for_profile(&home, &profiles_dir, current)?;

    if current == "gnome" {
        dump_dconf_gnome(&dconf_dump_path(&home));
    }

    println!("Saved session state for {current}");
    Ok(())
}

fn reclaim_previous_session(
    home: &Path,
    profiles_dir: &Path,
    target: &str,
) -> Result<(), String> {
    let state_path = last_session_path(home);
    let Ok(raw) = fs::read_to_string(&state_path) else {
        return Ok(());
    };

    let prev = match raw.trim() {
        "gnome" => "gnome",
        "plasma" => "plasma",
        _ => return Ok(()),
    };

    reclaim_for_profile(home, profiles_dir, prev)?;

    if prev == "gnome" && target != "gnome" {
        dump_dconf_gnome(&dconf_dump_path(home));
    }

    Ok(())
}

fn reclaim_for_profile(home: &Path, profiles_dir: &Path, profile: &str) -> Result<(), String> {
    for item in MANAGED_PATHS {
        let home_path = item.home_path(home);
        let Ok(meta) = fs::symlink_metadata(&home_path) else {
            continue;
        };

        if !meta.file_type().is_symlink() {
            let dest = item.profile_path(profiles_dir, profile);
            remove_existing(&dest)?;
            ensure_parent_dir(&dest)?;
            fs::rename(&home_path, &dest).map_err(|e| {
                format!(
                    "Failed to reclaim {} to {}: {e}",
                    home_path.display(),
                    dest.display()
                )
            })?;
        }
    }

    Ok(())
}

fn switch_symlinks(home: &Path, profiles_dir: &Path, target: &str) -> Result<(), String> {
    for item in MANAGED_PATHS {
        let home_path = item.home_path(home);
        let profile_path = item.profile_path(profiles_dir, target);

        if let Ok(meta) = fs::symlink_metadata(&home_path) {
            if meta.file_type().is_symlink() {
                fs::remove_file(&home_path).map_err(|e| {
                    format!("Failed to remove symlink {}: {e}", home_path.display())
                })?;
            } else if profile_path.exists() {
                remove_existing(&home_path)?;
            } else {
                ensure_parent_dir(&profile_path)?;
                fs::rename(&home_path, &profile_path).map_err(|e| {
                    format!(
                        "Failed to migrate {} to {}: {e}",
                        home_path.display(),
                        profile_path.display()
                    )
                })?;
            }
        }

        match item.kind {
            PathKind::Directory => {
                fs::create_dir_all(&profile_path).map_err(|e| {
                    format!("Failed to create {}: {e}", profile_path.display())
                })?;
                ensure_parent_dir(&home_path)?;
                symlink(&profile_path, &home_path).map_err(|e| {
                    format!(
                        "Failed to symlink {} -> {}: {e}",
                        home_path.display(),
                        profile_path.display()
                    )
                })?;
            }
            PathKind::File => {
                if profile_path.exists() {
                    ensure_parent_dir(&home_path)?;
                    symlink(&profile_path, &home_path).map_err(|e| {
                        format!(
                            "Failed to symlink {} -> {}: {e}",
                            home_path.display(),
                            profile_path.display()
                        )
                    })?;
                }
            }
        }
    }

    Ok(())
}

fn sync_dconf_gnome(home: &Path) {
    let dump_file = dconf_dump_path(home);
    if dump_file.exists() {
        match fs::read(&dump_file) {
            Ok(data) if !data.is_empty() => load_dconf_gnome(&data),
            Ok(_) => {}
            Err(e) => eprintln!("Warning: failed to read {}: {e}", dump_file.display()),
        }
    } else {
        dump_dconf_gnome(&dump_file);
    }
}

fn dconf_command(args: &[&str]) -> Command {
    let has_dbus = std::env::var("DBUS_SESSION_BUS_ADDRESS")
        .map(|v| !v.is_empty())
        .unwrap_or(false);

    if has_dbus {
        let mut cmd = Command::new("dconf");
        cmd.args(args);
        cmd
    } else {
        let mut cmd = Command::new("dbus-run-session");
        cmd.arg("--").arg("dconf").args(args);
        cmd
    }
}

fn dump_dconf_gnome(dest: &Path) {
    match dconf_command(&["dump", "/org/gnome/"]).output() {
        Ok(output) if output.status.success() => {
            if let Err(e) = ensure_parent_dir(dest) {
                eprintln!("Warning: {e}");
                return;
            }
            if let Err(e) = fs::write(dest, &output.stdout) {
                eprintln!("Warning: failed to write {}: {e}", dest.display());
            }
        }
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            eprintln!(
                "Warning: 'dconf dump /org/gnome/' exited with {}: {}",
                output.status,
                stderr.trim()
            );
        }
        Err(e) => {
            eprintln!("Warning: failed to run 'dconf dump /org/gnome/': {e}");
        }
    }
}

fn load_dconf_gnome(data: &[u8]) {
    match dconf_command(&["reset", "-f", "/org/gnome/"]).output() {
        Ok(output) if !output.status.success() => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            eprintln!(
                "Warning: 'dconf reset -f /org/gnome/' exited with {}: {}",
                output.status,
                stderr.trim()
            );
        }
        Err(e) => {
            eprintln!("Warning: failed to run 'dconf reset -f /org/gnome/': {e}");
        }
        _ => {}
    }

    let mut child = match dconf_command(&["load", "/org/gnome/"])
        .stdin(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(e) => {
            eprintln!("Warning: failed to spawn 'dconf load /org/gnome/': {e}");
            return;
        }
    };

    if let Some(mut stdin) = child.stdin.take()
        && let Err(e) = stdin.write_all(data)
    {
        eprintln!("Warning: failed to write to 'dconf load' stdin: {e}");
    }

    match child.wait() {
        Ok(status) if !status.success() => {
            eprintln!("Warning: 'dconf load /org/gnome/' exited with {status}");
        }
        Err(e) => {
            eprintln!("Warning: failed waiting for 'dconf load': {e}");
        }
        _ => {}
    }
}

fn ensure_parent_dir(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory {}: {e}", parent.display()))?;
    }
    Ok(())
}

fn remove_existing(path: &Path) -> Result<(), String> {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Ok(());
    };

    if meta.file_type().is_dir() && !meta.file_type().is_symlink() {
        fs::remove_dir_all(path)
            .map_err(|e| format!("Failed to remove directory {}: {e}", path.display()))
    } else {
        fs::remove_file(path)
            .map_err(|e| format!("Failed to remove file {}: {e}", path.display()))
    }
}
