#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use crossbeam_channel::{unbounded, Receiver, Sender};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RawEventKind {
    Press,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum RawSource {
    Keyboard,
    Mouse,
}

#[derive(Debug, Clone, Copy)]
struct RawInputEvent {
    kind: RawEventKind,
    source: RawSource,
    vk: u32,
    scan: u32,
    extended: bool,
    injected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct KeyId {
    source: RawSource,
    vk: u32,
    scan: u32,
    extended: bool,
    mode: InputMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
enum InputMode {
    Vk,
    Scan,
}

impl Default for InputMode {
    fn default() -> Self {
        Self::Vk
    }
}

#[derive(Debug, Clone, Deserialize)]
struct Config {
    #[serde(default)]
    input: InputConfig,
    #[serde(default)]
    window: WindowConfig,
    #[serde(default)]
    style: StyleConfig,
    #[serde(default)]
    vk_names: HashMap<String, String>,
    #[serde(default)]
    scan_names: HashMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
struct InputConfig {
    #[serde(default)]
    mode: InputMode,
    #[serde(default = "yes")]
    ignore_injected: bool,
    #[serde(default = "yes")]
    show_mouse_buttons: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct WindowConfig {
    #[serde(default)]
    x: Option<f32>,
    #[serde(default)]
    y: Option<f32>,
    #[serde(default = "default_width")]
    width: f32,
    #[serde(default = "default_height")]
    height: f32,
    #[serde(default = "yes")]
    always_on_top: bool,
    #[serde(default = "yes")]
    mouse_passthrough: bool,
    #[serde(default = "yes")]
    transparent: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct StyleConfig {
    #[serde(default = "default_key_height")]
    key_height: f32,
    #[serde(default = "default_corner_radius")]
    corner_radius: u8,
    #[serde(default = "default_font_size")]
    font_size: f32,
    #[serde(default = "default_vertical_gap")]
    vertical_gap: f32,
    #[serde(default = "default_horizontal_gap")]
    horizontal_gap: f32,
    #[serde(default = "default_text_margin_x")]
    text_margin_x: f32,
    #[serde(default = "default_right_padding")]
    right_padding: f32,
    #[serde(default = "default_bottom_padding")]
    bottom_padding: f32,
    #[serde(default = "default_stroke_width_history")]
    stroke_width_history: f32,
    #[serde(default = "default_stroke_width_holding")]
    stroke_width_holding: f32,
    #[serde(default = "default_max_history_rows")]
    max_history_rows: usize,
    #[serde(default = "default_solid_ms")]
    solid_ms: u64,
    #[serde(default = "default_fade_ms")]
    fade_ms: u64,

    #[serde(default = "default_history_fill")]
    history_fill: [u8; 4],
    #[serde(default = "default_history_border")]
    history_border: [u8; 4],
    #[serde(default = "default_history_text")]
    history_text: [u8; 4],
    #[serde(default = "default_holding_fill")]
    holding_fill: [u8; 4],
    #[serde(default = "default_holding_border")]
    holding_border: [u8; 4],
    #[serde(default = "default_holding_text")]
    holding_text: [u8; 4],
}

fn yes() -> bool { true }
fn default_width() -> f32 { 420.0 }
fn default_height() -> f32 { 720.0 }
fn default_key_height() -> f32 { 44.0 }
fn default_corner_radius() -> u8 { 12 }
fn default_font_size() -> f32 { 23.0 }
fn default_vertical_gap() -> f32 { 8.0 }
fn default_horizontal_gap() -> f32 { 8.0 }
fn default_text_margin_x() -> f32 { 15.0 }
fn default_right_padding() -> f32 { 18.0 }
fn default_bottom_padding() -> f32 { 18.0 }
fn default_stroke_width_history() -> f32 { 2.0 }
fn default_stroke_width_holding() -> f32 { 4.0 }
fn default_max_history_rows() -> usize { 18 }
fn default_solid_ms() -> u64 { 350 }
fn default_fade_ms() -> u64 { 1300 }
fn default_history_fill() -> [u8; 4] { [20, 22, 28, 150] }
fn default_history_border() -> [u8; 4] { [235, 235, 235, 120] }
fn default_history_text() -> [u8; 4] { [255, 255, 255, 220] }
fn default_holding_fill() -> [u8; 4] { [28, 30, 38, 210] }
fn default_holding_border() -> [u8; 4] { [255, 255, 255, 255] }
fn default_holding_text() -> [u8; 4] { [255, 255, 255, 255] }

impl Default for Config {
    fn default() -> Self {
        Self {
            input: InputConfig::default(),
            window: WindowConfig::default(),
            style: StyleConfig::default(),
            vk_names: HashMap::new(),
            scan_names: HashMap::new(),
        }
    }
}

impl Default for InputConfig {
    fn default() -> Self {
        Self { mode: InputMode::Vk, ignore_injected: true, show_mouse_buttons: true }
    }
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            width: default_width(),
            height: default_height(),
            always_on_top: true,
            mouse_passthrough: true,
            transparent: true,
        }
    }
}

impl Default for StyleConfig {
    fn default() -> Self {
        Self {
            key_height: default_key_height(),
            corner_radius: default_corner_radius(),
            font_size: default_font_size(),
            vertical_gap: default_vertical_gap(),
            horizontal_gap: default_horizontal_gap(),
            text_margin_x: default_text_margin_x(),
            right_padding: default_right_padding(),
            bottom_padding: default_bottom_padding(),
            stroke_width_history: default_stroke_width_history(),
            stroke_width_holding: default_stroke_width_holding(),
            max_history_rows: default_max_history_rows(),
            solid_ms: default_solid_ms(),
            fade_ms: default_fade_ms(),
            history_fill: default_history_fill(),
            history_border: default_history_border(),
            history_text: default_history_text(),
            holding_fill: default_holding_fill(),
            holding_border: default_holding_border(),
            holding_text: default_holding_text(),
        }
    }
}

impl Config {
    fn load() -> Self {
        let mut candidates = vec![PathBuf::from("keytrail.toml")];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.insert(0, dir.join("keytrail.toml"));
            }
        }
        for path in candidates {
            if let Ok(text) = fs::read_to_string(&path) {
                match toml::from_str::<Config>(&text) {
                    Ok(cfg) => return cfg,
                    Err(err) => eprintln!("Could not parse {}: {err}", path.display()),
                }
            }
        }
        Self::default()
    }
}

#[derive(Debug, Clone)]
struct ActiveKey {
    id: KeyId,
    label: String,
    press_order: u64,
    press_time: Instant,
}

#[derive(Debug, Clone)]
struct HistoryEvent {
    event_id: u64,
    row_id: u64,
    id: KeyId,
    label: String,
    press_order: u64,
    press_time: Instant,
    release_time: Instant,
}

#[derive(Debug, Clone)]
struct RowItem {
    id: KeyId,
    label: String,
    press_order: u64,
    width: f32,
    is_active_span: bool,
    history_event: Option<u64>,
}

#[derive(Debug, Clone)]
struct RectToPaint {
    rect: Rect,
    label_pos: Pos2,
    label: String,
    fill: Color32,
    border: Color32,
    text: Color32,
    stroke_width: f32,
}

struct KeyTrailApp {
    cfg: Config,
    rx: Receiver<RawInputEvent>,
    active: Vec<ActiveKey>,
    history: Vec<HistoryEvent>,
    next_order: u64,
    next_event_id: u64,
}

impl KeyTrailApp {
    fn new(rx: Receiver<RawInputEvent>, cfg: Config) -> Self {
        Self { cfg, rx, active: Vec::new(), history: Vec::new(), next_order: 1, next_event_id: 1 }
    }

