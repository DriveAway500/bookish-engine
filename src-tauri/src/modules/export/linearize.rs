//! Linearization of the canvas graph: a family of complete source-to-sink
//! routes that covers every arrow at minimum total length, with node ids as the
//! only tie-break and no arrow ever sacrificed (except the ones removed to break
//! cycles).
//!
//! The algorithm is specified in `MosaicPlus linearization, complete routes, no
//! repetition cap`. Section numbers in the comments refer to that document.
//!
//! This module is pure: it knows nothing about the project, the canvas file or
//! positions. Its input is `(ids, weights, arrows)` and its output is a
//! sequence of node occurrences. Nothing depends on the order in which the
//! input is given.

use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeSet, BinaryHeap};

use crate::modules::paths::ProjectPath;

/// An arrow of the canvas. `id` is its identity (a total order); `from` and
/// `to` index the node slices given to [`linearize`]. Parallel arrows must be
/// merged by the caller: two arrows between the same pair are one adjacency.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arrow {
    /// Identity of the arrow.
    pub id: u64,
    /// Index of the tail node.
    pub from: usize,
    /// Index of the head node.
    pub to: usize,
}

/// Result of [`linearize`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Linearization {
    /// The document: node occurrences (indices into the input nodes) in order.
    /// A node may occur many times; there is no deduplication.
    pub occurrences: Vec<usize>,
    /// The routes, in emission order. `occurrences` is their concatenation.
    pub routes: Vec<Vec<usize>>,
    /// Arrows (indices into the input arrows) removed to break cycles.
    pub removed: Vec<usize>,
    /// For every strongly connected component that had a cycle, its smallest node.
    pub cycle_starts: Vec<usize>,
    /// The smallest-id node of each block (weakly connected component), in
    /// block order.
    pub block_roots: Vec<usize>,
}

// ---- exact signed integers of fixed width -----------------------------------------------------
//
// Section 5 perturbs the costs to `c·β^m + β^(m-i)`, which needs about `m·log2(β)` bits. Two's
// complement on a fixed number of 64-bit limbs keeps the arithmetic exact without a dependency.

#[derive(Clone, PartialEq, Eq, Debug)]
struct Fx(Vec<u64>);

impl Fx {
    fn zero(width: usize) -> Self {
        Fx(vec![0; width])
    }

    fn from_u64(width: usize, value: u64) -> Self {
        let mut limbs = vec![0; width];
        if let Some(first) = limbs.first_mut() {
            *first = value;
        }
        Fx(limbs)
    }

    fn is_neg(&self) -> bool {
        self.0.last().is_some_and(|top| top >> 63 == 1)
    }

    fn add(&self, other: &Fx) -> Fx {
        let mut out = Vec::with_capacity(self.0.len());
        let mut carry = false;
        for (a, b) in self.0.iter().zip(&other.0) {
            let (s1, c1) = a.overflowing_add(*b);
            let (s2, c2) = s1.overflowing_add(u64::from(carry));
            out.push(s2);
            carry = c1 || c2;
        }
        Fx(out)
    }

    fn sub(&self, other: &Fx) -> Fx {
        let mut out = Vec::with_capacity(self.0.len());
        let mut borrow = false;
        for (a, b) in self.0.iter().zip(&other.0) {
            let (d1, b1) = a.overflowing_sub(*b);
            let (d2, b2) = d1.overflowing_sub(u64::from(borrow));
            out.push(d2);
            borrow = b1 || b2;
        }
        Fx(out)
    }

    fn neg(&self) -> Fx {
        Fx::zero(self.0.len()).sub(self)
    }

    /// `self * k` for a non-negative `self` that does not overflow the width.
    fn mul_small(&self, k: u64) -> Fx {
        let mut out = Vec::with_capacity(self.0.len());
        let mut carry: u128 = 0;
        for limb in &self.0 {
            let product = u128::from(*limb) * u128::from(k) + carry;
            out.push(product as u64);
            carry = product >> 64;
        }
        Fx(out)
    }
}

