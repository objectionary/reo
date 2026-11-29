// SPDX-FileCopyrightText: Copyright (c) 2022-2026 Yegor Bugayenko
// SPDX-License-Identifier: MIT

use anyhow::{anyhow, bail, Context, Result};
use log::debug;
use sodg::{Hex, Kind, Label, Script, Sodg};
use std::cmp;
use std::collections::{HashMap, HashSet};
use std::mem::{size_of, MaybeUninit};

/// The maximum number of edges a single cell of the [`Graph`] may have.
///
/// A formation needs an edge per attribute.
pub const EDGES: usize = 256;

/// The graph of objects, which [`crate::Universe`] evaluates.
pub type Graph = Sodg<EDGES>;

/// The number of bytes a single cell of a [`Graph`] takes in memory,
/// whether it is used or not.
///
/// The type of a cell is private in sodg, so its layout is mirrored
/// here: the kind, the attributes, the Δ- and λ-assets, and the room
/// for all [`EDGES`] edges, which takes almost all of it, inside the
/// `Option` that the graph keeps for every cell.
///
/// ```
/// assert!(reo::cell_size() > reo::EDGES * 48);
/// ```
#[must_use]
pub const fn cell_size() -> usize {
    #[allow(dead_code)]
    struct Edges {
        len: usize,
        pairs: [MaybeUninit<(Label, usize)>; EDGES],
    }
    #[allow(dead_code)]
    struct Cell {
        made: bool,
        kind: Kind,
        attrs: Vec<Label>,
        data: Option<Hex>,
        lambda: Option<String>,
        edges: Edges,
    }
    size_of::<Option<Cell>>()
}

/// The smallest capacity of a [`Graph`] made here.
const MIN_CAPACITY: usize = 16;

/// The edge from a dispatch or an application to its base or proto.
pub(crate) const PI: Label = Label::Greek('π');

/// The attribute of a decorated object.
pub(crate) const PHI: Label = Label::Greek('φ');

/// The attribute of a parent object.
pub(crate) const RHO: Label = Label::Greek('ρ');

/// Deploy the text printed by `phino sodg` to a new [`Graph`].
///
/// The graph is checked by [`validate`], so a script with positional
/// attributes, like `α0`, is rejected:
///
/// ```
/// let g = reo::deploy("F η0 foo\nF η1\nΔ η1 2A\nP η0 foo η1").unwrap();
/// assert_eq!(2, g.len());
/// assert!(reo::deploy("F η0 α0").is_err());
/// ```
///
/// The λ-asset `Package`, which `phino sodg` gives to a package, is
/// not deployed, since for REO a package is just a formation. Otherwise,
/// when the package `Φ.number` from `number/abs.sodg` is merged with
/// the object `Φ.number` from `number.sodg`, the object gets the atom
/// `Package` and can't be dataized:
///
/// ```
/// let g = reo::deploy("F η0 number\nF η1 abs\nλ η1 Package\nP η0 number η1").unwrap();
/// assert_eq!(None, g.atom(1));
/// ```
///
/// # Errors
///
/// If the script can't be parsed, uses positional attributes,
/// or gives a cell more than [`EDGES`] edges.
pub fn deploy(txt: &str) -> Result<Graph> {
    check_edges(txt)?;
    let mut g = Graph::empty(capacity_for(txt));
    let total = Script::from_str(&without_packages(txt)).deploy_to(&mut g)?;
    debug!("Deployed {total} commands into {} cells", g.len());
    validate(&g)?;
    Ok(g)
}

/// Remove the commands `λ c Package` from the script, keeping the
/// numbers of all other lines, so that errors still point to them.
fn without_packages(txt: &str) -> String {
    txt.lines()
        .map(|line| {
            let cmd = line.split_once('#').map_or(line, |(before, _)| before);
            let parts: Vec<&str> = cmd.split_whitespace().collect();
            if matches!(parts.as_slice(), ["λ", _, "Package"]) {
                ""
            } else {
                line
            }
        })
        .collect::<Vec<&str>>()
        .join("\n")
}

/// Make sure the graph doesn't use positional attributes, like `α0`,
/// which REO doesn't support.
///
/// # Errors
///
/// If a positional attribute is found, the error names the cell.
pub fn validate(g: &Graph) -> Result<()> {
    let mut keys = g.keys();
    keys.sort_unstable();
    for c in keys {
        let mut labels: Vec<Label> = g.attrs(c).to_vec();
        labels.extend(g.kids(c).map(|(a, _)| *a));
        match g.kind(c) {
            Kind::Dispatch(a) | Kind::Application(a) => labels.push(a),
            Kind::Formation | Kind::Termination | Kind::Void => {}
        }
        if let Some(a) = labels.iter().find(|a| matches!(a, Label::Alpha(_))) {
            bail!("The positional attribute {a} of c{c} is not supported, use a named one");
        }
    }
    Ok(())
}

