#!/usr/bin/env bash
# Build the SephOS Track A live/installer ISO: Ubuntu 24.04 LTS base (Linux LTS kernel),
# systemd, the SephOS service plane and the real Tulpa toolchain behind the sephos-tulpa broker.
#
#   sudo TULPA_BIN_SRC=/path/to/tulpa tools/tracka/build-image.sh [--profile vm|hw] [--desktop] [out.iso]
#
# Profiles: vm = linux-image-virtual (small; VirtualBox/QEMU), hw = linux-image-generic + firmware.
# --desktop adds the Xfce desktop + LightDM (large download). Requires: debootstrap,
# squashfs-tools, grub-pc-bin, grub-efi-amd64-bin, grub-common (grub-mkfont), xorriso, mtools, root.
#
# Admin account: --admin-user NAME (default "admin", or SEPHOS_ADMIN_USER); password from
# SEPHOS_ADMIN_PASSWORD, otherwise generated. The credentials are written next to the ISO as
# <iso>.admin.txt (mode 0600) and never into the repository. --no-admin skips the account.
# Branding (HermiTech theme) comes from os/branding/generated (tools/branding/generate.py).
set -euo pipefail
here="$(cd "$(dirname "$0")/../.." && pwd)"
profile=vm; desktop=0; out=""; admin_user="${SEPHOS_ADMIN_USER:-admin}"; admin=1
while [[ $# -gt 0 ]]; do
  case "$1" in
    --profile) profile="$2"; shift 2 ;;
    --desktop) desktop=1; shift ;;
    --admin-user) admin_user="$2"; shift 2 ;;
    --no-admin) admin=0; shift ;;
    *) out="$1"; shift ;;
  esac
done
out="${out:-$here/build/tracka/sephos-tracka-$profile.iso}"
work="${SEPHOS_WORK:-$here/build/tracka/work-$profile}"
mirror="${SEPHOS_MIRROR:-http://archive.ubuntu.com/ubuntu}"
suite=noble
[[ $EUID -eq 0 ]] || { echo "run as root" >&2; exit 77; }
: "${TULPA_BIN_SRC:?set TULPA_BIN_SRC to a Tulpa >= 3.6 binary built for x86_64 Linux}"
"$TULPA_BIN_SRC" -V | grep -q '^tulpa 3\.' || { echo "$TULPA_BIN_SRC is not Tulpa 3.x" >&2; exit 1; }

echo ">> building sephos-tulpa"
(cd "$here" && cargo build --release -p sephos-tulpa)
broker="$here/target/release/sephos-tulpa"

root="$work/rootfs"
if [[ ! -x "$root/usr/bin/apt-get" ]]; then
  echo ">> debootstrap $suite"
  mkdir -p "$work"
  debootstrap --variant=minbase --components=main,universe \
    --include=systemd-sysv,udev,dbus,ca-certificates,python3,python3-requests,python3-typer,sudo,openssh-server,iproute2,kmod,less,nano,e2fsprogs,acl,gpiod,i2c-tools \
    "$suite" "$root" "$mirror"
fi

mounts=(proc sys dev dev/pts)
cleanup() { for m in $(printf '%s\n' "${mounts[@]}" | tac); do umount -l "$root/$m" 2>/dev/null || true; done; }
trap cleanup EXIT
mount -t proc proc "$root/proc"; mount -t sysfs sys "$root/sys"
mount --bind /dev "$root/dev"; mount --bind /dev/pts "$root/dev/pts"
cp /etc/resolv.conf "$root/etc/resolv.conf"
cat > "$root/etc/apt/sources.list" <<SRC
deb $mirror $suite main universe
deb $mirror $suite-updates main universe
deb $mirror $suite-security main universe
SRC

kpkgs="linux-image-virtual"
[[ "$profile" == hw ]] && kpkgs="linux-image-generic linux-firmware intel-microcode amd64-microcode"
extra="casper initramfs-tools libpam-systemd polkitd systemd-resolved network-manager plymouth plymouth-label kbd"
# desktop: minimal Xfce on Xorg + LightDM; the greeter is web-greeter (built below) so the
# HermiTech login screens are live HTML/JS over the concept art
dpkgs="xserver-xorg-core xserver-xorg-video-vmware xserver-xorg-video-fbdev xserver-xorg-video-qxl \
  xserver-xorg-input-libinput x11-xserver-utils dbus-x11 lightdm xfce4-session xfwm4 xfce4-panel \
  xfdesktop4 xfce4-terminal xfce4-settings xfce4-appfinder thunar adwaita-icon-theme gnome-themes-extra zenity elementary-xfce-icon-theme fonts-dejavu-core \
  python3-gi python3-pyqt5 python3-pyqt5.qtwebengine python3-ruamel.yaml python3-pyinotify \
  gir1.2-lightdm-1 liblightdm-gobject-1-0"
