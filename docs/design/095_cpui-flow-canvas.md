# 095 · CPUI 版画布：用 CPUI 0.4 写一个 ReactFlow 等价物（设计稿）

> **设计稿（未实施）· 2026-12-24**
> 问题：如果 Easy CSV 迁到 CPUI，现在的 ReactFlow 管道画布该怎么写？
> **交互拍板（2026-12-24）**：去掉「鼠标按键交换」与鼠标中键；**左键**只做节点拖拽 / 画布平移（左侧工具轨「平移」）或框选（「框选」工具）；**右键**在节点上拖出连线、在空白画布上拖出切割删除。因此 §8 的「给 CPUI 补右键按住状态」成为**必须的前置项**（只补这一个输入能力；WASD/Space 平移、按键按住集合都不需要）。
> 结论先说：**不要找「CPUI 版 ReactFlow」，也不要用一块 `custom_area` 全自绘。** CPUI 0.4 已经把「缩放可交互子树」做成了容器能力（`.scale()` / `.translate()`，文档明确点名「适用于节点编辑器」），再加一个 `ui.canvas` 画边/底纹/预览，就是一个分层的、混合了真实控件的画布。下面给出架构、数据模型、代码骨架、全部交互的替代方案与限制。

### 0.1 CPUI 0.4.3 复核（2026-12-24，对照 GitHub `v0.4.3` 源码）

本稿按 0.4.0 编写；已 `git fetch` 上游并逐项核对 `v0.4.3`（`1ae45c6`）：

| 画布依赖的能力 | 0.4.3 状态 | 说明 |
|---|---|---|
| **右键按住拖拽**（`secondary_down` / `secondary_released`） | ❌ **仍未提供** | `crates/cpui/src/app/view.rs` 的 `MouseButton::Right` 仍只匹配 `ElementState::Pressed`（写入当帧 `input.secondary`），无 `Released` 分支；`Input` 仍只有 `secondary: bool`，无新增字段（0.4.0→0.4.3 `input.rs` 只加了 `scroll_ended`）。上游 issue 搜索 `secondary` 也没有对应 PR/issue。**§8.1 的 ~30–60 行补丁仍必须自己打或提 PR** |
| 按键按住集合（WASD/Space 平移） | ❌ 仍无 | 拍板后已不需要（平移只靠工具轨「平移」+ 左键拖动，中键也已删） |
| 旋转 / 多边形裁剪（切割分片掉落） | ❌ 仍无 | 容器仍只有 `scale` / `translate`；`Painter`/`Frame` 有 `fill_path`（可自绘碎片），但不能对真实控件子树旋转或按多边形裁剪 → 切割动画仍需按 §7 简化或自绘 |
| 缩放画布内的控件弹层 | ✅ 0.4.1 修复 | 缩放容器里的 `select` / `combobox` 选项列表按**未缩放**的本地宽度展开（#552）；圆角裁剪容器在子树缩放下按有效比例画边框（#524）；`Ui::reveal`、`Ui::spring`、`MotionEffect` 可用于菜单/浮层淡出、卡片入场/删除弹簧与按效果关动效 |
| 文本与 Windows 呈现 | ✅ 0.4.2 改进、0.4.3 回滚呈现 | 0.4.2：分数 DPI（125%/150%）垂直 hinting、按文字自身亮度选覆盖曲线、HiDPI 字形缓存、2×2 SDF 圆角、`CellSpan` / `Frame::cell_char_in`（等宽网格大字借格，适合表节点）；⚠️ **0.4.2 的 Windows DXGI/D3D11 呈现已在 0.4.3 回滚**（Windows 11 MPO/FXAA hover 抖动、无边框 DWM 模糊、驱动内存），0.4.3 恢复 GDI `softbuffer` 与 0.4.0 文本基线，并修复 X11 XIM `COMPOUND_TEXT` 中文提交 panic。**Windows 直接用 0.4.3，跳过 0.4.2** |
| 其他顺手收益 | ✅ | 0.4.1 修复中键拖动期间 pointer tracking 与重绘（#556；中键已不用，但拖动状态机更稳）、新增 `Ui::set_decorations` 运行时切换系统标题栏；0.4.1 文档明确 `Options::zoom` / `Ui::set_zoom` 是整体界面缩放，不要拿来替代画布的 `.scale()` |

**结论**：升级到 0.4.3 能拿到缩放内控件/文本/动效/Windows 呈现方面的修复，但**解不了核心缺口——右键按住拖拽仍需按 §8.1 补 `secondary_down` / `secondary_released`**；切割分片动画也仍需简化。升级建议：直接把依赖与补丁基线放到 `0.4.3`（`cpui = "0.4.3"`），不要停在 0.4.2。

### 0.2 与 GPUI 对比（2026-12-24，对照本地缓存的 `gpui 0.3.0` 源码）

| 维度 | CPUI 0.4.3 | GPUI 0.3.0（Apache-2.0，已发布 crates.io） |
|---|---|---|
| 右键按住拖拽（连线/切割前置） | ❌ 需按 §8.1 补 ~30–60 行 | ✅ 原生：`MouseMoveEvent { pressed_button: Option<MouseButton> }`（`src/interactive.rs:494`），配合 `on_mouse_down/on_mouse_up(MouseButton::Right, …)` 即可做右键拖拽 |
| 缩放画布里的真实控件子树 | ✅ `Container::scale/translate`：节点卡片可放按钮/输入框/下拉/Tooltip，命中/焦点/IME 自动跟随 | ❌ 无：`Style` 没有 transform 字段（仅 `svg.rs` 的 `with_transformation`）；画布内节点卡片通常只能整块自绘（文字、内联重命名输入/IME、按钮、菜单、hover 命中都要自己写） |
| 画布绘制能力 | CPU 光栅化；`Painter` 有 Path 三次贝塞尔/填充/描边/虚线/渐变/图标/文字；整帧约 0.1ms（800×600），脏矩形重绘 | GPU 渲染（blade/wgpu/d3d11）；`canvas` + `PathBuilder`（stroke/fill）+ `window.paint_path` + `with_content_mask`/layer，自定义绘制/裁剪/变换更强，更适合超大图或高频动画 |
| 控件库 | 内置 40+（表格/树/对话框/菜单/下拉/日期/颜色/Toast/Sheet…）；即时模式贴近 React 心智 | 核心较薄（div/text/img 等）；生态有 `gpui-kit`/`gpui-component`（Longbridge，60+ 组件，第三方） |
| 测试 | `cpui-test`：按角色/名称查找、指针/键盘/拖动/滚动、参考图快照、固定时钟 | `TestAppContext` / `VisualTestContext`（`simulate_mouse_down/up/move`、`#[gpui::test]`）；无内置参考图快照，UI 测试要自己搭 |
| 体积/运行时 | 主打轻量：hello ≈ 3 MB、idle 800×600 ≈ 28 MB、无 GPU 依赖 | GPU 渲染 + 较大依赖树/二进制；你此前 OmniaData 从 GPUI 迁回 CPUI 的原因之一就是打包体积偏大 |
| API 成熟度 | 0.4.3；文档/示例完整（`docs/zh-CN/*`）；你已有两个项目在用 | 0.3.0；Zed 生产验证、能力最强，但 `Entity`/`Context`/`Window` 心智与借用成本更高，0.x API 仍会变 |

