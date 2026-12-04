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
| Desktop (`--desktop`) | Concept-art boot splash, graphical login (web-greeter), Xfce with the raven wallpaper and a dark GTK theme | see "Concept art" below |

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

## Concept art (desktop profile)

The owner-supplied concept sheet `os/branding/art/sephos-concepts.png` has three panels.
`generate.py` (`concept_art()`) cuts it up as follows:

| Panel | Used for | Output |
|---|---|---|
| Banner (raven, planet, "BUILD. AUTOMATE. SECURE.", "> LOADING DESKTOP ENVIRONMENT…") | Plymouth theme `sephos-art`, GRUB background and loading frame, alternative wallpaper | `plymouth/sephos-art/`, `grub/sephos/`, `wallpaper/sephos-banner-*` |
| Login design B (raven portrait, gradient LOGIN) | Default greeter theme `sephos` | `greeter/loginB.jpg` |
| Login design A (orbit emblem over the planet) | Alternative greeter theme `sephos-orbit` | `greeter/loginA.jpg` |

The default desktop wallpaper (`wallpaper/sephos-hermitech-*`) is the owner's raven and cyber-hand
scene, `os/branding/art/sephos-wallpaper-raven-hand.jpg`, upscaled to 1920x1080 and 2560x1440.

The `sephos-art` splash fades the banner in. It masks the progress bar drawn in the art and
animates a live cyan-to-violet fill with a spark head in the same place. The raven's eye pulses,
stars twinkle and a scanline sweeps the screen.

The login screens are real, working HTML controls, not pictures of them. The baked-in form is
removed from each panel (inpainted), and `os/branding/greeter/` places live fields and buttons
exactly where the design drew them:

* Username and password fields, and LOGIN.
* FORGOT PASSWORD? shows how an administrator resets a password (`sudo passwd`).
* SHUTDOWN and RESTART call LightDM.
* A wrong password shakes the form and shows ACCESS DENIED in magenta.
* A successful login flashes the screen out into the Xfce session.

They run on web-greeter 3.5.3 (GPL-3.0, LightDM + QtWebEngine). `tools/tracka/web-greeter-src.sh`
fetches and pre-compiles it on the build host, then `build-image.sh --desktop` builds it inside
the chroot and purges the build tools.

* To switch designs, set `theme: sephos-orbit` in `/etc/lightdm/web-greeter.yml`.
* To preview the themes in a desktop browser, run `tools/branding/greeter-assemble.sh /tmp/g --mock`
  and open `/tmp/g/sephos/index.html`; the mock password is `hermitech`.
* QtWebEngine 5.15 is Chromium 87, so the CSS avoids `aspect-ratio` and `inset`.

`lightdm.conf` sets `autologin-user=` (empty), so the live ISO shows the greeter instead of
casper's automatic login. `greeter-hide-users=true` keeps the account list private; the admin
user name is pre-filled.

## Default programs (desktop profile)

.RAV IDE is installed as the desktop's IDE:

* It lives in `/opt/ravide` (from `LoQiseaking69/dotRAV_IDE`; the commit is recorded as
  `RAVIDE_COMMIT` in `/etc/sephos/release`).
* `/usr/bin/ravide` starts it with `TULPA_BIN=/usr/lib/sephos/shims/tulpa` and
  `SEPHOS_PRINCIPAL=ide`, so every Tulpa call goes through the SephOS broker under the `ide`
  policy.
* PySide6-Essentials, MuJoCo and pyqtgraph are installed in a venv; their wheels are fetched on
  the build host and installed offline.
* It is the first launcher on the dock and appears under Applications ▸ Development.
* .RAV IDE is BUSL-1.1 (HermiTech LLC). Shipping it inside SephOS is the licensor's own
  distribution.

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
