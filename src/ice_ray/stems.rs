//! T-junction assignment. Anneal global stem directions, then repair local
//! defects by searching for paths of flips and removing small convex unions.
use super::*;
const HUGE: f64 = 1000.;
const MAX_WALK: usize = 14;
const MAX_CHAIN: usize = 2 * MAX_WALK + 2;
const UNION_LIMIT: usize = 6;
const PHI_MIN: f64 = 44. * PI / 180.;
const SIN_MIN: f64 = 0.6946583704589973; // sin(44 degrees)

struct Junction {
    edges: [usize; 3],
    directions: [Vec2; 3],
    costs: [f64; 3],
    /// For each stem choice `s`, `[x, y, z]` where `y, z` are the two cells
    /// separated by `edges[s]` and `x` is the third cell across the through-line.
    triples: [[usize; 3]; 3],
}
impl Junction {
    fn new(g: &Graph, v: usize) -> Self {
        let adj = &g.vertices[v].adj;
        let edges = [adj[0], adj[1], adj[2]];
        let directions = edges.map(|e| {
            unit(sub(
                g.edges[e].other(Image::new(v)).at(&g.orig, &g.d),
                g.orig[v],
            ))
        });
        let costs = std::array::from_fn(|s| {
            let a = directions[(s + 1) % 3];
            let b = directions[(s + 2) % 3];
            let dev = PI - dot(a, b).clamp(-1., 1.).acos();
            let phi = cross(unit(sub(a, b)), directions[s]).abs().min(1.).asin();
            let gap = (PHI_MIN - phi).max(0.);
            2.5 * dev * dev + 6. * gap * gap
        });
        let triples = std::array::from_fn(|s| {
            let edge = g.edges[edges[s]];
            let (y, z) = (edge.left, edge.right);
            let other = g.edges[edges[usize::from(s == 0)]];
            let x = if other.left == y || other.left == z {
                other.right
            } else {
                other.left
            };
            [x, y, z]
        });
        Self {
            edges,
            directions,
            costs,
            triples,
        }
    }
}

// Reuse one walk buffer for all local cost and violation checks.
struct Chain {
    vertices: [Image; MAX_CHAIN + 1],
    edges: [usize; MAX_CHAIN],
    len: usize,
}
impl Chain {
    fn mark(&self, seen: &mut [u32], token: u32) {
        for &e in &self.edges[..self.len] {
            seen[e] = token
        }
    }
}
#[derive(Default)]
struct Score {
    cost: f64,
    violations: i32,
    bad_geometry: bool,
}
#[derive(Default)]
struct Local {
    edge: usize,
    count: usize,
    violations: i32,
    bad_geometry: bool,
}
#[derive(Clone, Copy, Default)]
struct Node {
    parent: usize,
    edge: usize,
    v: usize,
    stem: usize,
    prev: usize,
    delta: i32,
    depth: usize,
}
#[derive(Default)]
struct Search {
    nodes: Vec<Node>,
    low: Vec<usize>,
    high: Vec<usize>,
    visited: Vec<u32>,
    token: u32,
}

struct Solver<'a> {
    g: &'a Graph,
    junctions: Vec<Option<Junction>>,
    stems: Vec<usize>,
    chain: Chain,
    visited: Vec<u32>,
    seen: Vec<u32>,
    walks: u32,
    limit: u32,
    hard: f64,
    soft: f64,
    rand: &'a mut dyn FnMut() -> f64,
}

pub(super) fn solve(g: &Graph, rand: &mut dyn FnMut() -> f64) -> Option<(Vec<Vec<Image>>, usize)> {
    let n = g.vertices.len();
    let mut order = Vec::with_capacity(n);
    let mut stems = vec![0; n];
    let junctions = g
        .vertices
        .iter()
        .enumerate()
        .map(|(i, v)| {
            if v.kind != 0 {
                return None;
            }
            order.push(i);
            stems[i] = (rand() * 3.) as usize;
            Some(Junction::new(g, i))
        })
        .collect();
    let mut s = Solver {
        g,
        junctions,
        stems,
        chain: Chain {
            vertices: [Image::default(); MAX_CHAIN + 1],
            edges: [0; MAX_CHAIN],
            len: 0,
        },
        visited: vec![0; n],
        seen: vec![0; g.edges.len()],
        walks: 0,
        limit: if g.d.h > 0. { 18000 } else { 34000 },
        hard: HUGE,
        soft: 0.25,
        rand,
    };
    let mut search = Search {
        visited: vec![0; g.edges.len()],
        ..Search::default()
    };
    s.anneal(&mut order, &mut search);
    let unions = s.eliminate_unions(&mut search);
    s.break_cycles();
    let mut lines = Vec::new();
    let token = s.walks + 1;
    for &e in &g.interior {
        if s.seen[e] == token {
            continue;
        }
        if !s.walk(e) {
            return None;
        }
        s.chain.mark(&mut s.seen, token);
        lines.push(s.chain.vertices[..=s.chain.len].to_vec());
    }
    Some((lines, unions))
}

