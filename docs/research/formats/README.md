# File Format Specifications

Clean-room specifications of third-party file formats Seamwright reads for interoperability.
Implementers work from these documents only; analysis notes and samples are never committed.

| Format | Spec | Confidence |
|---|---|---|
| `.zprj` project container, plus the embedded `.zpac`, `.avt`, `.pos`, `.vmp`/`.vlp`/`.vrp` containers and the related `.zfab` container | [zprj.md](zprj.md) | Container, archive and record encoding VERIFIED (100 % of sample bytes attributed, byte-identical record round trip). Field semantics partial: geometry and texture references cross-checked, most other fields catalogued by name only. Encryption-key fields BLOCKED. Writing is blocked on an unidentified 32-byte header value |
