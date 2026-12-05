use serde::{Deserialize, Serialize};
use super::card::ExecutionKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LinkSessionMode {
    #[default]
    Continue,
    New,
}

impl LinkSessionMode {
    pub fn label(&self) -> &'static str {
        match self {
            LinkSessionMode::Continue => "Continue Session",
            LinkSessionMode::New => "New Session",
        }
    }

    pub fn wire_label(&self) -> &'static str {
        match self {
            LinkSessionMode::Continue => "shared",
            LinkSessionMode::New => "fresh",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowEdge {
    pub id: String,
    pub from_id: String,
    pub to_id: String,
    pub kind: ExecutionKind,
    pub active: bool,
    #[serde(default)]
    pub session_mode: LinkSessionMode,
}

impl FlowEdge {
    pub fn new(id: impl Into<String>, from_id: impl Into<String>, to_id: impl Into<String>) -> Self {
        Self::new_with_session(id, from_id, to_id, LinkSessionMode::Continue)
    }

    pub fn new_with_session(
        id: impl Into<String>,
        from_id: impl Into<String>,
        to_id: impl Into<String>,
        session_mode: LinkSessionMode,
    ) -> Self {
        Self {
            id: id.into(),
            from_id: from_id.into(),
            to_id: to_id.into(),
            kind: ExecutionKind::Sequential,
            active: false,
            session_mode,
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
            session_mode: LinkSessionMode::Continue,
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
            // Backward or wrap-around loop routing: routes around cards across row tiers
            let x_in = x2.saturating_sub(2).max(1);
            let x_out = (x1 + 2).max(x_in + 2);

            if y2 >= y1 + 4 {
                // Forward wrap-around: routes down into the horizontal gutter between row tiers
                let ym = ((y1 + y2) / 2).clamp(y1 + 2, y2.saturating_sub(2));

                for x in (x1 + 1)..x_out {
                    path.push((x, y1, '─'));
                }
                path.push((x_out, y1, '╮'));
                for y in (y1 + 1)..ym {
                    path.push((x_out, y, '│'));
                }
                path.push((x_out, ym, '╯'));
                for x in ((x_in + 1)..x_out).rev() {
                    path.push((x, ym, '─'));
                }
                path.push((x_in, ym, '╭'));
                for y in (ym + 1)..y2 {
                    path.push((x_in, y, '│'));
                }
                path.push((x_in, y2, '╰'));
                for x in (x_in + 1)..x2 {
                    path.push((x, y2, '─'));
                }
            } else if y1 >= y2 + 4 {
                // Backward wrap-around: routes up into the horizontal gutter between row tiers
                let ym = ((y1 + y2) / 2).clamp(y2 + 2, y1.saturating_sub(2));

                for x in (x1 + 1)..x_out {
                    path.push((x, y1, '─'));
                }
                path.push((x_out, y1, '╯'));
                for y in ((ym + 1)..y1).rev() {
                    path.push((x_out, y, '│'));
                }
                path.push((x_out, ym, '╮'));
                for x in ((x_in + 1)..x_out).rev() {
                    path.push((x, ym, '─'));
                }
                path.push((x_in, ym, '╰'));
                for y in ((y2 + 1)..ym).rev() {
                    path.push((x_in, y, '│'));
                }
                path.push((x_in, y2, '╭'));
                for x in (x_in + 1)..x2 {
                    path.push((x, y2, '─'));
                }
            } else {
                // Same tier or close tier fallback: routes underneath both cards
                let y_loop = y1.max(y2) + 3;

                for x in (x1 + 1)..x_out {
                    path.push((x, y1, '─'));
                }
                path.push((x_out, y1, '╮'));
                for y in (y1 + 1)..y_loop {
                    path.push((x_out, y, '│'));
                }
                path.push((x_out, y_loop, '╰'));
                for x in ((x_in + 1)..x_out).rev() {
                    path.push((x, y_loop, '─'));
                }
                path.push((x_in, y_loop, '╭'));
                for y in ((y2 + 1)..y_loop).rev() {
                    path.push((x_in, y, '│'));
                }
                path.push((x_in, y2, '╰'));
                for x in (x_in + 1)..x2 {
                    path.push((x, y2, '─'));
                }
            }
        }

        // Add arrow at target input port
        if let Some(last) = path.last_mut() {
            *last = (last.0, last.1, '►');
        }

        path
    }
}
