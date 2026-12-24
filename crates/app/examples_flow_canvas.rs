//! CPUI 画布 PoC（设计 095 的最小验证）：
//! 节点是**真实 CPUI 控件**（按钮可点）放在 `.scale().translate()` 的缩放子树里，
//! 点阵 / 边 / 连线预览 / 切割刀身用 `ui.canvas` + `Painter` 绘制。
//!
//! 运行：
//!   cargo run --release -p cpui --example flow_canvas
//!
//! 三个操作（与 easy-csv ReactFlow 版对齐）：
//! 1. 左键：拖节点；在空白处拖动平移画布；滚轮缩放；双击空白重置视图。
//! 2. 右键在节点上按住，拖到另一个节点松开：连线。
//! 3. 右键在空白处按住画一条直线（刀身）：切割删除穿过的节点与边——
//!    直线刀身 1px 尾 → 9px 头 + 弧形刀尖 + 扫光；节点内显示 1px 红色接缝；
//!    松手后边在 200ms 内淡出，节点切成两半按 0.7s 抛物线下落，740ms 后移除。
//!
//! 右键按住拖拽依赖 `Input::secondary_down` / `secondary_released`
//! （本仓库工作区已补：`crates/cpui/src/input.rs` + `app/view.rs` + `context.rs` +
//! `context/pointer.rs`）。

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use cpui::{
    App, Color, CursorIcon, FillRule, Font, Key, LineCap, Options, Painter, Path, Rect, Sizing,
    StrokeStyle, Ui,
};

const NODE_W: f32 = 210.0;
const NODE_H: f32 = 104.0;
const NODE_R: f32 = 10.0;
const CURVATURE: f32 = 0.25;
const MIN_ZOOM: f32 = 0.3;
const MAX_ZOOM: f32 = 2.0;

// 切割（对齐 easy-csv：useCutTool.ts / cutGeometry.ts / CutVisualization.tsx / index.css）
const CUT_EDGE_PROXIMITY: f32 = 20.0;
const SWEEP_MS: f32 = 380.0;
const CLOSE_MS: f32 = 220.0;
const EDGE_FADE_MS: f32 = 200.0;
const NODE_FALL_MS: f32 = 740.0;
const HOLD_RATIO: f32 = 0.12;
const GLINT_LENGTH: f32 = 56.0;
const TAIL_WIDTH: f32 = 1.0;
const HEAD_WIDTH: f32 = 9.0;
const TIP_LENGTH: f32 = 18.0;
const TIP_BELLY_ALONG: f32 = 6.0;
const TIP_BELLY_OFFSET: f32 = 7.2;

fn paper() -> Color {
    Color::hex(0xF4F0E6)
}
fn dot() -> Color {
    Color::hex(0xCFC8B8)
}
fn card_bg() -> Color {
    Color::hex(0xFFFDF8)
}
fn card_border() -> Color {
    Color::hex(0xD3CCBE)
}
fn ink() -> Color {
    Color::hex(0x1F2937)
}
fn muted() -> Color {
    Color::hex(0x6B7280)
}
fn edge_color() -> Color {
    Color::hex(0x64748B)
}
fn accent() -> Color {
    Color::hex(0x2563EB)
}
fn danger() -> Color {
    Color::hex(0xDC2626)
}
fn blade_glint() -> Color {
    // 近似 CSS color-mix(in oklab, var(--brand) 38%, #fff)
    Color::hex(0x9FBFFF)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Default)]
enum Gesture {
    #[default]
    Idle,
    DragNode {
        id: usize,
        start: (f32, f32),
        orig: (f32, f32),
        moved: bool,
    },
    Pan {
        start: (f32, f32),
        start_pan: (f32, f32),
    },
    Connect {
        from: usize,
    },
    /// 切割始终是一条直线：起手点（flow 坐标）→ 当前指针。
    Cut {
        start: (f32, f32),
    },
}

struct Node {
    id: usize,
    title: &'static str,
    sub: &'static str,
    pos: (f32, f32),
    clicks: u32,
}

/// 松手后逐渐淡出的刀身。
struct ClosingCut {
    start: (f32, f32),
    end: (f32, f32),
    started: Instant,
}

/// 一片被切下来的卡片（节点局部 flow 坐标的多边形）。
#[derive(Clone)]
struct CutPart {
    node_id: usize,
    polygon: Vec<(f32, f32)>,
    fall_dx: f32,
    fall_dy: f32,
    fall_rotation: f32,
}

/// 松手后的两阶段删除动画：200ms 删边，740ms 删节点。
struct CutAnim {
    started: Instant,
    hit_nodes: Vec<usize>,
    hit_edges: Vec<(usize, usize)>,
    parts: Vec<CutPart>,
    edges_removed: bool,
    nodes_removed: bool,
}

struct FlowCanvas {
    zoom: f32,
    pan: (f32, f32),
    nodes: Vec<Node>,
    edges: Vec<(usize, usize)>,
    selected: Option<usize>,
    hovered: Option<usize>,
    gesture: Gesture,
    pending_nodes: Vec<usize>,
    pending_edges: Vec<usize>,
    /// 节点内部 1px 接缝：node id → 节点局部坐标的两端点。
    pending_seams: HashMap<usize, ((f32, f32), (f32, f32))>,
    cut_started: Option<Instant>,
    cut_closing: Option<ClosingCut>,
    cut_anim: Option<CutAnim>,
    message: String,
}

impl FlowCanvas {
    fn new() -> Self {
        FlowCanvas {
            zoom: 1.0,
            pan: (0.0, 0.0),
            nodes: vec![
                Node {
                    id: 1,
                    title: "01 · 读取 CSV",
                    sub: "from input.csv",
                    pos: (96.0, 190.0),
                    clicks: 0,
                },
                Node {
                    id: 2,
                    title: "02 · 筛选 filter",
                    sub: "filter 金额 > 100",
                    pos: (430.0, 160.0),
                    clicks: 0,
                },
                Node {
                    id: 3,
                    title: "03 · 排序 sort",
                    sub: "sort 日期",
                    pos: (760.0, 240.0),
                    clicks: 0,
                },
            ],
            edges: vec![(1, 2), (2, 3)],
            selected: None,
            hovered: None,
            gesture: Gesture::Idle,
            pending_nodes: Vec::new(),
            pending_edges: Vec::new(),
            pending_seams: HashMap::new(),
            cut_started: None,
            cut_closing: None,
            cut_anim: None,
            message: "就绪：左键拖节点 / 右键拖出连线 / 右键空白处切刀".into(),
        }
    }

    fn to_flow(&self, p: (f32, f32)) -> (f32, f32) {
        ((p.0 - self.pan.0) / self.zoom, (p.1 - self.pan.1) / self.zoom)
    }

