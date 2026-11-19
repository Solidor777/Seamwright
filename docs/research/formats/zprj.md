# `.zprj` Project Container: Format Specification

## 1. Purpose and provenance

This document specifies the on-disk layout of `.zprj` garment project files written by the
reference commercial garment-CAD application, and of the container formats a project embeds
(avatar `.avt`, garment `.zpac`, pose `.pos`, render/scene presets `.vmp`/`.vlp`/`.vrp`) and
the closely related fabric container `.zfab`. Its only purpose is interoperability: letting
Seamwright open existing projects on platforms where the reference application does not run.

**Clean-room handoff.** Implementers read this document only. They must not consult the
reference binaries, the sample files' contents beyond the test vectors given here, or the
analysis scratch area.

**Methods used, in order.**

1. Black-box analysis of one third-party sample project (`reference-samples/`, about 45 MB,
   not committed) and of 106 container files shipped in the application's preset folder
   (`<install>/Preset/`), spanning container header versions 1 to 12.
2. A throwaway parser (kept outside version control) that walks every container to end of file,
   verifies every embedded ZIP member's CRC-32, decodes every record-encoded member with a
   generic decoder, and re-encodes the decoded trees byte for byte.
3. A string-table scan of the main executable, used only to (a) list the container type tags the
   application recognises and (b) check for cryptography near fields whose names refer to
   encryption keys (see section 11). **No code was decompiled or disassembled.** The layout
   was fully recoverable from the files, so the decompilation step was not needed.
4. The application was **not** run (it requires interactive online sign-in), so no
   controlled comparison file exists. Several open questions (section 14) need one.

**Evidence labels.** Every claim carries one of:

* **VERIFIED**: reproduced by the throwaway parser on the stated files, with the stated check.
* **INFERRED**: reasoned, not proven; the alternatives not yet excluded are listed.
* **UNKNOWN**: not determined.

**Redactions.** The sample and presets contain account names, local absolute paths, and
account-linked identifiers. None are reproduced here. Where a field holds such data the
spec says so and gives only its type and length behaviour.

**On-disk key strings.** Sections 7 to 9 quote the key strings stored inside the
record-encoded members (for example `mapPatternEditor`). These are file data, read from the
sample with the generic decoder, not identifiers taken from code; a reader cannot locate any
field without matching them literally. Whether quoting them is acceptable under the project's
clean-room rule is listed as open question Q1.

## 2. Layered model

A `.zprj` file is four nested layers. Each layer is self-delimiting.

| Layer | Name used here | What it is | Status |
|---|---|---|---|
| L1 | Container | Proprietary header + PNG thumbnails + small metadata blobs + one payload | VERIFIED |
| L2 | Payload archive | A standard ZIP archive (deflate) appended as the container's payload | VERIFIED |
| L3 | Members | Files inside the ZIP: nested containers (L1 again), keyed-record files, images, XML, JSON, text | VERIFIED |
| L4 | Keyed-record encoding | A self-describing binary tree encoding used by most non-image members | VERIFIED |

Nesting observed in the sample (VERIFIED by full walk):

```
.zprj  (container, tag ZPRJ, header v11)
 └─ ZIP
    ├─ <base>.osw            keyed record: scene manifest (entry point)
    ├─ <base>.xml            XML: environment (wind, lights, ground, background)
    ├─ <base>.cmt / .cmp     text: camera matrix / camera mode
    ├─ <base>.cpt            keyed record: camera properties
    ├─ <base>.smp            keyed record: simulation properties
    ├─ <base>_0.avt          container, tag AVT
    │   └─ ZIP: <base>_0.dan (keyed record: avatar), 25 JPEG/PNG textures, clofiles.json
    ├─ <base>.zpac           container, tag ZPAC
    │   └─ ZIP: <base>.pac (keyed record: garment), <base>.pos (container, tag POS,
    │           payload = keyed record), texture images, clofiles.json
    ├─ <base>.vmp / .vlp / .vrp   containers (render presets)
    │   └─ ZIP: one keyed record + referenced images (.jpg / Radiance .hdr) + clofiles.json
    ├─ img_3dwindow_bg_*.png  background image
    └─ clofiles.json          member-name → original absolute path map
```

`<base>` is the project's base file name. All integers are little-endian (VERIFIED: every offset,
size and count field decodes consistently under little-endian and lands on region boundaries).

## 3. Layer 1: container

### 3.1 Fixed prefix (all versions)

