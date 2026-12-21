//! Preview two spherical ring bands using one exact sketch sector per complete band.
use super::preview::{draw_arc_outline, draw_cell};
use crate::{
    cells::CellCandidate,
    host::{Host, Result},
    math::len2,
};
use serde_json::json;

pub(super) enum Band {
    Complete { seed: CellCandidate, spokes: usize },
    Partial(Vec<CellCandidate>),
}

pub(super) fn plan(cells: &[CellCandidate], spokes: usize) -> Vec<Band> {
    // The sphere planners keep the generator's radial order and its exact arcs.
    let radius = |cell: &CellCandidate| len2(cell.arc_outline[0].0);
    cells
        .chunk_by(|a, b| (radius(a) - radius(b)).abs() < 1e-6)
        .take(2)
        .map(|band| {
            if band.len() == spokes {
                Band::Complete {
                    seed: band[0].clone(),
                    spokes,
                }
            } else {
                Band::Partial(band.to_vec())
            }
        })
        .collect()
}

impl Band {
    pub(super) fn calls(&self) -> usize {
        match self {
            Self::Complete { seed, spokes } => seed.arc_outline.len() + usize::from(*spokes > 1),
            Self::Partial(cells) => cells.len(),
        }
    }
}

pub(super) fn emit(host: &mut Host, bands: Vec<Band>, mut budget: usize) -> Result<usize> {
    let mut drawn = 0;
    for band in bands {
        let calls = band.calls();
        match band {
            Band::Complete { seed, spokes } if budget >= calls => {
                let curves = draw_arc_outline(&seed.arc_outline, host)?;
                if spokes > 1 {
                    host.send(
                        "sketch.pattern.circular",
                        &json!({"entities":curves,"center":[0,0],"count":spokes,"angle":360}),
                    )?;
                }
                drawn += spokes;
                budget -= calls;
            }
            Band::Complete { seed, .. } if budget > 0 => {
                draw_cell(&seed, host, false)?;
                drawn += 1;
                budget -= 1;
            }
            Band::Partial(cells) => {
                let take = budget.min(cells.len());
                for cell in &cells[..take] {
                    draw_cell(cell, host, false)?;
                }
                drawn += take;
                budget -= take;
            }
            Band::Complete { .. } => break,
        }
    }
    Ok(drawn)
}
