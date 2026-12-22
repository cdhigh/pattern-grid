//! Inline DXF sketch emission. Keep arcs exact using LWPOLYLINE bulges and split
//! large sketches between entities to stay within the 1 MiB host JSON limit.
use crate::{
    cells::{CellCandidate, CellKind, regular_poly_vertices},
    host::{Host, Result, failure},
    math::{add2, js_round},
    surface::Plane,
};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

const HEADER: &str =
    "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n";
const FOOTER: &str = "0\nENDSEC\n0\nEOF\n";
// One MiB of command JSON. DXF consists only of ASCII, with newlines
// expanding to two bytes after JSON escaping.
const MAX_BYTES: usize = 500_000;

pub struct Chunk {
    text: String,
    cells: usize,
}

impl Chunk {
    fn new(capacity: usize) -> Self {
        let mut text = String::with_capacity(capacity.min(MAX_BYTES));
        text.push_str(HEADER);
        Self { text, cells: 0 }
    }
}

pub fn plan(cells: Vec<CellCandidate>) -> Vec<Chunk> {
    if cells.is_empty() {
        return Vec::new();
    }
    let mut chunks = Vec::new();
    let mut current = Chunk::new(128 + cells.len() * 160);
    let mut vertices = Vec::new();
    let mut remaining = cells.into_iter();
    while let Some(cell) = remaining.next() {
        let mark = current.text.len();
        append(&mut current.text, &mut vertices, cell);
        if current.text.len() == mark {
            continue;
        }
        if current.cells > 0 && current.text.len() + FOOTER.len() > MAX_BYTES {
            let tail = current.text.split_off(mark);
            current.text.push_str(FOOTER);
            chunks.push(current);
            current = Chunk::new(128 + (remaining.len() + 1) * tail.len());
            current.text.push_str(&tail);
        }
        current.cells += 1;
    }
    if current.cells > 0 {
        current.text.push_str(FOOTER);
        chunks.push(current);
    }
    chunks
}

/// Emit all DXF chunks into a fresh sketch on `plane`. The first chunk creates the
/// sketch on `plane`; any follow-up chunks append to it.
pub fn emit(host: &mut Host, chunks: Vec<Chunk>, plane: Plane) -> Result<(u64, usize)> {
    #[derive(Serialize)]
    struct Insert<'a> {
        text: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        plane: Option<Plane>,
    }
    #[derive(Deserialize)]
    struct Inserted {
        sketch: u64,
        created_sketch: Option<u64>,
    }
    let mut iter = chunks.into_iter();
    let first = iter.next().expect("non-empty DXF chunks");
    let Inserted {
        sketch,
        created_sketch,
    } = host.run(
        "sketch.insert_dxf",
        &Insert {
            text: &first.text,
            plane: Some(plane),
        },
    )?;
    if created_sketch.is_none() {
        return Err(failure(
            "sketch.insert_dxf",
            "Finish the active sketch before running Pattern Grid.",
        ));
    }
    let mut drawn = first.cells;
    for chunk in iter {
        host.send(
            "sketch.insert_dxf",
            &Insert {
                text: &chunk.text,
                plane: None,
            },
        )?;
        drawn += chunk.cells;
    }
    Ok((sketch, drawn))
}

// Store rounded coordinates as millionths of a millimetre. Consecutive
// duplicates must be removed after rounding, exactly as they appear in DXF.
fn quantize(x: f64) -> i64 {
    if x.is_finite() && x.abs() >= 1e-6 {
        js_round(x * 1e6) as i64
    } else {
        0
    }
}

#[inline]
fn push_u64(out: &mut String, mut n: u64) {
    let mut buf = [0u8; 20];
    let mut i = 20;
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    // Safety: buf[i..] contains only ASCII digits '0'..='9'.
    out.push_str(std::str::from_utf8(&buf[i..]).unwrap());
}

fn number(out: &mut String, n: i64) {
    if n < 0 {
        out.push('-')
    }
    let units = n.unsigned_abs();
    push_u64(out, units / 1_000_000);
    let mut frac = (units % 1_000_000) as u32;
    if frac != 0 {
        out.push('.');
        let mut place = 100_000u32;
        while frac != 0 {
            out.push((b'0' + (frac / place) as u8) as char);
            frac %= place;
            place /= 10;
        }
    }
    out.push('\n');
}

fn vertex(out: &mut String, [x, y]: [i64; 2]) {
    out.push_str("10\n");
    number(out, x);
    out.push_str("20\n");
    number(out, y);
}