| Offset | Size | Type | Field (coined name) | Meaning | Status |
|---|---|---|---|---|---|
| 0 | 12 | ASCII | `type_tag` | One space, the type tag, then spaces to 12 bytes, e.g. `" ZPRJ       "` | VERIFIED |
| 12 | 4 | ASCII | `vendor_magic` | Constant bytes `43 4C 4F 20` (`"CLO "`) | VERIFIED (106/106 + sample) |
| 16 | 4 | u32 | `header_version` | Selects which variable fields follow; values seen 1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12 | VERIFIED |
| 20 | 4 | u32 | `header_rest_len` | Header end offset minus 24 | VERIFIED (header end = 24 + value for all 107 files) |
| 24 | 4 | u32 | `thumb_offset` | Absolute offset of the main thumbnail; equals header end, or 0 when absent | VERIFIED |
| 28 | 4 | u32 | `thumb_size` | Byte length of the main thumbnail (PNG); 0 when absent | VERIFIED |
| 32 | 4 | u32 | `payload_offset` | Absolute offset of the payload | VERIFIED |
| 36 | 4 | u32 | `payload_size` | Payload length; `payload_offset + payload_size` equals file size in all 107 files | VERIFIED |
| 40 | 8 | i64 | `created_ms` | Unix time in milliseconds | VERIFIED (dates plausible in every file; sample's modified time matches its ZIP member DOS times at UTC+9) |
| 48 | 4 | u32 | `created_aux` | Values seen 2003, 2008, 2009, 2010; meaning unknown | UNKNOWN |
| 52 | 8 | i64 | `modified_ms` | Unix time in milliseconds | VERIFIED (as above) |
| 60 | 4 | u32 | `modified_aux` | As `created_aux` | UNKNOWN |
| 64 | 4+n | lpstr | `author` | Length-prefixed byte string (u32 length, no terminator): **account name of the saving user (PII)** | VERIFIED layout; content redacted |
| … | 12 | 3×u32 | `reserved_a` | Zero in all 107 files. May be three empty length-prefixed strings; indistinguishable on current samples | UNKNOWN |
| … | 4+n | lpstr | `writer_product` | Product-name string of the writing application | VERIFIED |
| … | 16 | 4×u32 | `writer_version` | major, minor, patch, revision. Sample: 2024, 2, 120, 51681 (matches the JSON blob in 3.3) | VERIFIED |

`lpstr` = u32 byte length followed by that many bytes. Encoding is ASCII in every sample.

### 3.2 Version-gated variable part

Fields follow `writer_version` in this order. Presence depends on `header_version`.

| Field | Present when | Layout | Meaning | Status |
|---|---|---|---|---|
| `extra_thumbs` | v = 2 | 3 × (u32 offset, u32 size) | Additional PNG thumbnails | VERIFIED (v2, 3 files) |
| `extra_thumbs` | v ≥ 3 | 4 × (u32 offset, u32 size) | Additional PNG thumbnails; unused slots have size 0 | INFERRED for v3 (only zeros seen except one file with 3 used slots; a reading of "3 pairs + 12 other bytes" is not excluded); VERIFIED v5, v7–v12 |
| `props` | v ≥ 3 | u32 count, then count × (lpstr key, lpstr value) | Free-form property pairs; fabric containers carry 7–10 human-readable descriptors (classification, colour, content, thickness, weight…); zero elsewhere | VERIFIED (all `.zfab` v7/v9/v12) |
| `aux_regions` | v = 4: 2 pairs; v = 5: 3 pairs; v ≥ 7: 4 pairs | n × (u32 offset, u32 size) | Purpose unknown; size 0 in every file seen; offsets point at the next region boundary or are 0 | VERIFIED layout; meaning UNKNOWN; v6 count UNKNOWN (no sample: 3 or 4) |
| `flag` | v ≥ 7 (v6 unknown) | u8 | 0 in 73 files, 1 in 1 file | UNKNOWN meaning |
| `blob_a` | v ≥ 8 | (u32 offset, u32 size) → region holding lpstr | JSON text; `{}` (written with newlines) or empty | VERIFIED layout; meaning UNKNOWN |
| `blob_b` | v ≥ 9 | (u32 offset, u32 size) → region holding lpstr | JSON compatibility/identity metadata (3.3) or empty | VERIFIED |
| `asset_name` | v ≥ 10 | lpstr (inline in header) | Empty in the sample project, `NULL` in avatar containers, an asset name in some pose presets | VERIFIED layout; meaning INFERRED |
| `blob_c` | v ≥ 11 | (u32 offset, u32 size) → region holding lpstr | 64 lowercase hex characters (32 bytes) in every v11/v12 file | VERIFIED layout; meaning UNKNOWN (3.4) |

v12 adds no header fields relative to v11 (VERIFIED: 11 v12 files parse with the v11 rule and end
exactly at `24 + header_rest_len`).

**Verification of the gating table.** With these rules the parser's computed header end equals
`24 + header_rest_len` for all 106 preset containers and every container nested in the sample.

### 3.3 Region order and contiguity

After the header, regions are packed with no gaps in this order: main thumbnail, extra
thumbnails (non-empty ones), `aux_regions` (non-empty ones), `blob_a`, `blob_b`, `blob_c`,
payload. VERIFIED for 107 files (all non-empty regions abut; the last ends at `payload_offset`).
Each blob region's first u32 equals region size minus 4 (VERIFIED: 63 `blob_a`, 61 `blob_b`,
26 `blob_c` regions).

**A reader never needs the variable part.** `payload_offset`/`payload_size` and the main
thumbnail pair sit at fixed offsets 24–39 in every version. A reader that only opens projects
can read the 40-byte prefix, check the magic, and seek to the payload. The variable part matters
for metadata display and for writing.

`blob_b` JSON (sample ZPRJ; values redacted, key structure VERIFIED by JSON parse):

| Key path | Type | Notes |
|---|---|---|
| `compatibility.sw` | object | `id`, `name` (= `writer_product`), `majorVersion`, `minorVersion`, `patchVersion`, `revisionVersion` (= `writer_version`) |
| `compatibility.colorwayCompatibilityVersion` | int | 0 |
| `compatibility.sceneAvatarList[]` | object | `id` (avatar template id), `hasSkinSuit`, `skeletonVersion`, `topologyVersion` |
| `compatibility.sceneGarment` | object | `hasSkinSuit` |
| `compatibility.compatibleAvatar` | object | avatar containers only |
| `closetIdList[]`, `rootClosetId`, `uniqueId`, `avatarList[].closetId`, `accessoryList[].closetId`, `posList[].{closetId,uniqueId}` | 32-hex strings | **Account/cloud-library identifiers; treat as sensitive** |

The executable's string table contains further sibling keys (fabric, button, zipper, trim and
topstitch lists) that the sample does not use.

### 3.4 `blob_c` (64 hex characters)