[[ $desktop -eq 1 ]] && extra="$extra $dpkgs"
[[ "$admin_user" =~ ^[a-z_][a-z0-9_-]{0,31}$ ]] || { echo "invalid admin user name: $admin_user" >&2; exit 2; }
echo ">> installing kernel and base packages ($profile)"
chroot "$root" /usr/bin/env DEBIAN_FRONTEND=noninteractive bash -c \
  "apt-get update -q && apt-get install -y -q --no-install-recommends $kpkgs $extra && apt-get clean"

echo ">> installing SephOS layer"
cp -a "$here/os/track-a/overlay/." "$root/"
install -D -m 0755 "$broker" "$root/usr/lib/sephos/bin/sephos-tulpa"
ln -sf /usr/lib/sephos/bin/sephos-tulpa "$root/usr/bin/sephos-tulpa"
install -d "$root/usr/lib/sephos/shims"
ln -sf /usr/lib/sephos/bin/sephos-tulpa "$root/usr/lib/sephos/shims/tulpa"
install -D -m 0755 "$TULPA_BIN_SRC" "$root/usr/lib/sephos/tulpa/bin/tulpa"
rm -rf "$root/usr/lib/sephos/python/sephos"
install -d "$root/usr/lib/sephos/python"
cp -a "$here/src/python" "$root/usr/lib/sephos/python/sephos"
find "$root/usr/lib/sephos/python" -name __pycache__ -prune -exec rm -rf {} +
cat > "$root/usr/bin/sephos" <<'SH'
#!/bin/sh
PYTHONPATH=/usr/lib/sephos/python exec python3 -m sephos.core.SephOS "$@"
SH
chmod 0755 "$root/usr/bin/sephos"
install -d "$root/usr/share/doc/sephos"
cp "$here"/docs/*.md "$root/usr/share/doc/sephos/"
{
  echo "SEPHOS_TRACK=A"
  echo "SEPHOS_PROFILE=$profile"
  echo "SEPHOS_COMMIT=$(git -C "$here" rev-parse --short HEAD 2>/dev/null || echo unknown)"
  echo "TULPA_VERSION=$("$TULPA_BIN_SRC" -V | awk '{print $2}')"
  echo "BUILT=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
} > "$root/etc/sephos/release"
echo sephos > "$root/etc/hostname"
: > "$root/etc/machine-id"

echo ">> HermiTech branding"
brand="$here/os/branding/generated"
[[ -f "$brand/plymouth/sephos/sephos.script" ]] || { echo "missing $brand; run tools/branding/generate.py" >&2; exit 1; }
install -d "$root/usr/share/plymouth/themes/sephos" "$root/usr/share/backgrounds/sephos" "$root/usr/share/fonts/truetype/sephos"
cp "$brand"/plymouth/sephos/* "$root/usr/share/plymouth/themes/sephos/"
cp "$brand"/wallpaper/*.png "$root/usr/share/backgrounds/sephos/"
cp "$here"/os/branding/fonts/*.ttf "$here"/os/branding/fonts/OFL-*.txt "$root/usr/share/fonts/truetype/sephos/"
install -d "$root/etc/initramfs-tools/conf.d"
echo "FRAMEBUFFER=y" > "$root/etc/initramfs-tools/conf.d/splash"
# GPU drivers for the boot splash: VirtualBox (vmwgfx, vboxvideo), QEMU/KVM (virtio-gpu); other
# machines use the firmware framebuffer through the built-in simpledrm driver
for m in vmwgfx vboxvideo virtio-gpu; do grep -qx "$m" "$root/etc/initramfs-tools/modules" 2>/dev/null || echo "$m" >> "$root/etc/initramfs-tools/modules"; done
# keep Ubuntu's ID for tooling; brand the human-readable name
rel="$root/etc/os-release"; src="$(readlink -f "$rel")"; [[ "$src" == "$root"* ]] || src="$root/usr/lib/os-release"
sed -e 's/^PRETTY_NAME=.*/PRETTY_NAME="SephOS (Track A, Ubuntu 24.04 LTS base)"/' "$src" > "$rel.new" && rm -f "$rel" && mv "$rel.new" "$rel"
rm -f "$root/etc/update-motd.d/10-help-text" "$root/etc/update-motd.d/50-motd-news" 2>/dev/null || true

