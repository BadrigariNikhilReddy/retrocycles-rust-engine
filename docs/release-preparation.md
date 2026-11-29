# Integration preview release preparation

Proposed title: **Retrocycles – Rust Engine Integration Preview (Win32)**  
Proposed tag: `integration-preview-eca770e`

No public release has been created from this preparation work.

## What the executable is

The preview executable is the original Retrocycles / Armagetron Advanced C++
client rebuilt from upstream revision
`c8489cf5cf43316ec04b55cddb2cfe5165e02ba3`. It statically links the Arena
Engine Rust bridge. Only these original half-edge operations delegate to Rust:

- checked segment intersection;
- unchecked infinite-line intersection and near-parallel fallback.

Rendering, menus, HUD, input, audio, networking, game rules, cycle movement,
wall ownership, and most collision processing remain in the original C++
implementation. This preview is not a complete Rust engine replacement.

## Binary identity

The tested integrated executable is 4,834,332 bytes with SHA-256:

`7e2148979e04841fb9fd80d87cf6894c769978e5a34d78612994c4eea7ca1cf6`

The PE symbol table contains both
`arena_checked_half_edge_intersection` and
`arena_unchecked_half_edge_intersection`.

## Resource provenance

The packaged `config`, `language`, `models`, `resource`, `sound`, and
`textures` trees originate from the pinned GPL-covered upstream source and its
resource-generation process. The build-generated resource layout is produced
by `resource/Makefile.am` and `batch/make/sortresources.py` from the tracked
`resource/proto` inputs. Generated configuration and language files come from
tracked source templates.

The installed Retrocycles-specific `textures/title.png` has no matching file
in the pinned source tree and is excluded. The package uses upstream's tracked
`textures/title.jpg`; it does not silently substitute unrelated artwork.

No original executable, dedicated server executable, user profile, scores,
logs, or downloaded automatic resources are packaged.

The upstream repository distributes these resources alongside `COPYING.txt`
under GPL-2.0-or-later and includes author-specific map notices where present.
This establishes a strong redistribution basis for the source-controlled data.
It is not a substitute for legal advice.

## Runtime DLL audit

| File | Identified version | License | Provenance evidence |
| --- | --- | --- | --- |
| `SDL.dll` | SDL 1.2.14 | LGPL-2.1-or-later | PE version metadata and matching pinned winlibs source headers |
| `SDL_image.dll` | SDL_image 1.2.4 | LGPL-2.0-or-later | PE metadata and pinned source header |
| `SDL_mixer.dll` | SDL_mixer 1.2.6 | LGPL-2.0-or-later | PE metadata and pinned source header |
| `iconv.dll` | GNU libiconv 1.9/1.9.1 | LGPL-2.1-or-later | Byte-identical to pinned winlibs binary; PE metadata |
| `libxml2.dll` | libxml2 2.6.20 | MIT | Byte-identical to pinned winlibs binary; source version header |
| `libpng13.dll` | libpng 1.2.8 | libpng license | Byte-identical to pinned winlibs binary; PE/source metadata |
| `zlib1.dll` | zlib 1.2.3 | zlib license | Byte-identical to pinned winlibs binary; PE/source metadata |
| `jpeg.dll` | IJG JPEG 6b | IJG license | Byte-identical to pinned winlibs binary; source header |

The ZIP includes the exact license texts from the corresponding historical
source distributions. The separately checksummed source ZIP includes those
historical source archives.

## GPL corresponding source

The binary and source ZIPs must be uploaded together. The source ZIP contains:

- the Arena Engine release commit and bridge;
- the complete pinned original source;
- the integration patch and header;
- the Windows build program and instructions;
- pinned Windows build metadata and winlibs source;
- the source archives corresponding to all redistributed native DLLs.

GitHub's automatic source archive alone is not sufficient because it does not
contain the pinned original client and third-party corresponding sources.

## Reproducibility and testing status

- Local binary rebuild: passed with MinGW.org GCC 6.3.0 and the Rust
  `i686-pc-windows-gnu` target.
- Fresh-directory extraction: passed.
- SHA-256 manifest verification: passed for all packaged files.
- Independent launch from the extracted tree: passed to the first-run language
  screen without using the development asset directory.
- Clean-machine/VM test: not complete. Windows Sandbox and Hyper-V are not
  available in the current environment.
- GitHub Actions full-client reproduction: the workflow at
  `.github/workflows/integration-preview.yml` successfully builds the Win32
  Rust bridge and constructs the integrated original client with the Rust link.
  Packaging, smoke testing, and artifact upload steps remain to be verified
  in the CI environment.

## Publication gate

Do not publish until:

1. the source ZIP is regenerated from the final committed release-preparation
   revision;
2. a clean Windows VM successfully launches and starts a local game;
3. the full client is reproduced in CI or the release is clearly documented as
   a locally reproduced preview build;
4. binary and source checksums are recorded in `SHA256SUMS.txt`;
5. the owner explicitly approves publication.