Differs between files whose `blob_b` is byte-identical, so it depends on the file content or is
random per save. It is **not** the plain SHA-256, SHA3-256 or BLAKE2s of: any contiguous byte range
of a 922-byte nested container, any contiguous range of its decoded inner member, the container
with `blob_c` zeroed, set to ASCII zeros or removed, or the payload, header, thumbnail, JSON or
member concatenation of the sample project (VERIFIED negative, by exhaustive hashing in the scratch
parser). Alternatives not excluded: a keyed MAC, a hash over data not stored contiguously, or a
random save identifier. **Readers ignore it. Whether the reference application rejects a file with
a wrong value is unknown (Q3); writers are blocked on this.**

### 3.5 Container type tags

Tags seen in files: `ZPRJ`, `ZPAC`, `AVT`, `POS`, `VMP`, `VLP`, `VRP`, `FAB`, `ARR`, `PAN`, `STP`,
`MSTP`, `PTP`, `SAP`, `BTN`, `BTH`, `ZPU`, `ZSL`, `ZSS`, `ZST`, `ZTH`. The executable's tag table
also lists `AVS`, `MEA`, `ANM`, `MTN`, `ZFAB`, `TCO`, `CMP`, `CMT`, `PSP`, `SEW`, `SSP`, `TAP`, `ZACS`,
`SST`, `ZBLC`, `ZMDR`, `ZCMR`, `ZSD`, `ZPL`, `ZREST`, `SAMD` (not seen in files; layout presumed
identical). Note `.zfab` files carry tag `FAB`, not `ZFAB`.

## 4. Layer 2: payload archive

| Property | Observation | Status |
|---|---|---|
| Payload kind | ZIP archive for ZPRJ, ZPAC, AVT, VMP, VLP, VRP, FAB, BTN, BTH, STP, MSTP, PTP, SAP, ZPU/ZSL/ZSS/ZST/ZTH; a bare keyed record for POS; a different, older positional encoding for ARR and PAN | VERIFIED (all preset files) |
| Offset base | ZIP-internal offsets (local header offsets, central directory offset) are relative to `payload_offset`, not to file start | VERIFIED (EOCD central-directory offset + `payload_offset` = actual central directory) |
| Entry order | Local headers are contiguous from payload start; central directory follows immediately; EOCD (no comment) ends exactly at file end | VERIFIED (sample: 0 unexplained bytes) |
| Compression | Method 8 (raw deflate) for every member, including already-compressed JPEG/PNG | VERIFIED |
| Deflate parameters | Recompressing each member with zlib raw deflate, level 6, window 15, memLevel 8, default strategy reproduces the stored stream **byte-identically** for all 13 top-level members | VERIFIED (zlib 1.2-family; another deflate implementation may differ) |
| Local header | "version needed" 45; a ZIP64 extended-information extra field (ID 0x0001, 16 bytes) whose two u64 values are **zero**; real sizes are in the 32-bit fields | VERIFIED (sample v11). The v3 preset project uses version 20 and no extra field |
| Central directory | Version made by 0 (MS-DOS), version needed 20, no extra fields, no comments | VERIFIED |
| Flags | General-purpose flags 0: no data descriptors, no encryption, no UTF-8 name flag | VERIFIED |
| Names | ASCII in samples; non-ASCII name encoding UNKNOWN (no flag bit 11 seen) | UNKNOWN |
| Size limit | Header offsets are 32-bit; an executable string states projects over 2 GB cannot be saved as one file | INFERRED (signed 32-bit limit) |

A general ZIP reader that tolerates prepended data (or is handed the payload slice) reads the
archive correctly; Python's standard `zipfile` did so unmodified (VERIFIED).

**`clofiles.json`** (present in every v11 ZIP level): a JSON object mapping each sibling member
name to the absolute path the file had on the saving machine. **Contains local user paths (PII).**
Not needed for loading (INFERRED: every reference in the records uses bare member names, 6.1).
Do not reproduce it on re-save.

## 5. Layer 4: keyed-record encoding

Most non-image members are one *record* in this encoding. It is self-describing, so a generic
decoder walks every file without schema knowledge.

### 5.1 Record

| Part | Layout |
|---|---|
| `n` | u8: number of entries (0–255; maximum seen 114) |
| `key_len[n]` | n × u8 |
| `type[n]` | n × u8 type codes (5.3) |
| `value_len[n]` | n × u32 |
| entries | n × (key bytes, value bytes), interleaved, in the same order |

An empty record is the single byte `00`. Keys are ASCII, at most 48 bytes seen, never empty,
never duplicated within a record, and in no sorted order (only 1 of about 164,000 records with
more than 2 keys happened to be sorted). Readers look keys up by name and must not depend on
position. **VERIFIED**: about 164,000 records across the sample's members decode with every
record and list ending exactly at its declared length and every member consumed exactly.

### 5.2 Containers inside values

| Type | Layout |
|---|---|
| list (20) | u32 `count`; if `count` = 0 nothing follows (4 bytes total); else u8 `elem_type`, `count` × u32 element lengths, then the elements concatenated. Elements are any type, including lists (nested lists seen) and records |
| array (21) | u32 `count`; if 0 nothing follows; else u8 `elem_type` then `count` fixed-size elements (no per-element lengths). Element types seen: 4, 5, 6, 10 |

VERIFIED (`size == 5 + count × element_size` for all of the roughly 304,600 arrays in the sample).

### 5.3 Type codes

