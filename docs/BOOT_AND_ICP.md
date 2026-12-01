# SephOS Boot and ICP Delivery Design

## Objective

Support both ordinary local PC boot and an optional ICP-assisted network boot / installation path using the same signed release artifacts.

## Traditional UEFI boot

1. UEFI firmware loads a signed boot manager from the EFI System Partition.
2. Secure Boot validates the boot manager and, where configured, the kernel and boot artifacts.
3. The boot manager loads the kernel and initramfs.
4. The initramfs verifies the root image / verity metadata and unlocks encrypted storage using the configured key flow.
5. The system starts the verified base image and graphical session.

Provide a USB live image and recovery environment. The installed system must boot without network connectivity.

## ICP-assisted boot

ICP does not execute a PC bootloader and is not a firmware interface. The local UEFI bootstrap is the executable trust boundary. It contacts an ICP canister only to obtain release metadata and artifact bytes.

1. Start a signed local UEFI network bootstrap or a signed USB bootstrap.
2. Resolve the configured release canister through a pinned configuration.
3. Retrieve a certified release manifest and artifact chunks.
4. Verify canister response certification according to the ICP interface used.
5. Verify the detached SephOS release signature against a locally trusted public key.
6. Enforce product, architecture, channel, sequence, expiry and rollback policy.
7. Verify every artifact chunk and the complete assembled artifact against manifest digests.
8. Boot or install only after all required verification succeeds.
9. Store verified artifacts in a local cache for offline recovery.

The bootstrap must fail closed on signature mismatch, digest mismatch, unsupported architecture, revoked signing key, forbidden rollback or invalid manifest. It must never silently fall back to an unverified image.

## Release manifest example

Illustrative schema only; the production format should be versioned and validated using a strict parser.

```json
{
  "schema": "sephos.release.v1",
  "product": "SephOS",
  "channel": "stable",
  "version": "0.1.0",
  "sequence": 1,
  "architecture": "x86_64",
  "minimum_bootstrap": "0.1.0",
  "artifacts": [
    {
      "role": "kernel",
      "name": "sephos-kernel.efi",
      "size": 0,
      "sha256": "REPLACE_WITH_REAL_DIGEST"
    },
    {
      "role": "root-image",
      "name": "sephos-root.img",
      "size": 0,
      "sha256": "REPLACE_WITH_REAL_DIGEST"
    }
  ],
  "source_commit": "REPLACE_WITH_COMMIT",
  "signing_key_id": "sephos-release-2026-01",
  "signature": "DETACHED_SIGNATURE"
}
```

The placeholder values above are deliberately nonfunctional. Never publish a release using placeholder hashes or signatures.

## ICP canister responsibilities

- Publish versioned release manifests.
- Serve immutable, content-addressed artifact chunks.
- Expose release channel pointers and revocation information.
- Support certified HTTP responses and stable artifact identifiers.
- Enforce administrative authorization for publishing and revoking releases.
- Keep an append-only publication history where practical.

Canisters must not contain release-signing private keys. A canister controller compromise must not be sufficient to create a valid SephOS release without the offline release-signing key.

## Key management

- Generate release-signing keys offline or within a controlled HSM.
- Pin the initial trust root in the bootstrap image and document enrollment/recovery.
- Use key identifiers, rotation metadata and a signed revocation mechanism.
- Require a deliberate trust-root update for key rotation.
- Keep development, testing and stable keys separate.
- Publish build provenance and reproducibility information.

## Failure and adversarial testing

Test at least: no network, DNS failure, unavailable canister, malformed manifest, stale manifest, wrong architecture, truncated chunk, altered chunk, incorrect signature, revoked key, rollback attempt, disk-full condition, power loss during download, and power loss during install/update.

## Non-negotiable invariant

ICP is optional for availability, not optional for verification of ICP-delivered artifacts. A verified local image remains bootable offline; an unverified network image is never bootable.