/// Make a copy of the graph with the capacity `cap`.
///
/// Every cell keeps its kind, its attributes, its edges, and its Δ- and
/// λ-assets. The cells are made one by one, in the order of their IDs,
/// so they keep their IDs too, unless there are holes between them,
/// for example, after [`Sodg::merge`] joins two cells into one: then
/// the cells after a hole get smaller IDs, while the root stays `c0`.
///
/// # Errors
///
/// If there is no root, a cell is not an object, an edge points
/// to an absent cell, or the cells don't fit into the capacity.
pub(crate) fn rebuilt(g: &Graph, cap: usize) -> Result<Graph> {
    rebuilt_with(g, cap, &HashMap::new())
}

/// Make a copy of the graph, like [`rebuilt`] does, giving the formations
/// in `attrs`, by their IDs in `g`, these attributes instead of their own.
fn rebuilt_with(g: &Graph, cap: usize, attrs: &HashMap<usize, Vec<Label>>) -> Result<Graph> {
    let mut keys = g.keys();
    keys.sort_unstable();
    if keys.first().is_some_and(|c| *c != 0) {
        bail!("There is no root c0 in the graph, it can't be rebuilt");
    }
    if let Some(c) = keys.iter().find(|c| g.kind(**c) == Kind::Void) {
        bail!("The cell c{c} is not an object, the graph can't be rebuilt");
    }
    if keys.len() > cap {
        bail!(
            "The graph has {} cells, they don't fit into the capacity of {cap}",
            keys.len()
        );
    }
    let ids: HashMap<usize, usize> = keys.iter().enumerate().map(|(i, c)| (*c, i)).collect();
    let to = |c: usize| {
        ids.get(&c)
            .copied()
            .with_context(|| format!("The cell c{c} is absent, the graph can't be rebuilt"))
    };
    let mut ng = Graph::empty(cap);
    for c in keys {
        let n = match g.kind(c) {
            Kind::Formation => ng.formation(attrs.get(&c).map_or(g.attrs(c), Vec::as_slice)),
            Kind::Dispatch(a) => ng.dispatch(to(g.kid(c, PI).unwrap_or(c))?, a),
            Kind::Application(a) => ng.application(
                to(g.kid(c, PI).unwrap_or(c))?,
                a,
                to(g.kid(c, a).unwrap_or(c))?,
            ),
            Kind::Termination => ng.termination(),
            Kind::Void => unreachable!(),
        };
        assert_eq!(ids[&c], n, "The cell c{c} was rebuilt as c{n}");
        if let Some(d) = g.data(c) {
            ng.delta(n, &d);
        }
        if let Some(name) = g.atom(c) {
            ng.lambda(n, name);
        }
        for (a, k) in g.kids(c) {
            ng.put(n, *a, to(*k)?);
        }
    }
    Ok(ng)
}

/// Merge the graph `right` into the graph `left`, matching their roots.
///
/// The attributes of the cells that were in `left` before the merge
/// are joined with the attributes of the cells merged into them.
///
/// # Errors
///
/// If the graphs can't be merged, for example, when a cell
/// would get more than [`EDGES`] edges.
pub fn merge(left: &Graph, right: &Graph) -> Result<Graph> {
    if left.kind(0) == Kind::Void {
        return Err(anyhow!("There is no root c0 in the graph to merge into"));
    }
    check_merge(left, right)?;
    let cap = left.len() + right.len() + MIN_CAPACITY;
    let mut g = rebuilt(left, cap)?;
    let before: Vec<(usize, Vec<Label>)> = g
        .keys()
        .into_iter()
        .filter(|c| g.kind(*c) == Kind::Formation)
        .map(|c| (c, g.attrs(c).to_vec()))
        .collect();
    g.merge(right, 0, 0)
        .context("Failed to merge the graphs, maybe they are not trees")?;
    let alive: HashSet<usize> = g.keys().into_iter().collect();
    let mut unions = HashMap::new();
    for (c, attrs) in before {
        if !alive.contains(&c) || g.kind(c) != Kind::Formation {
            continue;
        }
        let mut seen: HashSet<Label> = HashSet::new();
        let union: Vec<Label> = attrs
            .iter()
            .chain(g.attrs(c).iter())
            .filter(|a| seen.insert(**a))
            .copied()
            .collect();
        unions.insert(c, union);
    }
    let g = rebuilt_with(&g, cap, &unions)?;
    validate(&g)?;
    Ok(g)
}

