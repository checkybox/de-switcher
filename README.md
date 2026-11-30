# de-switcher

A zero-dependency Rust CLI session wrapper that isolates conflicting configuration files and `dconf` state between GNOME and KDE Plasma on a single Linux user account.

## Overview

Running GNOME and KDE Plasma under the same user account causes visual and functional conflicts: `kde-gtk-config` overwrites GTK settings and writes Breeze defaults into `/org/gnome/desktop/interface/`, while shared portal and font configurations bleed across environments.

`de-switcher` wraps Wayland session entry points and dynamically swaps symlinks and `dconf` branches before the desktop environment starts, keeping application data and general configs shared.

## How It Works

1. **Profile Storage:** Stores environment-specific files in `~/.de-profiles/gnome` and `~/.de-profiles/plasma`, tracking the active profile in `~/.de-profiles/.last_session`.
2. **Atomic Save Reclamation:** On session switch, inspects managed paths via `symlink_metadata`. If an application replaced a symlink with a regular file or directory during the previous session, it moves the updated file back into the previous profile.
3. **Symlink Isolation:** Replaces managed paths in `$HOME` with symlinks pointing to the target profile directory without creating dangling symlinks for files that do not exist yet.
4. **DConf Synchronization:** When leaving GNOME, dumps `/org/gnome/` to `~/.de-profiles/gnome/dconf-org-gnome.ini`. When entering GNOME, runs `dconf reset -f /org/gnome/` before loading the saved dump so keys written by KDE do not persist (automatically wrapping calls in `dbus-run-session` if `DBUS_SESSION_BUS_ADDRESS` is unset).
5. **Process Replacement:** Replaces itself with the target session command via `exec`.

### Managed Paths

**Directories:**
- `~/.config/fontconfig`
- `~/.config/xsettingsd`

**Individual Files (adjacent files such as `gtk-3.0/bookmarks` remain shared):**
- `~/.config/gtk-3.0/settings.ini`
- `~/.config/gtk-3.0/gtk.css`
- `~/.config/gtk-4.0/settings.ini`
- `~/.config/gtk-4.0/gtk.css`
- `~/.config/Trolltech.conf`
- `~/.config/mimeapps.list`
- `~/.config/xdg-desktop-portal/portals.conf`
- `~/.gtkrc-2.0`

## Requirements

- Rust toolchain (`cargo`)
- `dconf` and `dbus-run-session`
- `git` (for profile snapshots and rollback)
- Wayland sessions in `/usr/share/wayland-sessions/` (`gnome.desktop` and/or `plasma.desktop`)

## Step-by-Step Setup

To avoid profile contamination, set up `de-switcher` while only **one** desktop environment is installed, capture its clean baseline first, and then install the second environment.

1. **Start with a single DE installed** (for example, GNOME).
2. **Build and install `de-switcher`** as a regular user (`sudo` is invoked only when writing to `/usr/local/bin/` and `/usr/share/wayland-sessions/`):
   ```bash
   git clone [https://github.com/checkybox/de-switcher.git](https://github.com/checkybox/de-switcher.git)
   cd de-switcher
   chmod +x install.sh
   ./install.sh
   ```
3. **Capture the baseline of your first DE:**
   - Log out of your current session.
   - On the display manager login screen, select **GNOME (Isolated)** (or **Plasma (Isolated)**) and log in.
   - Verify with `de-switcher status` that your configs were migrated into `~/.de-profiles/<profile>/` and `dconf-org-gnome.ini` exists.
4. **Install the second desktop environment** (for example, KDE Plasma) using your system package manager.
5. **Generate the second isolated session entry:**
   Re-run `./install.sh` from the `de-switcher` directory. It will detect the newly installed `.desktop` session file and generate `plasma-isolated.desktop` (or `gnome-isolated.desktop`).
6. **Log into the second isolated session:**
   - Log out and select **Plasma (Isolated)** (or **GNOME (Isolated)**) in your display manager.
   - Configure your theme, fonts, and cursor as desired.
7. **Snapshot your clean profiles with Git** (see the section below).

> **Important:** Always use the **(Isolated)** session entries when logging in. Launching a non-isolated session of the opposite DE will modify the active symlinks and `dconf` database directly.

## Profile Backup & Rollback with Git

Tracking `~/.de-profiles` in a local Git repository lets you revert accidental changes in seconds if you ever log into a non-isolated session by mistake.

### 1. Create the Initial Baseline Snapshot

After configuring both GNOME and Plasma and verifying that switching between them works cleanly:

```bash
git -C ~/.de-profiles init -b main
git -C ~/.de-profiles add .
git -C ~/.de-profiles commit -m "Baseline clean GNOME and Plasma profiles"
```

### 2. Update the Snapshot After Intentional Theme Changes

Whenever you deliberately change themes, fonts, or icons inside an isolated session (and switch sessions once so `de-switcher` saves the updated `dconf` dump or reclaimed files):

```bash
git -C ~/.de-profiles status
git -C ~/.de-profiles add .
git -C ~/.de-profiles commit -m "Update profile settings"
```

### 3. Roll Back a Contaminated Profile

If a non-isolated session overwrites your symlinks or `dconf-org-gnome.ini`:

1. Restore all profile files to the last clean commit:
   ```bash
   git -C ~/.de-profiles checkout -- .
   git -C ~/.de-profiles clean -fd
   ```
2. If you are currently inside GNOME and its `dconf` state was overwritten, reload the restored dump immediately:
   ```bash
   dconf reset -f /org/gnome/ && dconf load /org/gnome/ < ~/.de-profiles/gnome/dconf-org-gnome.ini
   ```

## Usage

### Session Wrapper (invoked by `.desktop` session files)

```bash
de-switcher run <GNOME|KDE> <command> [args...]
```

### Check Current Profile and Symlink State

```bash
de-switcher status
```

### Hide DE-Specific Applications in the Other Environment

Copies the `.desktop` entry (from `/usr/share/applications` or Flatpak exports) to `~/.local/share/applications/` and sets `NotShowIn=`:

```bash
de-switcher hide org.kde.dolphin.desktop GNOME
```