chroot "$root" bash -c '
  set -e
  systemd-sysusers
  systemctl enable sephos-services.target sephos-interlockd.service sephos-status.service sephos-tulpa-launcher.service sephos-selftest.service sephos-console-theme.service NetworkManager.service ssh.service
  update-alternatives --install /usr/share/plymouth/themes/default.plymouth default.plymouth /usr/share/plymouth/themes/sephos/sephos.plymouth 200
  update-alternatives --set default.plymouth /usr/share/plymouth/themes/sephos/sephos.plymouth
  mkdir -p /etc/plymouth && printf "[Daemon]\nTheme=sephos\nShowDelay=0\n" > /etc/plymouth/plymouthd.conf
  update-initramfs -u -k all
'

if [[ $desktop -eq 1 ]]; then
  echo ">> web-greeter + SephOS login themes"
  wg="${WEB_GREETER_SRC:-$work/web-greeter-src}"
  [[ -f "$wg/Makefile" ]] || "$here/tools/tracka/web-greeter-src.sh" "$wg"
  rm -rf "$root/usr/src/web-greeter"; cp -a "$wg" "$root/usr/src/web-greeter"
  bdeps="build-essential rsync pyqt5-dev-tools libxcb1-dev libx11-dev liblightdm-gobject-1-dev"
  chroot "$root" /usr/bin/env DEBIAN_FRONTEND=noninteractive bash -c "
    set -e
    apt-get install -y -q --no-install-recommends $bdeps
    make -C /usr/src/web-greeter install DESTDIR=/ PREFIX=/usr >/var/log/web-greeter-build.log 2>&1 || { tail -40 /var/log/web-greeter-build.log; exit 1; }
    apt-get purge -y -q $bdeps && apt-get autoremove -y -q --purge && apt-get clean
  "
  rm -rf "$root/usr/src/web-greeter"
  SEPHOS_GREETER_USER="$([[ $admin -eq 1 ]] && echo "$admin_user")" \
    "$here/tools/branding/greeter-assemble.sh" "$root/usr/share/web-greeter/themes" >/dev/null
  install -d "$root/usr/share/plymouth/themes/sephos-art"
  cp "$brand"/plymouth/sephos-art/* "$root/usr/share/plymouth/themes/sephos-art/"
  install -d "$root/etc/lightdm/lightdm.conf.d"
  # autologin-user= (empty) also stops casper from configuring live-user autologin
  cat > "$root/etc/lightdm/lightdm.conf" <<'LDM'
[Seat:*]
autologin-user=
greeter-session=web-greeter
greeter-hide-users=true
user-session=xfce
display-setup-script=/usr/lib/sephos/display-setup.sh
LDM
  sed -i -e 's/^\( *\)theme: .*/\1theme: sephos/' -e 's/^\( *\)detect_theme_errors: .*/\1detect_theme_errors: False/' \
    -e 's#^\( *\)background_images_dir: .*#\1background_images_dir: /usr/share/backgrounds/sephos#' "$root/etc/lightdm/web-greeter.yml"
  echo ">> .RAV IDE (default IDE)"
  rv="${RAVIDE_SRC:-$work/ravide-src}"
  [[ -f "$rv/main.py" ]] || git clone -q https://github.com/LoQiseaking69/dotRAV_IDE.git "$rv"
  rm -rf "$root/opt/ravide"; install -d "$root/opt/ravide"
  (cd "$rv" && tar --exclude=.git --exclude=tests --exclude=installer --exclude='IMG_*' -cf - .) | tar -xf - -C "$root/opt/ravide"
  echo "RAVIDE_COMMIT=$(git -C "$rv" rev-parse --short HEAD 2>/dev/null || echo unknown)" >> "$root/etc/sephos/release"
  for n in 32 48 64 128 256 512; do
    install -D -m 0644 "$rv/assets/logo/ravide-mark-$n.png" "$root/usr/share/icons/hicolor/${n}x${n}/apps/ravide.png"
  done
  # PySide6 (Essentials only: QtCore/QtGui/QtWidgets) and MuJoCo are not in the Ubuntu archive.
  # Wheels are fetched on the build host (pinned to the image's CPython 3.12) and installed offline.
  whl="${RAVIDE_WHEELS:-$work/ravide-wheels}"; mkdir -p "$whl"
  [[ -n "$(ls "$whl"/pyside6_essentials-*.whl 2>/dev/null)" ]] ||
  # numpy<2 keeps it ABI-compatible with the archive's scipy/matplotlib (system site packages)
  python3 -m pip download -q -d "$whl" --only-binary=:all: --python-version 3.12 --implementation cp \
    --platform manylinux_2_28_x86_64 --platform manylinux_2_17_x86_64 --platform manylinux2014_x86_64 \
    'PySide6-Essentials>=6.5,<7' 'mujoco>=3.0' glfw 'pyqtgraph>=0.13' 'numpy<2'
  rm -rf "$root/tmp/ravide-wheels"; cp -a "$whl" "$root/tmp/ravide-wheels"
  chroot "$root" /usr/bin/env DEBIAN_FRONTEND=noninteractive bash -c "
    set -e
    apt-get install -y -q --no-install-recommends python3-venv python3-pip python3-numpy python3-scipy \
      python3-matplotlib python3-yaml python3-opengl libgl1 libegl1 libglx-mesa0 libgl1-mesa-dri \
      libxkbcommon-x11-0 libxcb-cursor0 libxcb-icccm4 libxcb-keysyms1 libxcb-image0 libxcb-render-util0 \
      libxcb-xinerama0 libxcb-xkb1 libxcb-shape0 libfontconfig1 libdbus-1-3
    python3 -m venv --system-site-packages /opt/ravide/venv
    /opt/ravide/venv/bin/pip install -q --no-index --find-links /tmp/ravide-wheels PySide6-Essentials mujoco glfw pyqtgraph 'numpy<2'
    rm -rf /tmp/ravide-wheels
    find /opt/ravide -name __pycache__ -prune -exec rm -rf {} +
    gtk-update-icon-cache -q /usr/share/icons/hicolor 2>/dev/null || true
    apt-get clean
  "
  # dock: .RAV IDE first (replaces the web-browser launcher; no browser ships in the image)
  px="$root/etc/xdg/xfce4/panel/default.xml"
  sed -i 's#<value type="string" value="xfce4-web-browser.desktop"/>#<value type="string" value="ravide.desktop"/>#' "$px"
  python3 - "$px" <<'PY'