impl Solver<'_> {
    #[inline]
    fn through(&self, v: usize, e: usize) -> Option<usize> {
        const OTHER: [[usize; 2]; 3] = [[1, 2], [2, 0], [0, 1]];
        let j = self.junctions[v].as_ref()?;
        let stem = self.stems[v];
        if j.edges[stem] == e {
            return None;
        }
        let [a, b] = OTHER[stem];
        let ea = j.edges[a];
        Some(if ea == e { j.edges[b] } else { ea })
    }

    fn walk(&mut self, start: usize) -> bool {
        self.walks += 1;
        let mut edge = start;
        let mut v = Image::new(self.g.edges[start].a);
        let mut steps = 0;
        while let Some(next) = self.through(v.id, edge) {
            v = self.g.edges[next].other(v);
            edge = next;
            steps += 1;
            if edge == start || steps > MAX_WALK {
                return false;
            }
        }
        self.chain.vertices[0] = v;
        self.visited[v.id] = self.walks;
        for k in 0..MAX_CHAIN {
            v = self.g.edges[edge].other(v);
            self.chain.edges[k] = edge;
            self.chain.vertices[k + 1] = v;
            if self.visited[v.id] == self.walks {
                return false;
            }
            self.visited[v.id] = self.walks;
            if let Some(next) = self.through(v.id, edge) {
                edge = next
            } else {
                self.chain.len = k + 1;
                return true;
            }
        }
        false
    }

    fn score(&self) -> Score {
        let k = self.chain.len;
        let vs = &self.chain.vertices;
        let g = self.g;
        let v0 = vs[0];
        let vk = vs[k];
        let b = g.vertices[v0.id].kind + g.vertices[vk.id].kind;
        if k == 1 && b == 0 {
            return Score {
                cost: self.soft * (2.8 * 4.),
                ..Score::default()
            };
        }
        let p0 = v0.at(&g.orig, &g.d);
        let chord = sub(vk.at(&g.orig, &g.d), p0);
        let len2 = norm2(chord);
        let inv_l2 = if len2 > 1e-24 { 1. / len2 } else { 1e24 };
        let inv_a2 = g.d.inv * g.d.inv;
        let opposite = g.opposite(v0.id, vk.id);
        let deficit = 3usize.saturating_sub(k + b) as f64;
        let mut c = 2.8 * deficit * deficit;
        if b == 2 && k >= 2 {
            c += 2.8 * 1.5
        }
        let mut bad = false;
        for v in [v0.id, vk.id] {
            if g.vertices[v].kind == 1 {
                let axis = 1 - g.vertices[v].side % 2;
                let sin2 = chord[axis] * chord[axis] * inv_l2;
                if sin2 < SIN_MIN * SIN_MIN {
                    let sin = sin2.sqrt();
                    bad |= sin < 0.44;
                    let gap = SIN_MIN - sin;
                    c += 10. * gap * gap;
                }
            }
        }
        let mut side = [0usize; 2];
        let weight = 16. * inv_a2 * inv_l2;
        for &im in &vs[1..k] {
            let off = cross(chord, sub(im.at(&g.orig, &g.d), p0));
            let dev2 = off * off;
            bad |= dev2 * inv_l2 * inv_a2 > 0.1849;
            c += weight * dev2;
            let v = im.id;
            let cr = cross(
                chord,
                self.junctions[v].as_ref().unwrap().directions[self.stems[v]],
            );
            side[usize::from(cr > 0.)] += 1;
            if cr * cr < SIN_MIN * SIN_MIN * len2 {
                let sin = (cr * cr * inv_l2).sqrt();
                bad |= sin < 0.44;
                let gap = SIN_MIN - sin;
                c += 10. * gap * gap;
            }
        }
        let excess = k
            .saturating_sub(MAX_SEGMENTS)
            .max(side[0].max(side[1]).saturating_sub(MAX_SIDE));
        let mut hard = if opposite { self.hard * 3. } else { 0. };
        let max_len = g.d.max_len * 0.92;
        if len2 > max_len * max_len {
            bad = true;
            if self.soft > 0.5 {
                hard += self.hard * (1. + (len2.sqrt() - max_len) * g.d.inv)
            }
        }
        hard += self.hard * excess as f64;
        Score {
            cost: self.soft * c + hard,
            violations: excess as i32 + 2 * i32::from(opposite),
            bad_geometry: bad,
        }
    }

    fn local_cost(&mut self, v: usize) -> f64 {
        let j = self.junctions[v].as_ref().unwrap();
        let s = self.stems[v];
        let base = self.soft * j.costs[s];
        let token = self.walks + 1;
        let mut cost = 0.;
        for e in [j.edges[s], j.edges[usize::from(s == 0)]] {
            if self.seen[e] == token {
                continue;
            }
            if self.walk(e) {
                self.chain.mark(&mut self.seen, token);
                cost += self.score().cost;
            } else {
                self.seen[e] = token;
                cost += self.hard * 100.;
            }
        }
        base + cost
    }

    fn inspect(&mut self, v: usize) -> Local {
        let token = self.walks + 1;
        let mut local = Local::default();
        for e in self.junctions[v].as_ref().unwrap().edges {
            if self.seen[e] == token {
                continue;
            }
            let viol = if self.walk(e) {
                self.chain.mark(&mut self.seen, token);
                let score = self.score();
                local.bad_geometry |= score.bad_geometry;
                score.violations
            } else {
                self.seen[e] = token;
                local.bad_geometry = true;
                100
            };
            if viol > 0 {
                local.edge = e;
                local.count += 1;
                local.violations += viol;
            }
        }
        local
    }

    fn clean(&mut self) -> bool {
        let mut clean = true;
        let token = self.walks + 1;
        for &e in &self.g.interior {
            if self.seen[e] == token {
                continue;
            }
            if self.walk(e) {
                self.chain.mark(&mut self.seen, token);
                clean &= self.score().violations == 0;
            } else {
                self.seen[e] = token;
                clean = false
            }
        }
        clean
    }

    fn break_cycles(&mut self) {
        for _ in 0..6 {
            let mut cycle = false;
            for &e in &self.g.interior {
                if self.walk(e) {
                    continue;
                }
                cycle = true;
                let edge = self.g.edges[e];
                let v = if self.junctions[edge.a].is_some() {
                    edge.a
                } else {
                    edge.b
                };
                if let Some(j) = &self.junctions[v] {
                    self.stems[v] = j.edges.iter().position(|&x| x == e).unwrap();
                }
            }
            if !cycle {
                break;
            }
        }
    }

    fn shuffle(&mut self, order: &mut [usize]) {
        for i in (1..order.len()).rev() {
            let j = ((self.rand)() * (i + 1) as f64) as usize;
            order.swap(i, j);
        }
    }

    fn sweep(&mut self, order: &mut [usize], temp: f64, polish: bool) {
        self.shuffle(order);
        for &v in order.iter() {
            if polish && self.walks >= self.limit {
                break;
            }
            let cur = self.stems[v];
            let base = self.local_cost(v);
            if temp > 0. {
                self.stems[v] = (cur + 1 + ((self.rand)() * 2.) as usize) % 3;
                let delta = self.local_cost(v) - base;
                if delta > 0. && (delta >= 16. * temp || (self.rand)() >= (-delta / temp).exp()) {
                    self.stems[v] = cur
                }
            } else {
                let mut best = cur;
                let mut best_cost = base - 1e-9;
                for s in 0..3 {
                    if s == cur {
                        continue;
                    }
                    self.stems[v] = s;
                    let cost = self.local_cost(v);
                    if cost < best_cost {
                        best = s;
                        best_cost = cost
                    }
                }
                self.stems[v] = best;
            }
        }
    }

    fn anneal(&mut self, order: &mut [usize], q: &mut Search) {
        let count = if self.g.d.h > 0. { 15 } else { 16 };
        for sw in 0..count {
            if self.walks >= self.limit * 55 / 100 && sw >= 5 {
                break;
            }
            let f = sw as f64 / (count - 1) as f64;
            let (hard, t) = if sw < 4 {
                let ratio = sw as f64 / 4.;
                (4. + 20. * ratio, 2.8 * (1. - ratio) + 1.)
            } else if sw == count - 7 {
                (3.5, 2.4)
            } else {
                (HUGE, 0.85 * (1. - 0.45 * f))
            };
            self.hard = hard;
            self.sweep(order, t, false);
            if (sw == 6 || sw == count - 1 || sw == 13) && self.clean() {
                break;
            }
        }
        self.hard = HUGE;
        self.soft = 1.;
        self.break_cycles();
        self.repair(q, 24, 7);
        self.repair(q, 110, 11);
        for _ in 0..5 {
            if self.walks >= self.limit * 88 / 100 {
                break;
            }
            let mut patch = self.patch();
            if patch.is_empty() {
                break;
            }
            self.soft = 0.15;
            for sw in 0..5 {
                if self.walks >= self.limit * 90 / 100 {
                    break;
                }
                self.hard = if sw == 0 { 3. } else { HUGE };
                self.sweep(&mut patch, if sw == 0 { 2.2 } else { 0.75 }, false);
            }
            self.hard = HUGE;
            self.soft = 1.;
            self.break_cycles();
            self.repair(q, 96, 10);
        }
        if self.walks < self.limit * 88 / 100 {
            for &v in order.iter() {
                if self.walks >= self.limit * 92 / 100 {
                    break;
                }
                let before = self.inspect(v);
                if !before.bad_geometry || before.violations > 0 {
                    continue;
                }
                let cur = self.stems[v];
                for s in 0..3 {
                    if s == cur {
                        continue;
                    }
                    self.stems[v] = s;
                    let after = self.inspect(v);
                    if !after.bad_geometry
                        && (after.violations == 0
                            || (after.violations == 1
                                && self.bfs(q, after.edge, 24, 7, v, Repair::Clean)))
                    {
                        break;
                    }
                    self.stems[v] = cur;
                }
            }
        }
        self.hard = HUGE * 10.;
        self.sweep(order, 0.8, true);
        self.sweep(order, 0., true);
    }

    // Violation vertices and their three-hop neighborhood.
    fn patch(&mut self) -> Vec<usize> {
        let mut patch = Vec::new();
        let mut added = vec![false; self.stems.len()];
        let mut push = |v: usize, patch: &mut Vec<usize>| {
            if !added[v] && self.g.vertices[v].kind == 0 {
                added[v] = true;
                patch.push(v)
            }
        };
        let token = self.walks + 1;
        for &e in &self.g.interior {
            if self.seen[e] == token {
                continue;
            }
            if self.walk(e) {
                self.chain.mark(&mut self.seen, token);
                if self.score().violations > 0 {
                    for v in &self.chain.vertices[..=self.chain.len] {
                        push(v.id, &mut patch)
                    }
                }
            } else {
                self.seen[e] = token;
                push(self.g.edges[e].a, &mut patch)
            }
        }
        let mut from = 0;
        for _ in 0..3 {
            let end = patch.len();
            for i in from..end {
                let v = patch[i];
                for &e in &self.g.vertices[v].adj {
                    push(self.g.edges[e].other(Image::new(v)).id, &mut patch)
                }
            }
            from = end;
        }
        patch
    }

    fn repair(&mut self, q: &mut Search, nodes: usize, depth: usize) {
        let mut seen = vec![0; self.g.edges.len()];
        for pass in 1..=2 {
            let mut changed = false;
            for &e in &self.g.interior {
                if self.walks >= self.limit * 84 / 100 {
                    break;
                }
                if seen[e] == pass {
                    continue;
                }
                if self.walk(e) {
                    self.chain.mark(&mut seen, pass);
                    if self.score().violations == 0 {
                        continue;
                    }
                } else {
                    seen[e] = pass
                }
                changed |= self.bfs(q, e, nodes, depth, NONE, Repair::Normal);
            }
            if !changed {
                break;
            }
        }
    }

    // Two-tier BFS prefers paths with no net increase in line violations.
    // Replay each path on the current graph and undo it on failure.
    fn bfs(
        &mut self,
        q: &mut Search,
        e: usize,
        max_nodes: usize,
        max_depth: usize,
        locked: usize,
        mode: Repair,
    ) -> bool {
        q.token += 1;
        if self.walk(e) {
            if self.score().violations == 0 {
                return false;
            }
            self.chain.mark(&mut q.visited, q.token);
        } else {
            q.visited[e] = q.token
        }
        q.nodes.clear();
        q.low.clear();
        q.high.clear();
        q.nodes.push(Node {
            edge: e,
            ..Node::default()
        });
        q.low.push(0);
        let (mut lo, mut hi) = (0, 0);
        for _ in 0..max_nodes {
            let head = if lo < q.low.len() {
                lo += 1;
                q.low[lo - 1]
            } else if hi < q.high.len() {
                hi += 1;
                q.high[hi - 1]
            } else {
                break;
            };
            let node = q.nodes[head];
            let mut path = [0; 32];
            let mut len = 0;
            let mut i = head;
            while i > 0 {
                path[len] = i;
                len += 1;
                i = q.nodes[i].parent
            }
            let path = &path[..len];
            for &idx in path.iter().rev() {
                let n = q.nodes[idx];
                self.stems[n.v] = n.stem;
            }
            let mut candidates = [0; MAX_CHAIN + 1];
            let mut count = 0;
            let walked = self.walk(node.edge);
            if !walked {
                let edge = self.g.edges[node.edge];
                self.chain.len = 1;
                self.chain.vertices[0] = Image::new(edge.a);
                self.chain.vertices[1] = Image::new(edge.b);
            }
            for im in &self.chain.vertices[..=self.chain.len] {
                let v = im.id;
                if v == locked
                    || self.junctions[v].is_none()
                    || (walked && path.iter().any(|&idx| q.nodes[idx].v == v))
                {
                    continue;
                }
                candidates[count] = v;
                count += 1;
            }
            let candidates = &mut candidates[..count];
            if mode == Repair::Random {
                self.shuffle(candidates)
            }
            for &v in candidates.iter() {
                let cur = self.stems[v];
                let old = self.inspect(v).violations;
                let off = if mode == Repair::Random {
                    ((self.rand)() * 3.) as usize
                } else {
                    0
                };
                for j in 0..3 {
                    let stem = (j + off) % 3;
                    if stem == cur {
                        continue;
                    }
                    self.stems[v] = stem;
                    let after = self.inspect(v);
                    let delta = node.delta + (after.violations - old);
                    if mode != Repair::Clean || !after.bad_geometry {
                        if delta < 0 {
                            return true;
                        }
                        if node.depth < max_depth
                            && q.nodes.len() < max_nodes * 2
                            && after.count == 1
                            && after.violations < 50
                            && delta <= 1
                            && self.walk(after.edge)
                        {
                            let edges = &self.chain.edges[..self.chain.len];
                            if let Some(&edge) = edges.iter().find(|&&e| q.visited[e] != q.token) {
                                self.chain.mark(&mut q.visited, q.token);
                                let idx = q.nodes.len();
                                q.nodes.push(Node {
                                    parent: head,
                                    edge,
                                    v,
                                    stem,
                                    prev: cur,
                                    delta,
                                    depth: node.depth + 1,
                                });
                                if delta <= 0 {
                                    q.low.push(idx)
                                } else {
                                    q.high.push(idx)
                                }
                            }
                        }
                    }
                    self.stems[v] = cur;
                }
            }
            for &idx in path {
                let n = q.nodes[idx];
                self.stems[n.v] = n.prev;
            }
        }
        false
    }

    fn eliminate_unions(&mut self, q: &mut Search) -> usize {
        let mut search = Unions::new(self.g.cells.len());
        let roots: Vec<_> = (0..self.g.cells.len()).collect();
        let mut count = 0;
        let g = self.g;
        for _ in 0..5 {
            search.run(self, &roots, true);
            let bad = std::mem::take(&mut search.found);
            count = bad.len();
            let mut changed = false;
            for (len, group) in bad {
                let mut vs = Vec::new();
                for &c in &group[..len] {
                    for im in &g.cells[c] {
                        if g.vertices[im.id].kind == 0 && !vs.contains(&im.id) {
                            vs.push(im.id)
                        }
                    }
                }
                changed |= self.break_union(&vs, q, &mut search);
            }
            if !changed {
                break;
            }
        }
        count
    }

    fn break_union(&mut self, vertices: &[usize], q: &mut Search, search: &mut Unions) -> bool {
        let mut best = None;
        let mut best_delta = -1e-6;
        let g = self.g;
        for &v in vertices {
            let cur = self.stems[v];
            let base = self.local_cost(v);
            let roots = &g.vertices[v].cells;
            let mut before = None;
            for s in 0..3 {
                if s == cur {
                    continue;
                }
                self.stems[v] = s;
                let change = self.local_cost(v) - base;
                if change > HUGE * 4. {
                    continue;
                }
                let initial = *before.get_or_insert_with(|| {
                    self.stems[v] = cur;
                    let n = search.run(self, roots, false);
                    self.stems[v] = s;
                    n
                });
                let delta = change + HUGE * 2. * (search.run(self, roots, false) - initial);
                if delta < best_delta {
                    best_delta = delta;
                    best = Some((v, s))
                }
            }
            self.stems[v] = cur;
        }
        if let Some((v, s)) = best {
            self.stems[v] = s;
            return true;
        }
        for &v in vertices {
            let cur = self.stems[v];
            let roots = &g.vertices[v].cells;
            let before = search.run(self, roots, false);
            for s in 0..3 {
                if s == cur {
                    continue;
                }
                self.stems[v] = s;
                let local = self.inspect(v);
                if local.violations == 1 {
                    let saved = self.stems.clone();
                    if self.bfs(q, local.edge, 56, 10, v, Repair::Random) {
                        if search.run(self, roots, false) < before {
                            return true;
                        }
                        self.stems = saved;
                    }
                }
                self.stems[v] = cur;
            }
        }
        false
    }
}

