// SPDX-FileCopyrightText: Copyright (c) 2022-2026 Yegor Bugayenko
// SPDX-License-Identifier: MIT

use std::fmt;

/// What a [`crate::Universe`] has done since it was made.
///
/// The counters only grow, through all dataizations of the Universe,
/// including the ones that atoms start themselves.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Stats {
    /// The number of cells taken from the graph since the start.
    pub cells: usize,
    /// How many of them became formations.
    pub formations: usize,
    /// How many of them became dispatches.
    pub dispatches: usize,
    /// How many of them became applications.
    pub applications: usize,
    /// How many of them became terminations.
    pub terminations: usize,
    /// The number of cells in the graph, now.
    pub used: usize,
    /// The number of cells the graph may have.
    pub capacity: usize,
    /// The number of formations copied, with all cells inside them.
    pub copies: usize,
    /// The number of applications evaluated, each to a new copy.
    pub applied: usize,
    /// The number of atoms called.
    pub atoms: usize,
    /// The number of attributes memoized in closed formations.
    pub memos: usize,
    /// The deepest recursion reached.
    pub depth: usize,
    /// The deepest recursion allowed.
    pub max_depth: usize,
}

impl fmt::Display for Stats {
    /// Print the stats in one line, like
    /// `120 cells added (40 formations, ...), 1200 of 100000 cells used (1%), ...`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} cells added ({} formations, {} dispatches, {} applications, {} terminations), \
             {} of {} cells used ({}%), {} copies, {} applied, {} atom calls, {} memos, \
             recursion depth {} of {}",
            self.cells,
            self.formations,
            self.dispatches,
            self.applications,
            self.terminations,
            self.used,
            self.capacity,
            self.used * 100 / self.capacity.max(1),
            self.copies,
            self.applied,
            self.atoms,
            self.memos,
            self.depth,
            self.max_depth,
        )
    }
}

#[test]
fn prints_stats_in_one_line() {
    let s = Stats {
        cells: 7,
        formations: 4,
        dispatches: 2,
        applications: 1,
        used: 50,
        capacity: 200,
        copies: 3,
        applied: 1,
        atoms: 2,
        memos: 5,
        depth: 9,
        max_depth: 256,
        ..Stats::default()
    };
    assert_eq!(
        "7 cells added (4 formations, 2 dispatches, 1 applications, 0 terminations), \
         50 of 200 cells used (25%), 3 copies, 1 applied, 2 atom calls, 5 memos, \
         recursion depth 9 of 256",
        s.to_string()
    );
}