**判断**：单看「ReactFlow 这种画布」，GPUI 确实更好一点（右键拖拽开箱即用、GPU 自绘/裁剪更强）；但看 Easy CSV 这种**大量表单/对话框/表格 + 节点卡片内要可交互**的应用，CPUI 的「真实控件放进缩放子树」能省掉一整层自绘控件的工作，右键缺口只是一次 30–60 行补丁，整体仍是 CPUI 更合适。不建议两套 UI 框架混用。若犹豫，用同一个垂直切片（打开 CSV → 预览 → 节点卡含按钮/重命名输入 → 右键连线/右键切割 → 缩放平移）各做 2 周 PoC 对比。

---

## 0. 一句话架构

```
                 ┌─────────────────────────────────────────────────────┐
   CanvasArea    │ ui.stack().fill().overflow_hidden()                 │
                 │                                                     │
   ① 底层 canvas │ ui.canvas(Sizing::FILL, Sizing::FILL)               │  ← 画点阵 + 所有边(+箭头/虚线)
                 │   .track_pointer().focusable().keys(…)              │     同时接收空白区指针(框选/切割/平移)
                 │                                                     │
   ② 缩放子树   │ ui.stack().fill().scale(zoom).translate(pan.x, pan.y)│  ← 节点是**真实 CPUI 控件**
                 │   └─ StepCard / TableNode（absolute.left/top）       │     卡片里的按钮/输入框/菜单/Tooltip 全原生
                 │      └─ 四个侧边的端口小控件（可 hover / 拖动连线）  │
                 │                                                     │
   ③ 顶层 canvas│ ui.canvas(Sizing::FILL, Sizing::FILL)               │  ← pointer_events_none：连线预览、框选矩形、
                 │   .pointer_events_none()                            │     切割轨迹、捕捉高亮
                 │                                                     │
   ④ 画布 chrome│ 左侧工具轨 / 缩放% / 画布菜单 / 手势图例 / 多选托盘  │  ← 正常按钮、tooltip、overlay 菜单
                 └─────────────────────────────────────────────────────┘
```

职责划分：

| ReactFlow / 现版 TS | CPUI 写法 | 为什么 |
|---|---|---|
| `<ReactFlow>` 视口 | `Viewport { zoom, pan }` + 一个 `.scale().translate()` 容器 | CPUI 自带子组件布局/绘制/命中/焦点/无障碍的变换（`docs/zh-CN/layout.md` §缩放和平移子树） |
| `nodes` + `nodeTypes` | `FlowNode { id, kind, pos, size }` + `enum NodeKind { Table, Step }`，每帧按 `nodes` 声明真实控件 | 步骤卡有按钮、内联重命名 input、参数胶囊、错误块、执行态、hover 条，用真实控件最省事 |
| `edges` + `defaultEdgeOptions` | 底层 `ui.canvas` 里 `Painter::stroke_path(Path::cubic_to)` + 箭头 `fill_path` | CPUI 画布有路径/描边/渐变/虚线（`StrokeStyle::dash`）、文字测量、图标 |
| `Handle` × 4 双向 | 每张卡片四个侧边锚点由我们自己算（`handle_anchor`），需要可拖时再放 4 个 12×12 的小控件当热区 | 现版 Handle 本来就是 `opacity:0` 的隐形锚点，几何在 `layout.ts` |
| `Background dots` | 底层 canvas 画点阵（按可见范围裁剪） | 22px 点阵、平移缩放跟随视口 |
| `onMove` / `fitView` / `setCenter` / `screenToFlowPosition` | 纯函数 `FlowView::{to_screen,to_flow,zoom_about,fit,center_on}` | 公式固定，可单测 |
| `onNodesChange` / `onNodeDragStop` | App 内 `Gesture` 状态机 + 手势结束时提交到 `steps` / `persist` | 与现有持久化结构（`step.position` / `savedInputPosition` / `savedEdges`）一致 |
| `onSelectionChange` / 框选 | `Selection { nodes: BTreeSet, edge: Option }` + 矩形相交命中（Partial 模式） | 几何命中在 Rust 纯函数模块 |
| `onConnect`（右键拖拽连线） | `Gesture::Connect`（右键拖拽**需要补 CPUI 一个能力**，见 §8；拍板保留右键） | **唯一真正的框架缺口** |
| 切割工具（右键在空白处画线） | `Gesture::Cut` + 手绘 canvas；几何移植 `cutGeometry.ts` | 动画需简化（无 CSS `clip-path`），见 §7/§8 |
| `ContextMenu` / `popover` / 参数浮层 | `ui.context_menu(&target)` / `ui.dropdown_menu(&⋯按钮)` / `ui.overlay(Place::At)` / `ui.floating_panel(&mut (x,y))` | CPUI 原生弹出层在窗口坐标锚定，不被缩放容器裁剪 |
| `Tooltip` | `ui.tooltip(&response, …)` / `.tooltip(…)` | 原生，支持延迟/方位，缩放子树里自动锚定 |
| `localStorage` 画布偏好 | Rust config（`canvas_left_tool` / `locked` / `dots` / `legend`；无 `swap_buttons`） | 原生版没有 localStorage |
| `onKeyDown` / `useCanvasKeyboardPan` | CPUI `Action` + `Keymap` 或 canvas `.keys(&[…])` / `ui.shortcut_pressed` | 动作模型天然对应快捷键/菜单/按钮 |
| `useStepClipboard` | App 字段 `clipboard: Option<Clipboard>`（`Cmd+C/V`） | 内部剪贴板即可 |
| vitest + RTL + jsdom | `cpui-test` Harness（`press_at`/`move_to`/`release_at`/`click`/`secondary_click`/`scroll_at`/`shortcut`/`assert_snapshot`） + Rust 几何单测 | CPUI 自带无显示器的测试台 |

---

## 1. 数据模型

放在独立模块 `crates/app/src/flow/`（或 `src/flow/`），不碰业务模型：

