//! Fit straight bars by principal component analysis. Every junction is
//! recomputed from line intersections, including during local optimization.
use super::*;
const MIN_ANGLE: f64 = 30. * PI / 180.;
const SOFT_ANGLE: f64 = MIN_ANGLE * 1.15;

#[derive(Default, Clone, Copy)]
struct Axis {
    center: Vec2,
    dir: Vec2,
}

#[derive(Default)]
struct Incident {
    stem: Option<Image>,
    through: Option<Image>,
}
#[derive(Default)]
struct Line {
    vertices: Vec<Image>,
    neighbors: Vec<usize>,
    cells: Vec<usize>,
    axis: Axis,
    active: u8,
}
struct Fit<'a> {
    g: &'a Graph,
    points: Vec<Vec2>,
    anchors: Vec<Vec2>,
    incident: Vec<Incident>,
    lines: Vec<Line>,
}

pub(super) fn solve(g: &Graph, chains: Vec<Vec<Image>>) -> Option<IceRayNetwork> {
    let mut incident: Vec<_> = g.vertices.iter().map(|_| Incident::default()).collect();
    let mut lines = Vec::with_capacity(chains.len());
    for (id, vertices) in chains.into_iter().enumerate() {
        let mut cells = Vec::new();
        for (m, &im) in vertices.iter().enumerate() {
            let at = &mut incident[im.id];
            let slot = if m == 0 || m == vertices.len() - 1 {
                &mut at.stem
            } else {
                &mut at.through
            };
            if slot.replace(Image { id, ..im }).is_some() {
                return None;
            }
            for &c in &g.vertices[im.id].cells {
                if !cells.contains(&c) {
                    cells.push(c)
                }
            }
        }
        lines.push(Line {
            vertices,
            cells,
            ..Line::default()
        })
    }
    for (v, j) in g.vertices.iter().zip(&incident) {
        if (v.kind == 0 && j.through.is_none()) || (v.kind < 2 && j.stem.is_none()) {
            return None;
        }
    }
    for (id, line) in lines.iter_mut().enumerate() {
        for im in &line.vertices {
            let j = &incident[im.id];
            let other = if j.through.is_some_and(|t| t.id == id) {
                j.stem
            } else {
                j.through
            };
            if let Some(other) = other
                && other.id != id
                && !line.neighbors.contains(&other.id)
            {
                line.neighbors.push(other.id);
            }
        }
    }
    let mut fit = Fit {
        g,
        points: g.orig.clone(),
        anchors: g.orig.clone(),
        incident,
        lines,
    };
    for i in 0..5 {
        fit.fit_axes();
        fit.intersect_all(0.5 * g.d.spacing);
        fit.relax(0.2 * (1. - i as f64 / 6.));
    }
    fit.fit_axes();
    fit.intersect_all(0.);
    fit.optimize();
    Some(fit.output())
}

