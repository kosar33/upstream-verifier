<!--
Copyright (c) 2026 Ilya <kosar.corp@gmail.com>
SPDX-License-Identifier: AGPL-3.0-only

This program is free software: you can redistribute it and/or modify
it under the terms of the GNU Affero General Public License as published by
the Free Software Foundation, version 3.

This program is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
GNU Affero General Public License for more details.

You should have received a copy of the GNU Affero General Public License
along with this program.  If not, see <https://www.gnu.org/licenses/>.
-->

# Third-party notices

`upstream-verifier` depends on third-party Rust crates pinned in
`Cargo.lock`. The inventory below was generated from `cargo metadata` and the
installed crate sources. All dependencies use permissive licenses (MIT,
Apache-2.0, BSD, ISC, Unicode-3.0, Zlib, CDLA-Permissive-2.0, CC0, Unlicense,
0BSD) or an `OR` choice that includes a permissive option; no dependency is
GPL/AGPL/SSPL-only. `r-efi` is `MIT OR Apache-2.0 OR LGPL-2.1-or-later`; the
project relies on the MIT/Apache option.

The full texts bundled by the crates are collected in
[THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt). Where a crate does not
bundle a license file, the file records the crate metadata and the upstream
repository; the SPDX expression is the authoritative identifier.

`lmfpd` is MIT-licensed; the crate does not bundle a license file, so its
upstream repository LICENSE text was fetched and included in
[THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt). The LMFPD reference bank
is downloaded at runtime by the SDK from its configured source and is not
redistributed in this repository. Its own terms apply to that data.

## Packages