import sys, re
p = sys.argv[1]; s = open(p).read()
# move launcher 19 (.RAV IDE) to the front of the dock
s = s.replace('<value type="int" value="15"/>\n        <value type="int" value="16"/>\n        <value type="int" value="17"/>\n        <value type="int" value="18"/>\n        <value type="int" value="19"/>',
              '<value type="int" value="15"/>\n        <value type="int" value="16"/>\n        <value type="int" value="19"/>\n        <value type="int" value="17"/>\n        <value type="int" value="18"/>')
open(p, "w").write(s)
PY
  grep -q ravide.desktop "$px" && [[ -f "$root/usr/share/applications/ravide.desktop" ]] || { echo ".RAV IDE launcher missing" >&2; exit 1; }

  # the art boot splash animates the drawn progress bar of the concept banner
  chroot "$root" bash -c '
    set -e
    update-alternatives --install /usr/share/plymouth/themes/default.plymouth default.plymouth /usr/share/plymouth/themes/sephos-art/sephos-art.plymouth 210
    update-alternatives --set default.plymouth /usr/share/plymouth/themes/sephos-art/sephos-art.plymouth
    sed -i "s/^Theme=.*/Theme=sephos-art/" /etc/plymouth/plymouthd.conf
    systemctl enable lightdm.service
    systemctl set-default graphical.target
    update-initramfs -u -k all
  '
fi

if [[ $admin -eq 1 ]]; then
  echo ">> admin account: $admin_user"
  pass="${SEPHOS_ADMIN_PASSWORD:-$(python3 -c 'import secrets,string; a=string.ascii_letters+string.digits; print("-".join("".join(secrets.choice(a) for _ in range(5)) for _ in range(4)))')}"
  chroot "$root" bash -c "id '$admin_user' >/dev/null 2>&1 || useradd -m -s /bin/bash -c 'SephOS Administrator' -G sudo,adm,dialout,sephos-tulpa,sephos-hw '$admin_user'"
  printf '%s:%s\n' "$admin_user" "$pass" | chroot "$root" chpasswd
  mkdir -p "$(dirname "$out")"
  ( umask 077; printf 'SephOS Track A admin account\nuser: %s\npassword: %s\ngroups: sudo adm dialout sephos-tulpa sephos-hw\n' "$admin_user" "$pass" > "$out.admin.txt" )
  echo "   credentials: $out.admin.txt"