impl Fit<'_> {
    fn fit_axes(&mut self) {
        for line in &mut self.lines {
            let point = |im: Image| im.at(&self.anchors, &self.g.d);
            let mut center = [0.; 2];
            for &im in &line.vertices {
                center = add(center, point(im))
            }
            center = center.map(|a| a / line.vertices.len() as f64);
            let (mut xx, mut xy, mut yy) = (0., 0., 0.);
            for &im in &line.vertices {
                let [x, y] = sub(point(im), center);
                xx += x * x;
                xy += x * y;
                yy += y * y;
            }
            let theta = 0.5 * (2. * xy).atan2(xx - yy);
            let mut dir = [theta.cos(), theta.sin()];
            if dot(
                dir,
                sub(
                    point(*line.vertices.last().unwrap()),
                    point(line.vertices[0]),
                ),
            ) < 0.
            {
                dir = mul(dir, -1.)
            }
            line.axis = Axis { center, dir };
        }
    }

    fn intersection(&self, v: usize) -> Option<Vec2> {
        let g = self.g;
        let vertex = &g.vertices[v];
        let at = &self.incident[v];
        let axis = |im: Image| {
            let line = self.lines[im.id].axis;
            (im.unshift(line.center, &g.d), line.dir)
        };
        if vertex.kind == 2 {
            return Some(g.orig[v]);
        }
        let (sc, sd) = axis(at.stem?);
        if vertex.kind == 1 {
            let b = vertex.side;
            let i = 1 - b % 2;
            let coord = [g.d.y0, g.d.x1, g.d.y1, g.d.x0][b];
            if sd[i].abs() < 0.2 {
                return None;
            }
            let mut p = add(sc, mul(sd, (coord - sc[i]) / sd[i]));
            p[i] = coord;
            Some(p)
        } else {
            let (tc, td) = axis(at.through?);
            let den = cross(td, sd);
            if den.abs() < 0.2 {
                return None;
            }
            Some(add(tc, mul(td, cross(sub(sc, tc), sd) / den)))
        }
    }
    fn intersect(&mut self, v: usize, limit: f64) -> usize {
        let Some(mut p) = self.intersection(v) else {
            self.points[v] = self.anchors[v];
            return 1;
        };
        if limit > 0. {
            let orig = self.g.orig[v];
            let delta = sub(p, orig);
            let length = norm2(delta).sqrt();
            if length > limit {
                p = add(orig, mul(delta, limit / length))
            }
        }
        self.points[v] = p;
        0
    }
    fn intersect_all(&mut self, limit: f64) -> usize {
        (0..self.points.len())
            .map(|v| self.intersect(v, limit))
            .sum()
    }
    fn relax(&mut self, weight: f64) {
        let g = self.g;
        for (v, vertex) in g.vertices.iter().enumerate() {
            if vertex.kind == 2 {
                continue;
            }
            let mut avg = [0.; 2];
            for &e in &vertex.adj {
                avg = add(avg, g.edges[e].other(Image::new(v)).at(&self.points, &g.d))
            }
            avg = avg.map(|a| a / vertex.adj.len() as f64);
            let p = self.points[v];
            let smoothed = add(p, mul(sub(avg, p), 0.14));
            self.anchors[v] = add(mul(smoothed, 1. - weight), mul(g.orig[v], weight));
        }
        let repel = g.d.min_edge * 1.45;
        for e in &g.edges {
            let im = e.other(Image::new(e.a));
            let edge = sub(im.at(&self.points, &g.d), self.points[e.a]);
            let orig = sub(im.at(&g.orig, &g.d), g.orig[e.a]);
            let len = norm2(edge).sqrt();
            let inverted = dot(edge, orig) <= 0.;
            if len < repel || inverted {
                let dir = unit(if inverted { orig } else { edge });
                let delta = mul(dir, 0.35 * (repel - if inverted { -len } else { len }));
                if g.vertices[e.a].kind != 2 {
                    self.anchors[e.a] = sub(self.anchors[e.a], delta)
                }
                if g.vertices[e.b].kind != 2 {
                    self.anchors[e.b] = add(self.anchors[e.b], delta)
                }
            }
        }
    }

    fn energy(&self, c: usize) -> (f64, bool) {
        let g = self.g;
        let cell = &g.cells[c];
        let inv = g.d.inv;
        let inv2 = inv * inv;
        let soft = g.d.min_edge * 1.2;
        let neg_cos_soft = -SOFT_ANGLE.cos();
        let (mut area, mut energy, mut angle_energy, mut valid) = (0., 0., 0., true);
        let mut p = cell[0].at(&self.points, &g.d);
        let p_last = cell[cell.len() - 1].at(&self.points, &g.d);
        let last_delta = sub(p, p_last);
        let mut prev = (last_delta, norm2(last_delta).sqrt());
        for (&v, &next) in cell.iter().zip(cell.iter().cycle().skip(1)) {
            let q = next.at(&self.points, &g.d);
            area += cross(p, q);
            let delta = sub(q, p);
            let len = norm2(delta).sqrt();
            if len < soft {
                let gap = (soft - len) * inv;
                energy += 600. * gap * gap;
                if len < g.d.min_edge {
                    valid = false;
                    energy += 8000. + 20000. * ((g.d.min_edge - len) * inv);
                }
            }
            energy += 0.15 * norm2(sub(p, v.at(&g.orig, &g.d))) * inv2;
            p = q;

            let (u, lu) = prev;
            let (w, lw) = (delta, len);
            prev = (w, lw);
            let scale = lu * lw;
            if scale < 1e-12 {
                valid = false;
                angle_energy += 50000.;
                continue;
            }
            let inv_l = 1. / scale;
            let cr = cross(u, w) * inv_l;
            let dt = dot(u, w) * inv_l;
            if cr < -1e-7 {
                valid = false;
                angle_energy += 50000. * (1. - cr)
            } else if cr < 1e-7 {
                if dt <= 0. {
                    valid = false;
                    angle_energy += 50000.
                }
            } else if dt < neg_cos_soft {
                let angle = PI - cr.atan2(dt);
                if angle < SOFT_ANGLE {
                    let gap = SOFT_ANGLE - angle;
                    angle_energy += 400. * gap * gap;
                    if angle < MIN_ANGLE {
                        valid = false;
                        angle_energy += 8000. + 20000. * (MIN_ANGLE - angle)
                    }
                }
            }
        }
        if area <= 1e-6 {
            valid = false;
            energy += 100000. + 50000. * (-area * inv2).max(0.)
        }
        (energy + angle_energy, valid)
    }

    fn penalty(&self, id: usize) -> f64 {
        let line = &self.lines[id];
        let d = &self.g.d;
        let mut cost = 0.;
        let mut prev = f64::NEG_INFINITY;
        let mut first = 0.;
        for (i, &im) in line.vertices.iter().enumerate() {
            let t = dot(sub(im.at(&self.points, d), line.axis.center), line.axis.dir);
            if i == 0 {
                first = t
            }
            let delta = t - prev;
            if delta < d.min_edge {
                cost += 25000. * (1. + (d.min_edge - delta) * d.inv)
            }
            prev = t;
        }
        let len = (prev - first).abs();
        if len > d.max_len {
            cost += 15000. * (1. + (len - d.max_len) * d.inv)
        }
        cost
    }

    fn wake_neighbors(&mut self, id: usize, priority: u8) {
        for i in 0..self.lines[id].neighbors.len() {
            let j = self.lines[id].neighbors[i];
            self.lines[j].active = self.lines[j].active.max(priority)
        }
    }

    fn mark_active(&mut self) -> bool {
        let mut any = false;
        for l in &mut self.lines {
            l.active = 0
        }
        for i in 0..self.lines.len() {
            if self.penalty(i) > 0. {
                any = true;
                self.lines[i].active = 1;
                self.wake_neighbors(i, 1)
            }
        }
        for (c, cell) in self.g.cells.iter().enumerate() {
            let (e, valid) = self.energy(c);
            if valid {
                continue;
            }
            any = true;
            let priority = if e >= 40000. { 2 } else { 1 };
            for im in cell {
                let j = &self.incident[im.id];
                for line in [j.through, j.stem].into_iter().flatten() {
                    self.lines[line.id].active = self.lines[line.id].active.max(priority);
                    self.wake_neighbors(line.id, priority)
                }
            }
        }
        any
    }

    fn update_line(&mut self, id: usize) -> usize {
        let mut n = 0;
        for i in 0..self.lines[id].vertices.len() {
            n += self.intersect(self.lines[id].vertices[i].id, 0.);
        }
        n
    }

    fn evaluate(&mut self, id: usize) -> f64 {
        let mut e = self.update_line(id) as f64 * 120000. + self.penalty(id);
        for &j in &self.lines[id].neighbors {
            e += self.penalty(j)
        }
        for &c in &self.lines[id].cells {
            e += self.energy(c).0
        }
        e
    }

    fn improve(&mut self, id: usize, step: f64, cos: f64, sin: f64) -> bool {
        let d = &self.g.d;
        let line = &self.lines[id];
        let orig = line.axis;
        let a = line.vertices[0].at(&self.points, d);
        let b = *line.vertices.last().unwrap();
        let [x, y] = self.points[b.id];
        let mid = [
            0.5 * (a[0] + x + b.x as f64 * d.w + b.y as f64 * d.shift),
            0.5 * (a[1] + y + b.y as f64 * d.h),
        ];
        let mut saved = [[0.; 2]; 32];
        for (dst, v) in saved.iter_mut().zip(&line.vertices) {
            *dst = self.points[v.id]
        }
        let mut best = self.evaluate(id);
        if best < 1. {
            self.lines[id].active = 0;
            return false;
        }
        let [dx, dy] = orig.dir;
        let mut selected = None;
        for rotate in [false, true] {
            for sign in [1., -1.] {
                let axis = if rotate {
                    let s = sin * sign;
                    Axis {
                        center: mid,
                        dir: [dx * cos - dy * s, dx * s + dy * cos],
                    }
                } else {
                    Axis {
                        center: add(orig.center, mul([-dy, dx], step * sign)),
                        ..orig
                    }
                };
                self.lines[id].axis = axis;
                let e = self.evaluate(id);
                if e < best - 1e-6 {
                    selected = Some(axis);
                    best = e;
                    break;
                }
            }
        }
        if let Some(axis) = selected {
            self.lines[id].axis = axis;
            self.update_line(id);
            if best > 100. {
                self.wake_neighbors(id, if best >= 40000. { 2 } else { 1 })
            } else {
                self.lines[id].active = 0
            }
            true
        } else {
            self.lines[id].active = 0;
            self.lines[id].axis = orig;
            for (p, v) in saved.into_iter().zip(&self.lines[id].vertices) {
                self.points[v.id] = p
            }
            false
        }
    }

    fn optimize(&mut self) {
        let mut left = if self.g.d.h > 0. { 180 } else { 800 };
        for (dist, angle) in [
            (0.12, 0.16_f64),
            (0.06, 0.08),
            (0.03, 0.04),
            (0.014, 0.018),
            (0.005, 0.007),
        ] {
            if !self.mark_active() {
                break;
            }
            let (cos, sin) = (angle.cos(), angle.sin());
            for _ in 0..if self.g.cells.len() > 260 { 2 } else { 3 } {
                let mut moved = false;
                for priority in [2, 1] {
                    for id in 0..self.lines.len() {
                        if self.lines[id].active != priority {
                            continue;
                        }
                        moved |= self.improve(id, dist * self.g.d.spacing, cos, sin);
                        left -= 1;
                        if left == 0 {
                            return;
                        }
                    }
                }
                if !moved {
                    break;
                }
            }
        }
    }

    fn output(mut self) -> IceRayNetwork {
        let mut invalid = self.intersect_all(0.);
        let g = self.g;
        let mut violations = 0;
        let position = |v: Image| v.at(&self.points, &g.d);
        for line in &self.lines {
            let vs = &line.vertices;
            let first = vs[0];
            let last = *vs.last().unwrap();
            let chord = sub(position(last), position(first));
            let chord_dir = unit(chord);
            let mut sides = [0; 2];
            for &im in &vs[1..vs.len() - 1] {
                let stem = self.incident[im.id].stem.unwrap();
                let branch = &self.lines[stem.id].vertices;
                let mut end = if branch[0].id == im.id {
                    branch[1]
                } else {
                    branch[branch.len() - 2]
                };
                end.x += im.x - stem.x;
                end.y += im.y - stem.y;
                let delta = sub(position(end), position(im));
                sides[usize::from(cross(chord_dir, delta) > 0.)] += 1;
            }
            if vs.len() > MAX_SEGMENTS + 1
                || sides[0].max(sides[1]) > MAX_SIDE
                || norm2(chord).sqrt() > g.d.max_len
                || g.opposite(first.id, last.id)
            {
                violations += 1
            }
        }
        let mut cells = Vec::with_capacity(g.cells.len());
        for (c, cell) in g.cells.iter().enumerate() {
            if !self.energy(c).1 {
                invalid += 1
            }
            let mut poly = Vec::with_capacity(cell.len());
            let mut prev = position(*cell.last().unwrap());
            let mut cur = position(cell[0]);
            for &im in cell.iter().cycle().skip(1).take(cell.len()) {
                let next = position(im);
                let u = sub(cur, prev);
                let w = sub(next, cur);
                let len = (norm2(u) * norm2(w)).sqrt();
                if len > 1e-12 && cross(u, w).abs() / len > 1e-6 {
                    poly.push(cur)
                }
                prev = cur;
                cur = next;
            }
            if poly.len() >= 3 {
                cells.push(poly)
            }
        }
        IceRayNetwork {
            cells,
            violations,
            invalid,
            unions: 0,
        }
    }
}
