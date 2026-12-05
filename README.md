SephOS Track A live ISO (headless/serial build) used for LoQi's SephOS sandboxes.

- File: `sephos-tracka-vm-selftest.iso` (203,624,448 bytes)
- SHA-256: `b17454ad60cf287ab706aad2f415df25cfdc23f91c3a963dd012ecca7a047054`
- Boot entries: **SephOS Track A (live)** and **live, boot self-test**. Serial console on ttyS0 at 115200.
- Live user: `sephos-live` (no password)
- Passed the headless VirtualBox Track A test run on 2026-12-04.

## Parts

GitHub refuses single files over 100 MB, so the ISO is split into 50 MB parts:

```bash
cat sephos-tracka-vm-selftest.iso.part0* > sephos-tracka-vm-selftest.iso
sha256sum -c SHA256SUMS
```

This branch holds only the image. It shares no history with `main`.
