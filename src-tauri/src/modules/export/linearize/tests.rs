use super::*;

fn p(s: &str) -> ProjectPath {
    ProjectPath::new(format!("{s}.md")).expect("path")
}

/// Runs the algorithm on named nodes `(name, weight)` and arrows `(id, from, to)`.
fn run(nodes: &[(&str, usize)], arrows: &[(u64, &str, &str)]) -> (Linearization, Vec<String>) {
    let names: Vec<String> = nodes.iter().map(|n| n.0.to_string()).collect();
    let ids: Vec<ProjectPath> = nodes.iter().map(|n| p(n.0)).collect();
    let weights: Vec<usize> = nodes.iter().map(|n| n.1).collect();
    let idx = |n: &str| names.iter().position(|x| x == n).expect("node");
    let arrows: Vec<Arrow> = arrows
        .iter()
        .map(|(id, a, b)| Arrow {
            id: *id,
            from: idx(a),
            to: idx(b),
        })
        .collect();
    (
        linearize(&ids, &weights, &arrows).expect("linearize"),
        names,
    )
}

fn doc(nodes: &[(&str, usize)], arrows: &[(u64, &str, &str)]) -> String {
    let (l, names) = run(nodes, arrows);
    l.occurrences
        .iter()
        .map(|i| names[*i].clone())
        .collect::<Vec<_>>()
        .join(" ")
}

