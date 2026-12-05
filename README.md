SephOS Track A live ISO (headless/serial build), used for LoQi's SephOS sandboxes.

- File: `sephos-tracka-live-branded.iso` (203,624,448 bytes)
- SHA-256: `91d015e63c54e6cab33c0206be9a583d02feeb2502955bd74f866f4910afd982`
- Base: `sephos-tracka-vm-selftest.iso` (SHA-256 `b17454ad…7054`, build a887862, passed the headless VirtualBox test run on 2026-12-04). It's still available at commit e20e4f5 of this branch.
- Added: HermiTech branding from Seph-OS `os/track-a/overlay` at 5b206d3:
  - ANSI SEPHOS banner in `/etc/issue`, and `issue.net`
  - `05-sephos` MOTD status panel (Ubuntu help-text and motd-news removed)
  - `sephos-prompt.sh`
  - console palette (`vtrgb`, `console-theme.sh`, `sephos-console-theme.service`)
- Repacked with `grub-mkrescue` like `tools/tracka/build-image.sh`. The original `grub.cfg` (live + boot self-test) is unchanged.
- Serial console on ttyS0 at 115200. Live user: `sephos-live` (no password).

## Parts

GitHub refuses single files over 100 MB, so the ISO is split into 50 MB parts:

```bash
cat sephos-tracka-live-branded.iso.part0* > sephos-tracka-live-branded.iso
sha256sum -c SHA256SUMS
```

This branch holds only images. It shares no history with `main`.