| Package | Version | SPDX | Repository |
| --- | --- | --- | --- |
| `adler2` | 2.0.1 | `0BSD OR MIT OR Apache-2.0` | https://github.com/oyvindln/adler2 |
| `aho-corasick` | 1.1.5 | `Unlicense OR MIT` | https://github.com/BurntSushi/aho-corasick |
| `android_system_properties` | 0.1.7 | `MIT OR Apache-2.0` | https://github.com/nical/android_system_properties |
| `anstream` | 1.0.1 | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git |
| `anstyle` | 1.0.15 | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git |
| `anstyle-parse` | 1.0.1 | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git |
| `anstyle-query` | 1.1.6 | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git |
| `anstyle-wincon` | 3.0.12 | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git |
| `anyhow` | 1.0.105 | `MIT OR Apache-2.0` | https://github.com/dtolnay/anyhow |
| `autocfg` | 1.5.2 | `Apache-2.0 OR MIT` | https://github.com/cuviper/autocfg |
| `aws-lc-rs` | 1.20.0 | `ISC AND (Apache-2.0 OR ISC)` | https://github.com/aws/aws-lc-rs |
| `aws-lc-sys` | 0.48.0 | `ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0)` | https://github.com/aws/aws-lc-rs |
| `base64` | 0.22.1 | `MIT OR Apache-2.0` | https://github.com/marshallpierce/rust-base64 |
| `base64` | 0.23.1 | `MIT OR Apache-2.0` | https://github.com/marshallpierce/rust-base64 |
| `block-buffer` | 0.10.4 | `MIT OR Apache-2.0` | https://github.com/RustCrypto/utils |
| `bumpalo` | 3.20.4 | `MIT OR Apache-2.0` | https://github.com/fitzgen/bumpalo |
| `bytes` | 1.12.2 | `MIT` | https://github.com/tokio-rs/bytes |
| `cc` | 1.15.0 | `MIT OR Apache-2.0` | https://github.com/rust-lang/cc-rs |
| `cfg-if` | 1.0.5 | `MIT OR Apache-2.0` | https://github.com/rust-lang/cfg-if |
| `chrono` | 0.4.46 | `MIT OR Apache-2.0` | https://github.com/chronotope/chrono |
| `clap` | 4.6.10 | `MIT OR Apache-2.0` | https://github.com/clap-rs/clap |
| `clap_builder` | 4.6.10 | `MIT OR Apache-2.0` | https://github.com/clap-rs/clap |
| `clap_derive` | 4.6.9 | `MIT OR Apache-2.0` | https://github.com/clap-rs/clap |
| `clap_lex` | 1.1.2 | `MIT OR Apache-2.0` | https://github.com/clap-rs/clap |
| `cmake` | 0.1.58 | `MIT OR Apache-2.0` | https://github.com/rust-lang/cmake-rs |
| `colorchoice` | 1.0.6 | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git |
| `core-foundation-sys` | 0.8.7 | `MIT OR Apache-2.0` | https://github.com/servo/core-foundation-rs |
| `cpufeatures` | 0.2.17 | `MIT OR Apache-2.0` | https://github.com/RustCrypto/utils |
| `crc32fast` | 1.5.6 | `MIT OR Apache-2.0` | https://github.com/srijs/rust-crc32fast |
| `crypto-common` | 0.1.7 | `MIT OR Apache-2.0` | https://github.com/RustCrypto/traits |
| `digest` | 0.10.7 | `MIT OR Apache-2.0` | https://github.com/RustCrypto/traits |
| `displaydoc` | 0.2.7 | `MIT OR Apache-2.0` | https://github.com/yaahc/displaydoc |
| `dunce` | 1.0.5 | `CC0-1.0 OR MIT-0 OR Apache-2.0` | https://gitlab.com/kornelski/dunce |
| `find-msvc-tools` | 0.1.18 | `MIT OR Apache-2.0` | https://github.com/rust-lang/cc-rs |
| `flate2` | 1.1.11 | `MIT OR Apache-2.0` | https://github.com/rust-lang/flate2-rs |
| `form_urlencoded` | 1.2.3 | `MIT OR Apache-2.0` | https://github.com/servo/rust-url |
| `futures-core` | 0.3.34 | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs |
| `futures-task` | 0.3.34 | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs |
| `futures-util` | 0.3.34 | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs |
| `generic-array` | 0.14.7 | `MIT` | https://github.com/fizyk20/generic-array.git |
| `getrandom` | 0.2.17 | `MIT OR Apache-2.0` | https://github.com/rust-random/getrandom |
| `getrandom` | 0.4.4 | `MIT OR Apache-2.0` | https://github.com/rust-random/getrandom |
| `heck` | 0.5.0 | `MIT OR Apache-2.0` | https://github.com/withoutboats/heck |
| `hex` | 0.4.3 | `MIT OR Apache-2.0` | https://github.com/KokaKiwi/rust-hex |
| `http` | 1.6.0 | `MIT OR Apache-2.0` | https://github.com/hyperium/http |
| `httparse` | 1.10.1 | `MIT OR Apache-2.0` | https://github.com/seanmonstar/httparse |
| `iana-time-zone` | 0.1.65 | `MIT OR Apache-2.0` | https://github.com/strawlab/iana-time-zone |
| `iana-time-zone-haiku` | 0.1.2 | `MIT OR Apache-2.0` | https://github.com/strawlab/iana-time-zone |
| `icu_collections` | 2.4.0 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_locale_core` | 2.4.0 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_normalizer` | 2.4.0 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_normalizer_data` | 2.4.0 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_properties` | 2.4.0 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_properties_data` | 2.4.0 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_provider` | 2.4.0 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `idna` | 1.1.0 | `MIT OR Apache-2.0` | https://github.com/servo/rust-url/ |
| `idna_adapter` | 1.2.2 | `Apache-2.0 OR MIT` | https://github.com/hsivonen/idna_adapter |
| `is_terminal_polyfill` | 1.70.2 | `MIT OR Apache-2.0` | https://github.com/polyfill-rs/is_terminal_polyfill |
| `itoa` | 1.0.19 | `MIT OR Apache-2.0` | https://github.com/dtolnay/itoa |
| `jobserver` | 0.1.36 | `MIT OR Apache-2.0` | https://github.com/rust-lang/jobserver-rs |
| `js-sys` | 0.3.107 | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys |
| `libc` | 0.2.192 | `MIT OR Apache-2.0` | https://github.com/rust-lang/libc |
| `litemap` | 0.8.3 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `lmfpd` | 0.4.0 | `MIT` | https://github.com/Ikaleio/dubias |
| `log` | 0.4.35 | `MIT OR Apache-2.0` | https://github.com/rust-lang/log |
| `memchr` | 2.8.4 | `Unlicense OR MIT` | https://github.com/BurntSushi/memchr |
| `miniz_oxide` | 0.9.1 | `MIT OR Zlib OR Apache-2.0` | https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide |
| `num-traits` | 0.2.19 | `MIT OR Apache-2.0` | https://github.com/rust-num/num-traits |
| `once_cell` | 1.21.4 | `MIT OR Apache-2.0` | https://github.com/matklad/once_cell |
| `once_cell_polyfill` | 1.70.2 | `MIT OR Apache-2.0` | https://github.com/polyfill-rs/once_cell_polyfill |
| `percent-encoding` | 2.3.2 | `MIT OR Apache-2.0` | https://github.com/servo/rust-url/ |
| `pin-project-lite` | 0.2.19 | `Apache-2.0 OR MIT` | https://github.com/taiki-e/pin-project-lite |
| `pkg-config` | 0.3.34 | `MIT OR Apache-2.0` | https://github.com/rust-lang/pkg-config-rs |
| `potential_utf` | 0.1.6 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `ppv-lite86` | 0.2.21 | `MIT OR Apache-2.0` | https://github.com/cryptocorrosion/cryptocorrosion |
| `proc-macro2` | 1.0.107 | `MIT OR Apache-2.0` | https://github.com/dtolnay/proc-macro2 |
| `quote` | 1.0.47 | `MIT OR Apache-2.0` | https://github.com/dtolnay/quote |
| `r-efi` | 7.2.0 | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | https://github.com/r-efi/r-efi |
| `rand` | 0.8.8 | `MIT OR Apache-2.0` | https://github.com/rust-random/rand |
| `rand_chacha` | 0.3.1 | `MIT OR Apache-2.0` | https://github.com/rust-random/rand |
| `rand_core` | 0.6.4 | `MIT OR Apache-2.0` | https://github.com/rust-random/rand |
| `regex` | 1.13.2 | `MIT OR Apache-2.0` | https://github.com/rust-lang/regex |
| `regex-automata` | 0.4.19 | `MIT OR Apache-2.0` | https://github.com/rust-lang/regex |
| `regex-syntax` | 0.8.12 | `MIT OR Apache-2.0` | https://github.com/rust-lang/regex |
| `ring` | 0.17.14 | `Apache-2.0 AND ISC` | https://github.com/briansmith/ring |
| `rustls` | 0.23.49 | `Apache-2.0 OR ISC OR MIT` | https://github.com/rustls/rustls |
| `rustls-pki-types` | 1.16.0 | `MIT OR Apache-2.0` | https://github.com/rustls/pki-types |
| `rustls-webpki` | 0.103.17 | `ISC` | https://github.com/rustls/webpki |
| `rustversion` | 1.0.23 | `MIT OR Apache-2.0` | https://github.com/dtolnay/rustversion |
| `ruzstd` | 0.9.1 | `MIT` | https://github.com/KillingSpark/zstd-rs |
| `serde` | 1.0.230 | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| `serde_core` | 1.0.230 | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| `serde_derive` | 1.0.230 | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| `serde_json` | 1.0.157 | `MIT OR Apache-2.0` | https://github.com/serde-rs/json |
| `sha2` | 0.10.9 | `MIT OR Apache-2.0` | https://github.com/RustCrypto/hashes |
| `shlex` | 2.0.1 | `MIT OR Apache-2.0` | https://github.com/comex/rust-shlex |
| `simd-adler32` | 0.3.10 | `MIT` | https://github.com/mcountryman/simd-adler32 |
| `slab` | 0.4.12 | `MIT` | https://github.com/tokio-rs/slab |
| `smallvec` | 1.16.7 | `MIT OR Apache-2.0` | https://github.com/smallvec/smallvec |
| `stable_deref_trait` | 1.2.1 | `MIT OR Apache-2.0` | https://github.com/storyyeller/stable_deref_trait |
| `strsim` | 0.11.1 | `MIT` | https://github.com/rapidfuzz/strsim-rs |
| `subtle` | 2.6.1 | `BSD-3-Clause` | https://github.com/dalek-cryptography/subtle |
| `syn` | 2.0.119 | `MIT OR Apache-2.0` | https://github.com/dtolnay/syn |
| `syn` | 3.0.10 | `MIT OR Apache-2.0` | https://github.com/dtolnay/syn |
| `synstructure` | 0.14.0 | `MIT` | https://github.com/mystor/synstructure |
| `tinystr` | 0.8.5 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `twox-hash` | 2.1.5 | `MIT` | https://github.com/shepmaster/twox-hash |
| `typenum` | 1.20.1 | `MIT OR Apache-2.0` | https://github.com/paholg/typenum |
| `unicode-ident` | 1.0.27 | `(MIT OR Apache-2.0) AND Unicode-3.0` | https://github.com/dtolnay/unicode-ident |
| `untrusted` | 0.9.0 | `ISC` | https://github.com/briansmith/untrusted |
| `ureq` | 2.12.1 | `MIT OR Apache-2.0` | https://github.com/algesten/ureq |
| `ureq` | 3.6.0 | `MIT OR Apache-2.0` | https://github.com/algesten/ureq |
| `ureq-proto` | 0.7.2 | `MIT OR Apache-2.0` | https://github.com/algesten/ureq-proto |
| `url` | 2.5.9 | `MIT OR Apache-2.0` | https://github.com/servo/rust-url |
| `utf8-zero` | 0.8.1 | `MIT OR Apache-2.0` | https://github.com/algesten/utf8-zero |
| `utf8_iter` | 1.1.0 | `Apache-2.0 OR MIT` | https://github.com/hsivonen/utf8_iter |
| `utf8parse` | 0.2.2 | `Apache-2.0 OR MIT` | https://github.com/alacritty/vte |
| `utf_types` | 1.0.0 | `Apache-2.0 OR MIT` | https://github.com/hsivonen/utf_types |
| `uuid` | 1.30.0 | `Apache-2.0 OR MIT` | https://github.com/uuid-rs/uuid |
| `version_check` | 0.9.5 | `MIT/Apache-2.0` | https://github.com/SergioBenitez/version_check |
| `wasi` | 0.11.1+wasi-snapshot-preview1 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/bytecodealliance/wasi |
| `wasm-bindgen` | 0.2.130 | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen |
| `wasm-bindgen-macro` | 0.2.130 | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro |
| `wasm-bindgen-macro-support` | 0.2.130 | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support |
| `wasm-bindgen-shared` | 0.2.130 | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared |
| `webpki-roots` | 0.26.11 | `CDLA-Permissive-2.0` | https://github.com/rustls/webpki-roots |
| `webpki-roots` | 1.0.12 | `CDLA-Permissive-2.0` | https://github.com/rustls/webpki-roots |
| `windows-core` | 0.62.2 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-implement` | 0.60.2 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-interface` | 0.59.3 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-link` | 0.101.0 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-link` | 0.2.1 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-result` | 0.4.1 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-strings` | 0.5.1 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-sys` | 0.101.0 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-sys` | 0.52.0 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-targets` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_aarch64_gnullvm` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_aarch64_msvc` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_i686_gnu` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_i686_gnullvm` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_i686_msvc` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_x86_64_gnu` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_x86_64_gnullvm` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_x86_64_msvc` | 0.52.6 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `writeable` | 0.6.4 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `yoke` | 0.8.4 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `yoke-derive` | 0.8.4 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zerocopy` | 0.8.66 | `BSD-2-Clause OR Apache-2.0 OR MIT` | https://github.com/google/zerocopy |
| `zerocopy-derive` | 0.8.66 | `BSD-2-Clause OR Apache-2.0 OR MIT` | https://github.com/google/zerocopy |
| `zerofrom` | 0.1.8 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zerofrom-derive` | 0.1.8 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zeroize` | 1.9.2 | `Apache-2.0 OR MIT` | https://github.com/RustCrypto/utils |
| `zerotrie` | 0.2.5 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zerovec` | 0.11.9 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zerovec-derive` | 0.11.7 | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zlib-rs` | 0.6.10 | `Zlib` | https://github.com/trifectatechfoundation/zlib-rs |
| `zmij` | 1.0.23 | `MIT` | https://github.com/dtolnay/zmij |

## License summary

- `(MIT OR Apache-2.0) AND Unicode-3.0`: 1
- `0BSD OR MIT OR Apache-2.0`: 1
- `Apache-2.0 AND ISC`: 1
- `Apache-2.0 OR ISC OR MIT`: 1
- `Apache-2.0 OR MIT`: 8
- `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT`: 1
- `BSD-2-Clause OR Apache-2.0 OR MIT`: 2
- `BSD-3-Clause`: 1
- `CC0-1.0 OR MIT-0 OR Apache-2.0`: 1
- `CDLA-Permissive-2.0`: 2
- `ISC`: 2
- `ISC AND (Apache-2.0 OR ISC)`: 1
- `ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0)`: 1
- `MIT`: 10
- `MIT OR Apache-2.0`: 101
- `MIT OR Apache-2.0 OR LGPL-2.1-or-later`: 1
- `MIT OR Zlib OR Apache-2.0`: 1
- `MIT/Apache-2.0`: 1
- `Unicode-3.0`: 18
- `Unlicense OR MIT`: 2
- `Zlib`: 1

The `assets/image_probe.png` image and all original source files in this
repository are authored by Ilya and licensed under AGPL-3.0-only, except the
reference tasks and third-party material identified in their own notices.