| Code | Value encoding | Size | Usual key prefix | Status |
|---|---|---|---|---|
| 1 | bool | 1 | `b`, `is` | VERIFIED |
| 4 | i32 (also enumerations) | 4 | `i`, `en`, `enum` | VERIFIED |
| 5 | u32 | 4 | `ui` | VERIFIED |
| 6 | f32 | 4 | `f` | VERIFIED |
| 7 | f64 | 8 | `f`, `d` | VERIFIED |
| 8 | raw byte string | var | `s` | VERIFIED layout; distinct from 15 in an unknown way |
| 10 | 2 × f32 | 8 | `v2` | VERIFIED |
| 11 | 3 × f32 | 12 | `v3`, `vec3` | VERIFIED |
| 12 | 4 × f32 | 16 | `v4` | VERIFIED |
| 13 | 3×3 f32 matrix | 36 | `m3` | VERIFIED size; element order (row/column major) UNKNOWN |
| 14 | 4×4 f32 matrix | 64 | `m4` | VERIFIED size; identity samples show 1.0 at elements 0, 5, 10, 15; translation position UNKNOWN |
| 15 | string / byte array | var | `qs` (text), `ba` (binary) | VERIFIED; no length prefix or terminator inside the value |
| 20 | list | var | `list` | VERIFIED |
| 21 | array | var | `arr`, `array` | VERIFIED |
| 22 | record | var | `map`, or none | VERIFIED |

Codes 0, 2, 3, 9 and 16–19 were never seen (UNKNOWN; a reader should fail softly on them and keep
the raw bytes). The key prefix agrees with the type code in every observed case, but readers must
dispatch on the code.

**Text strings.** Most text fields appear twice: `X` and `XUTF8`. The `UTF8` form is UTF-8. In the
sample all 12,539 pairs are identical ASCII, so the encoding of the plain form (local code page,
Latin-1, UTF-8) is UNKNOWN (Q4). Read the `UTF8` form when present.

**Binary blobs (`ba` keys, type 15)** hold packed little-endian arrays of f32 or u32 whose element
counts come from sibling count fields (7.3, 8).

### 5.4 Round trip

Decoding to an ordered tree and re-encoding reproduces the garment record (2,483,825 bytes), the
avatar record (34,072,578 bytes) and the pose record (98,960 bytes) byte-identically (VERIFIED).
A writer that preserves entry order and raw values loses nothing.

## 6. Embedded assets: storage and references

### 6.1 Reference mechanism

Records refer to other members by **bare file name** (no directory), matched against member names
in the ZIP that contains the record, or in the parent ZIP for scene-level references. VERIFIED by
matching every string value in the sample's records against all member names:

| Referencing field (path) | Target |
|---|---|
| `.osw` → `listAvatarFilePath[]` | the `.avt` member of the project ZIP |
| `.osw` → `qsClothFilePath` | the `.zpac` member of the project ZIP |
| `.pac` → `…mapSeamMaterial/listTexture[]/qsFileName` | image in the `.zpac` ZIP |
| `.dan` → `…listMatMesh[]/mapMaterial/listTexture[]/qsFileName` | images in the `.avt` ZIP |
| `.vmp` → `qsBGFileName` | image in the `.vmp` ZIP |
| `.vlp` → `listVRayLight[]/qsHDRFileName` | Radiance `.hdr` in the `.vlp` ZIP |

Some stored images are not referenced by any string in the sample (for example a seam-puckering
PNG inside the `.zpac`); how they are bound is UNKNOWN.

### 6.2 Asset kinds

| Asset | Storage | Status |
|---|---|---|
| Textures | Plain JPEG/PNG/Radiance HDR files as ZIP members, stored as-is (deflated by ZIP) | VERIFIED |
| Thumbnails | PNG in container regions: main 512×512, extras 500×500 | VERIFIED |
| Garment geometry | Inline in the `.pac` record (7) | VERIFIED |
| Fabric | Inline in the `.pac` record as `listFabric[]` records. A standalone `.zfab` (container tag `FAB` → ZIP → `.fab` record + texture) shares 29 of its 32 top-level keys with an embedded fabric record, so a project does not need external `.zfab` files | VERIFIED (key overlap); INFERRED (no external dependency) |
| Avatar | Nested `.avt` container; mesh in the `.dan` record (8) | VERIFIED |
| Pose | `.pos` container inside `.zpac`; its record payload equals the `.pac`'s `mapPatternEditor/mapPose` value except for 1 byte | VERIFIED |

## 7. Garment record (`.pac` inside `.zpac`)

Top-level entries (sample; t = type code):

| Key | t | Content (decoded or INFERRED from names and structure) |
|---|---|---|
| `uiVersion`, `uiTSSVersion`, `uiSaveType` | 5 | Record schema versions (sample `uiVersion` = 1001) |
| `mapPatternEditor` | 22 | **The 2D pattern data: pieces, seams, pose** (95 % of the record) |
| `listFabric` | 20 | Fabric definitions (6.2) |
| `mapColorWay` | 22 | Colourways: per-colourway assignments of fabric, colour and UV transform to pattern pieces |
| `listClothFileInfo` | 20 | **Contains encryption-related fields; see section 11** |
| `mapGarmentInformation` | 22 | Free text and display order of metadata fields |
| `mapAvatar` | 22 | Avatar template id + resizing parameters |
| `mapSMP` | 22 | Copy of the simulation properties record (same layout as `.smp`) |
| `listTemplateSkinsuitPosition` | 20 | List of binary blobs (f32 data) |
| `mapObjectBrowserGroup`, `mapUserSettings`, `mapKeyFrame`, `mapMetaverseConverterMap`, `mapClothController`, `mapGarmentRiggingManager` | 22 | UI, animation and export state (not decoded) |
| `qsClothIDList(UTF8)` | 15 | Text |
| `listButtonHeadStyle`, `listButtonHoleStyle`, `listTopStitchStyleProperty`, `listPuckeringProperty`, `listGraphicStyle`, `listTrimObjectStyle`, `listZipperStyle`, `listButtonHeadStyleMap`, `listResGarmentItemList` | 20 | Empty in sample |

### 7.1 `mapPatternEditor`