impl Ord for Fx {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.is_neg(), other.is_neg()) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            // Same sign: two's complement orders like unsigned, most significant limb first.
            _ => self.0.iter().rev().cmp(other.0.iter().rev()),
        }
    }
}
impl PartialOrd for Fx {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

// ---- min-cost flow (successive shortest paths with potentials) ---------------------------------

const INF_CAP: i64 = i64::MAX / 4;

struct Net {
    to: Vec<usize>,
    cap: Vec<i64>,
    cost: Vec<Fx>,
    adj: Vec<Vec<usize>>,
}

impl Net {
    fn new(nodes: usize) -> Self {
        Net {
            to: Vec::new(),
            cap: Vec::new(),
            cost: Vec::new(),
            adj: vec![Vec::new(); nodes],
        }
    }

    /// Adds `u → v` and its residual twin; returns the index of the forward arc.
    fn add(&mut self, u: usize, v: usize, cap: i64, cost: Fx) -> usize {
        let id = self.to.len();
        let back = cost.neg();
        self.to.push(v);
        self.cap.push(cap);
        self.cost.push(cost);
        self.to.push(u);
        self.cap.push(0);
        self.cost.push(back);
        if let Some(list) = self.adj.get_mut(u) {
            list.push(id);
        }
        if let Some(list) = self.adj.get_mut(v) {
            list.push(id + 1);
        }
        id
    }
}

/// Input of the excess problem (section 3): `g ≥ 0` per arrow with
/// `out_g(v) − in_g(v) = δ(v)` at internal nodes, free supply at sources and
/// free absorption at sinks, minimizing `Σ c(e)·g(e)`; among the optimal
/// solutions, the lexicographically smallest `(g(e₁), g(e₂), …)` (section 5).
struct Excess<'a> {
    /// Tail, head and cost `c(e)` of every arrow, **sorted by arrow id**.
    arrows: &'a [(usize, usize, u64)],
    delta: &'a [i64],
    source: &'a [bool],
    sink: &'a [bool],
    /// Nodes in topological order.
    topo: &'a [usize],
}

fn bits(x: u64) -> usize {
    (64 - x.leading_zeros()) as usize
}

