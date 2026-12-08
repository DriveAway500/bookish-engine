# MosaicPlus linearization: complete routes, no repetition cap

Dec 8, 2026 · @horseabird

The linear document is a family of complete source-to-sink routes that covers every arrow at minimum total length, with node ids as the only tie-break and no arrow ever sacrificed.

## 1. Model

The canvas is a finite directed acyclic graph G = (V, E). Cycles are removed beforehand (step 1 of the algorithm).

- **Weight.** ω(v) ∈ ℕ⁺. A file has ω = 1. A directory has ω = |L(d)|, the length of its own already-resolved sequence. Empty directories are not in V.
- **Identity.** Every node and every arrow has a unique id from a total order. Positions (y) are not used anywhere.
- **Sources and sinks.** S = nodes with no incoming arrow, T = nodes with no outgoing arrow. An isolated node is in both.
- **Route.** A path (v₀, …, v\_k) with v₀ ∈ S, v\_k ∈ T and every consecutive pair in E. Every arrow lies on at least one route, because G is finite and acyclic.
- **Family.** A finite multiset 𝒫 of routes. The document is D = p₁ · p₂ · … · p\_k, the concatenation of its routes in a fixed order.
- **Occurrence.** A position (i, j) in D: route i, place j. Its node is ν(i, j). Two occurrences of the same node are the same document, not copies. There is no deduplication by node id.
- **Weight of a route.** W(p) = Σ ω over its occurrences. Cost of a family: κ(𝒫) = Σ\_p W(p) = Σ\_v ω(v)·occ(v), which is the length of the flattened text.

## 2. Problem

An arrow (u, v) is respected when u and v are consecutive somewhere in D. Inside a route this holds for every arrow of the route. Across a route boundary the adjacent pair is (sink, source), and a sink has no outgoing arrow, so a boundary never fakes an arrow.

**Problem (MP).** Among families that cover every arrow, find one of minimum cost κ.

There is no cap on occurrences, so no arrow is sacrificed. The only edges reported as not respected are those removed to break cycles.

## 3. Reduction to a flow problem

Let f(e) be the number of routes through arrow e. A family is a flow, and a flow is a family:

- Any admissible family gives an integer f ≥ 1 with conservation at every node outside S ∪ T.
- Conversely, any integer f ≥ 1 with conservation decomposes into k = Σ\_{v∈S} out\_f(v) routes. Acyclicity guarantees the decomposition has no closed loops.

A unit of flow on e = (u, v) adds one occurrence of v, and one more of u if u is a source. With

```latex
c(e)=\omega(\mathrm{head}(e))+\omega(\mathrm{tail}(e))\,[\mathrm{tail}(e)\in S]
```

the cost becomes linear: κ = Σ\_e c(e)·f(e) + Σ\_{v isolated} ω(v). So MP is

```latex
\min_f \sum_{e\in E} c(e)\,f(e)\quad\text{s.t.}\quad f(e)\ge 1,\; f(e)\in\mathbb{Z},\quad \sum_{e\in\mathrm{in}(v)}f(e)=\sum_{e\in\mathrm{out}(v)}f(e)\;\;(v\notin S\cup T)
```

a minimum-cost flow with lower bounds. Its constraint matrix is a network matrix, so an integral optimum exists and the problem is polynomial.

**Excess form.** Write f = 1 + g with g ≥ 0, and δ(v) = d⁻(v) − d⁺(v). Conservation becomes out\_g(v) − in\_g(v) = δ(v) at internal nodes:

- A node with δ > 0 (more arrows in than out) must push δ extra units forward. In reading terms, an extra route arrives at v and must continue to a sink, repeating everything downstream.
- A node with δ < 0 (a split) must receive −δ extra units, supplied by a source or by a surplus node. In reading terms, the part before the split is repeated.
- Sources supply and sinks absorb any amount at no extra charge beyond c(e).

The base cost Σ c(e) is paid by f ≡ 1. The optimum adds the cheapest transport of the excess, a transportation problem on the DAG with arc costs c(e).

## 4. Properties of an optimal family

1. **Lower bound.** Every admissible family has occ(v) ≥ max(d⁻(v), d⁺(v), 1), because an occurrence has at most one predecessor and one successor. The bound holds with equality at every node when the graph is balanced (next property).
2. **Balanced graphs.** If δ(v) = 0 at every internal node, f ≡ 1 is optimal, nothing is repeated beyond the degrees, and κ\* = Σ\_e c(e) + Σ\_isolated ω(v).
3. **No redundant route.** In an optimal family every route has an arrow that no other route covers. Otherwise deleting the route keeps coverage and lowers κ, since ω > 0. Hence no two routes are identical, there are at most |E| routes, and |D| ≤ |E|·|V| occurrences. Repetition grows polynomially, never exponentially.
4. **Weights and ids do not change coverage.** Coverage is fixed by the model. Weights ω enter only through c(e) and decide which flow is cheapest. Ids never change κ\*; they only choose among equally cheap solutions.