| Key | t | Content |
|---|---|---|
| `mapPatternList/listPattern[]` | 20→22 | One record per pattern piece (8 in sample) |
| `mapPatternList/listInstance[]`, `arrSymmetricIndex` | | Piece instancing/symmetry |
| `mapSeamLinePairGroup` (+ `…WithHalfSymmetry` duplicate) | 22 | Seams (`listSeamLinePairGroup[]`); not decoded beyond structure |
| `mapPose` | 22 | Avatar pose (6.2) |
| `mapBrushMaterial`, `mapEditLinkPairGroup`, `mapPatternBlockManager`, `mapPlacementOnBondFabric` | 22 | Not decoded |
| `uiMaxGID` | 5 | Highest id handed out |
| `v2UVGuideBoxMin/Max`, `v2RulerCenterPosition` | 10 | 2D editor state |
| about 25 lists (`listZipper`, `listPiping`, `listButtonArbiter`, `listTrimObject`, …) | 20 | Empty in sample; layout UNKNOWN |

### 7.2 Pattern piece (`listPattern[]` element)

| Key | t | Content | Status |
|---|---|---|---|
| `mapShape2D` | 22 | Piece outline (7.2.1) | VERIFIED structure |
| `mapFabricShape2D` | 22 | Fabric index, grain line, `m3LtoUV`, and the 2D simulation mesh `mapMesh2D` (7.3) | VERIFIED structure |
| `baPosition3D` | 15 | f32 × 3 per mesh vertex: draped 3D positions | VERIFIED (size = 12 × `uiVertexCount2D` for all 8 pieces) |
| `baFaceMasking` | 15 | One byte per element; length does not equal the triangle count | INFERRED per-face flags; count relation UNKNOWN |
| `m4OffsetMatrix` | 14 | Placement transform | INFERRED |
| `listDummyShape[]` | 20→22 | Further shape records (internal lines?) | UNKNOWN |
| `mapOriginPatternPhysicalProperty`, `mapPatternDynamics`, `mapArrange`, `mapSymmetry`, `mapElement` | 22 | Physical-property overrides, arrangement, symmetry, name/visibility | Not decoded |
| `qsUuid(UTF8)` | 15 | 38-character braced UUID | VERIFIED |
| many `b…`/`ui…`/`f…` scalars | | Visibility, flags, quantities | Self-describing names; semantics not verified |

#### 7.2.1 Outline (`mapShape2D`)

| Key | Content | Status |
|---|---|---|
| `listPoint[]` | Corner points; each has `v2Position` (type 10), `uiID`, `arrSizeSpecificPosition` (array, grading), `iGradeRuleIdentifier` | VERIFIED structure |
| `listLine[]` | Edges; `uiStartPointIndex`, `uiEndPointIndex` index `listPoint`; edges form one closed loop (each edge starts where the previous ended; the last returns to point 0) | VERIFIED for all 8 pieces |
| `listLine[]/listPoint[]` | Interior control points of a curved edge (`v2Position`, `bHandleBinded`, `arrPointSizeSpec`); absent or empty for straight edges; `uiCtrlPointCnt` sometimes present | VERIFIED structure; **curve type (Bézier order, spline kind) UNKNOWN (Q5)** |
| `listLine[]/listMeshPoint[]` | Indices (`uiMeshPointIndex`) of 2D mesh vertices lying on the edge | INFERRED from names and value ranges |
| `listLine[]/iLineType`, `mapGID` | Edge kind; id record (`uiPatternGID`, `uiLineGID`, `sFilePath` = **absolute path of an imported source file, PII**) | Layout VERIFIED |
| `mapTransformer2D/m3Matrix` | Piece 2D transform | INFERRED |

Units: the coordinate magnitudes are consistent with millimetres; UNKNOWN until checked against a
known garment (Q6).

### 7.3 2D simulation mesh (`mapFabricShape2D/mapMesh2D`)

| Key | Content | Status |
|---|---|---|
| `uiVertexCount2D`, `uiTriangleCount`, `uiBaseVertexCount`, `uiBaseTriangleCount` | Counts | VERIFIED |
| `baTri`, `baBaseTri` | u32 × 3 per triangle (vertex indices) | VERIFIED (size = 12 × triangle count, 8/8 pieces) |
| `baRest`, `baTex` | f32 × 2 per vertex: rest-state 2D positions; texture coordinates | VERIFIED size (8 × vertex count); meaning INFERRED from names |
| `listMeshPointList[][]` | Per-edge mesh-point lists | Structure VERIFIED |

## 8. Avatar record (`.dan` inside `.avt`)

| Key | t | Content |
|---|---|---|
| `mapTransformer3D` | 22 | Scene graph: nested `listChildrenTransformer3D[]` (9 levels seen), each with `listMatShape[]` |
| `listSkinController[]` | 20→22 | Skinning data (`mapMesh/baPosition`, `baIndex`, `baInitPosition`, `baTriangleIndexList`, …) |
| `mapInitPoseData`, `mapDefaultAvatarRoot`, `listArr`, `listPan`, `mapResizingAvatar`, `mapModelParameter`, `mapStyleConfig`, `mapConvertingInfo` | | Pose, arrangement points/volumes, sizing; not decoded |
| `qsAvatarID`, `qsAvatarName`, `qsName`, `qsProductVersion`, `qsUuid` (+ `UTF8`) | 15 | Identification |
| `qsClosetId(UTF8)`, `listPosClosetIdList` | | Cloud-library ids (sensitive) |

Mesh layout (`listMatShape[]/mapShape`), a source/index scheme:

| Key | Content | Status |
|---|---|---|
| `listSource[]` | `{enPurpose, enType, enDataType, uiCount, baArray}`; `baArray` = `uiCount` × `enType` f32 values. `enDataType` 0 = position (3 floats), 1 = normal (3), 3 = texture coordinate (2) | VERIFIED sizes (27/27 sources); data-type meanings INFERRED from `iPositionSourceIndex` = 0 and `iNormalSourceIndex` = 1 |
| `listIndexedMesh[]` | `baPositionIndex` (u32 per corner), `arrayIndexLength` (corners per polygon; all 3 in the sample), `uiIndexCount`, `bQuadMesh`, `listTexCoordIndex`, material links | VERIFIED: max position index < position count; sum of `arrayIndexLength` = index count |
| `listMatMesh[]/mapMaterial` | Colours (`v4Ambient`, …) and `listTexture[]/qsFileName` (6.1) | Structure VERIFIED |

## 9. Small members

| Member | Format | Content | Status |
|---|---|---|---|
| `.osw` | record | Scene manifest: avatar and garment file references (6.1), counts/links (`uiAvatarCount`, `uiClothLink`…), animation parameters, `background2D` | VERIFIED structure; **the entry point** (INFERRED) |
| `.cpt` | record | Camera: `Fov`, `Near`, `Far`, film offsets, exposure, `m4LockedTransform`, white balance | VERIFIED |
| `.smp` | record | Simulation step settings (`fEntireTimeStep`, `uiSubStepCount`, `mapDeforMarvelProperty`) | VERIFIED structure |
| `.vmp`/`.vlp`/`.vrp` inner | record | Render, light and renderer presets | VERIFIED structure |
| `.cmt` | text | Fields separated by the 4-character token `\|^^\|`: `Version: 1`, `Type: n`, then 16 decimal floats (4×4 camera matrix), then an empty field | VERIFIED |
| `.cmp` | text | Same separator: `Version: 1`, `Mode: n`, 3 floats | VERIFIED |
| `.xml` | XML 1.0, UTF-8, CRLF | Root `Environment Version="5.0"`: `Wind`, two `Light`, ground and background settings | VERIFIED |
| `clofiles.json` | JSON | Member-name to absolute-path map (section 4) | VERIFIED |

## 10. Versioning and forward compatibility

* Three independent version axes: the container `header_version` (1–12 seen), the writer
  application version (header and `blob_b`), and per-record `uiVersion`-style fields
  (`.osw` 13, `.pac` 1001, `.dan` 9, `.pos` 100 in the sample). VERIFIED values.
* The keyed-record encoding is the forward-compatibility mechanism: unknown keys can be skipped
  by length, absent keys take defaults. This is what lets one reader open files from many
  application versions (INFERRED from design; the sample and presets parse with one decoder across
  container versions 3–12).
* Older containers (v1/v2 `SAP`, `FAB`; all `ARR`/`PAN`) contain members in a different positional
  encoding (u32 version, then length-prefixed strings). Not analysed: no project member uses it in
  the samples. `.zprj` at header v3 (2017) already uses the keyed-record encoding (VERIFIED).
* Structural changes between v3 and v11 projects: v11 adds the avatar, garment and preset
  containers, `clofiles.json`, the ZIP64 placeholder extras, metadata blobs and extra thumbnails.

## 11. Encryption and protection observations (BLOCKED)

* **No payload in the sample is encrypted.** Every member decodes as plaintext; ZIP encryption
  flags are clear. VERIFIED.
* **BLOCKED: `listClothFileInfo[]` in the garment record** holds `qsEncKey`/`qsEncKeyUTF8`
  (260-character text from a restricted character set) and `sEncKey2` (type 8, 96 or 160 bytes).
  The executable's string table shows a general-purpose cryptography library (cipher-mode and
  HMAC error strings) and an unexplained constant string next to these field names, so the values
  are INFERRED to be ciphertext or key material. Per the stop rule, these values were **not** decoded, the constant was not
  extracted or tried, and the code using them was not examined. Opening the garment does not need
  them (geometry, fabrics and colourways are plaintext). Readers keep them as opaque bytes and
  writers copy them unchanged.
* `listFabric[]/listFabricFileInfo[]` holds plaintext provenance fields (owner, supplier, date, time,
  client version, and an account user id, which is sensitive).
* `blob_c` (3.4) may be a keyed integrity value. Unresolved; not investigated further for the same
  reason.

## 12. Minimal valid file

The smallest real project seen is the preset empty project `<install>/Preset/Project/CLO/Untitled.Zprj`
(10,554 bytes): container v3, 3 thumbnails, a ZIP with 7 members (background PNG, `.osw`, `.xml`,
`.cmt`, `.cmp`, `.cpt`, `.smp`), no avatar, garment or `clofiles.json`. VERIFIED (0 unexplained
bytes, all CRCs pass).

A minimal v11 file for a writer would therefore be (INFERRED; acceptance by the reference
application UNTESTED, Q2/Q3): 40-byte prefix + author + reserved + product + version + 4 empty
thumb pairs + props count 0 + 4 empty aux pairs + flag 0 + `blob_a`/`blob_b`/`blob_c` + one PNG
thumbnail + a ZIP containing at least `.osw` and the camera, environment and simulation members.

## 13. Test vectors (sample project)

Sample: `reference-samples/MV2_Performance Long-Sleeve T-Shirt.zprj`, 44,750,894 bytes,
SHA-256 `08c1f753a681999bfd0fa60143a4a4464d6031c6a63bfcc51fe259aaacb05f1c`.

Container regions (absolute offsets; SHA-256 of exactly those bytes):