    fn to_screen(&self, p: (f32, f32)) -> (f32, f32) {
        (p.0 * self.zoom + self.pan.0, p.1 * self.zoom + self.pan.1)
    }

    fn zoom_about(&mut self, p: (f32, f32), factor: f32) {
        let nz = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let k = nz / self.zoom;
        self.pan = (
            p.0 - (p.0 - self.pan.0) * k,
            p.1 - (p.1 - self.pan.1) * k,
        );
        self.zoom = nz;
    }

    fn node_pos(&self, id: usize) -> Option<(f32, f32)> {
        self.nodes.iter().find(|n| n.id == id).map(|n| n.pos)
    }

    fn node_is_falling(&self, id: usize) -> bool {
        self.cut_anim
            .as_ref()
            .is_some_and(|anim| anim.hit_nodes.contains(&id))
    }

    fn node_at(&self, f: (f32, f32)) -> Option<usize> {
        self.nodes
            .iter()
            .rev()
            .filter(|n| !self.node_is_falling(n.id))
            .find(|n| {
                f.0 >= n.pos.0
                    && f.0 <= n.pos.0 + NODE_W
                    && f.1 >= n.pos.1
                    && f.1 <= n.pos.1 + NODE_H
            })
            .map(|n| n.id)
    }

    /// 与 useCutTool.ts 的 detectAndDeleteElements / moveCut 同一套命中规则：
    /// - 边：用两端锚点连线（不是贝塞尔曲线）做相交；或切割线任一端点到该线段距离 < 20（flow px）
    /// - 节点：与矩形相交即命中；但若已有边指向该节点（edgeTargets）则跳过节点（只删边）
    fn cut_hits(&self, a: (f32, f32), b: (f32, f32)) -> (Vec<usize>, Vec<usize>) {
        let mut hit_edges = Vec::new();
        let mut edge_targets = HashSet::new();
        for (i, &(from, to)) in self.edges.iter().enumerate() {
            let (Some(pa), Some(pb)) = (self.node_pos(from), self.node_pos(to)) else {
                continue;
            };
            let (es, et) = straight_edge_endpoints(pa, pb);
            let near = point_to_line_distance(a, es, et) < CUT_EDGE_PROXIMITY
                || point_to_line_distance(b, es, et) < CUT_EDGE_PROXIMITY;
            if near || segs_intersect(a, b, es, et) {
                hit_edges.push(i);
                edge_targets.insert(to);
            }
        }
        let mut hit_nodes = Vec::new();
        for n in &self.nodes {
            if edge_targets.contains(&n.id) {
                continue;
            }
            let r = (n.pos.0, n.pos.1, NODE_W, NODE_H);
            if seg_rect(a, b, r) {
                hit_nodes.push(n.id);
            }
        }
        (hit_edges, hit_nodes)
    }

    /// 实时更新待删边 / 待删节点 / 节点内 1px 接缝。
    fn update_cut_hits(&mut self, a: (f32, f32), b: (f32, f32)) {
        let (edges, nodes) = self.cut_hits(a, b);
        self.pending_edges = edges;
        self.pending_nodes = nodes;
        self.pending_seams.clear();
        for &id in &self.pending_nodes {
            if let Some(n) = self.nodes.iter().find(|n| n.id == id) {
                let local_a = (a.0 - n.pos.0, a.1 - n.pos.1);
                let local_b = (b.0 - n.pos.0, b.1 - n.pos.1);
                if let Some(seam) =
                    cut_intersection_points(local_a, local_b, NODE_W, NODE_H)
                {
                    self.pending_seams.insert(id, seam);
                }
            }
        }
    }

    /// 松手：按 React 的节奏启动两阶段动画（边 200ms，节点 740ms）。
    fn finish_cut(&mut self, a: (f32, f32), b: (f32, f32), now: Instant) {
        let (hit_edge_idx, hit_nodes) = self.cut_hits(a, b);
        let hit_edges: Vec<(usize, usize)> = hit_edge_idx
            .iter()
            .filter_map(|&i| self.edges.get(i).copied())
            .collect();

        let fall = calculate_fall_vector(a, b);
        let mut parts = Vec::new();
        for &id in &hit_nodes {
            let Some(n) = self.nodes.iter().find(|n| n.id == id) else {
                continue;
            };
            let local_a = (a.0 - n.pos.0, a.1 - n.pos.1);
            let local_b = (b.0 - n.pos.0, b.1 - n.pos.1);
            if let Some((p1, p2)) =
                cut_intersection_points(local_a, local_b, NODE_W, NODE_H)
            {
                let (part_a, part_b) = generate_cut_polygons(p1, p2, NODE_W, NODE_H);
                if part_a.len() >= 3 {
                    parts.push(CutPart {
                        node_id: id,
                        polygon: part_a,
                        fall_dx: fall.dx,
                        fall_dy: fall.dy,
                        fall_rotation: fall.rotation,
                    });
                }
                if part_b.len() >= 3 {
                    parts.push(CutPart {
                        node_id: id,
                        polygon: part_b,
                        fall_dx: -fall.dx * 0.6,
                        fall_dy: fall.dy * 1.2,
                        fall_rotation: -fall.rotation,
                    });
                }
            }
        }

        if !hit_nodes.is_empty() || !hit_edges.is_empty() {
            self.message = format!(
                "切割：{} 个节点、{} 条边正在删除…",
                hit_nodes.len(),
                hit_edges.len()
            );
            self.cut_anim = Some(CutAnim {
                started: now,
                hit_nodes,
                hit_edges,
                parts,
                edges_removed: false,
                nodes_removed: false,
            });
        } else {
            self.message = "切割未命中节点或连线".into();
        }

        // 无论是否命中，刀身都按 React 的 220ms 淡出。
        self.cut_closing = Some(ClosingCut {
            start: a,
            end: b,
            started: now,
        });
        self.cut_started = None;
        self.pending_nodes.clear();
        self.pending_edges.clear();
        self.pending_seams.clear();
    }