fn canonical_excess(p: &Excess<'_>) -> Result<Vec<u64>, String> {
    let m = p.arrows.len();
    let n = p.delta.len();
    let internal = |v: usize| {
        !p.source.get(v).copied().unwrap_or(false) && !p.sink.get(v).copied().unwrap_or(false)
    };
    let forced: u64 = (0..n)
        .filter(|v| internal(*v))
        .map(|v| p.delta.get(v).copied().unwrap_or(0).unsigned_abs())
        .sum();
    if forced == 0 {
        return Ok(vec![0; m]); // balanced: f ≡ 1 is optimal (property 2)
    }

    // β = m + 1, c'(e_i) = c(e_i)·β^m + β^(m−i), i = 1..m (section 5).
    let beta = m as u64 + 1;
    let sum_c: u64 = p.arrows.iter().map(|a| a.2).sum();
    let width =
        (m * bits(beta) + bits(sum_c) + 2 * bits(forced) + bits(n as u64 + 2) + 80) / 64 + 2;
    let mut pow = Vec::with_capacity(m + 1);
    pow.push(Fx::from_u64(width, 1));
    for k in 1..=m {
        let next = pow
            .get(k - 1)
            .map(|prev| prev.mul_small(beta))
            .ok_or("power table")?;
        pow.push(next);
    }
    let top = pow.get(m).ok_or("power table")?;
    let mut perturbed = Vec::with_capacity(m);
    let mut total = Fx::zero(width);
    for (i, (_, _, c)) in p.arrows.iter().enumerate() {
        let low = pow.get(m - 1 - i).ok_or("power table")?; // β^(m−(i+1))
        let value = top.mul_small(*c).add(low);
        total = total.add(&value);
        perturbed.push(value);
    }
    // Forced arcs carry −M: larger than any real total, so every optimum saturates them.
    let big_m = total
        .add(&Fx::from_u64(width, 1))
        .mul_small(forced + 2)
        .neg();

    let (ss, tt) = (n, n + 1);
    let mut net = Net::new(n + 2);
    let mut arc_of = Vec::with_capacity(m);
    for (i, (u, v, _)) in p.arrows.iter().enumerate() {
        let cost = perturbed.get(i).cloned().ok_or("cost table")?;
        arc_of.push(net.add(*u, *v, INF_CAP, cost));
    }
    let mut forced_arcs = Vec::new();
    for v in 0..n {
        let d = p.delta.get(v).copied().unwrap_or(0);
        if internal(v) && d > 0 {
            forced_arcs.push(net.add(ss, v, d, big_m.clone()));
        } else if internal(v) && d < 0 {
            forced_arcs.push(net.add(v, tt, -d, big_m.clone()));
        }
        if p.source.get(v).copied().unwrap_or(false) {
            net.add(ss, v, INF_CAP, Fx::zero(width));
        }
        if p.sink.get(v).copied().unwrap_or(false) {
            net.add(v, tt, INF_CAP, Fx::zero(width));
        }
    }

    // Initial potentials: shortest distances from SS over the acyclic network (some costs are negative).
    let mut pot: Vec<Option<Fx>> = vec![None; n + 2];
    if let Some(slot) = pot.get_mut(ss) {
        *slot = Some(Fx::zero(width));
    }
    let order: Vec<usize> = std::iter::once(ss)
        .chain(p.topo.iter().copied())
        .chain(std::iter::once(tt))
        .collect();
    for u in order {
        let Some(du) = pot.get(u).cloned().flatten() else {
            continue;
        };
        for &a in net.adj.get(u).map(Vec::as_slice).unwrap_or(&[]) {
            if a % 2 == 1 || net.cap.get(a).copied().unwrap_or(0) <= 0 {
                continue;
            }
            let (Some(&v), Some(c)) = (net.to.get(a), net.cost.get(a)) else {
                continue;
            };
            let candidate = du.add(c);
            let better = match pot.get(v).and_then(Option::as_ref) {
                None => true,
                Some(old) => candidate < *old,
            };
            if better {
                if let Some(slot) = pot.get_mut(v) {
                    *slot = Some(candidate);
                }
            }
        }
    }
    let mut pot: Vec<Fx> = pot
        .into_iter()
        .map(|x| x.unwrap_or_else(|| Fx::zero(width)))
        .collect();

    loop {
        // Dijkstra on reduced costs (all ≥ 0).
        let mut dist: Vec<Option<Fx>> = vec![None; n + 2];
        let mut via: Vec<usize> = vec![usize::MAX; n + 2];
        let mut heap = BinaryHeap::new();
        if let Some(slot) = dist.get_mut(ss) {
            *slot = Some(Fx::zero(width));
        }
        heap.push(Reverse((Fx::zero(width), ss)));
        while let Some(Reverse((d, u))) = heap.pop() {
            if dist
                .get(u)
                .and_then(Option::as_ref)
                .is_some_and(|best| d > *best)
            {
                continue;
            }
            for &a in net.adj.get(u).map(Vec::as_slice).unwrap_or(&[]) {
                if net.cap.get(a).copied().unwrap_or(0) <= 0 {
                    continue;
                }
                let (Some(&v), Some(c)) = (net.to.get(a), net.cost.get(a)) else {
                    continue;
                };
                let (Some(pu), Some(pv)) = (pot.get(u), pot.get(v)) else {
                    continue;
                };
                let reduced = c.add(pu).sub(pv);
                let candidate = d.add(&reduced);
                let better = match dist.get(v).and_then(Option::as_ref) {
                    None => true,
                    Some(old) => candidate < *old,
                };
                if better {
                    if let Some(slot) = dist.get_mut(v) {
                        *slot = Some(candidate.clone());
                    }
                    if let Some(slot) = via.get_mut(v) {
                        *slot = a;
                    }
                    heap.push(Reverse((candidate, v)));
                }
            }
        }
        let Some(d_tt) = dist.get(tt).cloned().flatten() else {
            break;
        };
        let real = d_tt.add(pot.get(tt).ok_or("potential")?);
        if !real.is_neg() {
            break; // no augmenting path pays for itself
        }
        for (v, d) in dist.iter().enumerate() {
            if let (Some(d), Some(slot)) = (d, pot.get_mut(v)) {
                *slot = slot.add(d);
            }
        }
        // Augment by the bottleneck of the path.
        let mut bottleneck = INF_CAP;
        let mut v = tt;
        while v != ss {
            let a = via.get(v).copied().ok_or("path")?;
            bottleneck = bottleneck.min(net.cap.get(a).copied().ok_or("path")?);
            v = net.to.get(a ^ 1).copied().ok_or("path")?;
        }
        let mut v = tt;
        while v != ss {
            let a = via.get(v).copied().ok_or("path")?;
            if let Some(c) = net.cap.get_mut(a) {
                *c -= bottleneck;
            }
            if let Some(c) = net.cap.get_mut(a ^ 1) {
                *c += bottleneck;
            }
            v = net.to.get(a ^ 1).copied().ok_or("path")?;
        }
    }

    if forced_arcs
        .iter()
        .any(|a| net.cap.get(*a).copied().unwrap_or(1) != 0)
    {
        return Err("the excess of the graph cannot be routed".into());
    }
    arc_of
        .iter()
        .map(|a| {
            net.cap
                .get(a ^ 1)
                .copied()
                .and_then(|c| u64::try_from(c).ok())
                .ok_or_else(|| "negative flow".to_string())
        })
        .collect()
}

