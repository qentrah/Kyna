# Release policy

A Kyna release is built from a clean, protected tag after Cargo, cross-platform, editor and packaging checks pass. Release jobs must use the checked-in dependency manifest and must not publish artifacts produced from a developer working tree.

Official artifacts include checksums and a dependency inventory. Production releases require provenance attestation, macOS Developer ID signing and notarization, Windows Authenticode signing, and verification on clean machines. Missing signing credentials block a production release; workflows must not silently publish unsigned installers under an official stable tag.

Marketplace and Open VSX publishing use repository secrets scoped to their respective publishers. Release logs, crash bundles, and diagnostics must redact authorization headers, credentials, and sensitive URL query values.

The CLI and optional native payloads share a signing helper and refresh binary
inventories after signing. Notarization must return `Accepted`; command success
alone is insufficient. Release assembly waits for all five desktop native package
checks and Android cross-compilation. Stable tags build an ARM64 Android package and run the same application on a hosted x86_64 emulator. Manual release rehearsals assemble an unsigned, unpublished `verified-release-candidate` bundle. macOS binaries use hardened runtime signing. Windows signs each application listed in the package inventory.