    fn process_input(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            if self.cfg.input.ignore_injected && ev.injected {
                continue;
            }
            if ev.source == RawSource::Mouse && !self.cfg.input.show_mouse_buttons {
                continue;
            }

            let id = self.event_to_id(ev);
            match ev.kind {
                RawEventKind::Press => self.on_press(id),
                RawEventKind::Release => self.on_release(id),
            }
        }
    }

    fn event_to_id(&self, ev: RawInputEvent) -> KeyId {
        let vk = normalize_vk(ev.vk, ev.scan, ev.extended);
        KeyId { source: ev.source, vk, scan: ev.scan, extended: ev.extended, mode: self.cfg.input.mode }
    }

    fn label_for(&self, id: KeyId) -> String {
        if id.source == RawSource::Mouse {
            return lookup_code(&self.cfg.vk_names, id.vk).unwrap_or_else(|| default_mouse_label(id.vk));
        }

        match id.mode {
            InputMode::Vk => lookup_code(&self.cfg.vk_names, id.vk).unwrap_or_else(|| default_vk_label(id.vk)),
            InputMode::Scan => lookup_scan(&self.cfg.scan_names, id.scan, id.extended)
                .unwrap_or_else(|| format!("SC{:02X}{}", id.scan, if id.extended { "E" } else { "" })),
        }
    }