// ---- the algorithm ----------------------------------------------------------------------------

/// Linearizes the graph. `ids[i]` and `weights[i]` describe node `i`; `arrows`
/// refer to nodes by index. Node ids must be unique and so must arrow ids; the
/// result depends on ids and weights only, never on the order of the slices.
pub fn linearize(
    ids: &[ProjectPath],
    weights: &[usize],
    arrows: &[Arrow],
) -> Result<Linearization, String> {
    let n = ids.len();
    if weights.len() != n {
        return Err("weights do not match nodes".into());
    }
    // Work in id order: node index == rank, arrow index == rank by id.
    let mut by_id: Vec<usize> = (0..n).collect();
    by_id.sort_by(|a, b| ids.get(*a).cmp(&ids.get(*b)));
    let mut rank = vec![0usize; n];
    for (r, original) in by_id.iter().enumerate() {
        if let Some(slot) = rank.get_mut(*original) {
            *slot = r;
        }
    }
    let omega: Vec<u64> = by_id
        .iter()
        .map(|o| weights.get(*o).copied().unwrap_or(1).max(1) as u64)
        .collect();

    let mut arc_order: Vec<usize> = (0..arrows.len()).collect();
    arc_order.sort_by_key(|i| arrows.get(*i).map(|a| a.id));
    // (id, tail rank, head rank, original index)
    let mut all: Vec<(u64, usize, usize, usize)> = Vec::with_capacity(arrows.len());
    for original in &arc_order {
        let a = arrows.get(*original).ok_or("arrow")?;
        let (Some(&u), Some(&v)) = (rank.get(a.from), rank.get(a.to)) else {
            return Err("arrow endpoint out of range".into());
        };
        all.push((a.id, u, v, *original));
    }
    if all.windows(2).any(|w| matches!(w, [a, b] if a.0 == b.0)) {
        return Err("arrow ids are not unique".into());
    }

    // 1. Break cycles (section 7, step 1).
    let (alive, removed, cycle_starts) = break_cycles(n, &all);
    let removed_original: Vec<usize> = removed
        .iter()
        .filter_map(|i| all.get(*i).map(|a| a.3))
        .collect();
    let cycle_starts_original: Vec<usize> = cycle_starts
        .iter()
        .filter_map(|r| by_id.get(*r).copied())
        .collect();
    let arcs: Vec<(u64, usize, usize)> = alive
        .iter()
        .filter_map(|i| all.get(*i).map(|a| (a.0, a.1, a.2)))
        .collect(); // sorted by id
    let m = arcs.len();

    // 2. Sources, sinks, δ, costs, arms (step 2).
    let mut indeg = vec![0usize; n];
    let mut outdeg = vec![0usize; n];
    let mut out_arcs: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_arcs: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, (_, u, v)) in arcs.iter().enumerate() {
        if let (Some(o), Some(i_)) = (outdeg.get_mut(*u), indeg.get_mut(*v)) {
            *o += 1;
            *i_ += 1;
        }
        if let Some(l) = out_arcs.get_mut(*u) {
            l.push(i);
        }
        if let Some(l) = in_arcs.get_mut(*v) {
            l.push(i);
        }
    }
    let source: Vec<bool> = indeg.iter().map(|d| *d == 0).collect();
    let sink: Vec<bool> = outdeg.iter().map(|d| *d == 0).collect();
    let delta: Vec<i64> = (0..n)
        .map(|v| {
            indeg.get(v).copied().unwrap_or(0) as i64 - outdeg.get(v).copied().unwrap_or(0) as i64
        })
        .collect();
    let topo = topological(n, &arcs, &indeg)?;

    let cost: Vec<(usize, usize, u64)> = arcs
        .iter()
        .map(|(_, u, v)| {
            let head = omega.get(*v).copied().unwrap_or(1);
            let tail = if source.get(*u).copied().unwrap_or(false) {
                omega.get(*u).copied().unwrap_or(1)
            } else {
                0
            };
            (*u, *v, head + tail)
        })
        .collect();

    let mut b_arm = vec![0u64; n];
    for v in &topo {
        let best = in_arcs
            .get(*v)
            .into_iter()
            .flatten()
            .filter_map(|a| arcs.get(*a))
            .filter_map(|(_, u, _)| b_arm.get(*u).copied())
            .max()
            .unwrap_or(0);
        if let Some(slot) = b_arm.get_mut(*v) {
            *slot = omega.get(*v).copied().unwrap_or(1) + best;
        }
    }
    let mut f_arm = vec![0u64; n];
    for v in topo.iter().rev() {
        let best = out_arcs
            .get(*v)
            .into_iter()
            .flatten()
            .filter_map(|a| arcs.get(*a))
            .filter_map(|(_, _, w)| f_arm.get(*w).copied())
            .max()
            .unwrap_or(0);
        if let Some(slot) = f_arm.get_mut(*v) {
            *slot = omega.get(*v).copied().unwrap_or(1) + best;
        }
    }

    // 3. Canonical optimal flow (step 3). f = 1 + g.
    let g = canonical_excess(&Excess {
        arrows: &cost,
        delta: &delta,
        source: &source,
        sink: &sink,
        topo: &topo,
    })?;
    let flow: Vec<usize> = g.iter().map(|x| 1 + *x as usize).collect();

    // 4. Units, pairing and tracing (section 6, steps 1–3).
    let mut start = Vec::with_capacity(m + 1);
    let mut total_units = 0usize;
    for f in &flow {
        start.push(total_units);
        total_units += f;
    }
    start.push(total_units);
    let unit_arc = |u: usize| -> usize { start.partition_point(|s| *s <= u).saturating_sub(1) };
    let mut next_unit: Vec<Option<usize>> = vec![None; total_units];
    for v in 0..n {
        if source.get(v).copied().unwrap_or(false) || sink.get(v).copied().unwrap_or(false) {
            continue;
        }
        let mut ins: Vec<(Reverse<u64>, u64, usize, usize)> = Vec::new();
        for a in in_arcs.get(v).into_iter().flatten() {
            let (id, tail, _) = arcs.get(*a).copied().ok_or("arc")?;
            let f = flow.get(*a).copied().ok_or("flow")?;
            for j in 0..f {
                ins.push((
                    Reverse(b_arm.get(tail).copied().unwrap_or(0)),
                    id,
                    j,
                    start.get(*a).copied().ok_or("start")? + j,
                ));
            }
        }
        let mut outs: Vec<(Reverse<u64>, u64, usize, usize)> = Vec::new();
        for a in out_arcs.get(v).into_iter().flatten() {
            let (id, _, head) = arcs.get(*a).copied().ok_or("arc")?;
            let f = flow.get(*a).copied().ok_or("flow")?;
            for j in 0..f {
                outs.push((
                    Reverse(f_arm.get(head).copied().unwrap_or(0)),
                    id,
                    j,
                    start.get(*a).copied().ok_or("start")? + j,
                ));
            }
        }
        if ins.len() != outs.len() {
            return Err("flow is not conserved".into());
        }
        ins.sort();
        outs.sort();
        for (i, o) in ins.iter().zip(&outs) {
            if let Some(slot) = next_unit.get_mut(i.3) {
                *slot = Some(o.3);
            }
        }
    }
    let mut routes: Vec<Vec<usize>> = Vec::new();
    for v in 0..n {
        if source.get(v).copied().unwrap_or(false) && sink.get(v).copied().unwrap_or(false) {
            routes.push(vec![v]); // isolated node: a route of its own
            continue;
        }
        if !source.get(v).copied().unwrap_or(false) {
            continue;
        }
        for a in out_arcs.get(v).into_iter().flatten() {
            let f = flow.get(*a).copied().ok_or("flow")?;
            for j in 0..f {
                let mut route = vec![v];
                let mut unit = start.get(*a).copied().ok_or("start")? + j;
                loop {
                    let (_, _, head) = arcs.get(unit_arc(unit)).copied().ok_or("arc")?;
                    route.push(head);
                    match next_unit.get(unit).copied().flatten() {
                        Some(next) => unit = next,
                        None => break,
                    }
                }
                routes.push(route);
            }
        }
    }

    // 5. Order routes and blocks (steps 4–5).
    let weight_of =
        |r: &[usize]| -> u64 { r.iter().map(|v| omega.get(*v).copied().unwrap_or(1)).sum() };
    routes.sort_by(|a, b| weight_of(b).cmp(&weight_of(a)).then_with(|| a.cmp(b)));

    let mut parent: Vec<usize> = (0..n).collect();
    fn find(parent: &mut [usize], mut x: usize) -> usize {
        while parent.get(x).copied().is_some_and(|p| p != x) {
            let up = parent.get(x).copied().unwrap_or(x);
            let grand = parent.get(up).copied().unwrap_or(up);
            if let Some(slot) = parent.get_mut(x) {
                *slot = grand;
            }
            x = grand;
        }
        x
    }
    for (_, u, v) in &arcs {
        let (a, b) = (find(&mut parent, *u), find(&mut parent, *v));
        if a != b {
            // The smaller index becomes the representative, which is the smallest id.
            let (lo, hi) = (a.min(b), a.max(b));
            if let Some(slot) = parent.get_mut(hi) {
                *slot = lo;
            }
        }
    }
    // (heaviest route weight, smallest node id) per block.
    let mut blocks: Vec<(u64, usize)> = Vec::new();
    let mut block_of_root = std::collections::BTreeMap::<usize, usize>::new();
    for route in &routes {
        let Some(first) = route.first() else { continue };
        let root = find(&mut parent, *first);
        let w = weight_of(route);
        match block_of_root.get(&root) {
            Some(i) => {
                if let Some(b) = blocks.get_mut(*i) {
                    b.0 = b.0.max(w);
                }
            }
            None => {
                block_of_root.insert(root, blocks.len());
                blocks.push((w, root));
            }
        }
    }
    let mut block_order: Vec<usize> = (0..blocks.len()).collect();
    block_order.sort_by(|a, b| {
        let (x, y) = (blocks.get(*a), blocks.get(*b));
        y.map(|b| b.0)
            .cmp(&x.map(|a| a.0))
            .then_with(|| x.map(|a| a.1).cmp(&y.map(|b| b.1)))
    });
    let mut rank_of_block = vec![0usize; blocks.len()];
    for (position, block) in block_order.iter().enumerate() {
        if let Some(slot) = rank_of_block.get_mut(*block) {
            *slot = position;
        }
    }
    let mut keyed: Vec<(usize, Vec<usize>)> = Vec::with_capacity(routes.len());
    for route in routes {
        let root = route
            .first()
            .map(|v| find(&mut parent, *v))
            .ok_or("empty route")?;
        let block = block_of_root.get(&root).copied().ok_or("block")?;
        keyed.push((rank_of_block.get(block).copied().unwrap_or(0), route));
    }
    keyed.sort_by_key(|(block, _)| *block); // stable: keeps the order of step 4 inside a block

    // Back to the caller's node indices.
    let back = |v: &usize| by_id.get(*v).copied().unwrap_or(*v);
    let routes: Vec<Vec<usize>> = keyed
        .into_iter()
        .map(|(_, r)| r.iter().map(back).collect())
        .collect();
    let occurrences = routes.iter().flatten().copied().collect();
    let block_roots = block_order
        .iter()
        .filter_map(|b| blocks.get(*b))
        .filter_map(|(_, root)| by_id.get(*root).copied())
        .collect();
    Ok(Linearization {
        occurrences,
        routes,
        removed: removed_original,
        cycle_starts: cycle_starts_original,
        block_roots,
    })
}