```rust
// flow/model.rs
use std::collections::BTreeSet;

pub type NodeId = String;
pub type EdgeId = String;

#[derive(Clone, Copy, Debug)]
pub struct FlowView {
    pub zoom: f32,              // 0.3 ..= 1.5（与现版 minZoom/maxZoom 一致）
    pub pan: (f32, f32),        // 画布左上角对应的 flow 原点在窗口逻辑像素中的偏移
}

impl FlowView {
    #[inline] fn to_screen(&self, p: (f32, f32)) -> (f32, f32) {
        (p.0 * self.zoom + self.pan.0, p.1 * self.zoom + self.pan.1)
    }
    #[inline] fn to_flow(&self, s: (f32, f32)) -> (f32, f32) {
        ((s.0 - self.pan.0) / self.zoom, (s.1 - self.pan.1) / self.zoom)
    }
    /// 围绕指针缩放：缩放前后指针下的 flow 点不动。
    fn zoom_about(&mut self, cursor: (f32, f32), factor: f32) {
        let z = (self.zoom * factor).clamp(0.3, 1.5);
        let k = z / self.zoom;
        self.pan = (cursor.0 - (cursor.0 - self.pan.0) * k,
                    cursor.1 - (cursor.1 - self.pan.1) * k);
        self.zoom = z;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FlowNode {
    pub id: NodeId,
    pub pos: (f32, f32),        // flow 坐标：卡片左上角
    pub size: (f32, f32),       // flow 尺寸：step=220×estimate_step_height；table=520×260
    pub selected: bool,
    pub highlighted: bool,
}

#[derive(Clone, Debug)]
pub struct Edge {
    pub id: EdgeId,
    pub source: NodeId,
    pub target: NodeId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side { Left, Right, Top, Bottom }

/// 画布交互状态机（放 App 或 PipelineCanvas 里，不持久化）
#[derive(Default)]
pub enum Gesture {
    #[default]
    Idle,
    Pan { start_pointer: (f32, f32), start_pan: (f32, f32) },
    Marquee { start_flow: (f32, f32), cur_flow: (f32, f32), additive: bool },
    PressNode { id: NodeId, start_pointer: (f32, f32) },
    DragNodes { start_pointer: (f32, f32), orig: Vec<(NodeId, (f32, f32))> },
    Connect { source: NodeId, source_rect: (f32, f32, f32, f32), cursor_flow: (f32, f32) },
    Cut { points: Vec<(f32, f32)>, pending_nodes: BTreeSet<NodeId>, pending_edges: BTreeSet<EdgeId> },
}
```

持久化沿用现有结构，不新增格式：

- 节点位置：`step.position`（`PipelineStep` 已有）；输入表 `savedInputPosition`；边 `savedEdges: Vec<PipelineEdge>`。
- 布局：把 `layout.ts` 的 `estimateStepHeight`（`46 + rows*20 + error_lines*16`）、`CARD_WIDTH=220`、`getLayoutedElements` 的打包器（`CARD_GAP_X=32 / CARD_GAP_Y=18 / STEPS_PER_COLUMN=5 / STEP_ORIGIN_X=64`、`inputPosition = (-500, 0)`）原样移植到 `flow/layout.rs`；`dagre` 在当前 TS 里其实只建图、结果从未用于步骤位置（设计 088 已指出），Rust 侧**不需要引入 dagre**，保留打包器即可。
- 边几何：移植 `resolve_handles`（按两节点中心 `|dy| >= |dx|` 选上下或左右）、`handle_anchor`、`pick_start_handle`、`getEdgeEndpoints`。

---

## 2. 画布主函数骨架

```rust
// flow/canvas.rs
use cpui::{Color, CursorIcon, Font, Key, LineCap, Path, Place, Rect, Response, Sizing, StrokeStyle, Ui};

pub struct PipelineCanvas {
    pub view: FlowView,
    pub selection: BTreeSet<NodeId>,
    pub gesture: Gesture,
    pub measured: HashMap<NodeId, (f32, f32)>, // 上一帧真实测得的卡片尺寸（flow 单位）
    pub clipboard: Option<Clipboard>,
    pub menu: Option<CanvasMenu>,              // overlay 菜单状态（位置 + 目标）
    pub hovered_node: Option<NodeId>,          // 供下一帧显示 hover 操作条
    pub deleting: Vec<DeletingNode>,           // 删除动画
    pub locked: bool,
    pub left_tool: LeftTool,                   // Select（框选） | Pan（左键拖动画布）
    pub dots: bool,
}

impl PipelineCanvas {
    pub fn show(
        &mut self,
        ui: &mut Ui<'_>,
        pipeline: &mut PipelineData,   // steps / edges / table 预览 / 执行态
        out: &mut CanvasIntents,       // 手势产生的高层意图，交给 App 统一处理
    ) {
        // 1) 读键盘 / 快捷键（Delete、Cmd+C/V、Esc 见 §5）
        // 2) 声明画布根 stack，左右/上下留白由外层布局给出
        let root = ui.stack().fill().overflow_hidden();
        let (
            (back_resp, front_resp, chrome),
            ...
        ) = root.children_with_response(|ui| {
            // ① 底层 canvas：点阵 + 边 + 空白区指针
            let back = self.back_canvas(ui, pipeline);
            // ② 缩放子树：节点（真实控件）
            self.node_layer(ui, pipeline, out);
            // ③ 顶层 canvas：预览 / 框选 / 切割（pointer_events_none）
            let front = self.front_overlay(ui);
            // ④ chrome：工具轨、缩放%、菜单、多选托盘…
            self.chrome(ui, pipeline, out);
            (back, front)
        });
        // 3) 用 back/front 的 Response 推进手势（顺序见 §5）
        self.advance_gesture(ui, pipeline, &back_resp, &front_resp, out);
    }
}
```

**立即模式的借用技巧**：闭包里遍历 `pipeline.steps` 的同时要改 `self.selection`，Rust 会冲突。做法是节点层只读快照、把点击/拖动/菜单结果写进 `Vec<NodeAction>`（或 `CanvasIntents`），闭包结束后统一应用；不要在遍历 `&pipeline.steps` 时 `self.selection.insert`。CPUI 应用通常把「画布状态」和「业务状态」放成两个字段，闭包只取其一的可变引用。

---

## 3. 坐标、缩放与平移

```rust
// 画布左上角在窗口里的位置，由 back canvas 的 Response 给出（上一帧布局）
let origin = (back_resp.rect().x, back_resp.rect().y);
let local = |p: (f32, f32)| (p.0 - origin.0, p.1 - origin.1);
let pointer_screen = ui.pointer().map(local);
let pointer_flow = pointer_screen.map(|p| self.view.to_flow(p));
```

- **滚轮缩放**（现版 ReactFlow 默认 `zoomOnScroll`；需保证在画布上滚轮不滚动外层）：
  ```rust
  if back_resp.hovered() && !ui.input().touch_scroll {
      let dy = ui.input().scroll;                    // 正向下
      if dy != 0.0 {
          let factor = (-dy / 200.0).exp();          // 与 CPUI 自己的滚轮缩放一致
          if let Some(p) = pointer_screen { self.view.zoom_about(p, factor); }
      }
  }
  ```
- **触控板捏合 / Ctrl+滚轮**：`if let Some(p) = ui.pinch_on(&back_resp) { self.view.zoom_about(p.center, p.factor); }`（`Pinch.center` 已是控件局部坐标）。
- **中键平移已删除**：不读取 `middle_*`。
- **左键平移**：左侧工具轨选「平移」时，空白处左键按下进入 `Gesture::Pan`（拍板后唯一的画布平移入口，不依赖 Space/中键/WASD）。
- **fitView**（双击空白 / 菜单「适应画布」）：取所有节点外接矩形，按 `padding = 0.3` 求 `zoom = min(vw/(bw*(1+2p)), vh/(bh*(1+2p)))` 再 clamp `0.3..=1.5`，`pan = 视口中心 - 内容中心*zoom`。
- **聚焦步骤**（命令输入框选中步骤，原 `useStepFocus` 事件）：`center_on(node.pos + (110, 45), zoom = max(zoom, 0.8))`，`highlighted = Some(id)` 用 1.5s 计时清除。
- 节点内部拿拖动增量：**用 `ui.subtree_scale()`**（等于 `zoom`），`flow_delta = (pointer - start_pointer) / ui.subtree_scale()`；不要用 `response.rect().width` 反推。

