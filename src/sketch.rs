//! Plan each sketch once, so multi-face call allocation uses the actual number
//! of DXF imports or preview operations, including the 500-instance host limit.
use crate::{
    cells::CellCandidate,
    host::{Host, Result},
};
mod concentric_preview;
mod dxf;
mod preview;

pub struct Drawing {
    calls: usize,
    data: Data,
}
enum Data {
    Dxf(Vec<dxf::Chunk>),
    Preview(Vec<preview::Op>),
    ConcentricPreview(Vec<concentric_preview::Band>),
}

pub fn plan_concentric_preview(cells: &[CellCandidate], spokes: usize) -> Drawing {
    let bands = concentric_preview::plan(cells, spokes);
    Drawing {
        calls: bands.iter().map(concentric_preview::Band::calls).sum(),
        data: Data::ConcentricPreview(bands),
    }
}

pub fn plan(cells: Vec<CellCandidate>, uniform_tol: f64, preview: bool) -> Drawing {
    if preview {
        let ops = preview::plan(cells, uniform_tol);
        Drawing {
            calls: ops.iter().map(preview::Op::calls).sum(),
            data: Data::Preview(ops),
        }
    } else {
        let chunks = dxf::plan(cells);
        Drawing {
            calls: chunks.len(),
            data: Data::Dxf(chunks),
        }
    }
}

impl Drawing {
    pub fn calls(&self) -> usize {
        self.calls
    }
    pub fn emit(self, host: &mut Host, budget: usize) -> Result<usize> {
        if budget == 0 {
            return Ok(0);
        }
        match self.data {
            Data::Dxf(chunks) => {
                let mut drawn = 0;
                for chunk in chunks.into_iter().take(budget) {
                    drawn += chunk.emit(host)?
                }
                Ok(drawn)
            }
            Data::Preview(ops) => preview::emit(host, ops, self.calls, budget),
            Data::ConcentricPreview(bands) => concentric_preview::emit(host, bands, budget),
        }
    }
}