    fn on_press(&mut self, id: KeyId) {
        if self.active.iter().any(|k| k.id == id) {
            return; // Ignore key-repeat while held.
        }
        let label = self.label_for(id);
        self.active.push(ActiveKey { id, label, press_order: self.next_order, press_time: Instant::now() });
        self.next_order += 1;
    }

    fn on_release(&mut self, id: KeyId) {
        let Some(index) = self.active.iter().position(|k| k.id == id) else { return; };
        let active = self.active.remove(index);
        let now = Instant::now();

        // If this key has already been stretched into visible history, releasing it should not
        // push a fresh row. Instead, the bottom held part disappears and a ghost rectangle remains
        // on the newest overlapped row.
        let anchor = self.newest_overlapped_row_for(active.press_order, active.press_time, now);
        let row_id = anchor.unwrap_or_else(|| {
            let id = self.next_event_id;
            self.next_event_id += 1;
            id
        });

        let event_id = self.next_event_id;
        self.next_event_id += 1;
        self.history.push(HistoryEvent {
            event_id,
            row_id,
            id: active.id,
            label: active.label,
            press_order: active.press_order,
            press_time: active.press_time,
            release_time: now,
        });
    }

    fn newest_overlapped_row_for(&self, _press_order: u64, press_time: Instant, now: Instant) -> Option<u64> {
        let visible = self.visible_history(now);
        visible
            .iter()
            .filter(|h| h.release_time >= press_time)
            .max_by_key(|h| h.row_id)
            .map(|h| h.row_id)
    }

    fn visible_history(&self, now: Instant) -> Vec<&HistoryEvent> {
        let total = Duration::from_millis(self.cfg.style.solid_ms + self.cfg.style.fade_ms);
        self.history.iter().filter(|h| now.duration_since(h.release_time) < total).collect()
    }

    fn prune_history(&mut self, now: Instant) {
        let total = Duration::from_millis(self.cfg.style.solid_ms + self.cfg.style.fade_ms);
        self.history.retain(|h| now.duration_since(h.release_time) < total);

        let mut rows: Vec<u64> = self.history.iter().map(|h| h.row_id).collect();
        rows.sort_unstable();
        rows.dedup();
        if rows.len() > self.cfg.style.max_history_rows {
            let keep: HashSet<u64> = rows[rows.len() - self.cfg.style.max_history_rows..].iter().copied().collect();
            self.history.retain(|h| keep.contains(&h.row_id));
        }
    }

    fn alpha_for_history(&self, h: &HistoryEvent, now: Instant) -> f32 {
        let elapsed_ms = now.duration_since(h.release_time).as_millis() as u64;
        if elapsed_ms <= self.cfg.style.solid_ms {
            1.0
        } else {
            let fade_elapsed = elapsed_ms - self.cfg.style.solid_ms;
            let fade_ms = self.cfg.style.fade_ms.max(1);
            (1.0 - fade_elapsed as f32 / fade_ms as f32).clamp(0.0, 1.0)
        }
    }

