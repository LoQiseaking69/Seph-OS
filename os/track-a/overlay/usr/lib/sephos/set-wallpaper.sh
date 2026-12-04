#!/bin/sh
# Apply the SephOS wallpaper to every connected output (connector names differ between
# VirtualBox, QEMU and real GPUs, so the static xfconf defaults cannot cover them all).
img=/usr/share/backgrounds/sephos/sephos-hermitech-1920x1080.png
[ -f "$img" ] || exit 0
command -v xfconf-query >/dev/null || exit 0
sleep 2
for out in $(xrandr 2>/dev/null | awk '/ connected/{print $1}'); do
  for ws in 0 1 2 3; do
    base=/backdrop/screen0/monitor$out/workspace$ws
    xfconf-query -c xfce4-desktop -p $base/last-image -n -t string -s "$img"
    xfconf-query -c xfce4-desktop -p $base/image-style -n -t int -s 5
  done
done