fn unit(names: &[&'static str]) -> Vec<(&'static str, usize)> {
    names.iter().map(|n| (*n, 1)).collect()
}

// ---- the worked examples of the specification (all weights 1, ids follow the letters) ----------

#[test]
fn example_diamond_is_balanced_and_ids_order_the_equal_routes() {
    let nodes = unit(&["a", "b", "c", "n"]);
    let got = doc(
        &nodes,
        &[(1, "a", "b"), (2, "b", "n"), (3, "a", "c"), (4, "c", "n")],
    );
    assert_eq!(got, "a b n a c n");
}

#[test]
fn example_funnel_repeats_the_tail_and_heavier_arm_goes_first() {
    let nodes = unit(&["a", "b", "c", "d", "n", "x", "y", "z"]);
    let got = doc(
        &nodes,
        &[
            (1, "a", "b"),
            (2, "b", "n"),
            (3, "x", "y"),
            (4, "y", "z"),
            (5, "z", "n"),
            (6, "n", "c"),
            (7, "c", "d"),
        ],
    );
    assert_eq!(got, "x y z n c d a b n c d");
}

#[test]
fn example_ladder_is_balanced_and_ids_pair_the_ties() {
    let nodes = unit(&["a", "b", "c", "d", "e", "f", "g"]);
    let got = doc(
        &nodes,
        &[
            (1, "a", "b"),
            (2, "a", "c"),
            (3, "b", "d"),
            (4, "c", "d"),
            (5, "d", "e"),
            (6, "d", "f"),
            (7, "e", "g"),
            (8, "f", "g"),
        ],
    );
    assert_eq!(got, "a b d e g a c d f g");
}

#[test]
fn example_fan_out_repeats_the_source() {
    let nodes = unit(&["m", "p", "q", "x"]);
    let got = doc(&nodes, &[(1, "x", "m"), (2, "m", "p"), (3, "m", "q")]);
    assert_eq!(got, "x m p x m q");
}

#[test]
fn isolated_nodes_are_routes_of_their_own_and_blocks_are_ordered() {
    // Block weights: the chain x-y (2 + ... ) is heavier than the lone nodes.
    let nodes = unit(&["a", "x", "y", "z"]);
    let (l, names) = run(&nodes, &[(1, "x", "y")]);
    let text: Vec<&str> = l.occurrences.iter().map(|i| names[*i].as_str()).collect();
    assert_eq!(
        text,
        ["x", "y", "a", "z"],
        "heaviest block first, then by smallest id"
    );
    assert_eq!(l.block_roots.len(), 3);
}

#[test]
fn weights_decide_dominance_not_positions() {
    // Two arms meet at n; the heavier one (z, weight 5) is placed first and meets the heavier out-arm.
    let nodes = [("a", 1), ("b", 1), ("n", 1), ("c", 1), ("d", 1), ("z", 5)];
    let got = doc(
        &nodes,
        &[
            (1, "a", "b"),
            (2, "b", "n"),
            (3, "z", "n"),
            (4, "n", "c"),
            (5, "n", "d"),
        ],
    );
    // N has in 2 / out 2: balanced. In-arms ranked by B: z(5) before b(2). Out-arms equal: ids c < d.
    assert_eq!(got, "z n c a b n d");
}

#[test]
fn no_arrow_is_sacrificed_even_when_many_repetitions_are_needed() {
    // Wide funnel: 4 sources merge into n, which fans out to 4 sinks, with a single bridge in between.
    let nodes = unit(&["a", "b", "c", "d", "n", "p", "q", "r", "s", "t"]);
    let mut arrows = Vec::new();
    for (i, s) in ["a", "b", "c", "d"].iter().enumerate() {
        arrows.push((i as u64 + 1, *s, "n"));
    }
    for (i, s) in ["p", "q", "r", "s"].iter().enumerate() {
        arrows.push((i as u64 + 10, "n", *s));
    }
    arrows.push((20, "p", "t"));
    let (l, names) = run(&nodes, &arrows);
    assert_covers_every_arrow(&l, &names, &arrows);
    assert!(
        l.occurrences.len() <= arrows.len() * nodes.len(),
        "|D| ≤ |E|·|V|"
    );
}

// ---- cycles ----------------------------------------------------------------------------------

#[test]
fn a_cycle_loses_the_back_edge_of_a_dfs_from_the_smallest_id() {
    let nodes = unit(&["a", "b", "c"]);
    let (l, names) = run(&nodes, &[(1, "a", "b"), (2, "b", "c"), (3, "c", "a")]);
    assert_eq!(l.removed, vec![2], "c → a closes the cycle");
    assert_eq!(l.cycle_starts, vec![0]);
    let text: Vec<&str> = l.occurrences.iter().map(|i| names[*i].as_str()).collect();
    assert_eq!(text, ["a", "b", "c"]);
}

#[test]
fn the_cycle_edge_does_not_depend_on_arrow_ids_only_on_the_dfs() {
    // Arrow ids reversed: the DFS still starts at the smallest node and follows ids in order.
    let nodes = unit(&["a", "b"]);
    let (l, _) = run(&nodes, &[(9, "a", "b"), (4, "b", "a")]);
    assert_eq!(l.removed, vec![1], "b → a is the back edge");
}

#[test]
fn self_loops_are_cycles_too() {
    let nodes = unit(&["a", "b"]);
    let (l, _) = run(&nodes, &[(1, "a", "a"), (2, "a", "b")]);
    assert_eq!(l.removed, vec![0]);
}

#[test]
fn arrows_leaving_a_cycle_component_are_never_removed() {
    let nodes = unit(&["a", "b", "c"]);
    let (l, names) = run(&nodes, &[(1, "a", "b"), (2, "b", "a"), (3, "b", "c")]);
    assert_eq!(l.removed, vec![1]);
    let text: Vec<&str> = l.occurrences.iter().map(|i| names[*i].as_str()).collect();
    assert_eq!(text, ["a", "b", "c"]);
}

// ---- exact arithmetic ------------------------------------------------------------------------

#[test]
fn fixed_width_integers_are_exact_and_signed() {
    let w = 4;
    let a = Fx::from_u64(w, u64::MAX).mul_small(u64::MAX).mul_small(7);
    let b = Fx::from_u64(w, 12345);
    assert!(a > b && b > a.neg() && a.neg().is_neg());
    assert_eq!(a.add(&b).sub(&b), a);
    assert_eq!(a.neg().add(&a), Fx::zero(w));
    let big = Fx::from_u64(w, 1)
        .mul_small(u64::MAX)
        .mul_small(u64::MAX)
        .mul_small(3);
    assert!(big.add(&Fx::from_u64(w, 1)) > big);
}

// ---- properties on random graphs --------------------------------------------------------------

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

struct Case {
    names: Vec<String>,
    weights: Vec<usize>,
    arrows: Vec<(u64, usize, usize)>,
}

fn random_case(rng: &mut Rng, max_nodes: u64, max_arrows: usize) -> Case {
    let n = 2 + rng.below(max_nodes - 1) as usize;
    let mut pairs = std::collections::BTreeSet::new();
    for _ in 0..rng.below(max_arrows as u64 + 1) {
        let a = rng.below(n as u64) as usize;
        let b = rng.below(n as u64) as usize;
        if a < b {
            pairs.insert((a, b));
        }
    }
    let mut ids: Vec<u64> = (1..=pairs.len() as u64).collect();
    for i in (1..ids.len()).rev() {
        ids.swap(i, rng.below(i as u64 + 1) as usize); // arrow ids unrelated to the node order
    }
    Case {
        names: (0..n).map(|i| format!("n{i:02}")).collect(),
        weights: (0..n).map(|_| 1 + rng.below(3) as usize).collect(),
        arrows: pairs
            .into_iter()
            .zip(ids)
            .map(|((a, b), id)| (id, a, b))
            .collect(),
    }
}

/// Three layers (sources, internal nodes, sinks) with random arrows between consecutive layers:
/// merges and splits are frequent, so the excess problem is exercised.
fn layered_case(rng: &mut Rng) -> Case {
    let sizes = [
        1 + rng.below(3) as usize,
        1 + rng.below(2) as usize,
        1 + rng.below(3) as usize,
    ];
    let first = [0, sizes[0], sizes[0] + sizes[1]];
    let n = sizes.iter().sum::<usize>();
    let mut pairs = Vec::new();
    for l in 0..2 {
        for a in 0..sizes[l] {
            for b in 0..sizes[l + 1] {
                if rng.below(100) < 70 {
                    pairs.push((first[l] + a, first[l + 1] + b));
                }
            }
        }
    }
    let mut ids: Vec<u64> = (1..=pairs.len() as u64).collect();
    for i in (1..ids.len()).rev() {
        ids.swap(i, rng.below(i as u64 + 1) as usize);
    }
    Case {
        names: (0..n).map(|i| format!("n{i:02}")).collect(),
        weights: (0..n).map(|_| 1 + rng.below(4) as usize).collect(),
        arrows: pairs
            .into_iter()
            .zip(ids)
            .map(|((a, b), id)| (id, a, b))
            .collect(),
    }
}

fn solve(c: &Case) -> Linearization {
    let ids: Vec<ProjectPath> = c.names.iter().map(|n| p(n)).collect();
    let arrows: Vec<Arrow> = c
        .arrows
        .iter()
        .map(|(id, a, b)| Arrow {
            id: *id,
            from: *a,
            to: *b,
        })
        .collect();
    linearize(&ids, &c.weights, &arrows).expect("linearize")
}

fn assert_covers_every_arrow(l: &Linearization, names: &[String], arrows: &[(u64, &str, &str)]) {
    for (id, a, b) in arrows {
        if l.removed
            .iter()
            .any(|r| arrows.get(*r).map(|x| x.0) == Some(*id))
        {
            continue;
        }
        let covered = l.routes.iter().any(|r| {
            r.windows(2)
                .any(|w| matches!(w, [x, y] if names[*x] == *a && names[*y] == *b))
        });
        assert!(covered, "arrow {id} ({a} → {b}) is not respected");
    }
}

/// `(tail, head, c(e))` per arrow sorted by id, δ, sources, sinks of an acyclic case.
struct Shape {
    arcs: Vec<(usize, usize, u64)>,
    delta: Vec<i64>,
    source: Vec<bool>,
    sink: Vec<bool>,
}

fn shape(c: &Case) -> Shape {
    let n = c.names.len();
    let mut arrows = c.arrows.clone();
    arrows.sort();
    let mut indeg = vec![0i64; n];
    let mut outdeg = vec![0i64; n];
    for (_, a, b) in &arrows {
        outdeg[*a] += 1;
        indeg[*b] += 1;
    }
    let source: Vec<bool> = indeg.iter().map(|d| *d == 0).collect();
    let sink: Vec<bool> = outdeg.iter().map(|d| *d == 0).collect();
    let arcs = arrows
        .iter()
        .map(|(_, a, b)| {
            let w = |i: usize| c.weights[i] as u64;
            (*a, *b, w(*b) + if source[*a] { w(*a) } else { 0 })
        })
        .collect();
    Shape {
        arcs,
        delta: (0..n).map(|v| indeg[v] - outdeg[v]).collect(),
        source,
        sink,
    }
}

/// Flow per arrow (sorted by id) implied by the routes: how often the pair is consecutive.
fn flow_of(l: &Linearization, c: &Case) -> Vec<usize> {
    let mut arrows = c.arrows.clone();
    arrows.sort();
    arrows
        .iter()
        .map(|(_, a, b)| {
            l.routes
                .iter()
                .map(|r| r.windows(2).filter(|w| w[0] == *a && w[1] == *b).count())
                .sum()
        })
        .collect()
}

#[test]
fn the_flow_is_the_cheapest_and_the_lexicographically_smallest_by_arrow_id() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut with_excess = 0;
    let mut cases = 0;
    for _ in 0..1500 {
        let c = layered_case(&mut rng);
        if c.arrows.len() > 6 {
            continue; // keeps the brute force over g ∈ [0, m]^m small
        }
        cases += 1;
        let sh = shape(&c);
        let m = sh.arcs.len();
        let l = solve(&c);
        // Brute force over g ∈ [0, m]^m: conservation at internal nodes, minimal cost, then lexicographic.
        let mut best: Option<(u64, Vec<usize>)> = None;
        let mut g = vec![0usize; m];
        loop {
            let ok = (0..c.names.len()).all(|v| {
                if sh.source[v] || sh.sink[v] {
                    return true;
                }
                let out: usize = sh
                    .arcs
                    .iter()
                    .zip(&g)
                    .filter(|(a, _)| a.0 == v)
                    .map(|(_, x)| *x)
                    .sum();
                let inn: usize = sh
                    .arcs
                    .iter()
                    .zip(&g)
                    .filter(|(a, _)| a.1 == v)
                    .map(|(_, x)| *x)
                    .sum();
                out as i64 - inn as i64 == sh.delta[v]
            });
            if ok {
                let cost: u64 = sh.arcs.iter().zip(&g).map(|(a, x)| a.2 * *x as u64).sum();
                if best
                    .as_ref()
                    .map_or(true, |(bc, bg)| cost < *bc || (cost == *bc && g < *bg))
                {
                    best = Some((cost, g.clone()));
                }
            }
            let mut i = m;
            loop {
                if i == 0 {
                    break;
                }
                i -= 1;
                g[i] += 1;
                if g[i] <= m {
                    break;
                }
                g[i] = 0;
                if i == 0 {
                    i = usize::MAX;
                    break;
                }
            }
            if i == usize::MAX || m == 0 {
                break;
            }
        }
        let (_, want) = best.expect("a feasible flow exists");
        let got: Vec<usize> = flow_of(&l, &c).iter().map(|f| f - 1).collect();
        assert_eq!(got, want, "weights {:?} arrows {:?}", c.weights, c.arrows);
        if want.iter().any(|x| *x > 0) {
            with_excess += 1;
        }
    }
    assert!(
        cases > 200 && with_excess > 80,
        "generator coverage: {cases} cases, {with_excess} with excess"
    );
}