/// Make sure no cell gets more than [`EDGES`] edges from the script,
/// since [`Sodg`] panics when a cell has no room for one more edge.
fn check_edges(txt: &str) -> Result<()> {
    let mut edges: HashMap<&str, HashSet<&str>> = HashMap::new();
    for line in txt.lines() {
        let cmd = line.split_once('#').map_or(line, |(before, _)| before);
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        match parts.as_slice() {
            ["P", c, a, _] => {
                edges.entry(c).or_default().insert(a);
            }
            ["D", c, _, _] => {
                edges.entry(c).or_default().insert("π");
            }
            ["A", c, _, a, _] => {
                let e = edges.entry(c).or_default();
                e.insert("π");
                e.insert(a);
            }
            _ => {}
        }
    }
    if let Some((c, e)) = edges.iter().find(|(_, e)| e.len() > EDGES) {
        bail!(
            "The cell {c} has {} edges, while no more than {EDGES} are allowed",
            e.len()
        );
    }
    Ok(())
}

/// Make sure no cell of `left` gets more than [`EDGES`] edges, when
/// `right` is merged into it, since [`Sodg`] panics when a cell
/// has no room for one more edge.
///
/// The cells of `right` are matched to the cells of `left` the same way
/// [`Sodg::merge`] does it: the roots are matched and then the kids
/// of matched cells are matched by their attributes.
fn check_merge(left: &Graph, right: &Graph) -> Result<()> {
    let mut seen = HashSet::new();
    let mut todo = vec![(0, 0)];
    while let Some((r, l)) = todo.pop() {
        if !seen.insert(r) {
            continue;
        }
        let mut labels: HashSet<Label> = left.kids(l).map(|(a, _)| *a).collect();
        for (a, k) in right.kids(r) {
            labels.insert(*a);
            if let Some(lk) = left.kid(l, *a) {
                todo.push((*k, lk));
            }
        }
        if labels.len() > EDGES {
            bail!(
                "The cell c{l} would have {} edges after the merge, while no more than {EDGES} are allowed",
                labels.len()
            );
        }
    }
    Ok(())
}

/// Calculate the capacity enough to deploy the script: every command
/// `F`, `D`, `A`, or `T` makes one cell.
fn capacity_for(txt: &str) -> usize {
    let cells = txt
        .lines()
        .filter(|line| {
            let cmd = line.split_once('#').map_or(*line, |(before, _)| before);
            matches!(cmd.split_whitespace().next(), Some("F" | "D" | "A" | "T"))
        })
        .count();
    cmp::max(MIN_CAPACITY, cells)
}

#[cfg(test)]
use std::str::FromStr;

#[test]
fn deploys_simple_script() -> Result<()> {
    let g = deploy("F η0 foo\nF η1\nΔ η1 00-2A\nP η0 foo η1")?;
    assert_eq!(2, g.len());
    assert_eq!(Some(1), g.kid(0, Label::from_str("foo")?));
    Ok(())
}

#[test]
fn rejects_positional_attribute() {
    let err = deploy("F η0 foo\nD η1 η0 x\nF η2\nA η3 η1 α0 η2\nP η0 foo η3").unwrap_err();
    assert!(
        err.to_string().contains("α0 of c3"),
        "Unexpected error: {err}"
    );
}

#[test]
fn rejects_positional_formation_attribute() {
    assert!(deploy("F η0 α1").is_err());
}

#[test]
fn rejects_numbers_as_names_of_cells() {
    let err = deploy("F 0 foo\nF 100\nP 0 foo 100").unwrap_err();
    assert!(
        format!("{err:#}").contains("must start with 'η'"),
        "{err:#}"
    );
}

#[test]
fn makes_cells_in_the_order_of_their_definition() -> Result<()> {
    let g = deploy("F η7 foo\nF η3\nΔ η3 2A\nP η7 foo η3")?;
    assert_eq!(Some(1), g.kid(0, Label::from_str("foo")?));
    assert_eq!(Some(Hex::from_slice(&[0x2A])), g.data(1));
    Ok(())
}