| Region | Offset | Length | SHA-256 |
|---|---|---|---|
| header (v11) | 0 | 225 | `b0238719f6145a4a6aa34caa8b7194ed61d2616c436d6c6339f02272c8f3cbd6` |
| main thumbnail | 225 | 69,205 | `383d612fb7d7dd099163b04180781cdd3dfa4e57edba499248b7350f0e7d36b9` |
| extra thumbnail 1 | 69,430 | 65,356 | `19d67b621f19616173db74843ba4c2465dc470b554cca4218eaa92b21a0339b4` |
| extra thumbnail 2 | 134,786 | 39,174 | `5957683ddf0b4c0b62be1f6a874afc09e48e05d1a4be6e427d650d4338786a2d` |
| extra thumbnail 3 | 173,960 | 59,531 | `c3ea16e539c14b62c27214bc8af040edfd0a0988c01d57984c58c01eedfdc1d0` |
| extra thumbnail 4 | 233,491 | 0 | (empty) |
| `blob_a` | 233,491 | 8 | `20a30893ba88bc02637cdc2b7a42fe026001d870e0b009032389337febfbef44` |
| `blob_b` | 233,499 | 806 | `ab444d14132a08a6fc572853ed152b793dc5d1592fb5b7d2e22594e2bb03a450` |
| `blob_c` | 234,305 | 68 | `b0f180d27a74d9decec819ab62769bf40d02f16e691f055b843cfbb96cad5a21` |
| payload (ZIP) | 234,373 | 44,516,521 | (sum of the ZIP parts below) |
| ZIP central directory | 44,749,801 | 1,071 | `f0edca151538593e47a9e94b10c923e4697ce0ba6dfbf35af2d1385cb844fc97` |
| ZIP end record | 44,750,872 | 22 | `8a937c221145ac9c9dcde5d1abb79f83e8d694179a00bc74e63521a37c62e8f8` |

Header field values: `header_version` 11, `header_rest_len` 201, `writer_version` (2024, 2, 120, 51681).

Decompressed members (compressed size / uncompressed size / SHA-256 of uncompressed bytes):

| Member | Comp. | Uncomp. | SHA-256 |
|---|---|---|---|
| `img_3dwindow_bg_Modelist.png` | 923 | 1,274 | `6407bbd58c93f1c487479fc0473c321a8490ecea6c1a00a20fb74371c1de8258` |
| `<base>.osw` | 479 | 1,113 | `84ebff07207cc212054ef6ff35663bdb509bd1af0e383135a4bfe7ce74b48040` |
| `<base>.xml` | 677 | 2,536 | `d4213891efadbd31a8d797235c73030d121aa3923a36d8574efef59cdfa4aa2f` |
| `<base>.cmt` | 79 | 179 | `771ee0e343f7ae83ef7227df8c885fb8c2b6c200ffb50c027afdc06a0f87d8bd` |
| `<base>.cmp` | 41 | 63 | `bb82fdd657fe305620d03e8be58f39289660b13ca2f5f5b9a9ca2d1bc1d1b236` |
| `<base>.cpt` | 346 | 626 | `8d82c1261f911ae2f38f95bd04762804c930e0f91a2f6715965174d3993be565` |
| `<base>_0.avt` | 41,750,720 | 42,120,639 | `352aea3fdb76133ac34c9676d79d35a4eccac290a0e86f22a9936c10891967fe` |
| `<base>_0.avt` → `<base>_0.dan` | 12,295,476 | 34,072,578 | `7555d24dca2aafd4f79be3ce332c1601c1d080b3a4aad933c98c48890741744a` |
| `<base>.zpac` | 716,835 | 726,908 | `e65f85b55795d7217bc1059807b233626ae53fb33e76062d9dea2874e542a29e` |
| `<base>.zpac` → `<base>.pac` | 438,627 | 2,483,825 | `f675ede63e0226dd3cc957443ff3df4867b4ec7d8406e9463d71d6726d2a2159` |
| `<base>.zpac` → `<base>.pos` | 54,593 | 135,451 | `bec488ecca5fca8b95cb3213f169f28aac26eed1eaabb28be4601e5dedcf780b` |
| `<base>.smp` | 464 | 897 | `cdc8c4874e4f7aafff9e6d94a1c282b58310f74e1cb82aa3a680108c56c29153` |
| `<base>.vmp` | 416,816 | 416,904 | `59f2102c58a05556dbf5e851a540204a3200a2347dc0b6d04b09c3b439c710c5` |
| `<base>.vlp` | 1,626,030 | 1,627,403 | `ef9acbf2791734304e1f9ad361dd6b8fd78a57553c304a8f7fbf17bda13b3df9` |
| `<base>.vrp` | 638 | 922 | `650c8162e4df4a573a0a996152fcc74cd4a1a846a1fd90c2c8f7485f73fd9c8e` |
| `<base>.vrp` → `<base>.vrp` (record) | 187 | 261 | `72fca7a02c6d5e1ef403a4b317c1017757d7e12946f43bacd300a1a870085d17` |
| `clofiles.json` | 257 | 1,822 | `9d15471ae900a93f7be4be6416e49541115c03c5f5d7f1783af084c5f67eb716` |

Structural counts for reader tests: the garment record has 8 pattern pieces with 2D-mesh vertex
counts 791, 507, 807, 801, 510, 1122, 1153, 281 and outline point counts 7, 6, 12, 7, 6, 10, 8, 10;
the avatar record has 9 mesh shapes (`mapShape`), the first with 5,885 positions.

## 14. Coverage and confidence

**Byte coverage (VERIFIED):** 44,750,894 of 44,750,894 bytes (100 %) of the sample are attributed to
a defined region (header, thumbnails, blobs, ZIP local headers, ZIP data, central directory, end
record) with 0 gaps and 0 overlaps; the same holds inside each nested container (`.avt`, `.zpac`,
`.pos`, `.vmp`, `.vlp`, `.vrp`) and the v3 preset project. Every ZIP member's CRC-32 and size
check. Of the 75.2 MB of decompressed leaf data, 48.7 % is keyed-record encoding (100 % decoded
structurally), 50.6 % standard image formats (JPEG, PNG, Radiance HDR), 0.7 % container
headers/thumbnails, under 0.1 % XML/JSON/text.