fn append(out: &mut String, buf: &mut Vec<[i64; 2]>, cell: CellCandidate) {
    let r = cell.diameter
        * if cell.kind == CellKind::Quatrefoil {
            0.25
        } else {
            0.5
        };
    match cell.kind {
        CellKind::Circle | CellKind::Slot | CellKind::Quatrefoil => {
            if !r.is_finite() || r <= 1e-4 {
                return;
            }
            let half = cell.slot_half_len;
            if cell.kind == CellKind::Circle || (cell.kind == CellKind::Slot && half <= 1e-4) {
                out.push_str("0\nCIRCLE\n");
                vertex(out, cell.center.map(quantize));
                out.push_str("40\n");
                number(out, quantize(r));
                return;
            }
            let slot = cell.kind == CellKind::Slot;
            let corners = if slot {
                [[-half, -r], [half, -r], [half, r], [-half, r]]
            } else {
                [[r, -r], [r, r], [-r, r], [-r, -r]]
            };
            let (sin, cos) = (cell.angle_deg * PI / 180.).sin_cos();
            out.push_str("0\nLWPOLYLINE\n70\n1\n90\n4\n");
            for (i, [x, y]) in corners.into_iter().enumerate() {
                vertex(
                    out,
                    add2(cell.center, [x * cos - y * sin, x * sin + y * cos]).map(quantize),
                );
                if !slot || i % 2 == 1 {
                    out.push_str("42\n1\n")
                }
            }
        }
        CellKind::FreePoly => {
            if !cell.arc_outline.is_empty() {
                out.push_str("0\nLWPOLYLINE\n70\n1\n90\n");
                push_u64(out, cell.arc_outline.len() as u64);
                out.push('\n');
                for (point, bulge) in cell.arc_outline {
                    vertex(out, point.map(quantize));
                    let b = quantize(bulge);
                    if b != 0 {
                        out.push_str("42\n");
                        number(out, b);
                    }
                }
                return;
            }
            let points = if cell.vertices.len() >= 3 {
                cell.vertices
            } else {
                regular_poly_vertices(
                    cell.center,
                    cell.diameter,
                    if cell.sides >= 3 { cell.sides } else { 6 },
                    cell.angle_deg,
                )
            };
            buf.clear();
            for point in points {
                let p = point.map(quantize);
                if buf.last() != Some(&p) {
                    buf.push(p)
                }
            }
            if buf.len() >= 2 && buf.first() == buf.last() {
                buf.pop();
            }
            if buf.len() < 3 {
                return;
            }
            out.push_str("0\nLWPOLYLINE\n70\n1\n90\n");
            push_u64(out, buf.len() as u64);
            out.push('\n');
            for &p in buf.iter() {
                vertex(out, p)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        cells::{CellShape, GridSpec, build_single_cell},
        host::Runtime,
    };
    use serde_json::Value;

    #[test]
    fn precision_and_closed_polyline() {
        let mut s = String::new();
        for x in [
            0.,
            -0.0000009,
            0.000001,
            -0.0000015,
            1.2300001,
            1000.,
            f64::INFINITY,
        ] {
            number(&mut s, quantize(x))
        }
        assert_eq!(s, "0\n0\n0.000001\n-0.000001\n1.23\n1000\n0\n");
        let poly = CellCandidate {
            vertices: vec![[1., 0.], [1.0000001, 0.], [0., 1.], [0., 0.], [1., 0.]],
            ..Default::default()
        };
        let dxf = &plan(vec![poly])[0].text;
        assert_eq!(
            dxf,
            &format!(
                "{HEADER}0\nLWPOLYLINE\n70\n1\n90\n3\n10\n1\n20\n0\n10\n0\n20\n1\n10\n0\n20\n0\n{FOOTER}"
            )
        );
    }

    #[test]
    fn slots_and_quatrefoils_have_exact_arcs() {
        for (shape, arcs) in [(CellShape::Slot, 2), (CellShape::Quatrefoil, 4)] {
            let c = build_single_cell(
                [0.; 2],
                &GridSpec {
                    shape,
                    ..Default::default()
                },
                false,
            );
            let chunks = plan(vec![c]);
            assert_eq!(chunks[0].text.matches("\n42\n").count(), arcs, "{shape:?}")
        }
        let d = crate::cells::Domain2D {
            u_min: -20.,
            u_max: 20.,
            v_min: -20.,
            v_max: 20.,
        };
        let seigaiha = crate::cells::generate_cells(
            d,
            &GridSpec {
                shape: CellShape::Seigaiha,
                ..Default::default()
            },
            1.5,
        );
        assert!(!seigaiha.is_empty());
        let expected: usize = seigaiha.iter().map(|c| c.arc_outline.len()).sum();
        let chunks = plan(seigaiha);
        assert_eq!(chunks[0].text.matches("\n42\n").count(), expected);
    }

    #[test]
    fn splits_large_imports_between_entities_and_sets_plane_only_on_first_chunk() {
        let c = build_single_cell(
            [1.13, -0.345],
            &GridSpec {
                shape: CellShape::Polygon,
                sides: 16,
                ..Default::default()
            },
            false,
        );
        let chunks = plan(vec![c; 2000]);
        assert!(chunks.len() > 1);
        assert_eq!(chunks.iter().map(|chunk| chunk.cells).sum::<usize>(), 2000);
        for chunk in &chunks {
            assert!(chunk.text.len() <= MAX_BYTES);
            assert!(chunk.text.starts_with(HEADER) && chunk.text.ends_with(FOOTER));
            assert_eq!(chunk.text.matches("LWPOLYLINE").count(), chunk.cells);
        }

        #[derive(Default)]
        struct Mock(Vec<(String, Value)>);
        impl Runtime for Mock {
            fn run(&mut self, cmd: &str, args: &str) -> Result<String> {
                self.0
                    .push((cmd.into(), serde_json::from_str(args).unwrap()));
                Ok(r#"{"sketch":7,"created_sketch":7}"#.into())
            }
        }
        let mut mock = Mock::default();
        let plane = Plane {
            origin: [0., 0., 5.],
            x_dir: [1., 0., 0.],
            y_dir: [0., 1., 0.],
        };
        let (sketch, drawn) = emit(&mut Host::new(&mut mock), chunks, plane).unwrap();
        assert_eq!((sketch, drawn), (7, 2000));
        assert!(mock.0.len() > 1);
        assert!(mock.0[0].1.get("plane").is_some());
        assert!(mock.0[0].1.get("path").is_none());
        for (cmd, args) in &mock.0[1..] {
            assert_eq!(cmd, "sketch.insert_dxf");
            assert!(args.get("plane").is_none());
        }
    }
}