    /// 推进删除动画，返回是否还需要继续请求帧。
    fn advance_cut_anim(&mut self, now: Instant) -> bool {
        let mut animating = false;
        if let Some(closing) = &self.cut_closing {
            if closing.started.elapsed().as_secs_f32() * 1000.0 >= CLOSE_MS {
                self.cut_closing = None;
            } else {
                animating = true;
            }
        }
        let mut finished = false;
        if let Some(anim) = &mut self.cut_anim {
            let elapsed = anim.started.elapsed().as_secs_f32() * 1000.0;
            if !anim.edges_removed && elapsed >= EDGE_FADE_MS {
                let hit_edges = anim.hit_edges.clone();
                self.edges
                    .retain(|e| !hit_edges.contains(e));
                anim.edges_removed = true;
            }
            if !anim.nodes_removed && elapsed >= NODE_FALL_MS {
                let hit_nodes = anim.hit_nodes.clone();
                let hit_edges = anim.hit_edges.clone();
                let old_nodes = std::mem::take(&mut self.nodes);
                for n in old_nodes {
                    if !hit_nodes.contains(&n.id) {
                        self.nodes.push(n);
                    }
                }
                let old_edges = std::mem::take(&mut self.edges);
                let mut removed_edges = 0;
                for (from, to) in old_edges {
                    if hit_nodes.contains(&from)
                        || hit_nodes.contains(&to)
                        || hit_edges.contains(&(from, to))
                    {
                        removed_edges += 1;
                    } else {
                        self.edges.push((from, to));
                    }
                }
                if let Some(sel) = self.selected {
                    if !self.nodes.iter().any(|n| n.id == sel) {
                        self.selected = None;
                    }
                }
                anim.nodes_removed = true;
                finished = true;
                let removed_nodes = hit_nodes.len();
                let total_removed_edges = hit_edges.len() + removed_edges;
                self.message = format!(
                    "切割删除了 {removed_nodes} 个节点、{total_removed_edges} 条边"
                );
            }
            if !finished {
                animating = true;
            }
        }
        if finished {
            self.cut_anim = None;
        }
        let _ = now;
        animating
    }
}

// ---------- 几何：锚点 / 贝塞尔 / 相交 ----------

fn anchor(pos: (f32, f32), side: Side) -> (f32, f32) {
    match side {
        Side::Left => (pos.0, pos.1 + NODE_H / 2.0),
        Side::Right => (pos.0 + NODE_W, pos.1 + NODE_H / 2.0),
        Side::Top => (pos.0 + NODE_W / 2.0, pos.1),
        Side::Bottom => (pos.0 + NODE_W / 2.0, pos.1 + NODE_H),
    }
}

fn opposite(side: Side) -> Side {
    match side {
        Side::Left => Side::Right,
        Side::Right => Side::Left,
        Side::Top => Side::Bottom,
        Side::Bottom => Side::Top,
    }
}

/// 与 `layout.ts` 的 `resolveHandles` 一致：按两节点中心的主轴方向选边。
fn resolve_sides(a: (f32, f32), b: (f32, f32)) -> (Side, Side) {
    let ac = (a.0 + NODE_W / 2.0, a.1 + NODE_H / 2.0);
    let bc = (b.0 + NODE_W / 2.0, b.1 + NODE_H / 2.0);
    let (dx, dy) = (bc.0 - ac.0, bc.1 - ac.1);
    if dy.abs() >= dx.abs() {
        if dy >= 0.0 {
            (Side::Bottom, Side::Top)
        } else {
            (Side::Top, Side::Bottom)
        }
    } else if dx >= 0.0 {
        (Side::Right, Side::Left)
    } else {
        (Side::Left, Side::Right)
    }
}

/// 与 `getEdgeEndpoints` 一致：两端锚点之间的直线（切割命中用的是它，不是贝塞尔曲线）。
fn straight_edge_endpoints(a: (f32, f32), b: (f32, f32)) -> ((f32, f32), (f32, f32)) {
    let (ss, ts) = resolve_sides(a, b);
    (anchor(a, ss), anchor(b, ts))
}

fn ctrl_offset(d: f32) -> f32 {
    if d >= 0.0 {
        0.5 * d
    } else {
        CURVATURE * 25.0 * (-d).sqrt()
    }
}

/// ReactFlow `getBezierPath` 的控制点算法（curvature = 0.25）。
fn ctrl(side: Side, x1: f32, y1: f32, x2: f32, y2: f32) -> (f32, f32) {
    match side {
        Side::Left => (x1 - ctrl_offset(x1 - x2), y1),
        Side::Right => (x1 + ctrl_offset(x2 - x1), y1),
        Side::Top => (x1, y1 - ctrl_offset(y1 - y2)),
        Side::Bottom => (x1, y1 + ctrl_offset(y2 - y1)),
    }
}

/// 一条边在 flow 坐标下的 (源侧, 起点, c1, c2, 终点)。
fn edge_curve(a: (f32, f32), b: (f32, f32)) -> (Side, (f32, f32), (f32, f32), (f32, f32), (f32, f32)) {
    let (ss, ts) = resolve_sides(a, b);
    let sp = anchor(a, ss);
    let tp = anchor(b, ts);
    let c1 = ctrl(ss, sp.0, sp.1, tp.0, tp.1);
    let c2 = ctrl(ts, tp.0, tp.1, sp.0, sp.1);
    (ss, sp, c1, c2, tp)
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

fn orient(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

fn on_seg(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> bool {
    p.0 >= a.0.min(b.0) - 1e-3
        && p.0 <= a.0.max(b.0) + 1e-3
        && p.1 >= a.1.min(b.1) - 1e-3
        && p.1 <= a.1.max(b.1) + 1e-3
}

/// 线段相交（含端点接触/共线），对应 `linesIntersect` 的宽松版本。
fn segs_intersect(a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32)) -> bool {
    let d1 = orient(c, d, a);
    let d2 = orient(c, d, b);
    let d3 = orient(a, b, c);
    let d4 = orient(a, b, d);
    let proper = ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0));
    proper
        || (d1.abs() < 1e-4 && on_seg(c, d, a))
        || (d2.abs() < 1e-4 && on_seg(c, d, b))
        || (d3.abs() < 1e-4 && on_seg(a, b, c))
        || (d4.abs() < 1e-4 && on_seg(a, b, d))
}

fn point_in_rect(p: (f32, f32), r: (f32, f32, f32, f32)) -> bool {
    p.0 >= r.0 && p.0 <= r.0 + r.2 && p.1 >= r.1 && p.1 <= r.1 + r.3
}

fn seg_rect(a: (f32, f32), b: (f32, f32), r: (f32, f32, f32, f32)) -> bool {
    if point_in_rect(a, r) || point_in_rect(b, r) {
        return true;
    }
    let (x0, y0, x1, y1) = (r.0, r.1, r.0 + r.2, r.1 + r.3);
    segs_intersect(a, b, (x0, y0), (x1, y0))
        || segs_intersect(a, b, (x1, y0), (x1, y1))
        || segs_intersect(a, b, (x1, y1), (x0, y1))
        || segs_intersect(a, b, (x0, y1), (x0, y0))
}