---

## 4. 三层渲染细节

### 4.1 底层 canvas：点阵 + 边

```rust
fn back_canvas(&mut self, ui: &mut Ui<'_>, p: &PipelineData) -> Response {
    let resp = ui.canvas(Sizing::FILL, Sizing::FILL)
        .track_pointer()
        .focusable()
        .keys(&[Key::Delete, Key::Backspace, Key::Escape])
        .paint(|pt| {
            let (w, h) = pt.size(); // 首帧为 0，布局完成后 CPUI 会自动重绘
            let theme = pt.theme();
            // --- 点阵：只在可见 flow 范围内画 ---
            if self.dots {
                let gap = 22.0 * self.view.zoom;
                let r = (2.0 * self.view.zoom).clamp(0.6, 2.0);
                let ox = self.view.pan.0.rem_euclid(gap);
                let oy = self.view.pan.1.rem_euclid(gap);
                let mut y = oy;
                while y < h {
                    let mut x = ox;
                    while x < w {
                        // Painter::circle 是描边圆；填充圆用 rounded(Rect, r, color)
                        pt.rounded(Rect::new(x - r, y - r, r * 2.0, r * 2.0), r, theme.border_strong.alpha(0.35));
                        x += gap;
                    }
                    y += gap;
                }
            }
            // --- 边：先算可见性（flow 外接矩形与边包围盒相交）再画 ---
            for edge in &p.edges {
                let Some((a, b)) = node_rects(p, &edge.source, &edge.target) else { continue };
                let (sh, th) = resolve_handles(edge, a, b);
                let s = handle_anchor(a, sh);
                let t = handle_anchor(b, th);
                let (c1, c2) = bezier_controls(s, sh, t, th, 0.25);
                // 选中/预览高亮：宽一点或用 accent
                let color = self.edge_color(theme, edge);
                let mut path = Path::new();
                path.move_to(s.0, s.1).cubic_to(c1.0, c1.1, c2.0, c2.1, t.0, t.1);
                let style = if edge.source == TABLE_ID {
                    // 输入表出发的边：虚线；phase 用时间推进（只在画布可见时 request_repaint）
                    StrokeStyle::new(1.5).cap(LineCap::Round).dash(&[6.0, 4.0], dash_phase)
                } else {
                    StrokeStyle::new(1.5).cap(LineCap::Round)
                };
                pt.stroke_path(&path, style, color);
                draw_arrow_head(pt, t, c2, color); // 闭合三角：Path 三点 + fill_path
            }
            // 手势中的临时图形也可以画在这里（见 4.3 也可放顶层）
            pt.opaque();
        });
    resp
}
```

- **贝塞尔控制点与 ReactFlow `getBezierPath` 一致**（curvature 0.25）：
  ```rust
  fn offset(d: f32, c: f32) -> f32 { if d >= 0.0 { 0.5 * d } else { c * 25.0 * (-d).sqrt() } }
  fn ctrl(side: Side, x1: f32, y1: f32, x2: f32, y2: f32, c: f32) -> (f32, f32) {
      match side {
          Side::Left   => (x1 - offset(x1 - x2, c), y1),
          Side::Right  => (x1 + offset(x2 - x1, c), y1),
          Side::Top    => (x1, y1 - offset(y1 - y2, c)),
          Side::Bottom => (x1, y1 + offset(y2 - y1, c)),
      }
  }
  // 边 c1 = ctrl(source_side, s..t)，c2 = ctrl(target_side, t..s)
  // 现版 TS 在 data 里写了 curvature: 0.5，但默认 edge 不读 data，实际视觉是 0.25 —— Rust 侧按 0.25 即可
  ```
- **文字/图标**：若要在边上画标签或快捷键提示，`pt.text(Font::ui(11.0), pos, text, color)`；图标 `pt.icon(IconName::…, rect, color)`。
- **箭头**：取 `c2 → t` 方向向量归一化，画 7.5×5 的闭合三角形 `fill_path`（`MarkerType.ArrowClosed` 等价）。

### 4.2 缩放子树：节点是真实控件

```rust
fn node_layer(&mut self, ui: &mut Ui<'_>, p: &PipelineData, actions: &mut Vec<NodeAction>) {
    ui.stack()
        .fill()
        .scale(self.view.zoom)
        .translate(self.view.pan.0, self.view.pan.1)
        .children(|ui| {
            for node in &p.nodes {
                let x = node.pos.0;
                let y = node.pos.1;
                match node.kind {
                    NodeKind::Step(ref step) => {
                        let (_, resp) = ui.container(
                                cpui::Style::column()
                                    .absolute().left(x).top(y).w(220.0)
                                    .rounded(8.0).bg_surface().bordered().shadow_sm()
                            )
                            .children_with_response(|ui| {
                                step_card(ui, step, node, self, actions); // 卡片内容见下
                            });
                        // 记录真实测量尺寸（flow 单位 = 窗口尺寸 / zoom）
                        let r = resp.rect();
                        let z = ui.subtree_scale();
                        self.note_measured(&node.id, (r.w / z, r.h / z));
                        // 点击 / 拖动 / 右键（见 §5）
                        if resp.pressed() { actions.push(NodeAction::Press(node.id.clone())); }
                        if resp.clicked() { actions.push(NodeAction::Click(node.id.clone())); }
                        if resp.hovered() { self.hovered_node = Some(node.id.clone()); }
                    }
                    NodeKind::Table(ref t) => {
                        table_node(ui, t, node, self, actions); // 520×260，自己用 ui.table / scroll
                    }
                }
            }
        });
}
```

要点：

- **卡片结构**：`ui.row()` 标题（执行态圆点 + `ui.text(alias)` + 原命令名徽标）、参数胶囊（`ui.flow()` 或 `ui.row()` 内 `ui.badge`/自绘小圆角）、错误块（`.bg(...)` + 红色文字）、右上 hover 操作条（参数/重命名/⋯ 三个小按钮，`.absolute().top(-30).right(0)`）。按钮 `/`、`⋯` 用 `ui.button`，重命名用 `ui.text_input(&mut edit_value)`（支持 IME，回车 `.submitted()`，Esc `ui.key_pressed_on(&input_resp, Key::Escape)`）。
- **hover 操作条**：CPUI 容器没有 CSS `group-hover`。两选一：
  1. 用上一帧的 `self.hovered_node` 控制 `opacity`（`ui.animate(("strip", id), if hovered {1.0} else {0.0})`）——1 帧延迟无感；
  2. 总是渲染但 `opacity` 0 + `pointer_events_none`，选中时显示。
