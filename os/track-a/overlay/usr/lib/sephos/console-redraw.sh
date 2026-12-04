#!/bin/sh
# Repaint the active text console after a display mode change. When VirtualBox resizes the
# guest screen (window maximised, guest additions size hint), vmwgfx changes mode and fbcon can
# leave the screen black until a key is pressed. A VT round-trip forces a full redraw.
command -v fgconsole >/dev/null 2>&1 || exit 0
v=$(fgconsole 2>/dev/null) || exit 0
case "$v" in ''|*[!0-9]*) exit 0 ;; esac
# only for text consoles; a graphical session owns its own redraws
[ -n "$(loginctl list-sessions --no-legend 2>/dev/null | awk '{print $1}' | xargs -r -I{} loginctl show-session {} -p Type --value 2>/dev/null | grep -E 'x11|wayland')" ] && exit 0
sleep 0.3
chvt 63 2>/dev/null && chvt "$v" 2>/dev/null
exit 0