/// `pointToLineDistance`：点到线段的距离。
fn point_to_line_distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (c, d) = (b.0 - a.0, b.1 - a.1);
    let (ax, ay) = (p.0 - a.0, p.1 - a.1);
    let len_sq = c * c + d * d;
    let param = if len_sq != 0.0 {
        (ax * c + ay * d) / len_sq
    } else {
        0.0
    };
    let (xx, yy) = if param < 0.0 {
        a
    } else if param > 1.0 {
        b
    } else {
        (a.0 + param * c, a.1 + param * d)
    };
    dist(p, (xx, yy))
}

/// `getCutIntersectionPoints`：直线与矩形的两个交点（节点局部坐标）。
fn cut_intersection_points(
    s: (f32, f32),
    e: (f32, f32),
    rw: f32,
    rh: f32,
) -> Option<((f32, f32), (f32, f32))> {
    let (dx, dy) = (e.0 - s.0, e.1 - s.1);
    if dx.abs() < 1e-10 && dy.abs() < 1e-10 {
        return None;
    }
    let edges = [
        ((0.0, 0.0), (rw, 0.0)),
        ((rw, 0.0), (rw, rh)),
        ((0.0, rh), (rw, rh)),
        ((0.0, 0.0), (0.0, rh)),
    ];
    let mut pts: Vec<(f32, f32)> = Vec::new();
    for ((x1, y1), (x2, y2)) in edges {
        let (ex, ey) = (x2 - x1, y2 - y1);
        let denom = dx * ey - dy * ex;
        if denom.abs() < 1e-10 {
            continue;
        }
        let t = ((x1 - s.0) * ey - (y1 - s.1) * ex) / denom;
        let u = ((x1 - s.0) * dy - (y1 - s.1) * dx) / denom;
        if (-0.001..=1.001).contains(&t) && (-0.001..=1.001).contains(&u) {
            let px = (s.0 + t * dx).clamp(0.0, rw);
            let py = (s.1 + t * dy).clamp(0.0, rh);
            if !pts
                .iter()
                .any(|p| (p.0 - px).abs() < 2.0 && (p.1 - py).abs() < 2.0)
            {
                pts.push((px, py));
            }
        }
    }
    if pts.len() >= 2 {
        Some((pts[0], pts[1]))
    } else if pts.len() == 1 {
        let p = pts[0];
        let corners = [(0.0, 0.0), (rw, 0.0), (rw, rh), (0.0, rh)];
        let nearest = *corners
            .iter()
            .min_by(|a, b| dist(**a, p).partial_cmp(&dist(**b, p)).unwrap())
            .unwrap();
        Some((p, nearest))
    } else {
        None
    }
}

/// `generateCutClipPaths`：按切线把矩形分成两块多边形（节点局部坐标）。
fn generate_cut_polygons(
    p1: (f32, f32),
    p2: (f32, f32),
    rw: f32,
    rh: f32,
) -> (Vec<(f32, f32)>, Vec<(f32, f32)>) {
    let line_dx = p2.0 - p1.0;
    let line_dy = p2.1 - p1.1;
    let mut side_a = Vec::new();
    let mut side_b = Vec::new();
    for corner in [(0.0, 0.0), (rw, 0.0), (rw, rh), (0.0, rh)] {
        let c = line_dx * (corner.1 - p1.1) - line_dy * (corner.0 - p1.0);
        if c >= 0.0 {
            side_a.push(corner);
        } else {
            side_b.push(corner);
        }
    }
    let build = |side: Vec<(f32, f32)>| -> Vec<(f32, f32)> {
        if side.is_empty() {
            return Vec::new();
        }
        // React 版按相对 p1 的角度排序，在水平/垂直居中切割时会产生自交的蝴蝶结
        // （两条对角线交叉，一半被裁掉）。这里把角点与 p1/p2 一起按矩形中心角度排序，
        // 得到同一刀的两块干净凸多边形，观感与 React 预期的“两半卡片”一致。
        let mut points = side;
        points.push(p1);
        points.push(p2);
        let mut unique: Vec<(f32, f32)> = Vec::new();
        for pt in points {
            if !unique
                .iter()
                .any(|u| (u.0 - pt.0).hypot(u.1 - pt.1) < 0.5)
            {
                unique.push(pt);
            }
        }
        let (cx, cy) = (rw / 2.0, rh / 2.0);
        unique.sort_by(|a, b| {
            let aa = (a.1 - cy).atan2(a.0 - cx);
            let bb = (b.1 - cy).atan2(b.0 - cx);
            aa.partial_cmp(&bb).unwrap_or(std::cmp::Ordering::Equal)
        });
        unique
    };
    (build(side_a), build(side_b))
}

/// `calculateFallVector`：70% 重力 + 30% 切割方向，旋转 ±30°。
fn calculate_fall_vector(a: (f32, f32), b: (f32, f32)) -> FallVector {
    let mut cut_dx = b.0 - a.0;
    let mut cut_dy = b.1 - a.1;
    let len = (cut_dx * cut_dx + cut_dy * cut_dy).sqrt();
    if len > 0.0 {
        cut_dx /= len;
        cut_dy /= len;
    }
    let fdx = cut_dx * 0.3 * 120.0;
    let fdy = (0.7 + cut_dy * 0.3) * 200.0;
    let angle = cut_dx.atan2(1.0).to_degrees();
    let rotation = (angle * 0.5).clamp(-30.0, 30.0);
    FallVector {
        dx: fdx,
        dy: fdy,
        rotation,
    }
}

struct FallVector {
    dx: f32,
    dy: f32,
    rotation: f32,
}

/// CSS cubic-bezier(0.45, 0, 0.85, 0.4)（cut-part-fall 的缓动）。
fn fall_ease(x: f32) -> f32 {
    let (x1, y1, x2, y2) = (0.45_f32, 0.0_f32, 0.85_f32, 0.4_f32);
    let bx = |u: f32| 3.0 * (1.0 - u).powi(2) * u * x1 + 3.0 * (1.0 - u) * u * u * x2 + u.powi(3);
    let by = |u: f32| 3.0 * (1.0 - u).powi(2) * u * y1 + 3.0 * (1.0 - u) * u * u * y2 + u.powi(3);
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if bx(mid) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    by((lo + hi) / 2.0)
}

// ---------- 画笔：箭头 / 刀身 / 接缝 / 轮廓 ----------

fn draw_arrow(p: &mut Painter<'_>, from_ctrl: (f32, f32), tip: (f32, f32), color: Color) {
    let dx = tip.0 - from_ctrl.0;
    let dy = tip.1 - from_ctrl.1;
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let (ux, uy) = (dx / len, dy / len);
    let (bx, by) = (tip.0 - ux * 9.0, tip.1 - uy * 9.0);
    let (px, py) = (-uy, ux);
    let mut path = Path::new();
    path.move_to(tip.0, tip.1);
    path.line_to(bx + px * 4.5, by + py * 4.5);
    path.line_to(bx - px * 4.5, by - py * 4.5);
    path.close();
    p.fill_path(&path, FillRule::NonZero, color);
}