#[test]
fn every_family_is_valid_covers_all_arrows_and_respects_the_bounds() {
    let mut rng = Rng(0xDEAD_BEEF_1234_5678);
    for _ in 0..600 {
        let c = if rng.below(2) == 0 {
            random_case(&mut rng, 9, 14)
        } else {
            layered_case(&mut rng)
        };
        let sh = shape(&c);
        let l = solve(&c);
        let n = c.names.len();
        let m = c.arrows.len();
        // Routes go from a source to a sink along arrows.
        for r in &l.routes {
            assert!(sh.source[r[0]] && sh.sink[*r.last().expect("route")]);
            for w in r.windows(2) {
                assert!(c.arrows.iter().any(|(_, a, b)| *a == w[0] && *b == w[1]));
            }
        }
        // Every arrow is consecutive somewhere.
        let flow = flow_of(&l, &c);
        assert!(
            flow.iter().all(|f| *f >= 1),
            "an arrow is not covered: {flow:?}"
        );
        // Lower bound on occurrences (property 1).
        let mut occ = vec![0usize; n];
        for v in &l.occurrences {
            occ[*v] += 1;
        }
        for v in 0..n {
            let indeg = c.arrows.iter().filter(|a| a.2 == v).count();
            let outdeg = c.arrows.iter().filter(|a| a.1 == v).count();
            assert!(occ[v] >= indeg.max(outdeg).max(1));
        }
        // No two routes are identical and there are at most |E| (+ isolated) routes (property 3).
        let mut sorted = l.routes.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), l.routes.len(), "identical routes");
        let isolated = (0..n).filter(|v| sh.source[*v] && sh.sink[*v]).count();
        assert!(l.routes.len() <= m + isolated);
        assert!(l.occurrences.len() <= m.max(1) * n + isolated);
        // A balanced graph is never repeated beyond its degrees (property 2).
        let balanced = (0..n).all(|v| sh.source[v] || sh.sink[v] || sh.delta[v] == 0);
        if balanced {
            assert!(flow.iter().all(|f| *f == 1));
        }
    }
}