#[test]
fn rebuilds_with_larger_capacity() -> Result<()> {
    let g = deploy(
        "F η0 x y\nD η1 η0 x\nF η2\nA η3 η1 z η2\nΔ η2 00-00-00-00-00-00-00-2A\nλ η0 L_foo\nP η0 y η3",
    )?;
    let ng = rebuilt(&g, 1024)?;
    assert_eq!(g.len(), ng.len());
    assert_eq!(Kind::Application(Label::from_str("z")?), ng.kind(3));
    assert_eq!(Some(1), ng.kid(3, PI));
    assert_eq!(Some(2), ng.kid(3, Label::from_str("z")?));
    assert_eq!(Some("L_foo"), ng.atom(0));
    assert_eq!(42, ng.data(2).unwrap().to_i64()?);
    assert_eq!(Some(3), ng.kid(0, Label::from_str("y")?));
    Ok(())
}

#[test]
fn merges_two_graphs() -> Result<()> {
    let left = deploy("F η0 foo\nF η1\nΔ η1 2A\nP η0 foo η1")?;
    let right = deploy("F η0 bar\nF η1\nΔ η1 2B\nP η0 bar η1")?;
    let g = merge(&left, &right)?;
    assert_eq!(3, g.len());
    assert_eq!(
        vec!["foo", "bar"],
        g.attrs(0)
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    );
    Ok(())
}

#[test]
fn merges_graphs_with_dispatches_of_root() -> Result<()> {
    let left = deploy("F η0 bar\nF η1\nΔ η1 00-00-00-00-00-00-00-2A\nP η0 bar η1")?;
    let right = deploy("F η0 foo\nD η1 η0 bar\nP η0 foo η1")?;
    let mut empty = Graph::empty(MIN_CAPACITY);
    empty.formation(&[]);
    let g = merge(&merge(&empty, &left)?, &right)?;
    let mut uni = crate::Universe::from_graph(g)?;
    assert_eq!(42, uni.dataize("Φ.foo")?.to_i64()?);
    Ok(())
}

#[test]
fn merges_package_into_object_of_the_same_name() -> Result<()> {
    let object =
        deploy("F η0 num\nF η1 φ\nF η2\nΔ η2 00-00-00-00-00-00-00-2A\nP η1 φ η2\nP η0 num η1")?;
    let package =
        deploy("F η0 num\nF η1 abs # the package\nλ η1 Package\nF η2\nP η1 abs η2\nP η0 num η1")?;
    let mut empty = Graph::empty(MIN_CAPACITY);
    empty.formation(&[]);
    for g in [
        merge(&merge(&empty, &object)?, &package)?,
        merge(&merge(&empty, &package)?, &object)?,
    ] {
        let num = g.kid(0, Label::from_str("num")?).unwrap();
        assert_eq!(None, g.atom(num));
        let mut uni = crate::Universe::from_graph(g)?;
        assert_eq!(42, uni.dataize("Φ.num")?.to_i64()?);
    }
    Ok(())
}

#[test]
fn keeps_line_numbers_without_packages() {
    let err = deploy("F η0 x\nλ η0 Package\nP η0 x").unwrap_err();
    assert!(format!("{err:#}").contains("line no.3"), "{err:#}");
}

#[cfg(test)]
fn wide(attrs: std::ops::RangeInclusive<usize>) -> String {
    let mut txt = String::from("F η0");
    for i in attrs.clone() {
        txt.push_str(&format!(" a{i}"));
    }
    for i in attrs {
        txt.push_str(&format!("\nF η{i}\nP η0 a{i} η{i}"));
    }
    txt
}

#[test]
fn deploys_widest_formation() -> Result<()> {
    assert_eq!(EDGES + 1, deploy(&wide(1..=EDGES))?.len());
    Ok(())
}

#[test]
fn rejects_too_wide_formation() {
    let err = deploy(&wide(1..=EDGES + 1)).unwrap_err();
    assert!(
        err.to_string()
            .contains(&format!("The cell η0 has {} edges", EDGES + 1)),
        "Unexpected error: {err}"
    );
}

#[test]
fn rejects_too_wide_merge() -> Result<()> {
    let left = deploy(&wide(1..=EDGES))?;
    let right = deploy("F η0 extra\nF η1\nP η0 extra η1")?;
    let err = merge(&left, &right).unwrap_err();
    assert!(
        err.to_string()
            .contains(&format!("The cell c0 would have {} edges", EDGES + 1)),
        "Unexpected error: {err}"
    );
    assert_eq!(EDGES + 1, merge(&left, &left)?.len());
    Ok(())
}