fn poly_path(pts: &[(f32, f32)]) -> Path {
    let mut path = Path::new();
    if let Some((x, y)) = pts.first() {
        path.move_to(*x, *y);
        for &(x, y) in &pts[1..] {
            path.line_to(x, y);
        }
        path.close();
    }
    path
}

/// 圆角矩形轮廓（CPUI Painter 没有现成描边圆角矩形，用 Path 拼）。
fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    let r = r.min(w / 2.0).min(h / 2.0);
    let mut p = Path::new();
    p.move_to(x + r, y);
    p.line_to(x + w - r, y);
    p.quad_to(x + w, y, x + w, y + r);
    p.line_to(x + w, y + h - r);
    p.quad_to(x + w, y + h, x + w - r, y + h);
    p.line_to(x + r, y + h);
    p.quad_to(x, y + h, x, y + h - r);
    p.line_to(x, y + r);
    p.quad_to(x, y, x + r, y);
    p.close();
    p
}

/// 一条从 `a` 到 `b`、在两端宽度为 `wa` / `wb` 的锥形带（`CutVisualization.ribbon`）。
fn ribbon(a: (f32, f32), b: (f32, f32), wa: f32, wb: f32) -> [(f32, f32); 4] {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let (nx, ny) = (-dy / len, dx / len);
    let at = |p: (f32, f32), w: f32| -> (f32, f32) {
        (p.0 + nx * w / 2.0, p.1 + ny * w / 2.0)
    };
    let other = |p: (f32, f32), w: f32| -> (f32, f32) {
        (p.0 - nx * w / 2.0, p.1 - ny * w / 2.0)
    };
    [
        at(a, wa),
        at(b, wb),
        other(b, wb),
        other(a, wa),
    ]
}

/// 复刻 CutVisualization.tsx 的刀身：1px 尾 → 9px 头 + 内刃 + 扫光 + 弧形刀尖。
fn draw_katana(
    p: &mut Painter<'_>,
    start: (f32, f32),
    end: (f32, f32),
    alpha: f32,
    sweep: f32,
) {
    let (dx, dy) = (end.0 - start.0, end.1 - start.1);
    let length = (dx * dx + dy * dy).sqrt();
    if length < 1.0 {
        return;
    }
    let (dir_x, dir_y) = (dx / length, dy / length);
    let (normal_x, normal_y) = (-dir_y, dir_x);
    let tip_len = TIP_LENGTH.min(length * 0.35);
    let head_base = (
        end.0 - dir_x * tip_len,
        end.1 - dir_y * tip_len,
    );
    let half_head = HEAD_WIDTH / 2.0;
    let tip_left = (
        head_base.0 + normal_x * half_head,
        head_base.1 + normal_y * half_head,
    );
    let tip_right = (
        head_base.0 - normal_x * half_head,
        head_base.1 - normal_y * half_head,
    );
    let belly = (
        end.0 - dir_x * TIP_BELLY_ALONG + normal_x * TIP_BELLY_OFFSET,
        end.1 - dir_y * TIP_BELLY_ALONG + normal_y * TIP_BELLY_OFFSET,
    );

    // 与 CutVisualization.tsx 相同的绘制顺序：刀身 → 内刃 → 扫光 → 刀尖。
    // 刀身：1px → 9px
    let body = ribbon(start, head_base, TAIL_WIDTH, HEAD_WIDTH);
    p.fill_path(&poly_path(&body), FillRule::NonZero, ink().alpha(0.62 * alpha));

    // 内刃：从 52% 到刀头，0.4px → 3.6px
    let core_start = (
        start.0 + (end.0 - start.0) * 0.52,
        start.1 + (end.1 - start.1) * 0.52,
    );
    let core = ribbon(core_start, head_base, 0.4, 3.6);
    p.fill_path(&poly_path(&core), FillRule::NonZero, ink().alpha(alpha));

    // 扫光：一次手势从尾扫到头，56px 长。
    let glint_len = GLINT_LENGTH.min(length * 0.45);
    let glint_t = (glint_len / length).max((sweep * (1.0 + glint_len / length)).min(1.0));
    let glint_head = (
        start.0 + (end.0 - start.0) * glint_t,
        start.1 + (end.1 - start.1) * glint_t,
    );
    let tail_t = glint_t - glint_len / length;
    let glint_tail = (
        start.0 + (end.0 - start.0) * tail_t,
        start.1 + (end.1 - start.1) * tail_t,
    );
    let glint = ribbon(glint_tail, glint_head, 0.0, 3.0);
    p.fill_path(
        &poly_path(&glint),
        FillRule::NonZero,
        blade_glint().alpha(0.8 * alpha),
    );

    // 刀尖：一边弧形（belly）一边直线，顶点在指针处。
    let mut tip_path = Path::new();
    tip_path.move_to(tip_left.0, tip_left.1);
    tip_path.quad_to(belly.0, belly.1, end.0, end.1);
    tip_path.line_to(tip_right.0, tip_right.1);
    tip_path.close();
    p.fill_path(&tip_path, FillRule::NonZero, ink().alpha(alpha));
}

impl App for FlowCanvas {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let pointer = ui.pointer();
        let (
            pressed,
            down,
            secondary,
            secondary_down,
            secondary_released,
            scroll,
            touch_scroll,
            shift,
        ) = {
            let i = ui.input();
            (
                i.pressed,
                i.down,
                i.secondary,
                i.secondary_down,
                i.secondary_released,
                i.scroll,
                i.touch_scroll,
                i.shift,
            )
        };
        let esc = ui.key_pressed(Key::Escape);
        let now = Instant::now();

        // 1) 滚轮缩放（围绕指针）
        if scroll != 0.0 && !touch_scroll && !secondary_down {
            if let Some(p) = pointer {
                self.zoom_about(p, (-scroll / 200.0).exp());
                self.message = format!("缩放 {:.0}%", self.zoom * 100.0);
            }
        }

        // 2) Esc 取消当前手势
        if esc && !matches!(self.gesture, Gesture::Idle) {
            if matches!(self.gesture, Gesture::Cut { .. }) {
                self.cut_started = None;
            }
            self.gesture = Gesture::Idle;
            self.pending_nodes.clear();
            self.pending_edges.clear();
            self.pending_seams.clear();
            self.message = "已取消手势".into();
        }

        // 3) 推进松手后的动画（刀身淡出 / 边淡出 / 节点两半掉落）
        let mut animating = self.advance_cut_anim(now);