/// Kahn's algorithm, smallest node first, so the order is deterministic.
fn topological(
    n: usize,
    arcs: &[(u64, usize, usize)],
    indeg: &[usize],
) -> Result<Vec<usize>, String> {
    let mut remaining = indeg.to_vec();
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (_, u, v) in arcs {
        if let Some(l) = out.get_mut(*u) {
            l.push(*v);
        }
    }
    let mut ready: BTreeSet<usize> = (0..n).filter(|v| remaining.get(*v) == Some(&0)).collect();
    let mut order = Vec::with_capacity(n);
    while let Some(v) = ready.pop_first() {
        order.push(v);
        for w in out.get(v).into_iter().flatten() {
            if let Some(d) = remaining.get_mut(*w) {
                *d -= 1;
                if *d == 0 {
                    ready.insert(*w);
                }
            }
        }
    }
    if order.len() == n {
        Ok(order)
    } else {
        Err("the graph still has a cycle".into())
    }
}

/// Removes the back edges of a DFS that starts at the smallest node of every
/// strongly connected component and follows arrows in id order. `arrows` are
/// `(id, tail, head)` sorted by id. Returns the indices of the arrows that
/// stay, those removed, and the start node of each cyclic component.
fn break_cycles(
    n: usize,
    arrows: &[(u64, usize, usize, usize)],
) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, a) in arrows.iter().enumerate() {
        if let Some(l) = out.get_mut(a.1) {
            l.push(i); // already in id order
        }
    }
    // Iterative Tarjan.
    let mut index = vec![usize::MAX; n];
    let mut low = vec![0usize; n];
    let mut on_stack = vec![false; n];
    let mut component = vec![usize::MAX; n];
    let mut stack: Vec<usize> = Vec::new();
    let mut counter = 0usize;
    let mut components = 0usize;
    for root in 0..n {
        if index.get(root) != Some(&usize::MAX) {
            continue;
        }
        let mut call: Vec<(usize, usize)> = vec![(root, 0)];
        if let Some(s) = index.get_mut(root) {
            *s = counter;
        }
        low[root] = counter;
        counter += 1;
        stack.push(root);
        on_stack[root] = true;
        while let Some(&(v, next)) = call.last() {
            if let Some(&ai) = out.get(v).and_then(|l| l.get(next)) {
                if let Some(top) = call.last_mut() {
                    top.1 += 1;
                }
                let w = arrows.get(ai).map_or(v, |a| a.2);
                if index.get(w) == Some(&usize::MAX) {
                    index[w] = counter;
                    low[w] = counter;
                    counter += 1;
                    stack.push(w);
                    on_stack[w] = true;
                    call.push((w, 0));
                } else if on_stack.get(w).copied().unwrap_or(false) {
                    low[v] = low[v].min(index[w]);
                }
            } else {
                call.pop();
                if low[v] == index[v] {
                    while let Some(w) = stack.pop() {
                        on_stack[w] = false;
                        component[w] = components;
                        if w == v {
                            break;
                        }
                    }
                    components += 1;
                }
                if let Some(&(parent, _)) = call.last() {
                    low[parent] = low[parent].min(low[v]);
                }
            }
        }
    }

    let mut members: Vec<Vec<usize>> = vec![Vec::new(); components];
    for (v, c) in component.iter().enumerate() {
        if let Some(l) = members.get_mut(*c) {
            l.push(v);
        }
    }
    let mut removed = vec![false; arrows.len()];
    let mut starts = Vec::new();
    for nodes in &members {
        let Some(&start) = nodes.first() else {
            continue;
        };
        let has_self_loop = nodes.iter().any(|v| {
            out.get(*v)
                .into_iter()
                .flatten()
                .any(|ai| arrows.get(*ai).is_some_and(|a| a.1 == a.2))
        });
        if nodes.len() < 2 && !has_self_loop {
            continue;
        }
        starts.push(start);
        let comp = component.get(start).copied().unwrap_or(0);
        let mut state = vec![0u8; n]; // 0 unvisited, 1 on the DFS stack, 2 done
        let mut call: Vec<(usize, usize)> = vec![(start, 0)];
        state[start] = 1;
        while let Some(&(v, next)) = call.last() {
            let next_arrow = out.get(v).and_then(|l| l.get(next)).copied();
            let Some(ai) = next_arrow else {
                state[v] = 2;
                call.pop();
                continue;
            };
            if let Some(top) = call.last_mut() {
                top.1 += 1;
            }
            let w = arrows.get(ai).map_or(v, |a| a.2);
            if component.get(w) != Some(&comp) {
                continue; // leaves the component: not part of any cycle
            }
            match state.get(w).copied().unwrap_or(2) {
                1 => removed[ai] = true, // back edge
                0 => {
                    state[w] = 1;
                    call.push((w, 0));
                }
                _ => {}
            }
        }
    }
    let alive = (0..arrows.len())
        .filter(|i| !removed.get(*i).copied().unwrap_or(false))
        .collect();
    let gone = (0..arrows.len())
        .filter(|i| removed.get(*i).copied().unwrap_or(false))
        .collect();
    starts.sort_unstable();
    (alive, gone, starts)
}

#[cfg(test)]
mod tests;