- **卡片右键**：`onContextMenu` 现在只 `preventDefault`（右键留给连线/切割）；CPUI 卡片本身不做 `context_menu`，右键按压由 `advance_gesture` 根据 pointer 命中的节点处理或由卡片 `secondary_clicked()` 发起。
- **端口**：连线在卡片任意位置右键起手，目标与源侧均用几何判定（`pick_start_handle` / `node_at(flow)`），**不需要端口热区控件**；卡片 hover 时可在四边中点画 6px 小圆作为视觉提示（自绘在卡片容器内或底层 canvas 上均可）。
- **TableNode**：用 CPUI 原生 `ui.table` 或 `ui.scroll` + 行/列控件重建表头/预览行；列头双击编辑列名（内联 `ui.text_input`）、右键 `ui.context_menu(&header_resp)` 触发快速操作；分隔符徽标按钮 `ui.dropdown_menu`/dialog；**拖拽把手只放在表头/页脚**（原 `dragHandle: ".table-node-header, .table-node-footer"`），表体单元格里按下不进入 `PressNode`（交给选择/滚动/复制）。节点尺寸保持 520×260、卡片 500 宽。
- **弹出层锚定**：卡片里的 `⋯` 菜单用 `ui.dropdown_menu(&more_btn)`，Tooltip 用 `ui.tooltip(&btn, ...)`；CPUI 0.4 文档明确：缩放子树里的触发器，其弹出层锚在**未缩放窗口坐标**中的变换后位置。参数浮层用 `ui.popover(&card_resp)`（自动跟随缩放/平移）或 `ui.floating_panel(&mut panel_pos)`（可拖动标题栏；拖动量写回 `step.position`，等价原 `StepMoveApi`）。
- **测量与边的分辨率**：底层 canvas 在本帧节点布局前绘制，所以边几何用 `node.size`（初始用 `estimate_step_height`，之后用 `measured` 覆盖）。当 `measured` 与缓存差 > 0.5px 时更新并 `ui.request_repaint()` 补一帧；或直接用 `estimate_step_height` 作为唯一真相（与现版 `layout.ts` 一致，边端点本来就用估算高度），只在错误块/特殊字体导致实际高度偏差时用 measured 校正。

### 4.3 顶层画布：预览与临时图形

```rust
fn front_overlay(&mut self, ui: &mut Ui<'_>) -> Response {
    ui.canvas(Sizing::FILL, Sizing::FILL)
        .pointer_events_none()
        .paint(|pt| {
            match &self.gesture {
                Gesture::Connect { source, cursor_flow, .. } => {
                    let (s, side) = pick_start_handle(source, cursor_flow);
                    let (t, tside) = snap_to_target(cursor_flow).unwrap_or((*cursor_flow, opposite(side)));
                    let (c1, c2) = bezier_controls(s, side, t, tside, 0.25);
                    let mut path = Path::new();
                    path.move_to(s.0, s.1).cubic_to(c1.0, c1.1, c2.0, c2.1, t.0, t.1);
                    pt.stroke_path(&path, StrokeStyle::new(1.5).dash(&[5.0, 4.0], 0.0), pt.theme().accent);
                    // 两端小圆点：rounded(Rect, r, color)
                }
                Gesture::Marquee { start_flow, cur_flow, .. } => {
                    // flow 矩形 → 屏幕矩形，描边虚线 + 8% accent 填充
                }
                Gesture::Cut { points, .. } => {
                    // 把 freehand 点连成 polyline，描边粗一点 + 高亮穿过节点的需删除段
                }
                _ => {}
            }
        })
}
```

> 也可以把预览直接画在底层 canvas 上；只有「连线预览要盖在节点之上」时才需要顶层 canvas（现版 `ConnectionVisualization` 就是绝对定位覆盖层）。顶层 canvas 加 `pointer_events_none()`，不抢节点点击。

### 4.4 Chrome（画布内浮层）

- 左侧工具轨：`ui.column().absolute().left(8).top(...)` 或 `ui.overlay(Place::At(x, y))`，两个单选按钮（框选 / 平移）+ `⋯` 菜单（`ui.dropdown_menu`：整理画布 / 适应画布 / 重置缩放 / 锁定画布 / 显示点阵 / 手势图例）。**没有「交换鼠标键」按钮**。
- 缩放百分比：`ui.text(format!("{}%", (zoom*100.0).round()))`，画布菜单打开时显示。
- 多选托盘：`selected.len() >= 2 && gesture == Idle && !locked` 时，`ui.overlay(Place::At(...))` 或底部 absolute 容器：`N 步 · 复制 · 删除`，`ui.button` 文字按钮 + 键帽；动作 `DeleteSelected` / `CopySelected`。
- 循环拒绝提示：`ui.overlay(Place::At(cx - w/2, 16))` 一条 toast 样容器，2s 自动消失（`ui.animate`）。
- 手势图例：右下角一行小字，选中托盘出现时隐藏。

---

## 5. 交互状态机：每个手势怎么落到 CPUI 输入上

CPUI 的输入事实（`crates/cpui/src/input.rs`、`app/view.rs`）：

| 能力 | CPUI 字段 | 说明 |
|---|---|---|
| 左键按下 / 移动 / 松开 | `pressed` / `down` / `released`，`response.pressed()` / `released()` | 按住期间每帧有帧（`down` 为真） |
| 中键 | `middle_*` | **不使用**（拍板删除中键平移） |
| 右键 | `secondary`（**仅按下那一帧**） | 没有 `secondary_down` / `secondary_released` ← §8 必须补 |
| 指针 | `ui.pointer()`（窗口逻辑像素）、`response.hovered()`、`track_pointer()` | 画布需 `.track_pointer()` 才有逐帧指针移动 |
| 修饰键 | `input.shift`、`input.command`（macOS Cmd / 其它 Ctrl） | 没有 `alt` / `ctrl` 独立字段 |
| 滚轮 / 捏合 | `input.scroll`、`input.scroll_x`、`ui.pinch_on(&resp)` | |
| 键盘 | `ui.key_pressed(Key::…)`、`ui.shortcut_pressed(Shortcut::…)`、`response.keys(&[…])` + `key_pressed_on`、`Action`/`Keymap` | 只有「本帧按下」，无「按住键集合」 |
| 触摸拖动 | `ui.grab(&response)` | 避免拖动被识别为滚动 |

### 5.1 手势路由表

| 起手 | 条件 | 状态 | 移动 | 结束 |
|---|---|---|---|---|
| 空白左键按下 | 工具=平移 | `Pan` | `pan = start_pan + Δpointer` | 松开 → Idle |
| 空白左键按下 | 工具=框选 | `Marquee` | 更新 `cur_flow` | 松开：选与矩形相交（Partial）的节点；无 Shift 先清空；空白无移动 → 清空选择 |
| 节点左键按下 | 未锁定 | `PressNode` | 移动 > 3px：若非选中先单选；进入 `DragNodes`（记录所有选中节点原位）；`Δflow = Δpointer / zoom` 更新位置 | 松开：`DragNodes` 提交一次位置（写回 `step.position` / `inputPosition`，触发持久化）；`PressNode` 无移动 → 点击选择（Shift/Cmd 切换多选） |
| 节点右键按下 | 未锁定 | `Connect`（依赖 §8 补齐右键按住） | `pick_start_handle` 选源侧；若指针在另一节点矩形内 → 吸附到 `resolve_handles` 给出的目标侧并高亮 | 松开在合法目标上 → 去重 + 环检测 → 加边；否则取消；Esc 取消 |
| 空白右键按下 | 未锁定 | `Cut`（依赖 §8 补齐右键按住） | 累积 `points`（相邻点 > 3px）；实时求 `pending_nodes`/`pending_edges` | 松开：阶段一 200ms 边淡出，阶段二节点掉落 400ms，然后提交删除（`onStepsChange`/`onEdgesChange`）；Esc 取消 |
| 滚轮 / 捏合 | 画布 hover | — | `zoom_about(pointer, factor)` | — |
| 双击空白 | 任意 | — | `fit_view()` | — |