**Semantic coverage** is far lower: field meanings come from key names plus the size and index
checks listed. Pattern outlines, 2D/3D meshes, avatar meshes and texture references are
cross-checked; most other subtrees are catalogued by name only.

| Area | Confidence |
|---|---|
| Container prefix (offsets 0–39), region contiguity, header length rule | VERIFIED |
| Version gating v1–v5, v7–v12 | VERIFIED (v3 thumb-slot count INFERRED; v6 UNKNOWN) |
| ZIP layer, deflate parameters | VERIFIED |
| Keyed-record grammar, type codes seen, round trip | VERIFIED |
| Asset reference by bare member name | VERIFIED (6 reference kinds) |
| Pattern piece outline topology and mesh array sizes | VERIFIED |
| Curve interpolation, units, matrix element order | UNKNOWN |
| `created_aux`, `reserved_a`, `aux_regions`, `flag`, `blob_a`, `blob_c` | UNKNOWN |
| Encryption-key fields | BLOCKED (not analysed) |
| Plain (non-`UTF8`) string encoding | UNKNOWN |
| Older positional encoding (ARR/PAN, v1–v2 members) | Not analysed (out of project scope) |

## 15. Open questions

Each needs a decision or a controlled experiment. Experiments that need the reference application
need a signed-in session (user action).

| # | Question | Resolving experiment |
|---|---|---|
| Q1 | Is quoting on-disk record key strings (sections 7–9) acceptable under the clean-room rule? They are file data and needed for lookup, not identifiers from code | User decision |
| Q2 | Does the application open a file this spec's minimal layout describes? | Write a minimal v11 file with Seamwright's writer and open it |
| Q3 | Is `blob_c` checked on load, and what is it? | Change one hex digit of `blob_c` in a copy of a saved file and open it. If rejected, writing is blocked until resolved without key extraction |
| Q4 | Encoding of plain (non-`UTF8`) strings and of ZIP member names | Save a project whose piece and file names contain non-ASCII characters; compare the two string forms |
| Q5 | Curve type of `listLine[]/listPoint[]` control points | Draw a known cubic curve (2 handles) and a known spline in the application; compare stored points |
| Q6 | Units and axis conventions (2D mm? 3D y-up?), matrix element order | Save a rectangle of known size at a known placement |
| Q7 | Meaning of `created_aux`, `reserved_a`, `aux_regions`, `flag`, `blob_a`; v6 layout | Find a v6 file; save files with different options and diff headers |
| Q8 | Projects with several garments or avatars: member naming (`_1.avt`?) and `.osw` lists | Save a project with two avatars and two garments |
| Q9 | How unreferenced images (seam-puckering PNG) are bound | Rename the member and observe the load result |
| Q10 | `baFaceMasking` length relation; `listDummyShape` role | Compare pieces with known internal lines and masks |

## 16. Recommended Rust reader architecture

Types and strategy only. Adding any dependency (for example a ZIP or deflate crate) needs the
user's consent under the project rules.

* **Layering mirrors the format.** One module per layer: container, archive, keyed record,
  typed schema views. Each layer takes a byte slice and returns borrowed views, so a 45 MB project
  is not copied (memory-map or read once).
* **`ContainerHeader`**: `tag: [u8; 11]`, `version: u32`, `thumb: Region`, `payload: Region`,
  `created_ms`/`modified_ms: i64` plus raw aux values, `author`, `writer_product`,
  `writer_version: [u32; 4]`, and an `Option` per version-gated field. Parse the 40-byte prefix
  eagerly; parse the variable part through a single version-gate table (section 3.2) and check that
  it ends at `24 + header_rest_len`. On failure fall back to prefix-only mode instead of rejecting,
  because the payload is still reachable.
* **`Payload`**: enum `{ Archive(slice), Record(slice), Legacy(slice) }`, chosen by content (`PK\x03\x04`
  signature, else record). Archive offsets are relative to the payload slice.
* **Keyed-record decoder**: lazy cursor API. `Record` holds an entry table
  `(key: &[u8], type: TypeCode, value: &[u8])` built in one pass over the header arrays, so a
  lookup by key is cheap and unvisited subtrees cost nothing. `Value` decoding is on demand:
  scalars, fixed vectors and matrices; `List` and `Array` iterators; nested `Record`. Unknown type
  codes yield `Value::Opaque(code, bytes)`, never an error.
* **Typed views** (`Project`, `SceneManifest`, `Garment`, `PatternPiece`, `Outline`, `Mesh2D`,
  `Avatar`, `MeshSource`, `Fabric`) wrap a `Record` and expose fields by key with explicit defaults.
  They are where key strings live, in one table per view, so a format change touches one place.
* **Lossless round trip** for writing: keep the original ordered entry list and the raw bytes of
  any subtree not modified; re-encode only edited subtrees. Copy encryption-key fields and unknown
  header fields verbatim.
* **Untrusted-input hardening**: every length checked against the enclosing slice before use;
  a nesting-depth limit (observed maximum 36 when every list and record level counts; allow margin); count × element-size
  overflow checks; a decompressed-size cap per ZIP member; no recursion on attacker-controlled
  depth without the limit.
* **Asset resolution**: resolve bare member names against the containing archive first, then the
  parent archive. Never use `clofiles.json` paths.
* **Tests**: fixtures stay out of the repository (third-party sample). Use the hashes and counts in
  section 13 as assertions behind an opt-in test that reads the sample from a configured path, plus
  synthetic files built by Seamwright's own writer for always-on tests.