    fn draw(&self, ui: &mut egui::Ui) {
        let now = Instant::now();
        let style = &self.cfg.style;
        let painter = ui.painter();
        let area = ui.max_rect();
        let bottom_y = area.bottom() - style.bottom_padding - style.key_height;
        let held_row_index: isize = -1;

        let visible = self.visible_history(now);
        let row_ids = self.visible_row_ids_newest_first(&visible);
        let row_index: HashMap<u64, usize> = row_ids.iter().enumerate().map(|(i, row_id)| (*row_id, i)).collect();

        let mut row_time: HashMap<u64, Instant> = HashMap::new();
        for h in &visible {
            row_time
                .entry(h.row_id)
                .and_modify(|t| {
                    if h.release_time < *t {
                        *t = h.release_time;
                    }
                })
                .or_insert(h.release_time);
        }

        let mut rows: BTreeMap<usize, Vec<RowItem>> = BTreeMap::new();
        for h in &visible {
            for (&row_id, &ri) in &row_index {
                let Some(&rt) = row_time.get(&row_id) else { continue; };

                // A history key appears on every visible row that happened while it was held.
                if rt >= h.press_time && rt <= h.release_time {
                    rows.entry(ri).or_default().push(RowItem {
                        id: h.id,
                        label: h.label.clone(),
                        press_order: h.press_order,
                        width: key_width(&h.label, style),
                        is_active_span: false,
                        history_event: Some(h.event_id),
                    });
                }
            }
        }

        // Active keys stretch into every visible row that happened while the key has been held.
        let mut active_top_row: HashMap<KeyId, Option<usize>> = HashMap::new();
        for active in &self.active {
            let mut top: Option<usize> = None;

            for (&row_id, &ri) in &row_index {
                let Some(&rt) = row_time.get(&row_id) else { continue; };

                if rt >= active.press_time {
                    top = Some(top.map_or(ri, |old| old.max(ri)));
                    rows.entry(ri).or_default().push(RowItem {
                        id: active.id,
                        label: active.label.clone(),
                        press_order: active.press_order,
                        width: key_width(&active.label, style),
                        is_active_span: true,
                        history_event: None,
                    });
                }
            }

            active_top_row.insert(active.id, top);
        }

        let mut bottom_items: Vec<RowItem> = self.active.iter().map(|k| RowItem {
            id: k.id,
            label: k.label.clone(),
            press_order: k.press_order,
            width: key_width(&k.label, style),
            is_active_span: true,
            history_event: None,
        }).collect();
        bottom_items.sort_by_key(|item| item.press_order);

        let right_edge = area.right() - style.right_padding;
        let bottom_positions = pack_row(&bottom_items, right_edge, style.horizontal_gap);

        let mut row_positions: HashMap<(usize, KeyId, Option<u64>), f32> = HashMap::new();
        let mut active_x: HashMap<KeyId, f32> = HashMap::new();

        for item in &bottom_items {
            if let Some(&x) = bottom_positions.get(&(item.id, item.history_event)) {
                active_x.entry(item.id).and_modify(|old| *old = old.min(x)).or_insert(x);
            }
        }

        for (ri, items) in &mut rows {
            items.sort_by_key(|item| item.press_order);
            items.dedup_by_key(|item| (item.id, item.history_event, item.is_active_span));
            let positions = pack_row(items, right_edge, style.horizontal_gap);
            for item in items {
                if let Some(&x) = positions.get(&(item.id, item.history_event)) {
                    row_positions.insert((*ri, item.id, item.history_event), x);
                    if item.is_active_span {
                        active_x.entry(item.id).and_modify(|old| *old = old.min(x)).or_insert(x);
                    }
                }
            }
        }

        let mut paint: Vec<RectToPaint> = Vec::new();

        // History rectangles are spans across all visible rows that occurred while the key was held.
        // As older rows fade out, the span becomes shorter from the top.
        // The key itself fades according to its own release time.
        for h in &visible {
            let mut spanned_rows: Vec<usize> = Vec::new();
            let mut x_candidates: Vec<f32> = Vec::new();

            for (&row_id, &ri) in &row_index {
                let Some(&rt) = row_time.get(&row_id) else { continue; };

                if rt >= h.press_time && rt <= h.release_time {
                    spanned_rows.push(ri);

                    if let Some(&x) = row_positions.get(&(ri, h.id, Some(h.event_id))) {
                        x_candidates.push(x);
                    }
                }
            }

            if spanned_rows.is_empty() {
                continue;
            }

            let top_ri = *spanned_rows.iter().max().unwrap();
            let bottom_ri = *spanned_rows.iter().min().unwrap();

            let w = key_width(&h.label, style);
            let x = x_candidates
                .into_iter()
                .reduce(f32::min)
                .unwrap_or(right_edge - w);

            let top_y = row_y(bottom_y, top_ri, style);
            let bottom = row_y(bottom_y, bottom_ri, style) + style.key_height;

            let alpha = self.alpha_for_history(h, now);
            let rect = Rect::from_min_max(egui::pos2(x, top_y), egui::pos2(x + w, bottom));

            let label_y = row_y(bottom_y, bottom_ri, style) + style.key_height / 2.0;

            paint.push(RectToPaint {
                rect,
                label_pos: egui::pos2(x + w / 2.0, label_y),
                label: h.label.clone(),
                fill: rgba_scaled(style.history_fill, alpha),
                border: rgba_scaled(style.history_border, alpha),
                text: rgba_scaled(style.history_text, alpha),
                stroke_width: style.stroke_width_history,
            });
        }

        // Active rectangles can be stretched from the bottom row up to the newest visible overlapped row.
        for active in &self.active {
            let w = key_width(&active.label, style);
            let x = active_x.get(&active.id).copied().unwrap_or(right_edge - w);
            let top_y = match active_top_row.get(&active.id).copied().flatten() {
                Some(top_ri) => row_y(bottom_y, top_ri, style),
                None => row_y_for_held(bottom_y, held_row_index, style),
            };
            let bottom = row_y_for_held(bottom_y, held_row_index, style) + style.key_height;
            let rect = Rect::from_min_max(egui::pos2(x, top_y), egui::pos2(x + w, bottom));
            let label_y = row_y_for_held(bottom_y, held_row_index, style) + style.key_height / 2.0;
            paint.push(RectToPaint {
                rect,
                label_pos: egui::pos2(x + w / 2.0, label_y),
                label: active.label.clone(),
                fill: rgba(style.holding_fill),
                border: rgba(style.holding_border),
                text: rgba(style.holding_text),
                stroke_width: style.stroke_width_holding,
            });
        }

        // Paint history first, then held/stretched keys so held keys have the hard border cue.
        paint.sort_by(|a, b| a.stroke_width.partial_cmp(&b.stroke_width).unwrap_or(std::cmp::Ordering::Equal));
        for p in paint {
            painter.rect_filled(p.rect, egui::CornerRadius::same(style.corner_radius), p.fill);
            painter.rect_stroke(p.rect, egui::CornerRadius::same(style.corner_radius), Stroke::new(p.stroke_width, p.border), StrokeKind::Outside);
            painter.text(p.label_pos, Align2::CENTER_CENTER, p.label, FontId::proportional(style.font_size), p.text);
        }
    }

