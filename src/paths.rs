use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    Directory,
    File,
}

#[derive(Clone, Copy, Debug)]
pub struct ManagedPath {
    pub kind: PathKind,
    /// Path relative to `$HOME` (e.g. `.config/fontconfig` or `.gtkrc-2.0`)
    pub home_rel: &'static str,
    /// Path relative to `$HOME/.de-profiles/<profile>` (e.g. `fontconfig` or `.gtkrc-2.0`)
    pub profile_rel: &'static str,
}

impl ManagedPath {
    pub fn home_path(&self, home: &Path) -> PathBuf {
        home.join(self.home_rel)
    }

    pub fn profile_path(&self, profiles_dir: &Path, profile: &str) -> PathBuf {
        profiles_dir.join(profile).join(self.profile_rel)
    }
}

pub const MANAGED_PATHS: &[ManagedPath] = &[
    // Directories
    ManagedPath {
        kind: PathKind::Directory,
        home_rel: ".config/fontconfig",
        profile_rel: "fontconfig",
    },
    ManagedPath {
        kind: PathKind::Directory,
        home_rel: ".config/xsettingsd",
        profile_rel: "xsettingsd",
    },
    // Individual Files
    ManagedPath {
        kind: PathKind::File,
        home_rel: ".config/gtk-3.0/settings.ini",
        profile_rel: "gtk-3.0/settings.ini",
    },
    ManagedPath {
        kind: PathKind::File,
        home_rel: ".config/gtk-3.0/gtk.css",
        profile_rel: "gtk-3.0/gtk.css",
    },
    ManagedPath {
        kind: PathKind::File,
        home_rel: ".config/gtk-4.0/settings.ini",
        profile_rel: "gtk-4.0/settings.ini",
    },
    ManagedPath {
        kind: PathKind::File,
        home_rel: ".config/gtk-4.0/gtk.css",
        profile_rel: "gtk-4.0/gtk.css",
    },
    ManagedPath {
        kind: PathKind::File,
        home_rel: ".config/Trolltech.conf",
        profile_rel: "Trolltech.conf",
    },
    ManagedPath {
        kind: PathKind::File,
        home_rel: ".config/mimeapps.list",
        profile_rel: "mimeapps.list",
    },
    ManagedPath {
        kind: PathKind::File,
        home_rel: ".config/xdg-desktop-portal/portals.conf",
        profile_rel: "xdg-desktop-portal/portals.conf",
    },
    ManagedPath {
        kind: PathKind::File,
        home_rel: ".gtkrc-2.0",
        profile_rel: ".gtkrc-2.0",
    },
];

pub fn get_home() -> Result<PathBuf, String> {
    std::env::var("HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| "HOME environment variable is not set or empty".to_string())
}

pub fn profiles_root(home: &Path) -> PathBuf {
    home.join(".de-profiles")
}

pub fn last_session_path(home: &Path) -> PathBuf {
    profiles_root(home).join(".last_session")
}

pub fn dconf_dump_path(home: &Path) -> PathBuf {
    profiles_root(home).join("gnome").join("dconf-org-gnome.ini")
}
