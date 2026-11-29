// SPDX-FileCopyrightText: Copyright (c) 2022-2026 Yegor Bugayenko
// SPDX-License-Identifier: MIT

mod common;

use crate::common::compiler::compile_one;
use anyhow::Result;
use predicates::boolean::PredicateBooleanExt;
use tempfile::TempDir;

#[test]
fn dataizes_simple_program() -> Result<()> {
    let tmp = TempDir::new()?;
    let first = tmp.path().join("first.reo");
    compile_one(
        "
        F η0 foo
        F η1
        Δ η1 d0-bf-d1-80-d0-b8-d0-b2-d0-b5-d1-82
        P η0 foo η1
        ",
        first.clone(),
    )?;
    let dump = tmp.path().join("d.reo");
    assert_cmd::Command::cargo_bin("reo")
        .unwrap()
        .arg("dataize")
        .arg("--dump")
        .arg(dump.as_os_str())
        .arg(first.as_os_str())
        .arg("foo")
        .assert()
        .success()
        .stdout("D0-BF-D1-80-D0-B8-D0-B2-D0-B5-D1-82\n");
    assert!(dump.exists());
    Ok(())
}

#[test]
fn dumps_after_mistake() -> Result<()> {
    let tmp = TempDir::new()?;
    let first = tmp.path().join("first.reo");
    compile_one("F η0", first.clone())?;
    let dump = tmp.path().join("d1.reo");
    assert_cmd::Command::cargo_bin("reo")
        .unwrap()
        .arg("dataize")
        .arg("--dump")
        .arg(dump.as_os_str())
        .arg(first.as_os_str())
        .arg("ν42")
        .assert()
        .failure();
    assert!(dump.exists());
    Ok(())
}

#[test]
fn dataizes_with_fixed_capacity() -> Result<()> {
    let tmp = TempDir::new()?;
    let first = tmp.path().join("first.reo");
    compile_one("F η0 foo\nF η1\nΔ η1 2A\nP η0 foo η1", first.clone())?;
    assert_cmd::Command::cargo_bin("reo")
        .unwrap()
        .arg("dataize")
        .arg("--capacity=16")
        .arg(first.as_os_str())
        .arg("foo")
        .assert()
        .success()
        .stdout("2A\n");
    Ok(())
}

#[test]
fn fails_with_too_small_capacity() -> Result<()> {
    let tmp = TempDir::new()?;
    let first = tmp.path().join("first.reo");
    compile_one("F η0 foo\nF η1\nΔ η1 2A\nP η0 foo η1", first.clone())?;
    assert_cmd::Command::cargo_bin("reo")
        .unwrap()
        .arg("dataize")
        .arg("--capacity=2")
        .arg(first.as_os_str())
        .arg("foo")
        .assert()
        .failure()
        .stderr(predicates::str::contains("too small"));
    Ok(())
}

#[test]
fn prints_info_messages_when_verbose() -> Result<()> {
    let tmp = TempDir::new()?;
    let first = tmp.path().join("first.reo");
    compile_one("F η0 foo\nF η1\nΔ η1 2A\nP η0 foo η1", first.clone())?;
    assert_cmd::Command::cargo_bin("reo")
        .unwrap()
        .arg("dataize")
        .arg("--verbose")
        .arg(first.as_os_str())
        .arg("foo")
        .assert()
        .success()
        .stdout(predicates::str::contains("Dataization result, in"))
        .stdout(predicates::str::contains(
            "Dataization stats: 0 cells added",
        ))
        .stdout(predicates::str::contains(" atoms in REO"))
        .stdout(predicates::str::contains(" B (2 cells) in "))
        .stdout(predicates::str::contains(" edges each) for the graph ("))
        .stdout(predicates::str::contains("B in memory)"));
    Ok(())
}

#[test]
fn prints_stats_when_graph_is_full() -> Result<()> {
    let tmp = TempDir::new()?;
    let first = tmp.path().join("first.reo");
    compile_one(
        "F η0 foo\nF η1 x φ\nD η4 η1 x\nP η1 φ η4\nF η2\nΔ η2 2A\nA η3 η1 x η2\nP η0 foo η3",
        first.clone(),
    )?;
    assert_cmd::Command::cargo_bin("reo")
        .unwrap()
        .arg("dataize")
        .arg("--verbose")
        .arg("--capacity=6")
        .arg(first.as_os_str())
        .arg("foo")
        .assert()
        .failure()
        .stderr(predicates::str::contains("The graph is full"))
        .stdout(predicates::str::contains("6 of 6 cells used (100%)"));
    Ok(())
}

#[test]
fn prints_unknown_atoms_when_verbose() -> Result<()> {
    let tmp = TempDir::new()?;
    let first = tmp.path().join("first.reo");
    compile_one(
        "F η0 foo bar\nF η1\nΔ η1 2A\nP η0 foo η1\nF η2\nλ η2 L_nowhere\nP η0 bar η2",
        first.clone(),
    )?;
    assert_cmd::Command::cargo_bin("reo")
        .unwrap()
        .arg("dataize")
        .arg("--verbose")
        .arg(first.as_os_str())
        .arg("foo")
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "The graph refers to 1 atoms, 1 of them are not in REO\n",
        ))
        .stdout(predicates::str::contains("L_nowhere").not());
    Ok(())
}

#[test]
fn prints_names_of_unknown_atoms_when_tracing() -> Result<()> {
    let tmp = TempDir::new()?;
    let first = tmp.path().join("first.reo");
    compile_one(
        "F η0 foo bar\nF η1\nΔ η1 2A\nP η0 foo η1\nF η2\nλ η2 L_nowhere\nP η0 bar η2",
        first.clone(),
    )?;
    assert_cmd::Command::cargo_bin("reo")
        .unwrap()
        .arg("dataize")
        .arg("--trace")
        .arg(first.as_os_str())
        .arg("foo")
        .assert()
        .success()
        .stdout(predicates::str::contains("The atoms not in REO: L_nowhere"));
    Ok(())
}