    fn visible_row_ids_newest_first(&self, visible: &[&HistoryEvent]) -> Vec<u64> {
        let mut ids: Vec<u64> = visible.iter().map(|h| h.row_id).collect();
        ids.sort_unstable();
        ids.dedup();
        ids.reverse();
        if ids.len() > self.cfg.style.max_history_rows {
            ids.truncate(self.cfg.style.max_history_rows);
        }
        ids
    }
}

impl eframe::App for KeyTrailApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_input();
        self.prune_history(Instant::now());

        // Only animate while fade-out history exists.
        // Held-only keys are static; the hook will wake us on release.
        if !self.history.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(33)); // ~30 FPS fade animation
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !self.cfg.window.mouse_passthrough {
            let response = ui.interact(
                ui.max_rect(),
                ui.id().with("drag_overlay_window"),
                egui::Sense::click_and_drag(),
            );

            if response.drag_started_by(egui::PointerButton::Primary) {
                ui.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
        }

        self.draw(ui);
    }
}

fn pack_row(items: &[RowItem], right_edge: f32, gap: f32) -> HashMap<(KeyId, Option<u64>), f32> {
    let total_width: f32 = items.iter().map(|i| i.width).sum::<f32>() + gap * items.len().saturating_sub(1) as f32;
    let mut x = right_edge - total_width;
    let mut positions = HashMap::new();
    for item in items {
        positions.insert((item.id, item.history_event), x);
        x += item.width + gap;
    }
    positions
}

fn key_width(label: &str, style: &StyleConfig) -> f32 {
    let char_count = label.chars().count().max(1) as f32;
    let text_guess = char_count * style.font_size * 0.62;
    (text_guess + style.text_margin_x * 2.0).max(style.key_height)
}

fn row_y(bottom_y: f32, row_index_from_bottom: usize, style: &StyleConfig) -> f32 {
    bottom_y - (row_index_from_bottom as f32 + 1.0) * (style.key_height + style.vertical_gap)
}

fn row_y_for_held(bottom_y: f32, _held_row_index: isize, _style: &StyleConfig) -> f32 {
    bottom_y
}

fn rgba(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

fn rgba_scaled(c: [u8; 4], alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], ((c[3] as f32) * alpha).round().clamp(0.0, 255.0) as u8)
}

