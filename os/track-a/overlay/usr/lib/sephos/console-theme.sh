#!/bin/sh
# Apply the HermiTech palette to the Linux virtual consoles (OSC "P" palette escapes;
# needs no extra packages). Colours are read from /etc/sephos/vtrgb (setvtrgb format).
f=/etc/sephos/vtrgb
[ -r "$f" ] || exit 0
r=$(sed -n 1p "$f"); g=$(sed -n 2p "$f"); b=$(sed -n 3p "$f")
seq=""
i=0
while [ $i -lt 16 ]; do
  rv=$(echo "$r" | cut -d, -f$((i+1))); gv=$(echo "$g" | cut -d, -f$((i+1))); bv=$(echo "$b" | cut -d, -f$((i+1)))
  seq="$seq$(printf '\033]P%X%02x%02x%02x' $i "$rv" "$gv" "$bv")"
  i=$((i+1))
done
for t in /dev/tty1 /dev/tty2 /dev/tty3 /dev/tty4 /dev/tty5 /dev/tty6; do
  [ -w "$t" ] && printf '%s' "$seq" > "$t"
done
exit 0
