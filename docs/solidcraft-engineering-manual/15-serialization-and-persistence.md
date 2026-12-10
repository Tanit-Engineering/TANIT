# 15. Serialization & Persistence Architecture

## 1. Native Design Container Format (`.sc`)

SolidCraft saves parametric designs as compressed ZIP container files with the `.sc` extension (`crates/format` and `crates/doc/src/format.rs`).

```text
design.sc (ZIP Container)
├── manifest.json         # Header: Format version, application version, preview bounds
├── document.cbor         # CBOR-encoded `Document` (features, DAG, parameters, history)
├── preview.png           # 256x256 / 512x512 PNG thumbnail image for file browsers
├── blobs/                # Large binary assets (imported mesh buffers, point clouds)
│   ├── mesh_01.bin
│   └── cloud_02.bin
└── provenance/           # Cryptographic signatures (Ed25519) & COSE_Sign1 audit records
```

---

## 2. Version Tagging & Migration Registry (`solidcraft-format`)

To ensure backward compatibility across application versions:

- **Format Tag:** Every `.sc` file specifies a numerical format version tag in `manifest.json`.
- **Migration Pipeline (`crates/format/src/registry.rs`):** When opening an older design file, SolidCraft applies sequential, deterministic migration steps to upgrade the document schema to the current application version.
- **Pending Migration Rules (`crates/doc/src/format/pending/`):** Any breaking schema change must be accompanied by a dedicated migration file in `pending/`. This ensures that format changes are tracked individually and verified via integration scripts (`scripts/test-format-pending.sh`).

---

## 3. Cryptographic Provenance & Signatures

For industrial CAD compliance and supply chain verification, `.sc` containers support COSE_Sign1 (RFC 9052) cryptographic signatures:

- **Signatures (`ed25519-dalek`, `pgp`):** Design manifests can be cryptographically signed using OpenPGP or Ed25519 smartcard keys.
- **Tamper Detection:** On file load, the system computes CRC-32 and SHA-256 digests over embedded blobs and verifies provenance signatures. Corrupted or altered files display a security warning.