fn lookup_code(map: &HashMap<String, String>, code: u32) -> Option<String> {
    let keys = [format!("0x{:02X}", code), format!("0x{:X}", code), code.to_string()];
    keys.iter().find_map(|k| map.get(k).cloned())
}

fn lookup_scan(map: &HashMap<String, String>, scan: u32, extended: bool) -> Option<String> {
    let keys = [
        format!("0x{:02X}{}", scan, if extended { "E" } else { "" }),
        format!("0x{:02X}", scan),
        format!("0x{:X}", scan),
        scan.to_string(),
    ];
    keys.iter().find_map(|k| map.get(k).cloned())
}

fn normalize_vk(vk: u32, scan: u32, extended: bool) -> u32 {
    match vk {
        0x10 => match scan { 0x36 => 0xA1, _ => 0xA0 }, // Shift -> L/R Shift
        0x11 => if extended { 0xA3 } else { 0xA2 },    // Ctrl -> L/R Ctrl
        0x12 => if extended { 0xA5 } else { 0xA4 },    // Alt -> L/R Alt
        _ => vk,
    }
}

fn default_mouse_label(vk: u32) -> String {
    match vk {
        0x01 => "LMB".into(),
        0x02 => "RMB".into(),
        0x04 => "MMB".into(),
        0x05 => "M4".into(),
        0x06 => "M5".into(),
        _ => format!("M{vk:02X}"),
    }
}

fn default_vk_label(vk: u32) -> String {
    match vk {
        0x08 => "⌫".into(),
        0x09 => "⇥".into(),
        0x0D => "↵".into(),
        0x10 => "⇧".into(),
        0x11 => "Ctrl".into(),
        0x12 => "Alt".into(),
        0x13 => "Pause".into(),
        0x14 => "Caps".into(),
        0x1B => "Esc".into(),
        0x20 => "␠".into(),
        0x21 => "PgUp".into(),
        0x22 => "PgDn".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x25 => "←".into(),
        0x26 => "↑".into(),
        0x27 => "→".into(),
        0x28 => "↓".into(),
        0x2D => "Ins".into(),
        0x2E => "Del".into(),
        0x5B => "WinL".into(),
        0x5C => "WinR".into(),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x6A => "Num*".into(),
        0x6B => "Num+".into(),
        0x6D => "Num-".into(),
        0x6E => "Num.".into(),
        0x6F => "Num/".into(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0xA0 => "⇧L".into(),
        0xA1 => "⇧R".into(),
        0xA2 => "CtrlL".into(),
        0xA3 => "CtrlR".into(),
        0xA4 => "AltL".into(),
        0xA5 => "AltR".into(),
        0xBA => ";".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xC0 => "`".into(),
        0xDB => "[".into(),
        0xDC => "\\".into(),
        0xDD => "]".into(),
        0xDE => "'".into(),
        0xE2 => "\\".into(),
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk).unwrap_or('?').to_string(),
        _ => format!("VK{:02X}", vk),
    }
}

fn install_transparent_visuals(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();

    visuals.window_fill = Color32::TRANSPARENT;
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.extreme_bg_color = Color32::TRANSPARENT;
    visuals.faint_bg_color = Color32::TRANSPARENT;

    ctx.set_visuals(visuals);
}

fn install_symbol_font(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\seguisym.ttf") {
        fonts.font_data.insert(
            "segoe_ui_symbol".to_owned(),
            egui::FontData::from_owned(bytes).into(),
        );

        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe_ui_symbol".to_owned());

        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .insert(0, "segoe_ui_symbol".to_owned());
    }

    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result<()> {
    let cfg = Config::load();
    let (tx, rx) = unbounded::<RawInputEvent>();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("KeyTrail Overlay")
        .with_inner_size(Vec2::new(cfg.window.width, cfg.window.height))
        .with_decorations(false)
        .with_resizable(true)
        .with_taskbar(true)
        .with_has_shadow(false);

    if let (Some(x), Some(y)) = (cfg.window.x, cfg.window.y) {
        viewport = viewport.with_position(Pos2::new(x, y));
    }

    if cfg.window.transparent {
        viewport = viewport.with_transparent(true);
    }
    if cfg.window.always_on_top {
        viewport = viewport.with_always_on_top();
    }
    if cfg.window.mouse_passthrough {
        viewport = viewport.with_mouse_passthrough(true);
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        ..Default::default()
    };

    eframe::run_native(
        "KeyTrail Overlay",
        options,
        Box::new(move |cc| {
            install_transparent_visuals(&cc.egui_ctx);
            install_symbol_font(&cc.egui_ctx);

            input::start_input_thread(tx, cc.egui_ctx.clone());

            Ok(Box::new(KeyTrailApp::new(rx, cfg)))
        }),
    )
}

