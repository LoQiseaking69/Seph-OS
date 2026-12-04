# SephOS Boot and ICP Delivery Design

## Implementation status (branch `feat/tulpa-first-class-integration`)

| Boot flow | Artifact | Status |
|---|---|---|
| **Track A, x86-64 PC** (Linux LTS) | `tools/tracka/build-image.sh`: an Ubuntu 24.04 LTS casper live ISO. GRUB hybrid BIOS + UEFI, `linux-image-virtual` (vm profile) or `-generic` + firmware (hw profile). | Boots in QEMU (TCG) and passes the 14-check SephOS self-test. VirtualBox results are in ENGINEERING_REPORT.md. Not signed, no Secure Boot, no installer yet. |
| **Track B, x86-64** (native Rust kernel) | `tools/trackb/build-iso.sh`: a GRUB Multiboot2 ISO carrying the freestanding `kernel/` ELF | Reaches `SEPHOS-TRACKB-BOOT-OK` in QEMU (SeaBIOS and OVMF UEFI) and in VirtualBox 7.2.6 (BIOS). Early init only. |
| **ARM / Zynq-7000 (ZedBoard) via U-Boot** | `docs/uboot_setup.md` (unchanged) | Documented only. No image builds for ARM yet; no hardware evidence. |
| **FPGA bitstream programming** | `src/python/core/FPGAdev.py` generates Vivado TCL | A separate flow from OS boot. Generation is tested. Vivado and JTAG/SD programming are unverified. |
| **ICP-assisted delivery** | — | Documented only. No canister, bootstrap or client code exists in any audited repo. |

These flows are kept distinct on purpose:

* x86-64 UEFI/BIOS firmware loads GRUB, and GRUB loads a Linux kernel (Track A) or a
  Multiboot2 kernel (Track B).
* On the ZedBoard, the BootROM loads the FSBL, the FSBL loads U-Boot, and U-Boot loads the
  kernel.
* An FPGA bitstream is configuration for the programmable logic, loaded by the FSBL, U-Boot or
  JTAG. It is not an OS boot stage.
* ICP, if built, only delivers and certifies artifacts. Signatures, hash checks, rollback
  protection and offline recovery stay local. The signed Tulpa package path already shows this
  pattern: an Ed25519 manifest, per-file digests and a monotonic sequence, verified against a
  local keyring with no network.

**Decentralized components.** `tulpa-depin-infra` is Solana-only (Anchor, Token-2022) and
devnet-stage. It contains no ICP code and has no role in booting, signing or updating SephOS.
Solana and ICP are separate chains and are documented separately.

SephOS retains its existing embedded U-Boot direction while adding conventional PC boot and ICP-assisted distribution. These are platform-specific boot adapters that converge on signed, versioned SephOS releases and a common userspace/service model.

## 1. Conventional PC boot (x86-64)

1. UEFI firmware starts the signed SephOS boot manager from the EFI System Partition.
2. Secure Boot validates the signed boot components according to the enrolled trust chain.
3. The boot manager loads a compatible kernel and initramfs.
4. The initramfs verifies the root image and unlocks encrypted storage through the configured key flow.
5. The system starts the SephOS service layer and graphical environment.

The first validation target is QEMU/OVMF, followed by a published list of physical PCs. A USB installer/live/recovery image is mandatory. Local boot must work without ICP or internet access.

## 2. Embedded boot (existing ZedBoard path)

The repository already documents U-Boot startup for the Xilinx Zynq-7000 ZedBoard, including the FSBL, optional FPGA bitstream, SD-card boot media and U-Boot boot arguments. Preserve and validate this path rather than replacing it with a PC-only UEFI design.

Future embedded boot adapters should support:
- Zynq-7000/ZedBoard as the initial retained reference target.
- Board-specific FSBL/firmware, device tree, U-Boot configuration and FPGA bitstream.
- ARM64 UEFI or U-Boot on additional boards where supported.
- Signed board profiles that bind image, architecture, firmware, device tree and bitstream compatibility.

The existing guide is a configuration document, not evidence that a current SephOS image has successfully booted on the board. Record actual hardware tests separately.

## 3. ICP-assisted boot and image delivery

ICP does not execute a PC bootloader and is not a firmware interface. A local signed bootstrap performs network retrieval and verification. The same release service can publish x86-64 images and board-specific ARM/FPGA bundles.

1. Start a signed local UEFI bootstrap, U-Boot-capable retrieval stage, or signed USB recovery environment.
2. Resolve the configured release canister through pinned configuration.
3. Retrieve certified release metadata and content-addressed artifact chunks.
4. Verify ICP response certification according to the chosen canister interface.
5. Independently verify the detached SephOS release signature against a locally trusted public key.
6. Enforce product, architecture/board profile, channel, release sequence, expiry, revocation and rollback policy.
7. Verify each chunk and assembled artifact against manifest digests.
8. Verify compatibility between kernel/image, device tree, firmware and FPGA bitstream.
9. Boot or install only after all required checks succeed.
10. Cache verified artifacts locally for offline boot and recovery.

For PCs, network retrieval can use UEFI HTTP/PXE support where available or a small signed bootstrap environment. For ZedBoard, U-Boot can load locally staged artifacts or use a network-capable retrieval path; do not assume a stock U-Boot build implements ICP-specific certification or HTTPS behavior. A capable local retrieval agent may stage verified artifacts for U-Boot.

## 4. Release manifest

The versioned manifest should include product, channel, semantic version, monotonic release sequence, minimum allowed version, target architecture and board profile, kernel/initramfs/root/installer/recovery roles, device tree/firmware/FPGA bitstream references where applicable, artifact size and digest, signing-key ID and detached signature, source commit, build provenance, expiration, revocation and release notes.

Use content-addressed artifacts and chunked downloads so interrupted transfers can resume safely. Never publish placeholder hashes or signatures as a real release.

## 5. ICP canister responsibilities

- Publish immutable, versioned release manifests.
- Serve content-addressed artifact chunks for multiple architectures/board profiles.
- Expose release channels, revocation information and artifact metadata.
- Support certified HTTP responses and stable artifact identifiers.
- Enforce administrative authorization for publication and revocation.
- Keep publication history and build provenance references.

Canisters must not hold the SephOS release-signing private key. A canister controller compromise must not be sufficient to forge a valid release.

## 6. Trust and key management

- Generate release-signing keys offline or in a controlled HSM.
- Pin the initial trust root in the bootstrap and document enrollment/recovery.
- Support key identifiers, rotation and signed revocation.
- Separate development, testing and stable keys.
- Publish provenance and reproducibility attestations.
- Keep private keys out of source control, images and canisters.

ICP certification authenticates canister-served data under ICP's model; it does not prove that a software image is safe. Local release-signature verification remains mandatory.

## 7. Failure and adversarial tests

Test no network, DNS failure, unavailable canister, malformed/stale manifest, wrong architecture or board profile, truncated/altered chunk, incorrect signature, revoked key, rollback, disk full, interrupted download, power loss during install, invalid device tree/bitstream pairing and recovery from USB.

## Non-negotiable invariant

SephOS must boot and recover conventionally without ICP. ICP-delivered images must be verified locally before use. No image is trusted solely because it was returned by a canister.