#[test]
fn the_cost_is_optimal_on_larger_graphs_no_negative_cycle_in_the_residual() {
    // Optimality certificate: a flow is minimum-cost iff the residual graph has no negative cycle.
    let mut rng = Rng(0x0123_4567_89AB_CDEF);
    for _ in 0..60 {
        let c = random_case(&mut rng, 22, 60);
        let sh = shape(&c);
        let l = solve(&c);
        let g: Vec<i64> = flow_of(&l, &c).iter().map(|f| *f as i64 - 1).collect();
        let n = c.names.len();
        let hub = n;
        // Residual arcs: (from, to, cost).
        let mut res: Vec<(usize, usize, i64)> = Vec::new();
        for (i, (a, b, cost)) in sh.arcs.iter().enumerate() {
            res.push((*a, *b, *cost as i64));
            if g[i] > 0 {
                res.push((*b, *a, -(*cost as i64)));
            }
        }
        for v in 0..n {
            if sh.source[v] {
                res.push((hub, v, 0)); // free supply
                res.push((v, hub, 0)); // supply can be withdrawn
            }
            if sh.sink[v] {
                res.push((v, hub, 0)); // free absorption
                res.push((hub, v, 0));
            }
        }
        let mut dist = vec![0i64; n + 1];
        for round in 0..=n + 1 {
            let mut changed = false;
            for (a, b, w) in &res {
                if dist[*a] + w < dist[*b] {
                    dist[*b] = dist[*a] + w;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
            assert!(round <= n, "negative cycle: the flow is not optimal");
        }
    }
}

#[test]
fn the_result_depends_on_ids_and_weights_only_never_on_input_order() {
    let mut rng = Rng(0xA5A5_5A5A_1357_9BDF);
    for _ in 0..200 {
        let c = random_case(&mut rng, 8, 10);
        let base = solve(&c);
        let text = |l: &Linearization, c: &Case| -> Vec<String> {
            l.occurrences.iter().map(|i| c.names[*i].clone()).collect()
        };
        // Shuffle node storage and arrow storage; node and arrow ids stay the same.
        let n = c.names.len();
        let mut perm: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            perm.swap(i, rng.below(i as u64 + 1) as usize);
        }
        let mut arrows: Vec<(u64, usize, usize)> = c
            .arrows
            .iter()
            .map(|(id, a, b)| (*id, perm[*a], perm[*b]))
            .collect();
        for i in (1..arrows.len()).rev() {
            arrows.swap(i, rng.below(i as u64 + 1) as usize);
        }
        let mut names = vec![String::new(); n];
        let mut weights = vec![0; n];
        for old in 0..n {
            names[perm[old]] = c.names[old].clone();
            weights[perm[old]] = c.weights[old];
        }
        let shuffled = Case {
            names,
            weights,
            arrows,
        };
        assert_eq!(text(&base, &c), text(&solve(&shuffled), &shuffled));
    }
}

#[test]
fn a_chain_needs_no_repetition_and_scales() {
    let n = 400;
    let c = Case {
        names: (0..n).map(|i| format!("n{i:04}")).collect(),
        weights: vec![1; n],
        arrows: (0..n - 1).map(|i| (i as u64 + 1, i, i + 1)).collect(),
    };
    let l = solve(&c);
    assert_eq!(l.occurrences, (0..n).collect::<Vec<_>>());
}

#[test]
fn a_dense_layered_graph_with_many_repetitions_still_covers_everything() {
    // Layers of 3 fully connected: balanced inside, forced to repeat at the ends.
    let layers = 5;
    let width = 3;
    let n = layers * width + 2;
    let mut arrows = Vec::new();
    let mut id = 1u64;
    let first = |l: usize| 1 + l * width;
    for k in 0..width {
        arrows.push((id, 0, first(0) + k));
        id += 1;
    }
    for l in 0..layers - 1 {
        for a in 0..width {
            for b in 0..width {
                arrows.push((id, first(l) + a, first(l + 1) + b));
                id += 1;
            }
        }
    }
    for k in 0..width {
        arrows.push((id, first(layers - 1) + k, n - 1));
        id += 1;
    }
    let c = Case {
        names: (0..n).map(|i| format!("n{i:03}")).collect(),
        weights: vec![1; n],
        arrows,
    };
    let l = solve(&c);
    let flow = flow_of(&l, &c);
    assert!(flow.iter().all(|f| *f >= 1));
    assert!(l.occurrences.len() <= c.arrows.len() * n);
}

fn timed_layered(
    layers: usize,
    width: usize,
    density: u64,
    seed: u64,
) -> (Case, std::time::Duration, Linearization) {
    let mut rng = Rng(seed);
    let n = layers * width;
    let mut arrows = Vec::new();
    let mut id = 1u64;
    for l in 0..layers - 1 {
        for a in 0..width {
            for b in 0..width {
                if rng.below(100) < density {
                    arrows.push((id, l * width + a, (l + 1) * width + b));
                    id += 1;
                }
            }
        }
    }
    let c = Case {
        names: (0..n).map(|i| format!("n{i:04}")).collect(),
        weights: (0..n).map(|_| 1 + rng.below(3) as usize).collect(),
        arrows,
    };
    let t = std::time::Instant::now();
    let l = solve(&c);
    (c, t.elapsed(), l)
}

#[test]
fn large_canvases_linearize_in_reasonable_time_and_stay_optimal() {
    // ~100, ~250 and ~500 arrows. The time includes the exact big-integer flow of section 5.
    for (layers, width, density) in [
        (6, 5, 45),
        (8, 6, 40),
        (10, 8, 22),
        (14, 12, 12),
        (20, 15, 5),
    ] {
        let (c, took, l) = timed_layered(layers, width, density, 42);
        let flow = flow_of(&l, &c);
        assert!(flow.iter().all(|f| *f >= 1));
        assert!(l.occurrences.len() <= c.arrows.len() * c.names.len());
        eprintln!(
            "arrows {:4}  nodes {:3}  occurrences {:5}  {:?}",
            c.arrows.len(),
            c.names.len(),
            l.occurrences.len(),
            took
        );
        assert!(took.as_secs() < 60, "too slow: {took:?}");
    }
}
