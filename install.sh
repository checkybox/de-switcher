#!/usr/bin/env bash
set -euo pipefail

if [[ "$(id -u)" -eq 0 ]]; then
    echo "Error: Run install.sh as a regular user, not root (sudo will be invoked only when needed)." >&2
    exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

echo "Building de-switcher (release)..."
cargo build --release

BIN_SRC="$SCRIPT_DIR/target/release/de-switcher"
BIN_DEST="/usr/local/bin/de-switcher"

echo "Installing binary to $BIN_DEST..."
sudo install -m 755 "$BIN_SRC" "$BIN_DEST"

generate_session_file() {
    local src="$1"
    local dest="$2"
    local new_name="$3"
    local de_arg="$4"

    local tmp
    tmp="$(mktemp)"
    awk -v new_name="$new_name" -v de_arg="$de_arg" -v bin="$BIN_DEST" '
        /^Name=/ && !name_done {
            print "Name=" new_name
            name_done = 1
            next
        }
        /^Exec=/ && !exec_done {
            orig = substr($0, 6)
            print "Exec=" bin " run " de_arg " " orig
            exec_done = 1
            next
        }
        { print }
    ' "$src" > "$tmp"

    echo "Generating $dest..."
    sudo install -m 644 "$tmp" "$dest"
    rm -f "$tmp"
}

GNOME_SRC="/usr/share/wayland-sessions/gnome.desktop"
GNOME_DEST="/usr/share/wayland-sessions/gnome-isolated.desktop"
if [[ -f "$GNOME_SRC" ]]; then
    generate_session_file "$GNOME_SRC" "$GNOME_DEST" "GNOME (Isolated)" "GNOME"
else
    echo "Note: $GNOME_SRC not found; skipping GNOME isolated session."
fi

PLASMA_SRC="/usr/share/wayland-sessions/plasma.desktop"
PLASMA_DEST="/usr/share/wayland-sessions/plasma-isolated.desktop"
if [[ -f "$PLASMA_SRC" ]]; then
    generate_session_file "$PLASMA_SRC" "$PLASMA_DEST" "Plasma (Isolated)" "KDE"
else
    echo "Note: $PLASMA_SRC not found (Plasma does not appear to be installed yet)."
    echo "Re-run ./install.sh after installing KDE Plasma to automatically generate $PLASMA_DEST."
fi

SERVICE_DEST="/etc/systemd/user/de-switcher-save.service"
SERVICE_TMP="$(mktemp)"
cat > "$SERVICE_TMP" <<'EOF'
[Unit]
Description=Save de-switcher session state on logout
PartOf=graphical-session.target
After=graphical-session.target

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=/bin/true
ExecStop=/usr/local/bin/de-switcher save

[Install]
WantedBy=graphical-session.target
EOF

echo "Installing systemd user service to $SERVICE_DEST..."
sudo install -d -m 755 /etc/systemd/user
sudo install -m 644 "$SERVICE_TMP" "$SERVICE_DEST"
rm -f "$SERVICE_TMP"

echo "Installation complete."
echo "Run the following command once as your regular user to enable the logout hook:"
echo "  systemctl --user enable de-switcher-save.service"
