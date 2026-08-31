//! Scene generators — produce NodeInstance vectors for various demo scenes.

use crate::types::NodeInstance;

/// A named scene with its nodes.
pub struct Scene {
    pub name: &'static str,
    pub description: &'static str,
    pub nodes: Vec<NodeInstance>,
}

/// Generate a grid of colored nodes (the stress test scene).
pub fn grid_scene(cols: usize, rows: usize, node_size: f32, gap: f32) -> Vec<NodeInstance> {
    let count = cols * rows;
    let mut nodes = Vec::with_capacity(count);
    let step = node_size + gap;

    for i in 0..count {
        let col = i % cols;
        let row = i / cols;
        let x = col as f32 * step + 20.0;
        let y = row as f32 * step + 20.0;

        let t = (col as f32 / cols.max(1) as f32, row as f32 / rows.max(1) as f32);
        let r = t.0 * 0.6 + 0.2;
        let g = t.1 * 0.5 + 0.3;
        let b = (1.0 - t.0) * 0.7 + 0.2;

        let is_rounded = (i % 7) == 0;
        let radii = if is_rounded { node_size * 0.3 } else { 0.0 };

        nodes.push(NodeInstance::rounded_rect(
            x, y, node_size, node_size, radii,
            [r, g, b, 0.9],
        ));
    }

    // Interactive highlights
    for i in (0..count).step_by(1000) {
        nodes[i].flags |= 2;
        nodes[i].color = [1.0, 1.0, 1.0, 1.0];
        nodes[i].z_index = 1;
    }

    nodes
}

/// Generate a scatter plot with random-ish positioned nodes.
pub fn scatter_scene(count: usize, area_w: f32, area_h: f32) -> Vec<NodeInstance> {
    let mut nodes = Vec::with_capacity(count);

    for i in 0..count {
        // Deterministic pseudo-random using index
        let hash1 = ((i * 1103515245 + 12345) & 0x7fffffff) as f32 / 0x7fffffff as f32;
        let hash2 = ((i * 22695477 + 1) & 0x7fffffff) as f32 / 0x7fffffff as f32;
        let hash3 = ((i * 214013 + 2531011) & 0x7fffffff) as f32 / 0x7fffffff as f32;

        let x = hash1 * area_w;
        let y = hash2 * area_h;
        let size = 4.0 + hash3 * 16.0;

        let r = hash1;
        let g = hash3;
        let b = 1.0 - hash1 * 0.5;

        nodes.push(NodeInstance::rounded_rect(x, y, size, size, size * 0.2, [r, g, b, 0.85]));
    }

    nodes
}

/// Generate a "dashboard" scene with panels and charts.
pub fn dashboard_scene() -> Vec<NodeInstance> {
    let mut nodes = Vec::new();
    let bg = [0.08, 0.08, 0.10, 1.0];

    // Background panel
    nodes.push(NodeInstance::rounded_rect(20.0, 20.0, 760.0, 560.0, 8.0, bg));

    // Header bar
    nodes.push(NodeInstance::rounded_rect(20.0, 20.0, 760.0, 50.0, 8.0, [0.12, 0.12, 0.16, 1.0]));
    for i in 0..5 {
        nodes.push(NodeInstance::rounded_rect(
            40.0 + i as f32 * 80.0, 30.0, 60.0, 30.0, 4.0,
            [0.2, 0.4, 0.8, 0.6],
        ));
    }

    // Chart area — colored bars
    for i in 0..20 {
        let h = 30.0 + ((i * 7 + 3) % 15) as f32 * 8.0;
        let colors = [
            [0.3, 0.6, 1.0, 0.8],
            [0.4, 0.8, 0.6, 0.8],
            [1.0, 0.6, 0.3, 0.8],
            [0.8, 0.4, 0.9, 0.8],
        ];
        nodes.push(NodeInstance::rounded_rect(
            40.0 + i as f32 * 36.0, 400.0 - h, 28.0, h, 3.0,
            colors[i % 4],
        ));
    }

    // Grid of stat cards
    for row in 0..3 {
        for col in 0..4 {
            let x = 40.0 + col as f32 * 180.0;
            let y = 100.0 + row as f32 * 120.0;
            nodes.push(NodeInstance::rounded_rect(x, y, 160.0, 100.0, 6.0, [0.10, 0.10, 0.14, 1.0]));
            // Mini sparkline
            for k in 0..8 {
                let sh = 10.0 + ((k * 3 + row + col) % 6) as f32 * 6.0;
                nodes.push(NodeInstance::rounded_rect(
                    x + 10.0 + k as f32 * 18.0, y + 70.0 - sh, 12.0, sh, 2.0,
                    [0.3, 0.7, 0.5, 0.7],
                ));
            }
        }
    }

    // Mark stat cards as interactive
    for i in 7..19 {
        if i < nodes.len() {
            nodes[i].flags |= 2;
        }
    }

    nodes
}

/// Generate a "data grid" scene — simulates a spreadsheet with thousands of cells.
pub fn data_grid_scene(cols: usize, rows: usize) -> Vec<NodeInstance> {
    let count = cols * rows;
    let mut nodes = Vec::with_capacity(count);
    let cell_w = 80.0;
    let cell_h = 24.0;

    for i in 0..count {
        let col = i % cols;
        let row = i / cols;
        let x = col as f32 * cell_w;
        let y = row as f32 * cell_h;

        // Alternating row colors with header
        let color = if row == 0 {
            [0.15, 0.15, 0.20, 1.0]
        } else if row % 2 == 0 {
            [0.08, 0.08, 0.10, 1.0]
        } else {
            [0.10, 0.10, 0.12, 1.0]
        };

        nodes.push(NodeInstance::quad(x, y, cell_w - 1.0, cell_h - 1.0, color));
    }

    nodes
}

/// Generate all available scenes.
pub fn all_scenes() -> Vec<Scene> {
    vec![
        Scene {
            name: "Stress Test",
            description: "100,000 colored nodes in a grid — the ultimate GPU stress test",
            nodes: grid_scene(500, 200, 20.0, 4.0),
        },
        Scene {
            name: "Scatter Plot",
            description: "50,000 randomly-positioned nodes simulating a data visualization",
            nodes: scatter_scene(50_000, 8000.0, 8000.0),
        },
        Scene {
            name: "Dashboard",
            description: "A simulated analytics dashboard with charts and stat cards",
            nodes: dashboard_scene(),
        },
        Scene {
            name: "Data Grid",
            description: "50,000 cells simulating a high-performance spreadsheet",
            nodes: data_grid_scene(250, 200),
        },
    ]
}
