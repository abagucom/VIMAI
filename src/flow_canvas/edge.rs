use super::card::ExecutionKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowEdge {
    pub id: String,
    pub from_id: String,
    pub to_id: String,
    pub kind: ExecutionKind,
    pub active: bool,
}

impl FlowEdge {
    pub fn new(id: impl Into<String>, from_id: impl Into<String>, to_id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            from_id: from_id.into(),
            to_id: to_id.into(),
            kind: ExecutionKind::Sequential,
            active: false,
        }
    }

    pub fn new_with_kind(
        id: impl Into<String>,
        from_id: impl Into<String>,
        to_id: impl Into<String>,
        kind: ExecutionKind,
    ) -> Self {
        Self {
            id: id.into(),
            from_id: from_id.into(),
            to_id: to_id.into(),
            kind,
            active: false,
        }
    }

    /// Computes the 2D path of glyphs to draw an orthogonal connection wire between
    /// an output port at (x1, y1) and an input port at (x2, y2).
    pub fn compute_wire_path(x1: u16, y1: u16, x2: u16, y2: u16) -> Vec<(u16, u16, char)> {
        let mut path = Vec::new();

        if x2 >= x1 + 2 {
            let xm = (x1 + x2) / 2;

            // Horizontal segment from source
            for x in (x1 + 1)..xm {
                path.push((x, y1, '─'));
            }

            if y1 == y2 {
                for x in xm..x2 {
                    path.push((x, y1, '─'));
                }
            } else if y2 > y1 {
                path.push((xm, y1, '╮'));
                for y in (y1 + 1)..y2 {
                    path.push((xm, y, '│'));
                }
                path.push((xm, y2, '╰'));
                for x in (xm + 1)..x2 {
                    path.push((x, y2, '─'));
                }
            } else {
                path.push((xm, y1, '╯'));
                for y in ((y2 + 1)..y1).rev() {
                    path.push((xm, y, '│'));
                }
                path.push((xm, y2, '╭'));
                for x in (xm + 1)..x2 {
                    path.push((x, y2, '─'));
                }
            }
        } else {
            // Backward or overlapping loop routing: routes around cards
            let x_out = x1 + 2;
            for x in (x1 + 1)..=x_out {
                path.push((x, y1, '─'));
            }
            let y_loop = y1.max(y2) + 3;
            path.push((x_out, y1, '╮'));
            for y in (y1 + 1)..y_loop {
                path.push((x_out, y, '│'));
            }
            path.push((x_out, y_loop, '╰'));

            let x_in = x2.saturating_sub(2);
            for x in (x_in..x_out).rev() {
                path.push((x, y_loop, '─'));
            }
            path.push((x_in, y_loop, '╭'));
            for y in (y2 + 1..y_loop).rev() {
                path.push((x_in, y, '│'));
            }
            path.push((x_in, y2, '╰'));
            for x in (x_in + 1)..x2 {
                path.push((x, y2, '─'));
            }
        }

        // Add arrow at target input port
        if let Some(last) = path.last_mut() {
            *last = (last.0, last.1, '►');
        }

        path
    }
}