## 5. Canonical optimum

Optimal flows are rarely unique, so one is selected by id alone. Order the arrows e₁ < e₂ < … < e\_m by id. The canonical flow g\* is the optimal g that is lexicographically smallest in (g(e₁), g(e₂), …, g(e\_m)).

It is computed with exact integer arithmetic by perturbing costs. Let β = m + 1 and

```latex
c'(e_i)=c(e_i)\,\beta^{m}+\beta^{m-i}
```

Every optimal flow has g(e) < β by property 3, so the perturbation term identifies g uniquely, and its total stays below β^m, so it never overrides a real cost difference. Minimizing c' returns g\*, then f\* = 1 + g\*.

## 6. Dominance and serialization

With f\* fixed, dominance by weight decides who continues with whom and in what order routes appear. Define the arm weights over the whole graph:

```latex
B(v)=\omega(v)+\max_{u\in\mathrm{pred}(v)}B(u),\qquad F(v)=\omega(v)+\max_{w\in\mathrm{succ}(v)}F(w)
```

with max over an empty set equal to 0. B(u) is the heaviest chain arriving at u, F(w) the heaviest chain leaving w.

1. **Units.** At a node v each arrow e contributes f\*(e) units, numbered j = 1…f\*(e). In-units and out-units are equal in number at every internal node.
2. **Pairing.** Sort the in-units of v by (−B(tail), id(e), j) and the out-units by (−F(head), id(e), j). The k-th in-unit continues into the k-th out-unit. Heavy arms meet heavy arms, in-arms and out-arms are ranked on the same weight scale, and ties fall to ids.
3. **Tracing.** Each out-unit of a source starts a route. Follow the pairings until a sink ends it.
4. **Route order.** Sort routes by (−W(p), sequence of node ids, lexicographic). A prefix tie is impossible because routes end at sinks, and identical routes do not exist by property 3, so the order is total.
5. **Components.** Each weakly connected component forms one block. Blocks are ordered by (−weight of the heaviest route, smallest node id). Routes sit inside their block in the order of step 4.
6. **Flattening.** Replace each directory occurrence by its resolved sequence L(d). This is a monoid homomorphism, so inner resolutions are never redone, and |h(p)| = W(p).

The result is a function of (G, ω, ids) only. It does not depend on storage order, creation order or coordinates, and renaming nodes by an id-preserving bijection renames the output.

## 7. Algorithm

1. **Prepare.** Drop empty directories. Break cycles: in each strongly connected component, run a DFS that starts at the smallest id and follows arrows in id order, and remove the back edges. Report them as cycle edges. Compute ω bottom-up through the directory tree.
2. **Costs and arms.** Compute S, T, δ, c(e), B and F in topological order.
3. **Flow.** Solve the excess problem with perturbed costs c' by successive shortest paths with potentials. There are at most Σ|δ| ≤ 2|E| augmentations, each a shortest-path search on the residual graph.
4. **Pair and trace** as in section 6, steps 1 to 3.
5. **Order** routes and blocks as in steps 4 and 5, concatenate, and apply the flattening.

Output size is at most |E|·|V| occurrences plus isolated nodes. The only non-linear part of the cost is the flow computation, which is polynomial.

## 8. Worked examples

All weights are 1 and ids follow the letters.

| Graph | Routes in emission order | Document |
| --- | --- | --- |
| A→B→N, A→C→N | A B N; A C N | A B N A C N |
| A→B→N, X→Y→Z→N, N→C→D | X Y Z N C D; A B N C D | X Y Z N C D A B N C D |
| A→{B,C}→D→{E,F}→G | A B D E G; A C D F G | A B D E G A C D F G |
| X→M, M→P, M→Q | X M P; X M Q | X M P X M Q |

- **Diamond.** f ≡ 1, κ\* = 6, and ids order the two equal routes.
- **Funnel.** N has δ = 1, so one extra unit continues N→C→D, costing 2 on top of the base cost 9. The heavier arm Z→N takes the first unit and the route weights are 6 and 5.
- **Ladder.** Balanced, so f ≡ 1. At D both in-arms and both out-arms tie, and ids pair them.
- **Fan-out.** M has δ = −1, so the source X is repeated to feed the second branch.