#[cfg(windows)]
mod input {
    use super::{RawEventKind, RawInputEvent, RawSource, Sender};
    use once_cell::sync::OnceCell;
    use eframe::egui;
    use std::ptr::null_mut;
    use std::thread;
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    static SENDER: OnceCell<Sender<RawInputEvent>> = OnceCell::new();
    static EGUI_CTX: OnceCell<egui::Context> = OnceCell::new();

    pub fn start_input_thread(tx: Sender<RawInputEvent>, egui_ctx: egui::Context) {
        let _ = SENDER.set(tx);
        let _ = EGUI_CTX.set(egui_ctx);

        thread::spawn(|| unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let keyboard_hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), module, 0);
            let mouse_hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), module, 0);

            if keyboard_hook.is_null() || mouse_hook.is_null() {
                eprintln!("Failed to install keyboard or mouse hook");
                return;
            }

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            UnhookWindowsHookEx(keyboard_hook);
            UnhookWindowsHookEx(mouse_hook);
        });
    }

    unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 {
            let kb = *(lparam as *const KBDLLHOOKSTRUCT);
            let kind = match wparam as u32 {
                WM_KEYDOWN | WM_SYSKEYDOWN => Some(RawEventKind::Press),
                WM_KEYUP | WM_SYSKEYUP => Some(RawEventKind::Release),
                _ => None,
            };
            if let Some(kind) = kind {
                let injected = (kb.flags & LLKHF_INJECTED) != 0;
                let extended = (kb.flags & LLKHF_EXTENDED) != 0;
                send(RawInputEvent { kind, source: RawSource::Keyboard, vk: kb.vkCode, scan: kb.scanCode, extended, injected });
            }
        }
        CallNextHookEx(null_mut(), code, wparam, lparam)
    }

    unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 {
            let ms = *(lparam as *const MSLLHOOKSTRUCT);
            let mapped = match wparam as u32 {
                WM_LBUTTONDOWN => Some((RawEventKind::Press, 0x01)),
                WM_LBUTTONUP => Some((RawEventKind::Release, 0x01)),
                WM_RBUTTONDOWN => Some((RawEventKind::Press, 0x02)),
                WM_RBUTTONUP => Some((RawEventKind::Release, 0x02)),
                WM_MBUTTONDOWN => Some((RawEventKind::Press, 0x04)),
                WM_MBUTTONUP => Some((RawEventKind::Release, 0x04)),
                WM_XBUTTONDOWN => Some((RawEventKind::Press, xbutton_vk(ms.mouseData))),
                WM_XBUTTONUP => Some((RawEventKind::Release, xbutton_vk(ms.mouseData))),
                _ => None,
            };
            if let Some((kind, vk)) = mapped {
                let injected = (ms.flags & LLMHF_INJECTED) != 0;
                send(RawInputEvent { kind, source: RawSource::Mouse, vk, scan: vk, extended: false, injected });
            }
        }
        CallNextHookEx(null_mut(), code, wparam, lparam)
    }

    fn send(ev: RawInputEvent) {
        if let Some(tx) = SENDER.get() {
            let _ = tx.send(ev);
        }

        if let Some(ctx) = EGUI_CTX.get() {
            ctx.request_repaint();
        }
    }

    fn xbutton_vk(mouse_data: u32) -> u32 {
        let hi = ((mouse_data >> 16) & 0xFFFF) as u16;
        match hi {
            XBUTTON1 => 0x05,
            XBUTTON2 => 0x06,
            _ => 0x00,
        }
    }
}

#[cfg(not(windows))]
mod input {
    use super::{RawInputEvent, Sender};

    pub fn start_input_thread(_tx: Sender<RawInputEvent>, _egui_ctx: eframe::egui::Context) {
        eprintln!("This minimal build currently installs global hooks only on Windows.");
    }
}
