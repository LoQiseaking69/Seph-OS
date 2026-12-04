# SephOS Branding (HermiTech theme)

SephOS Track A ships the HermiTech look from `LoQiseaking69/HermiTech-web`:

* **Palette** (`assets/css/style.css`): background `#060910`, text `#e0e0ff`, neon cyan
  `#00f0ff`, magenta `#ff2e9d`, violet `#7700ff`.
* **Type:** Orbitron, Rajdhani and Share Tech Mono. All three are OFL and vendored in
  `os/branding/fonts` with their licences.
* **Mark:** the HermiTech raven outline (`assets/images/raven/body.svg`, unclipped as
  `os/branding/src/raven-full.svg`).

| Surface | What it looks like | Source |
|---|---|---|
| GRUB menu | Gridded navy background, SEPHOS wordmark, raven watermark, cyan selection, magenta countdown bar | `os/branding/src/theme.txt`; the build makes the GRUB fonts with `grub-mkfont` |
| Kernel loading | Full-screen branded "> LOADING KERNEL" frame instead of GRUB's terminal box | `grub/sephos/loading.png` |
| **Boot animation** | Plymouth script theme, details below | `os/branding/src/sephos.script` |
| Console | 16-colour brand palette and an ANSI SEPHOS banner in `/etc/issue` | `etc/sephos/vtrgb`, `console-theme.sh`, `etc/issue` |
| Login status | A MOTD panel showing the Tulpa version, interlock state, launcher status and build ID | `etc/update-motd.d/05-sephos` |
| Shell prompt | Cyan `user@host`, magenta path, `▸` | `etc/profile.d/sephos-prompt.sh` |
| Desktop (`--desktop`) | Wallpaper and LightDM greeter | `wallpaper/`, Xfce and LightDM config in the overlay |

The boot animation runs these steps:

1. The HUD corners and the orbit ring fade in.
2. The raven fades in. A magenta halo then breathes under it.
3. Six cyan and magenta nodes orbit on a tilted ellipse, passing behind the raven.
4. A scanline sweeps the screen every 4 s.
5. The SEPHOS wordmark fades in, then gets an RGB-split glitch every 4 s.
6. A cyan-to-magenta progress bar with a spark head fills while status lines step through:
   POWERING ON, then MOUNTING SYSTEM IMAGE, then ARMING HARDWARE INTERLOCK, then LOADING TULPA
   RUNTIME, then SEALING SANDBOX, then SYSTEM READY.

Shutdown shows "POWERING DOWN" in magenta. The theme also supports a password prompt for an
encrypted disk.

Regenerate the assets with `pip install pillow cairosvg && python3 tools/branding/generate.py`. The
generated files are committed, so building an image needs no imaging libraries.

## Notes for the image

* The kernel command line carries `quiet splash plymouth.ignore-serial-consoles`. Without
  `ignore-serial-consoles`, Plymouth sees the serial console that the VM harness logs from and
  falls back to text.
* The initramfs includes `vmwgfx`, `vboxvideo` and `virtio-gpu`, so the splash shows on
  VirtualBox and QEMU. Other machines use the firmware framebuffer through the built-in simpledrm
  driver.
* The admin account comes from `build-image.sh --admin-user NAME`, default `admin`. Its groups
  are `sudo`, `adm`, `dialout`, `sephos-tulpa` and `sephos-hw`. The password comes from
  `SEPHOS_ADMIN_PASSWORD` or is generated. It is written only to `<iso>.admin.txt` (mode 0600)
  next to the ISO and never committed.
