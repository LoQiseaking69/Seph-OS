#!/usr/bin/env bash
# Build the SephOS Track B kernel and a hybrid BIOS+UEFI GRUB ISO.
#   tools/trackb/build-iso.sh [out.iso]
# Needs: cargo, grub-mkrescue (grub-pc-bin + grub-efi-amd64-bin), xorriso, mtools.
# Target: x86_64-unknown-none when its standard library is installed, else the hosted
# x86_64-unknown-linux-gnu fallback (see kernel/.cargo/config.toml). Override with SEPHOS_KTARGET.
set -euo pipefail
here="$(cd "$(dirname "$0")/../.." && pwd)"
out="${1:-$here/build/trackb/sephos-trackb.iso}"
target="${SEPHOS_KTARGET:-}"
if [[ -z "$target" ]]; then
  if rustup target list --installed 2>/dev/null | grep -qx x86_64-unknown-none; then
    target=x86_64-unknown-none
  else
    target=x86_64-unknown-linux-gnu
  fi
fi
for t in grub-mkrescue xorriso; do
  command -v "$t" >/dev/null || { echo "missing $t (apt install grub-pc-bin grub-efi-amd64-bin grub-common xorriso mtools)" >&2; exit 69; }
done

(cd "$here/kernel" && cargo build --release --target "$target")
elf="$here/kernel/target/$target/release/sephos-kernel"
grub-file --is-x86-multiboot2 "$elf" || { echo "kernel is not Multiboot2-compliant" >&2; exit 1; }

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/boot/grub"
cp "$elf" "$stage/boot/sephos-kernel.elf"
cat > "$stage/boot/grub/grub.cfg" <<'CFG'
set timeout=1
set default=0
serial --unit=0 --speed=115200
terminal_input console serial
terminal_output console serial
menuentry "SephOS Track B kernel (early-init)" {
    multiboot2 /boot/sephos-kernel.elf track=b console=ttyS0
    boot
}
CFG
mkdir -p "$(dirname "$out")"
grub-mkrescue -o "$out" "$stage" >/dev/null 2>&1
sha256sum "$out" | tee "$out.sha256"
echo "target: $target"
