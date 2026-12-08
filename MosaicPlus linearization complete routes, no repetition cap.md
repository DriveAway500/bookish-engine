# MosaicPlus linearization: complete routes, no repetition cap

Dec 8, 2026 · horseabird

The linear document is a family of complete source-to-sink routes that covers every arrow at minimum total length, with node IDs as the only tie-break and no arrow ever sacrificed.

## 1. Model

The canvas is a finite directed acyclic graph $G = (V, E)$. Cycles are removed beforehand (step 1 of the algorithm).

- **Weight.** $\omega(v) \in \mathbb{N}^{+}$. A file has $\omega = 1$. A directory has $\omega = |L(d)|$, the length of its own already-resolved sequence. Empty directories are not in $V$.
- **Identity.** Every node and every arrow has a unique ID from a total order. Positions ($y$) are not used anywhere.
- **Sources and sinks.** $S$ is the set of nodes with no incoming arrow; $T$ is the set of nodes with no outgoing arrow. An isolated node is in both.
- **Route.** A path $(v_0, \ldots, v_k)$ with $v_0 \in S$, $v_k \in T$, and every consecutive pair in $E$. Every arrow lies on at least one route, because $G$ is finite and acyclic.
- **Family.** A finite multiset $\mathcal{P}$ of routes. The document is $D = p_1 \cdot p_2 \cdot \ldots \cdot p_k$, the concatenation of its routes in a fixed order.
- **Occurrence.** A position $(i, j)$ in $D$: route $i$, place $j$. Its node is $\nu(i, j)$. Two occurrences of the same node are the same document, not copies. There is no deduplication by node ID.
- **Weight of a route.** $W(p) = \sum \omega$ over its occurrences. Cost of a family: $\kappa(\mathcal{P}) = \sum_{p} W(p) = \sum_{v} \omega(v)\,\operatorname{occ}(v)$, which is the length of the flattened text.

## 2. Problem

An arrow $(u, v)$ is respected when $u$ and $v$ are consecutive somewhere in $D$. Inside a route this holds for every arrow of the route. Across a route boundary the adjacent pair is (sink, source), and a sink has no outgoing arrow, so a boundary never fakes an arrow.

**Problem (MP).** Among families that cover every arrow, find one of minimum cost $\kappa$.

There is no cap on occurrences, so no arrow is sacrificed. The only edges reported as not respected are those removed to break cycles.

## 3. Reduction to a flow problem

Let $f(e)$ be the number of routes through arrow $e$. A family is a flow, and a flow is a family:

- Any admissible family gives an integer $f \geq 1$ with conservation at every node outside $S \cup T$.
- Conversely, any integer $f \geq 1$ with conservation decomposes into $k = \sum_{v \in S} \operatorname{out}_f(v)$ routes. Acyclicity guarantees the decomposition has no closed loops.

A unit of flow on $e = (u, v)$ adds one occurrence of $v$, and one more of $u$ if $u$ is a source. With

$$
c(e)=\omega(\mathrm{head}(e))+\omega(\mathrm{tail}(e))\,[\mathrm{tail}(e)\in S]
$$

the cost becomes linear:

$$
\kappa = \sum_{e} c(e)\,f(e) + \sum_{v\text{ isolated}} \omega(v).
$$

So MP is

$$
\begin{aligned}
\min_f \quad & \sum_{e\in E} c(e)\,f(e) \\
\text{s.t.} \quad & f(e)\geq 1,\quad f(e)\in\mathbb{Z}, \\
& \sum_{e\in\mathrm{in}(v)}f(e)=\sum_{e\in\mathrm{out}(v)}f(e),
\quad v\notin S\cup T.
\end{aligned}
$$

a minimum-cost flow with lower bounds. Its constraint matrix is a network matrix, so an integral optimum exists and the problem is polynomial.

**Excess form.** Write $f = 1 + g$ with $g \geq 0$, and $\delta(v) = d^{-}(v) - d^{+}(v)$. Conservation becomes $\operatorname{out}_g(v) - \operatorname{in}_g(v) = \delta(v)$ at internal nodes:

- A node with $\delta > 0$ (more arrows in than out) must push $\delta$ extra units forward. In reading terms, an extra route arrives at $v$ and must continue to a sink, repeating everything downstream.
- A node with $\delta < 0$ (a split) must receive $-\delta$ extra units, supplied by a source or by a surplus node. In reading terms, the part before the split is repeated.
- Sources supply and sinks absorb any amount at no extra charge beyond $c(e)$.

The base cost $\sum c(e)$ is paid by $f \equiv 1$. The optimum adds the cheapest transport of the excess, a transportation problem on the DAG with arc costs $c(e)$.

## 4. Properties of an optimal family

1. **Lower bound.** Every admissible family has $\operatorname{occ}(v) \geq \max(d^{-}(v), d^{+}(v), 1)$, because an occurrence has at most one predecessor and one successor. The bound holds with equality at every node when the graph is balanced (next property).
2. **Balanced graphs.** If $\delta(v) = 0$ at every internal node, $f \equiv 1$ is optimal, nothing is repeated beyond the degrees, and
   $$\kappa^{*} = \sum_e c(e) + \sum_{v\text{ isolated}} \omega(v).$$
3. **No redundant route.** In an optimal family every route has an arrow that no other route covers. Otherwise deleting the route keeps coverage and lowers $\kappa$, since $\omega > 0$. Hence no two routes are identical, there are at most $|E|$ routes, and $|D| \leq |E|\cdot|V|$ occurrences. Repetition grows polynomially, never exponentially.
4. **Weights and IDs do not change coverage.** Coverage is fixed by the model. Weights $\omega$ enter only through $c(e)$ and decide which flow is cheapest. IDs never change $\kappa^{*}$; they only choose among equally cheap solutions.