        // 4) 推进 / 结束当前手势
        let flow_ptr = pointer.map(|p| self.to_flow(p));
        let gesture = std::mem::take(&mut self.gesture);
        match gesture {
            Gesture::Idle => {}
            Gesture::DragNode {
                id,
                start,
                orig,
                mut moved,
            } => {
                if let Some(p) = pointer {
                    let dx = p.0 - start.0;
                    let dy = p.1 - start.1;
                    if !moved && (dx * dx + dy * dy).sqrt() > 4.0 {
                        moved = true;
                    }
                    if moved && down {
                        let np = (orig.0 + dx / self.zoom, orig.1 + dy / self.zoom);
                        if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
                            n.pos = np;
                        }
                    }
                }
                if down {
                    self.gesture = Gesture::DragNode {
                        id,
                        start,
                        orig,
                        moved,
                    };
                } else if moved {
                    if let Some(n) = self.nodes.iter().find(|n| n.id == id) {
                        self.message = format!("节点 {id} 移到 ({:.0}, {:.0})", n.pos.0, n.pos.1);
                    }
                }
            }
            Gesture::Pan { start, start_pan } => {
                let mut moved = false;
                if let Some(p) = pointer {
                    let pan = (
                        start_pan.0 + (p.0 - start.0),
                        start_pan.1 + (p.1 - start.1),
                    );
                    moved = (pan.0 - start_pan.0).abs() + (pan.1 - start_pan.1).abs() > 0.0;
                    if down {
                        self.pan = pan;
                    }
                }
                if down {
                    self.gesture = Gesture::Pan { start, start_pan };
                } else if moved {
                    self.message = format!("画布平移到 ({:.0}, {:.0})", self.pan.0, self.pan.1);
                }
            }
            Gesture::Connect { from } => {
                if secondary_down && !secondary_released {
                    self.gesture = Gesture::Connect { from };
                } else if let Some(f) = flow_ptr {
                    if let Some(to) = self.node_at(f) {
                        if to == from {
                            self.message = "连线取消：未拖到其他节点".into();
                        } else if self.edges.iter().any(|&(a, b)| a == from && b == to) {
                            self.message = "这条边已存在".into();
                        } else {
                            self.edges.push((from, to));
                            self.message = format!("已连线：节点 {from} → 节点 {to}");
                        }
                    } else {
                        self.message = "连线取消：没有落在节点上".into();
                    }
                } else {
                    self.message = "连线取消：指针离开窗口".into();
                }
            }
            Gesture::Cut { start } => {
                if secondary_down && !secondary_released {
                    let end = flow_ptr.unwrap_or(start);
                    self.update_cut_hits(start, end);
                    self.gesture = Gesture::Cut { start };
                    // 扫光 380ms 需要持续重绘（指针移动本身也会因 secondary_down 触发帧）。
                    if self
                        .cut_started
                        .is_some_and(|t| t.elapsed().as_secs_f32() * 1000.0 < SWEEP_MS)
                    {
                        animating = true;
                    }
                } else {
                    let end = flow_ptr.unwrap_or(start);
                    self.finish_cut(start, end, now);
                }
            }
        }

        // 5) 新手势：右键（节点=连线，空白=切刀）、左键（节点=拖动/选中，空白=平移）
        if matches!(self.gesture, Gesture::Idle) {
            if let Some(p) = pointer {
                let f = self.to_flow(p);
                if secondary {
                    if let Some(id) = self.node_at(f) {
                        self.selected = Some(id);
                        self.gesture = Gesture::Connect { from: id };
                        self.message = format!("连线：从节点 {id} 拖到另一节点松开（Esc 取消）");
                    } else if self.cut_anim.is_none() {
                        self.cut_closing = None;
                        self.gesture = Gesture::Cut { start: f };
                        self.cut_started = Some(now);
                        self.pending_nodes.clear();
                        self.pending_edges.clear();
                        self.pending_seams.clear();
                        self.message = "切刀：按住右键拉出直线，松开切割（Esc 取消）".into();
                    }
                } else if pressed {
                    if let Some(id) = self.node_at(f) {
                        if shift && self.selected == Some(id) {
                            self.selected = None;
                        } else {
                            self.selected = Some(id);
                        }
                        let orig = self.node_pos(id).unwrap_or_default();
                        self.gesture = Gesture::DragNode {
                            id,
                            start: p,
                            orig,
                            moved: false,
                        };
                    } else {
                        self.selected = None;
                        self.gesture = Gesture::Pan {
                            start: p,
                            start_pan: self.pan,
                        };
                    }
                }
            }
        }

        self.hovered = pointer.and_then(|p| self.node_at(self.to_flow(p)));
        let cursor = match &self.gesture {
            Gesture::Connect { .. } => CursorIcon::Crosshair,
            Gesture::Cut { .. } => CursorIcon::Crosshair,
            Gesture::Pan { .. } | Gesture::DragNode { moved: true, .. } => CursorIcon::Grabbing,
            Gesture::DragNode { .. } => CursorIcon::Grab,
            Gesture::Idle => {
                if self.hovered.is_some() {
                    CursorIcon::Grab
                } else {
                    CursorIcon::Default
                }
            }
        };
        ui.set_cursor(cursor);

        // ---------- 渲染 ----------
        ui.stack().fill().children(|ui| {
            // ① 底层 canvas：点阵 + 边
            let back = ui.canvas(Sizing::FILL, Sizing::FILL).paint(|p| {
                let (w, h) = p.size();
                p.rect(Rect::new(0.0, 0.0, w, h), paper());
                p.opaque();

                // 点阵
                let gap = 24.0 * self.zoom;
                if gap >= 8.0 {
                    let r = (1.2 * self.zoom).clamp(0.5, 2.0);
                    let ox = self.pan.0.rem_euclid(gap);
                    let oy = self.pan.1.rem_euclid(gap);
                    let mut y = oy;
                    let mut rows = 0;
                    while y < h && rows < 400 {
                        let mut x = ox;
                        let mut cols = 0;
                        while x < w && cols < 800 {
                            p.rounded(Rect::new(x - r, y - r, r * 2.0, r * 2.0), r, dot());
                            x += gap;
                            cols += 1;
                        }
                        y += gap;
                        rows += 1;
                    }
                }

                // 边
                for (i, &(from, to)) in self.edges.iter().enumerate() {
                    let (Some(a), Some(b)) = (self.node_pos(from), self.node_pos(to)) else {
                        continue;
                    };
                    let (_, s, c1, c2, t) = edge_curve(a, b);
                    let s = self.to_screen(s);
                    let c1 = self.to_screen(c1);
                    let c2 = self.to_screen(c2);
                    let t = self.to_screen(t);

                    let pending = self.pending_edges.contains(&i);
                    let mut color = edge_color();
                    let width = 1.6;
                    let mut dashed: Option<&[f32]> = None;
                    let mut fade_alpha = 1.0;

                    if pending {
                        color = danger().alpha(0.55);
                        dashed = Some(&[3.0, 4.0]);
                    }

                    if let Some(anim) = &self.cut_anim {
                        if !anim.edges_removed && anim.hit_edges.contains(&(from, to)) {
                            let elapsed = anim.started.elapsed().as_secs_f32() * 1000.0;
                            fade_alpha = (1.0 - elapsed / EDGE_FADE_MS).clamp(0.0, 1.0);
                            dashed = Some(&[10.0, 10.0]);
                        }
                    }
                    color = color.alpha(color.a * fade_alpha);

                    let mut path = Path::new();
                    path.move_to(s.0, s.1);
                    path.cubic_to(c1.0, c1.1, c2.0, c2.1, t.0, t.1);
                    let style = if let Some(dash) = dashed {
                        StrokeStyle::new(width)
                            .cap(LineCap::Round)
                            .dash(dash, 0.0)
                    } else {
                        StrokeStyle::new(width).cap(LineCap::Round)
                    };
                    p.stroke_path(&path, style, color);
                    draw_arrow(p, c2, t, color);
                }
            });
            if back.double_clicked() {
                self.zoom = 1.0;
                self.pan = (0.0, 0.0);
                self.gesture = Gesture::Idle;
                self.pending_nodes.clear();
                self.pending_edges.clear();
                self.pending_seams.clear();
                self.message = "视图已重置（100%）".into();
            }

            // ② 缩放子树：节点是真实 CPUI 控件
            let mut clicked_node: Option<usize> = None;
            ui.stack()
                .fill()
                .scale(self.zoom)
                .translate(self.pan.0, self.pan.1)
                .children(|ui| {
                    for i in 0..self.nodes.len() {
                        let id = self.nodes[i].id;
                        if self.node_is_falling(id) {
                            // 正在播放切割掉落的节点：由顶层 canvas 自绘两片多边形，
                            // 这里不再画真实卡片（CPUI 0.4.3 不能对控件做多边形裁剪）。
                            continue;
                        }
                        let title = self.nodes[i].title;
                        let sub = self.nodes[i].sub;
                        let pos = self.nodes[i].pos;
                        let clicks = self.nodes[i].clicks;
                        let selected = self.selected == Some(id);
                        let hovered = self.hovered == Some(id);
                        let border = if selected {
                            accent()
                        } else if hovered {
                            Color::hex(0x94A3B8)
                        } else {
                            card_border()
                        };
                        let border_w = if selected { 2.0 } else { 1.0 };
                        ui.column()
                            .absolute()
                            .left(pos.0)
                            .top(pos.1)
                            .w(NODE_W)
                            .h(NODE_H)
                            .p(12)
                            .gap(6)
                            .rounded(NODE_R)
                            .bg(card_bg())
                            .border(border_w, border)
                            .shadow_md()
                            .children(|ui| {
                                ui.row().gap(8).items_center().children(|ui| {
                                    ui.text(title).font_medium().text_color(ink());
                                    ui.spacer();
                                    if clicks > 0 {
                                        ui.text(format_args!("{clicks}")).text_sm().muted();
                                    }
                                });
                                ui.text(sub).text_sm().muted();
                                ui.row().gap(8).items_center().children(|ui| {
                                    if ui.button("点我 +1").small().clicked() {
                                        clicked_node = Some(id);
                                    }
                                    ui.text("真实控件").text_sm().muted();
                                });
                            });
                    }
                });
            if let Some(id) = clicked_node {
                if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
                    n.clicks += 1;
                    self.message = format!(
                        "节点 {id} 的按钮被点击（{} 次）：{:.0}% 缩放下真实控件事件正常",
                        n.clicks,
                        self.zoom * 100.0
                    );
                }
            }

            // ③ 顶层 canvas（不吃指针）：连线预览 / 接缝与待删高亮 / 切割碎片 / 刀身 / 帮助
            ui.canvas(Sizing::FILL, Sizing::FILL)
                .pointer_events_none()
                .paint(|p| {
                    // 连线预览
                    if let Gesture::Connect { from } = &self.gesture {
                        if let (Some(a), Some(ptr)) = (self.node_pos(*from), pointer) {
                            let f = self.to_flow(ptr);
                            let target = self.node_at(f).filter(|&id| id != *from);
                            let (ss, sp, ts, tp, target_rect) = if let Some(tid) = target {
                                let b = self.node_pos(tid).unwrap();
                                let (ss, ts) = resolve_sides(a, b);
                                (
                                    ss,
                                    anchor(a, ss),
                                    ts,
                                    anchor(b, ts),
                                    Some((b.0, b.1, NODE_W, NODE_H)),
                                )
                            } else {
                                let ac = (a.0 + NODE_W / 2.0, a.1 + NODE_H / 2.0);
                                let inside = f.0 >= a.0
                                    && f.0 <= a.0 + NODE_W
                                    && f.1 >= a.1
                                    && f.1 <= a.1 + NODE_H;
                                let ss = if inside {
                                    Side::Right
                                } else {
                                    let (dx, dy) = (f.0 - ac.0, f.1 - ac.1);
                                    if dy.abs() >= dx.abs() {
                                        if dy >= 0.0 {
                                            Side::Bottom
                                        } else {
                                            Side::Top
                                        }
                                    } else if dx >= 0.0 {
                                        Side::Right
                                    } else {
                                        Side::Left
                                    }
                                };
                                (ss, anchor(a, ss), opposite(ss), f, None)
                            };
                            let c1 = ctrl(ss, sp.0, sp.1, tp.0, tp.1);
                            let c2 = ctrl(ts, tp.0, tp.1, sp.0, sp.1);
                            let sp = self.to_screen(sp);
                            let tp = self.to_screen(tp);
                            let c1 = self.to_screen(c1);
                            let c2 = self.to_screen(c2);
                            if let Some(r) = target_rect {
                                let s = self.to_screen((r.0, r.1));
                                p.rounded(
                                    Rect::new(s.0, s.1, r.2 * self.zoom, r.3 * self.zoom),
                                    NODE_R * self.zoom,
                                    accent().alpha(0.12),
                                );
                            }
                            let mut path = Path::new();
                            path.move_to(sp.0, sp.1);
                            path.cubic_to(c1.0, c1.1, c2.0, c2.1, tp.0, tp.1);
                            p.stroke_path(
                                &path,
                                StrokeStyle::new(1.8)
                                    .cap(LineCap::Round)
                                    .dash(&[5.0, 4.0], 0.0),
                                accent(),
                            );
                            let r = 4.0 * self.zoom.clamp(0.6, 1.5);
                            p.rounded(Rect::new(sp.0 - r, sp.1 - r, r * 2.0, r * 2.0), r, accent());
                            p.rounded(Rect::new(tp.0 - r, tp.1 - r, r * 2.0, r * 2.0), r, accent());
                        }
                    }

                    // 切割待删节点：1px 红色外描边（offset 2px）+ 卡片内 1px 接缝
                    let outline_w = (1.0 * self.zoom).max(0.8);
                    for &id in &self.pending_nodes {
                        if let Some(pos) = self.node_pos(id) {
                            let s = self.to_screen(pos);
                            let w = NODE_W * self.zoom;
                            let h = NODE_H * self.zoom;
                            let off = 2.0 * self.zoom;
                            let outline = rounded_rect_path(
                                s.0 - off,
                                s.1 - off,
                                w + off * 2.0,
                                h + off * 2.0,
                                NODE_R * self.zoom + off,
                            );
                            p.stroke_path(
                                &outline,
                                StrokeStyle::new(outline_w).cap(LineCap::Round),
                                danger().alpha(0.55),
                            );
                            if let Some(&(p1, p2)) = self.pending_seams.get(&id) {
                                let g1 = self.to_screen((pos.0 + p1.0, pos.1 + p1.1));
                                let g2 = self.to_screen((pos.0 + p2.0, pos.1 + p2.1));
                                p.line(
                                    g1,
                                    g2,
                                    (1.0 * self.zoom).max(0.8),
                                    danger().alpha(0.9),
                                );
                            }
                        }
                    }

                    // 切割掉落的两片多边形（简化自绘：保留卡片底色/边框，不裁真实控件内容）
                    if let Some(anim) = &self.cut_anim {
                        let elapsed = anim.started.elapsed().as_secs_f32() * 1000.0;
                        let raw = (elapsed / NODE_FALL_MS).clamp(0.0, 1.0);
                        let progress = if raw <= HOLD_RATIO {
                            0.0
                        } else {
                            fall_ease((raw - HOLD_RATIO) / (1.0 - HOLD_RATIO))
                        };
                        let opacity = if raw <= HOLD_RATIO {
                            1.0
                        } else {
                            (1.0 - (raw - HOLD_RATIO) / (1.0 - HOLD_RATIO)).clamp(0.0, 1.0)
                        };
                        for part in &anim.parts {
                            let Some(pos) = self.node_pos(part.node_id) else {
                                continue;
                            };
                            let center = (pos.0 + NODE_W / 2.0, pos.1 + NODE_H / 2.0);
                            let angle = part.fall_rotation * progress;
                            let (sin_a, cos_a) = angle.to_radians().sin_cos();
                            let dx = part.fall_dx * progress;
                            let dy = part.fall_dy * progress;
                            let mut screen_pts = Vec::with_capacity(part.polygon.len());
                            for &(lx, ly) in &part.polygon {
                                let gx = pos.0 + lx;
                                let gy = pos.1 + ly;
                                let vx = gx - center.0;
                                let vy = gy - center.1;
                                let rx = vx * cos_a - vy * sin_a;
                                let ry = vx * sin_a + vy * cos_a;
                                let fx = center.0 + rx + dx;
                                let fy = center.1 + ry + dy;
                                screen_pts.push(self.to_screen((fx, fy)));
                            }
                            if screen_pts.len() >= 3 {
                                let path = poly_path(&screen_pts);
                                p.fill_path(
                                    &path,
                                    FillRule::NonZero,
                                    card_bg().alpha(opacity),
                                );
                                p.stroke_path(
                                    &path,
                                    StrokeStyle::new((1.0 * self.zoom).max(0.8))
                                        .cap(LineCap::Round),
                                    card_border().alpha(opacity),
                                );
                            }
                        }
                    }

                    // 刀身（CutVisualization.tsx 的 katana）
                    let blade = if let Gesture::Cut { start } = &self.gesture {
                        let end = pointer.map(|q| self.to_flow(q)).unwrap_or(*start);
                        let elapsed = self
                            .cut_started
                            .map_or(1.0, |t| t.elapsed().as_secs_f32() * 1000.0 / SWEEP_MS);
                        Some((*start, end, 1.0, elapsed.clamp(0.0, 1.0)))
                    } else if let Some(closing) = &self.cut_closing {
                        let elapsed =
                            closing.started.elapsed().as_secs_f32() * 1000.0 / CLOSE_MS;
                        let alpha = (1.0 - elapsed).clamp(0.0, 1.0);
                        if alpha > 0.0 {
                            Some((closing.start, closing.end, alpha, 1.0))
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some((a, b, alpha, sweep)) = blade {
                        let s = self.to_screen(a);
                        let e = self.to_screen(b);
                        draw_katana(p, s, e, alpha, sweep);
                    }

                    // 帮助 / 状态面板
                    let panel = Rect::new(14.0, 14.0, 660.0, 118.0);
                    p.rounded(panel, 10.0, Color::hex(0xFFFFFF).alpha(0.92));
                    let title_font = Font::ui(13.0).bold();
                    let body = Font::ui(12.0);
                    p.text(
                        title_font,
                        (28.0, 24.0),
                        "CPUI 画布 PoC — 3 个操作（节点=真实控件，边/预览/刀身=Canvas）",
                        ink(),
                    );
                    p.text(
                        body,
                        (28.0, 46.0),
                        "1. 左键：拖节点 / 拖空白平移 / 滚轮缩放 / 双击空白重置",
                        ink(),
                    );
                    p.text(body, (28.0, 64.0), "2. 右键在节点上拖到另一节点松开：连线", ink());
                    p.text(
                        body,
                        (28.0, 82.0),
                        "3. 右键空白按住拉出刀身直线：松手后节点切成两半掉落、边先淡出（Esc 取消）",
                        ink(),
                    );
                    p.text(
                        body,
                        (28.0, 104.0),
                        format_args!(
                            "缩放 {:.0}% · 节点 {} · 连线 {} · {}",
                            self.zoom * 100.0,
                            self.nodes.len(),
                            self.edges.len(),
                            self.message
                        ),
                        muted(),
                    );
                });
        });

        // 动画进行中继续请求帧（刀身扫光 / 淡出 / 两片掉落）。
        if animating || self.cut_anim.is_some() || self.cut_closing.is_some() {
            ui.request_repaint();
        }
    }
}

fn main() -> Result<(), cpui::Error> {
    let options = Options::new("CPUI Flow Canvas PoC").size(1180.0, 720.0);
    cpui::run(options, FlowCanvas::new())
}