fi

echo ">> squashfs + ISO"
iso="$work/iso"
rm -rf "$iso"; mkdir -p "$iso/casper" "$iso/boot/grub"
cp "$root"/boot/vmlinuz-* "$iso/casper/vmlinuz"
cp "$root"/boot/initrd.img-* "$iso/casper/initrd"
# GRUB theme + fonts (HermiTech)
install -d "$iso/boot/grub/themes/sephos"
cp "$here"/os/branding/generated/grub/sephos/* "$iso/boot/grub/themes/sephos/"
f="$here/os/branding/fonts"
grub-mkfont -s 20 -o "$iso/boot/grub/themes/sephos/orbitron-medium-20.pf2" "$f/Orbitron-Medium.ttf"
grub-mkfont -s 20 -o "$iso/boot/grub/themes/sephos/orbitron-bold-20.pf2" "$f/Orbitron-Bold.ttf"
grub-mkfont -s 16 -o "$iso/boot/grub/themes/sephos/sharetech-16.pf2" "$f/ShareTechMono-Regular.ttf"
grub-mkfont -s 14 -o "$iso/boot/grub/themes/sephos/sharetech-14.pf2" "$f/ShareTechMono-Regular.ttf"
cleanup; trap - EXIT
rm -f "$root/etc/resolv.conf"
mksquashfs "$root" "$iso/casper/filesystem.squashfs" -noappend -comp xz -e boot -wildcards -e 'var/cache/apt/archives/*.deb' >/dev/null
du -sx --block-size=1 "$root" | cut -f1 > "$iso/casper/filesystem.size"
# SEPHOS_SELFTEST_DEFAULT=1 makes the self-test entry the default (headless VM verification)
cat > "$iso/boot/grub/grub.cfg" <<CFG
set timeout=5
set default=${SEPHOS_SELFTEST_DEFAULT:-0}
serial --unit=0 --speed=115200
insmod all_video
insmod gfxterm
insmod png
set gfxmode=1280x720,1024x768,auto
set gfxpayload=keep
loadfont /boot/grub/themes/sephos/orbitron-medium-20.pf2
loadfont /boot/grub/themes/sephos/orbitron-bold-20.pf2
loadfont /boot/grub/themes/sephos/sharetech-16.pf2
loadfont /boot/grub/themes/sephos/sharetech-14.pf2
terminal_input console serial
terminal_output gfxterm
set theme=/boot/grub/themes/sephos/theme.txt
# branded full-screen frame while the kernel and initrd load (instead of GRUB's terminal box)
function sephos_loading {
    unset theme
    background_image -m stretch /boot/grub/themes/sephos/loading.png
    terminal_output gfxterm
    set color_normal=black/black
    clear
}
set menu_color_normal=light-gray/black
set menu_color_highlight=light-cyan/black
menuentry "SephOS  //  Track A" {
    sephos_loading
    linux /casper/vmlinuz boot=casper noprompt username=sephos-live hostname=sephos quiet splash loglevel=3 consoleblank=0 plymouth.ignore-serial-consoles console=ttyS0,115200 console=tty0
    initrd /casper/initrd
}
menuentry "SephOS  //  Track A  //  boot self-test" {
    sephos_loading
    linux /casper/vmlinuz boot=casper noprompt username=sephos-live hostname=sephos quiet splash loglevel=3 consoleblank=0 plymouth.ignore-serial-consoles console=ttyS0,115200 console=tty0 sephos.selftest=1
    initrd /casper/initrd
}
menuentry "SephOS  //  Track A  //  verbose (no splash)" {
    linux /casper/vmlinuz boot=casper noprompt username=sephos-live hostname=sephos consoleblank=0 console=tty0 console=ttyS0,115200
    initrd /casper/initrd
}
CFG
mkdir -p "$(dirname "$out")"
grub-mkrescue -o "$out" "$iso" -- -volid SEPHOS_TRACKA >/dev/null 2>&1
sha256sum "$out" | tee "$out.sha256"
