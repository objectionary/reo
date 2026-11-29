// SPDX-FileCopyrightText: Copyright (c) 2022-2026 Yegor Bugayenko
// SPDX-License-Identifier: MIT

use anyhow::{bail, Context, Result};
use glob::glob;
use log::debug;
use reo::Graph;
use std::path::Path;
use std::sync::Mutex;

/// Only one test at a time may build target/runtime.reo, while others
/// wait for it, instead of loading it half-built.
static BUILDING: Mutex<()> = Mutex::new(());

/// Load target/runtime.reo, building it from the .sodg files in
/// target/eo/sodg/, which `make` prints, if it is not there yet.
pub fn load_runtime() -> Result<Graph> {
    let _guard = BUILDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let pack = Path::new("target/runtime.reo");
    if !pack.exists() {
        build_runtime(pack)?;
    }
    Graph::load(pack)
}

/// Compile all .sodg files in target/eo/sodg/ and merge them into
/// the `pack`, through a temporary file, so that a failed build never
/// leaves a half-built pack behind.
fn build_runtime(pack: &Path) -> Result<()> {
    let sources = Path::new("target/eo/sodg");
    let target = Path::new("target/eo/reo");
    let mut total = 0;
    for f in glob(format!("{}/**/*.sodg", sources.display()).as_str())? {
        let src = f?;
        if src.is_dir() {
            continue;
        }
        total += 1;
        let rel = src.as_path().strip_prefix(sources)?.with_extension("reo");
        let bin = target.join(rel);
        let parent = bin
            .parent()
            .context(format!("Can't get parent of {}", bin.display()))?;
        fsutils::mkdir(parent.to_str().unwrap());
        assert_cmd::Command::cargo_bin("reo")?
            .arg("compile")
            .arg(src.as_os_str())
            .arg(bin.as_os_str())
            .assert()
            .success();
        debug!("compiled {}", bin.display());
    }
    if total == 0 {
        bail!(
            "There are no .sodg files in {}, run `make` first",
            sources.display()
        );
    }
    let tmp = pack.with_extension("reo.tmp");
    assert_cmd::Command::cargo_bin("reo")?
        .arg("empty")
        .arg(tmp.as_os_str())
        .assert()
        .success();
    for f in glob(format!("{}/**/*.reo", target.display()).as_str())? {
        let bin = f?;
        if bin.is_dir() {
            continue;
        }
        assert_cmd::Command::cargo_bin("reo")?
            .arg("merge")
            .arg(tmp.as_os_str())
            .arg(bin.as_os_str())
            .assert()
            .success();
        debug!("merged {}", bin.display());
    }
    std::fs::rename(&tmp, pack)?;
    Ok(())
}

#[test]
fn loads_runtime() -> Result<()> {
    let g = load_runtime()?;
    assert!(!g.is_empty());
    Ok(())
}