> 鼠标约定（拍板）：**左键 = 节点拖拽 / 空白拖动画布（平移工具）/ 框选（框选工具）**；**右键 = 节点上拖出连线、空白处拖出切割删除**。无中键、无按键交换。

### 5.2 键盘

优先用 CPUI **Action + Keymap**（`docs/zh-CN/guide.md` §动作和键位）声明一个 `CanvasAction` 枚举：

| 动作 | 默认键 | 行为 |
|---|---|---|
| `DeleteSelection` | Delete / Backspace | 删除选中步骤（锁定或正在删除动画时忽略） |
| `CopySelection` | `Mod+C` | 复制选中步骤 + 内部边到 `self.clipboard`（清空选择，对齐现版） |
| `PasteSelection` | `Mod+V` | 生成新 id（`step-{时间戳}-{随机}`），`position: None` 走打包器，重建内部边 |
| `Cancel` | Esc | 取消 Connect/Cut/Marquee，关闭菜单 |
| `FitView` | `Mod+0`（可选） | `fit_view()` |
| `TidyLayout` | 无 | 清空位置后重跑打包器（菜单/工具轨触发） |

注意：

- 有焦点的 `text_input`（重命名/搜索）会消费字符键和 `Mod+A/C/V`，CPUI 动作不会误触发；这正好替代现版 `isTyping` 判断。
- `ui.key_pressed_on(&canvas_resp, Key::Delete)` 只在画布拥有焦点时生效（点空白会把焦点给画布）。若希望全局 Delete 删除选中，用 `Action` 更稳。
- **不做 WASD / Space 平移**：CPUI `Input` 没有「当前按住的键」集合（只有本帧按键和 `shift`/`command`）；拍板后平移只由左侧工具轨「平移」+ 左键拖动承担，中键也已删除，因此**不需要**给 CPUI 补按键集合。

### 5.3 选择、循环检测与锁定

- 选择：`Selection { nodes: BTreeSet<NodeId>, edge: Option<EdgeId> }`。节点点击（无拖动）→ 无修饰键单选并同步 `selectedStepId`；`shift`/`command` → 切换多选。`table-node` 不参与多选/删除（对齐现版过滤）。
- 框选：矩形相交判定用 flow 坐标；`SelectionMode.Partial` = 只要与 marquee 有交集即选中。
- 连线合法：`source != target`、`source` 不能是 `table-node` 起手（现版 `clickedNode !== "table-node"`；但输入表可以作**目标**）、边已存在则忽略、`would_create_cycle(edges, source, target)` 时拒绝并弹「会形成循环」提示（现有 `cycleRejected`）。
- 锁定：`locked` 时禁用节点拖动、连线、切割、菜单、删除、复制粘贴（对齐现版菜单禁用与 `nodesDraggable` 语义）；仍允许左键平移、缩放、选中查看。
- **删除的偏好**：`swap_buttons`（鼠标交换）与中键平移不再存在；config 只留 `canvas_left_tool`（框选/平移）、`locked`、`dots`、`legend`。

---

## 6. 连线：几何与预览的精确复刻

1. **选边**：`resolve_handles` 已按两节点中心的主轴方向决定 `Right→Left` / `Left→Right` / `Bottom→Top` / `Top→Bottom`（`|dy| >= |dx|` 优先上下）。
2. **预览**：`pick_start_handle(source_rect, cursor_flow)`：光标在源节点矩形内 → 恒为 `Right`；否则按相对中心的 `dx/dy` 主导方向选侧。目标节点命中用**几何** `node_at(flow_cursor)`（不依赖控件 hover；与现版 `getNodeAtPosition` 等价），命中且不是源 → `resolve_handles` 给出最终两侧并吸附。
3. **路径**：用 §4.1 的控制点公式 + `Path::move_to().cubic_to()`；预览与最终边用同一函数，保证「预览 = 最终边」。
4. **创建**：写入 `savedEdges`（`PipelineEdge { id: "e-{source}-{target}", source, target }`）；现版无 label、无多边，保持。
5. **动画边**：输入表出发的边 `animated: true`。CPUI 版可选：
   - 虚线相位随时间推进（`dash(&[6,4], phase)`），仅当该边可见时每帧 `ui.request_repaint()`；注意这会让底层 canvas 持续重绘（CPU 渲染整块画布），可用 `ui.profile_frames(true)` 量一下 60fps 预算（CPUI 文档：800×600 整帧约 0.1ms，一般没问题）；
   - 或降级为静态虚线（不跑动画）——视觉差异小，省掉常驻重绘。

---

## 7. 切割工具与删除动画

> **对齐现版（2026-12-24 核对 `useCutTool.ts` / `cutGeometry.ts` / `CutVisualization.tsx` / `index.css:491-603`）**：现版切割**不是 freehand**，而是起手点到当前指针的两点直线；PoC 已按同一套语义实现并实测。

**几何**直接移植 `src/modules/pipeline/lib/cutGeometry.ts`（纯函数，配 Rust 单测）：

- `point_to_line_distance`、`lines_intersect`、`line_intersects_rect`
- `get_cut_intersection_points`：直线与节点矩形四边的交点 → 节点内 1px 红色接缝（`pendingSeam`）
- `generate_cut_clip_paths` / `calculate_fall_vector`：两片多边形与掉落向量（`dx=cutDx*0.3*120`、`dy=(0.7+cutDy*0.3)*200`、`rotation=clamp(atan2(cutDx,1)*90°, ±30°)`；partB 为 `(-dx*0.6, dy*1.2, -rotation)`）

**命中规则（`useCutTool.ts`）**：

- 边：用两端锚点之间的**直线**（不是贝塞尔曲线）与切割线做相交，或切割线任一端点到该线段距离 `< 20`（flow px）→ 待删边（红色 `3 4` 虚线、opacity 0.55）。
- 节点：跳过 `table-node`，跳过已被边命中的 `edgeTargets`（`edgeTargets.add(edge.target)`，只删边不删目标节点）；其余与矩形相交（4 条边相交或端点在内）→ 待删节点（卡片外 1px 红色 outline、offset 2px + 卡片内 1px 红色 seam，opacity 0.9）。

**视觉与节奏**：

