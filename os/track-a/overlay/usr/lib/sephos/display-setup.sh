#!/bin/sh
# LightDM display-setup-script. In a VirtualBox VM without guest additions the guest picks a
# large default mode that does not fit the VM window; use 1280x720 there (16:9 like the art).
# Override with SEPHOS_VM_MODE in /etc/sephos/display.conf (e.g. SEPHOS_VM_MODE=1920x1080).
[ -r /etc/sephos/display.conf ] && . /etc/sephos/display.conf
case "$(systemd-detect-virt 2>/dev/null)" in
  oracle) mode="${SEPHOS_VM_MODE:-1280x720}" ;;
  *) exit 0 ;;
esac
out=$(xrandr 2>/dev/null | awk '/ connected/{print $1; exit}')
[ -n "$out" ] || exit 0
xrandr --output "$out" --mode "$mode" 2>/dev/null && exit 0
# mode not offered by the driver: add it
ml=$(cvt ${mode%x*} ${mode#*x} 60 2>/dev/null | sed -n 's/^Modeline "[^"]*" *//p')
[ -n "$ml" ] || exit 0
xrandr --newmode sephos-vm $ml 2>/dev/null; xrandr --addmode "$out" sephos-vm 2>/dev/null
xrandr --output "$out" --mode sephos-vm 2>/dev/null
exit 0