#[derive(PartialEq)]
enum Repair {
    Normal,
    Clean,
    Random,
}

// Redelmeier enumeration. A reflex corner forces the adjacent missing cell;
// otherwise branch over the unused frontier, forbidding earlier siblings.
struct Unions {
    limit: usize,
    budget: i32,
    member: Vec<bool>,
    forbid: Vec<bool>,
    group: Vec<usize>,
    found: Vec<(usize, [usize; UNION_LIMIT])>,
}
impl Unions {
    fn new(n: usize) -> Self {
        Self {
            limit: UNION_LIMIT.min(n.saturating_sub(1)),
            budget: 0,
            member: vec![false; n],
            forbid: vec![false; n],
            group: Vec::with_capacity(UNION_LIMIT),
            found: Vec::new(),
        }
    }
    fn run(&mut self, s: &Solver<'_>, roots: &[usize], ordered: bool) -> f64 {
        self.found.clear();
        if self.limit < 3 {
            return 0.;
        }
        for &r in roots {
            self.budget = 2000;
            self.visit(s, r, if ordered { r } else { 0 });
        }
        self.found.len() as f64
    }
    fn visit(&mut self, s: &Solver<'_>, c: usize, min: usize) {
        self.group.push(c);
        self.member[c] = true;
        self.dfs(s, min);
        self.group.pop();
        self.member[c] = false;
    }
    fn dfs(&mut self, s: &Solver<'_>, min: usize) {
        self.budget -= 1;
        if self.budget <= 0 {
            return;
        }
        for &c in &self.group {
            for im in &s.g.cells[c] {
                let v = im.id;
                let Some(j) = &s.junctions[v] else { continue };
                let [x, y, z] = j.triples[s.stems[v]];
                if self.member[y] == self.member[z] {
                    continue;
                }
                if self.member[x] {
                    let missing = if self.member[y] { z } else { y };
                    if self.group.len() < self.limit && missing >= min && !self.forbid[missing] {
                        self.visit(s, missing, min)
                    }
                    return;
                }
            }
        }
        if self.group.len() >= 3 {
            let len = self.group.len();
            let mut key = [0usize; UNION_LIMIT];
            key[..len].copy_from_slice(&self.group);
            key[..len].sort_unstable();
            let entry = (len, key);
            if !self.found.contains(&entry) {
                self.found.push(entry)
            }
            return;
        }
        // At most two cells can branch, so their combined frontier is bounded by
        // twice the Voronoi clipping buffer size.
        let mut next = [0; 128];
        let mut count = 0;
        for &c in &self.group {
            for &nbr in &s.g.neighbors[c] {
                if nbr >= min
                    && !self.member[nbr]
                    && !self.forbid[nbr]
                    && !next[..count].contains(&nbr)
                {
                    next[count] = nbr;
                    count += 1;
                }
            }
        }
        for &c in &next[..count] {
            self.visit(s, c, min);
            self.forbid[c] = true;
        }
        for &c in &next[..count] {
            self.forbid[c] = false
        }
    }
}