- 刀身（`CutVisualization.tsx`）：直线锥形 katana——尾 1px → 头 9px 刀身（`ink` 62%）、52% 起 0.4→3.6px 内刃（`ink` 100%）、弧形刀尖（`TIP_LENGTH=18`、`TIP_BELLY_ALONG=6`、`TIP_BELLY_OFFSET=7.2`）；56px 扫光在 `SWEEP_MS=380` 内从尾扫到头一次。
- 松手：刀身 220ms 淡出（`isClosingCut`）；命中边 200ms 淡出（`strokeDasharray "10"`）后删除；命中节点在 740ms 时移除，期间两片多边形 `cut-part-fall` 0.7s `cubic-bezier(0.45,0,0.85,0.4)`（前 12% 保持，之后 translate + rotate + opacity→0）；松手 220ms 后清 cutPath/pending/seams。

**CPUI 版渲染**：

- 顶层 `pointer_events_none` canvas 画刀身 / 待删节点 outline+seam / 两片掉落多边形；底层 canvas 画边与待删边虚线；节点用 `.scale().translate()` 缩放子树里的真实控件。
- 松手后用 `CutAnim { started: Instant, … }` 计时，`ui.request_repaint()` 驱动每帧；200ms 删边、740ms 删节点并清理挂在节点上的边。
- **CPUI 0.4.3 限制造成的差异**：① 不能对真实控件子树做多边形裁剪/旋转，掉落的两片用 canvas 自绘卡片底色+1px 边框多边形（不含卡片文字/阴影；命中节点在掉落期间不再画真实卡片）；② `CursorIcon` 无隐藏变体，切刀时系统光标仍可见（现版 `.canvas-cutting { cursor: none }`），PoC 用 `Crosshair` 并在刀尖处收束；③ 现版 `generateCutClipPaths` 按相对 `p1` 的角度排序，水平/垂直居中切割会生成自交蝴蝶结（两片被裁成三角形）；PoC 改为按矩形中心角度排序，得到干净的两半（观感与预期一致）。

---

## 8. 必须补的 CPUI 能力（拍板保留右键拖拽后，这是唯一前置缺口）

### 8.1 右键按住状态（「右键拖拽连线」「右键拖拽切割删除」的前置）

**现状**（`cpui/crates/cpui/src/app/view.rs:1213-1224`，**0.4.3 仍未变**，见 §0.1）：`MouseButton::Right` 只处理 `ElementState::Pressed`，写入当帧的 `input.secondary`；没有 `Released` 分支；`Input` 没有 `secondary_down` / `secondary_released`。`Response::secondary_clicked()` 也只在按下帧为真。因此 CPUI 目前只能做「右键点一下弹菜单」，**做不了「右键按住拖拽」**。

拍板后右键连线（节点上）与右键切割删除（空白画布）都要保留，**不能**退化成端口左键或切割工具，所以这个扩展必须做（改 `cpui` 仓 + 发版/本地 patch 均可）：给 CPUI 补 2 个输入字段与平台分支：

```rust
// input.rs
/// Secondary button held.
pub secondary_down: bool,
/// Secondary button released.
pub secondary_released: bool,
```

```rust
// app/view.rs（当前 Right 只匹配 Pressed，补齐 Released）
WindowEvent::MouseInput { state, button: MouseButton::Right, .. } => {
    let input = &mut self.ctx.input;
    match state {
        ElementState::Pressed  => { input.secondary = true; input.secondary_down = true; }
        ElementState::Released => { input.secondary_released = true; input.secondary_down = false; }
    }
    input.touch = false;
    self.touched = true;
    self.redraw();
}
```

同时每帧结束重置新字段（与 `secondary` 同处 `input.rs:1031` 附近），并在 `App`/`Context` 中保持「按下瞬间的指针目标」无需改（画布自己用几何命中即可）。约 30–60 行 + 3 个事件测试（按下、移动、松开；触屏长按回归）。之后画布手势直接读：起手 `back_resp.secondary_clicked()` / 节点 `card_resp.secondary_clicked()`，进行中 `ui.input().secondary_down`，结束 `ui.input().secondary_released`。**注意**：右键按下时若同帧触发了 `ui.context_menu` 会打开菜单，画布不要对同一目标声明 `context_menu`；我们的菜单是自定义 overlay，不冲突（列头右键仍可用 `context_menu`，因为列头不参与连线/切割）。

**PoC 实测补齐（2026-12-24，验证时必须一起改）**：只加字段 + `Right` 的 `Released` 分支还不够——`context/pointer.rs::pointer_moved`（以及 `pointer_left`、`cancel_pointer`）、`context.rs` 的 `dragged`/`settle`、`app/view.rs::resizes_by_edges` 都要把 `input.secondary_down` 当作「按住」状态；否则右键在普通控件 / 空白上拖动时不会请求重绘，连线与切割预览会停在按下那一帧（松开时仍会生效，但看不到实时预览与吸附高亮）。另加单元测试 `a_secondary_button_drag_keeps_the_pointer_and_asks_for_frames`（`context::pointer::tests` 3 例全过）。

### 8.2 不需要的扩展

- **按键按住集合**：WASD / Space 平移已按拍板去掉，平移只靠左侧工具轨「平移」+ 左键拖动（中键也删了），不需要 `pressed_keys` / `key_down`。
- **鼠标交换**：`swap_buttons` 删除，配置与工具轨都不再有这一项；右键语义固定为「连线 / 切割删除」。
- **中键**：不使用 `middle_*`，避免和画布交互混淆。

---

## 9. 代码位置与阶段计划（如果决定迁移）

建议新目录（原生壳内，独立于 Tauri 版）：

```
src/flow/
├── mod.rs            // PipelineCanvas 入口
├── model.rs          // FlowView / FlowNode / Edge / Side / Gesture / Selection
├── view.rs           // to_screen/to_flow/zoom_about/fit/center_on（纯函数 + 单测）
├── geometry.rs       // 贝塞尔控制点、handle_anchor、resolve_handles、边/节点命中、marquee
├── cut.rs            // cutGeometry 移植（纯函数 + 单测）
├── layout.rs         // estimate_step_height、打包器、tidy
├── canvas.rs         // 三层声明、手势状态机、chrome
├── nodes/
│   ├── step_card.rs  // 步骤卡（真实控件）
│   └── table_node.rs // 输入表节点（ui.table/scroll + 列头菜单/重命名）
└── style.rs          // 画布 token → CPUI Color/Theme 映射
```

> **PoC 已落地并实测（2026-12-24）**：在 CPUI 仓库（不进 easy-csv 仓库）新增 `crates/cpui/examples/flow_canvas.rs`，运行 `cargo run --release -p cpui --example flow_canvas`。只保留 3 个操作：① 左键拖节点 / 拖空白平移 / 滚轮缩放 / 双击空白重置；② 右键在节点上拖到另一节点松开连线；③ 右键在空白处按住拉出直线刀身切割删除穿过的节点与边（Esc 取消）。实测通过：节点内真实 `button` 在 188% 缩放下可点击（文字按缩放后尺寸清晰渲染）、右键连线实时贝塞尔预览 + 目标节点吸附高亮、切刀直线刀身（1→9px + 弧形刀尖 + 56px 扫光）与节点 1px 红色 outline+seam、被切边红色 `3 4` 虚线（opacity .55）、松手后刀身 220ms 淡出 / 命中边 200ms 淡出 / 节点两片多边形 740ms 下落旋转后删除、双击重置视图。切刀与现版 React 的残余差异见 §7（掉落碎片无文字/阴影、系统光标无法隐藏）。CPUI 侧改动目前是工作区未提交修改（`crates/cpui/src/input.rs`、`app/view.rs`、`context.rs`、`context/pointer.rs`），dev 分支已快进到 0.4.3+#582；可直接作为上游 PR 的基础。

