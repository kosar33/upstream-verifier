// =====================================================================================================================
// Copyright (c) 2026 Ilya <kosar.corp@gmail.com>
// SPDX-License-Identifier: AGPL-3.0-only
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as published by
// the Free Software Foundation, version 3.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.
// =====================================================================================================================

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=asm/fnv1a64.S");

    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_arch != "x86_64" || target_os != "linux" {
        println!("cargo:warning=assembly checksum is x86_64-linux only; using the Rust fallback");
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR is set"));
    let obj = out_dir.join("fnv1a64.o");
    let lib = out_dir.join("libasm_checksum.a");

    let status = Command::new("cc")
        .args(["-c", "asm/fnv1a64.S", "-o"])
        .arg(&obj)
        .status()
        .expect("failed to invoke the C compiler for asm/fnv1a64.S");
    assert!(status.success(), "assembly compilation failed");

    let status = Command::new("ar")
        .args(["rcs"])
        .arg(&lib)
        .arg(&obj)
        .status()
        .expect("failed to invoke ar");
    assert!(status.success(), "archiving assembly object failed");

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=asm_checksum");
}