## 5. Canonical optimum

Optimal flows are rarely unique, so one is selected by ID alone. Order the arrows $e_1 < e_2 < \ldots < e_m$ by ID. The canonical flow $g^{*}$ is the optimal $g$ that is lexicographically smallest in $(g(e_1), g(e_2), \ldots, g(e_m))$.

It is computed with exact integer arithmetic by perturbing costs. Let $\beta = m + 1$ and

$$
c'(e_i)=c(e_i)\,\beta^{m}+\beta^{m-i}
$$

Every optimal flow has $g(e) < \beta$ by property 3, so the perturbation term identifies $g$ uniquely, and its total stays below $\beta^m$, so it never overrides a real cost difference. Minimizing $c'$ returns $g^{*}$, then $f^{*} = 1 + g^{*}$.

## 6. Dominance and serialization

With $f^{*}$ fixed, dominance by weight decides who continues with whom and in what order routes appear. Define the arm weights over the whole graph:

$$
\begin{aligned}
B(v)&=\omega(v)+\max_{u\in\mathrm{pred}(v)}B(u),\\
F(v)&=\omega(v)+\max_{w\in\mathrm{succ}(v)}F(w)
\end{aligned}
$$

with max over an empty set equal to $0$. $B(u)$ is the heaviest chain arriving at $u$, $F(w)$ the heaviest chain leaving $w$.

1. **Units.** At a node $v$ each arrow $e$ contributes $f^{*}(e)$ units, numbered $j = 1, \ldots, f^{*}(e)$. In-units and out-units are equal in number at every internal node.
2. **Pairing.** Sort the in-units of $v$ by $(-B(\mathrm{tail}(e)), \operatorname{id}(e), j)$ and the out-units by $(-F(\mathrm{head}(e)), \operatorname{id}(e), j)$. The $k$-th in-unit continues into the $k$-th out-unit. Heavy arms meet heavy arms, in-arms and out-arms are ranked on the same weight scale, and ties fall to IDs.
3. **Tracing.** Each out-unit of a source starts a route. Follow the pairings until a sink ends it.
4. **Route order.** Sort routes by $(-W(p), \text{sequence of node IDs}, \text{lexicographic})$. A prefix tie is impossible because routes end at sinks, and identical routes do not exist by property 3, so the order is total.
5. **Components.** Each weakly connected component forms one block. Blocks are ordered by (negative weight of the heaviest route, smallest node ID). Routes sit inside their block in the order of step 4.
6. **Flattening.** Replace each directory occurrence by its resolved sequence $L(d)$. This is a monoid homomorphism, so inner resolutions are never redone, and $|h(p)| = W(p)$.

The result is a function of $(G, \omega, \text{IDs})$ only. It does not depend on storage order, creation order or coordinates, and renaming nodes by an ID-preserving bijection renames the output.

## 7. Algorithm

1. **Prepare.** Drop empty directories. Break cycles: in each strongly connected component, run a DFS that starts at the smallest ID and follows arrows in ID order, and remove the back edges. Report them as cycle edges. Compute $\omega$ bottom-up through the directory tree.
2. **Costs and arms.** Compute $S$, $T$, $\delta$, $c(e)$, $B$ and $F$ in topological order.
3. **Flow.** Solve the excess problem with perturbed costs $c'$ by successive shortest paths with potentials. There are at most $\sum |\delta| \leq 2|E|$ augmentations, each a shortest-path search on the residual graph.
4. **Pair and trace** as in section 6, steps 1 to 3.
5. **Order** routes and blocks as in steps 4 and 5, concatenate, and apply the flattening.

Output size is at most $|E|\cdot|V|$ occurrences plus isolated nodes. The only non-linear part of the cost is the flow computation, which is polynomial.

## 8. Worked examples

All weights are $1$ and IDs follow the letters.

| Graph | Routes in emission order | Document |
| --- | --- | --- |
| $A\to B\to N$, $A\to C\to N$ | $A\ B\ N$; $A\ C\ N$ | $A\ B\ N\ A\ C\ N$ |
| $A\to B\to N$, $X\to Y\to Z\to N$, $N\to C\to D$ | $X\ Y\ Z\ N\ C\ D$; $A\ B\ N\ C\ D$ | $X\ Y\ Z\ N\ C\ D\ A\ B\ N\ C\ D$ |
| $A\to\{B,C\}\to D\to\{E,F\}\to G$ | $A\ B\ D\ E\ G$; $A\ C\ D\ F\ G$ | $A\ B\ D\ E\ G\ A\ C\ D\ F\ G$ |
| $X\to M$, $M\to P$, $M\to Q$ | $X\ M\ P$; $X\ M\ Q$ | $X\ M\ P\ X\ M\ Q$ |

- **Diamond.** $f \equiv 1$, $\kappa^{*} = 6$, and IDs order the two equal routes.
- **Funnel.** $N$ has $\delta = 1$, so one extra unit continues $N\to C\to D$, costing $2$ on top of the base cost $9$. The heavier arm $Z\to N$ takes the first unit and the route weights are $6$ and $5$.
- **Ladder.** Balanced, so $f \equiv 1$. At $D$ both in-arms and both out-arms tie, and IDs pair them.
- **Fan-out.** $M$ has $\delta = -1$, so the source $X$ is repeated to feed the second branch.