阶段（单人、熟悉 CPUI 的前提下约 **4–6 周**，对应设计 094 里画布 6–10 周的估计下沿）：

| 阶段 | 内容 | 验收 |
|---|---|---|
| S0（2–4 天） | **CPUI 补右键按住状态（§8.1，前置）** + 三层骨架 + 点阵 + 2 个静态节点 + 1 条贝塞尔边 + 滚轮缩放/工具轨左键平移/fit | 右键 down/up 测试通过；缩放后文字清晰、命中正确；缩放子树里按钮可点 |
| S1（1 周） | 步骤卡/表节点真实控件版、选中/左键拖动/多选/框选/删除/Copy-Paste、位置持久化、打包器 | 与现版画布布局一致；harness 能拖动并断言位置变化 |
| S2（1 周） | 右键连线（节点上）、吸附预览、去重/环检测、`⋯`/参数浮层/`floating_panel` 联动 | 预览与最终边重合；循环被拒并提示 |
| S3（1 周） | 右键切割删除（空白画布，含简化动画）、锁定/工具轨/点阵/图例/托盘、视口偏好落 config、聚焦高亮 | 切割几何单测全绿；锁定态不可改图 |
| S4（3–5 天） | `cpui-test`：几何单测 + Harness 指针交互 + 截图基线；100 节点性能测量 | 拖拽/平移 60fps 预算内；CI 可跑 |

---

## 10. 与现版 ReactFlow 的行为差异清单（需要拍板/知晓）

1. **右键拖拽（前置依赖）**：必须给 CPUI 补 `secondary_down/released`（§8.1）；补齐后右键连线与右键切割删除与现版一致。不补则这两项无法实现（拍板已排除端口左键/切割工具替代方案）。
2. **平移与鼠标约定**：去掉鼠标交换、中键与 Space/WASD；平移只靠左侧工具轨「平移」+ 左键拖动，框选只在「框选」工具下生效；节点左键拖动不受工具影响。
3. **切割掉落动画**：无 CSS `clip-path` + 旋转分片 → PoC 已用顶层 canvas 自绘两片多边形（卡片底色+边框，不含文字/阴影）实现下坠旋转；与现版有视觉降级，若必须保留真实卡片内容需等 CPUI 支持控件裁剪/快照。
4. **卡片入场动画 / hover 操作条**：用 `ui.animate` + 一帧 hover 状态，能做近似；无 CSS `group-hover` 的零延迟。
5. **主题**：现版画布大量使用 `--canvas-bg` / `--canvas-ink` / `--paper` / `--flow-line-color` 等 CSS 变量与暖色主题（含暗色两套、多套 accent）。CPUI 有自己的 `Theme`（light/dark），需要把画布 token 映射成 CPUI 主题/局部颜色常量；**不做这层映射，原生画布的观感会与现版不同**（这属于设计 094 里「设计系统重建」的一部分）。
6. **表节点**：现版是 DOM 表格 + 横向滚动 + 列宽测量 + 内联重命名 + 列头右键；CPUI 侧用 `ui.table`/`ui.scroll` 重建后，列宽/截断/对齐需按 `TableNode.tsx` 逐项对齐（数字列右对齐、空值短线、行号等）。
7. **右键菜单**：现版画布卡片右键不再弹菜单（等 ⋯ / Shift+F10），列头右键弹快速操作；CPUI 的 `context_menu` 是「在目标上按次键」，若保留右键连线则列头仍可用 `context_menu`（列头本身不参与连线），卡片不声明即可。
8. **工具提示与无障碍**：CPUI 原生 tooltip 比现版自绘更稳；画布节点用真实控件自动获得焦点/读屏（`aria_label` 可给自绘画布补充角色，如 `Role::Group` / 自定义名称）。
9. **多窗口/多标签**：画布状态按标签页实例保存；切换标签页重绘时 `Gesture` 需取消（避免拖动跨标签残留）。
10. **测试迁移**：现版画布相关 vitest 用例（`FlowPanel` 交互、`cutGeometry`、`layout` 等）需改写为 Rust 单测 + `cpui-test` Harness；几何纯函数可以 1:1 对照。

---

## 11. 结论

- ReactFlow 在 CPUI 里**不是**一个控件，而是三件事的组合：
  1. **视口**：`FlowView` + `.scale().translate()` 容器；
  2. **节点**：真实 CPUI 控件（这也是 CPUI 0.4 专门为节点编辑器提供缩放子树的原因）；
  3. **边/预览**：`ui.canvas` + `Path::cubic_to()`（控制点公式照抄 `getBezierPath`，预览=最终边）。
- 交互全部收敛到 `Gesture` 状态机 + 纯几何模块（命中/框选/贝塞尔/切割），可单测、可 `cpui-test` 驱动。
- 唯一的硬缺口在 CPUI 输入层：**右键按住拖拽**（`secondary_down` / `secondary_released`，~30–60 行扩展 + 测试），这是保留右键连线与右键切割删除的前置；按键按住集合不需要（WASD/Space 平移已砍），中键与鼠标交换已删除。
- 最终鼠标映射：**左键** = 节点拖拽 / 平移工具下拖动画布 / 框选工具下框选；**右键** = 节点上拖出连线、空白处拖出切割删除；滚轮/捏合缩放；双击空白 fitView。
- 视觉差异主要在切割分片动画与暖色主题映射；功能上可以做到与现版 0.8.9 画布对齐。

### 参考（CPUI 0.4 源码/文档，本机 `D:\init\Deaktop\workspace\rs\cpui`）

- 缩放子树：`docs/zh-CN/layout.md` §「缩放和平移子树」（`Container::scale` / `translate` / `ui.subtree_scale()`）
- 自绘：`docs/zh-CN/widgets.md` §3–§6、`docs/zh-CN/guide.md` §9 自定义绘制；`crates/cpui/src/ui/painter.rs`（`rect/rounded/line/circle/fill_path/stroke_path/fill_path_gradient/text/measure/icon/opaque`）
- 输入：`crates/cpui/src/input.rs`（`Input` / `CursorIcon` / `Pinch`）、`crates/cpui/src/app/view.rs:1190-1315`（鼠标/滚轮）、`:1437`（键盘）
- 弹出层：`crates/cpui/src/ui/popup.rs`（`popover` / `dropdown_menu` / `context_menu`）、`crates/cpui/src/ui/container.rs`（`overlay(Place::At…)`）、`crates/cpui/src/ui/floating_panel.rs`
- 测试：`docs/zh-CN/testing.md`（`Harness` / `press_at` / `move_to` / `release_at` / `assert_snapshot`）
- 现版画布：`src/modules/pipeline/FlowPanel.tsx`、`nodes/{PipelineStepNode,TableNode}.tsx`、`hooks/{useConnectGesture,useCutTool,usePipelineLayout,useStepClipboard,useStepFocus,useCanvasKeyboardPan}.ts`