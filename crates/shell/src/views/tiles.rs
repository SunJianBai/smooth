//! Smooth's tile style for the Windows 10 style Start menu: a rail of places at the far left, the list of all apps beside
//! it, and on the right a wall of boxes: six small cells across, 65 units apart, a large tile taking two by two, boxes of
//! tabs with coloured chips above them, and every tile showing only its icon.
use crate::state::*;
use crate::ui::*;
use smooth_core::applist::{self, Row};
use smooth_core::color::{rgb, Color};
use smooth_core::config::StartAt;
use smooth_core::i18n::tr;
use smooth_core::start::{self, Groups, Pin, Slot, Target, Tile, TileGroup};
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
/// The rail of places at the far left: centred at x = 27.
const RAIL_CX: f32 = 27.0;
/// The app list starts at x = 52, 336 wide; its contents line up at x = 65 and 106.
const LIST_X: f32 = 52.0;
const LIST_W: f32 = 336.0;
/// The wall of boxes starts at x = 401, measured from the left edge of the menu.
const WALL_X: f32 = 401.0;
const RIGHT_MARGIN: f32 = 22.0;
/// A small tile is 60 units; cells step 65; a large tile is 125, two by two.
pub const CELL: f32 = 60.0;
pub const CELL_STEP: f32 = 65.0;
const CELL_GAP: f32 = 5.0;
/// A box is 7 units wider than its six-cell grid; its tiles are inset 4 from the left and 3 from the top.
const SLOT_PAD: f32 = 7.0;
const INNER_X: f32 = 4.0;
const INNER_Y: f32 = 3.0;
const TILE_R: f32 = 14.0;
const BED_R: f32 = 20.0;
const COL_GAP: f32 = 14.0;
/// Above the grid: the title of a group or the row of tab chips.
const GROUP_HEAD: f32 = 59.0;
const GROUP_TAIL: f32 = 8.0;
const TAB_H: f32 = 31.0;
const TAB_TOP: f32 = 20.0;
const TAB_GAP: f32 = 5.0;
/// The list rows, headings and letter rows are all 45 high.
const ROW_H: f32 = 45.0;
const HEAD_H: f32 = 45.0;
const LETTER_H: f32 = 45.0;
/// How many apps the menu suggests, and how many it counts as just installed.
const SUGGEST: usize = 6;
const FRESH: usize = 5;
/// The default height of the Windows 10 style tile menu.
const DEFAULT_H: f32 = 882.0;
/// The lowest the boxes go while there is anything in them.
const LEAST: f32 = 320.0;

pub fn cols(st: &State) -> usize {
    st.cfg.tiles.cols.clamp(6, 16)
}
fn grid_w(c: usize) -> f32 {
    c as f32 * CELL + (c - 1) as f32 * CELL_GAP
}
fn slot_w(c: usize) -> f32 {
    grid_w(c) + SLOT_PAD
}
fn rows_h(rows: usize) -> f32 {
    rows.max(1) as f32 * CELL_STEP
}
fn cell_rect(s: &Slot) -> Rect {
    rect(
        s.col as f32 * CELL_STEP,
        s.row as f32 * CELL_STEP,
        s.w as f32 * CELL_STEP - CELL_GAP,
        s.h as f32 * CELL_STEP - CELL_GAP,
    )
}

/// Colours are stored as 0xAABBGGRR: low byte red, then green, then blue, high byte alpha.
fn unpack_color(v: u32) -> (Color, f32) {
    let r = v & 0xff;
    let g = (v >> 8) & 0xff;
    let b = (v >> 16) & 0xff;
    let a = ((v >> 24) & 0xff) as f32 / 255.0;
    (rgb((r << 16) | (g << 8) | b), a)
}

/// One box of the wall: a single group, or the groups that share it as tabs.
struct Bed<'a> {
    bed: Option<u32>,
    col: Option<u8>,
    tabs: Vec<&'a TileGroup>,
}

impl<'a> Bed<'a> {
    fn active(&self) -> &'a TileGroup {
        self.tabs.iter().find(|g| g.open).copied().unwrap_or(self.tabs[0])
    }
    /// The colour and strength of the container of the active group, stored per group.
    fn tint(&self) -> Option<(Color, f32)> {
        let (col, a) = unpack_color(self.active().color?);
        // Palette colours are opaque; the appearance transparency is stored in the alpha byte.
        Some((col, if a <= 0.001 { 0.4 } else { a }))
    }
    fn cols(&self) -> usize {
        self.active().cols()
    }
    fn rows(&self, c: usize) -> usize {
        let active = self.active();
        let c = c.min(active.cols()).max(6);
        let needed = start::group_slots(active, c).1.max(1);
        active.rows.map_or(needed, |n| usize::from(n).max(1))
    }
    fn height(&self, c: usize) -> f32 {
        GROUP_HEAD + rows_h(self.rows(c)) + GROUP_TAIL
    }
}

/// The boxes in the order they stand, the tabs of one box kept together.
fn beds(groups: &Groups) -> Vec<Bed<'_>> {
    let mut out: Vec<Bed> = vec![];
    for g in &groups.list {
        if let Some(b) = g.bed {
            if let Some(found) = out.iter_mut().find(|x| x.bed == Some(b)) {
                found.tabs.push(g);
                continue;
            }
            out.push(Bed { bed: Some(b), col: g.col, tabs: vec![g] });
        } else {
            out.push(Bed { bed: None, col: g.col, tabs: vec![g] });
        }
    }
    out
}

fn col_count(beds: &[Bed]) -> usize {
    let most = beds.iter().filter_map(|b| b.col).map(|c| c as usize + 1).max().unwrap_or(0);
    most.max(2).min(3)
}

/// Which box stands in which column, in the order of each column. A box without a column of its own goes to the
/// shortest column, the way a new one is put down where there is room.
fn layout(beds: &[Bed], c: usize) -> (usize, Vec<Vec<usize>>, Vec<f32>) {
    let n = col_count(beds);
    fn bed_h(b: &Bed, c: usize) -> f32 {
        b.height(b.cols().min(c).max(6))
    }
    let mut cols: Vec<Vec<usize>> = vec![vec![]; n];
    let mut heights = vec![0.0f32; n];
    let mut loose = vec![];
    for (i, b) in beds.iter().enumerate() {
        match b.col {
            Some(col) if (col as usize) < n => {
                cols[col as usize].push(i);
                heights[col as usize] += bed_h(b, c);
            }
            _ => loose.push(i),
        }
    }
    for i in loose {
        let k = (0..n).min_by(|a, b| heights[*a].total_cmp(&heights[*b])).unwrap_or(0);
        cols[k].push(i);
        heights[k] += bed_h(&beds[i], c);
    }
    (n, cols, heights)
}

fn wall_w(n: usize, c: usize) -> f32 {
    n as f32 * slot_w(c) + (n - 1) as f32 * COL_GAP
}

// ── The list of apps on the left ────────────────────────────────────────────────────────────────────────────────

fn listed(st: &State) -> Vec<&smooth_platform::apps::App> {
    let key = (st.apps.len(), st.cfg.search.hidden.len());
    if let Some((n, h, idx)) = st.listed_cache.borrow().as_ref() {
        if (*n, *h) == key {
            return idx.iter().filter_map(|&i| st.apps.get(i)).collect();
        }
    }
    let mut idx: Vec<usize> = (0..st.apps.len()).filter(|&i| !st.cfg.search.hidden.contains(&st.apps[i].id)).collect();
    idx.sort_by_cached_key(|&i| st.app_name(&st.apps[i].id).to_lowercase());
    let out = idx.iter().filter_map(|&i| st.apps.get(i)).collect();
    *st.listed_cache.borrow_mut() = Some((key.0, key.1, idx));
    out
}

/// What the left column shows from top to bottom: headings for the apps that are suggested or just installed, then the
/// apps in the order of their names, with folders and their letters.
enum Entry {
    Head(&'static str),
    App(usize),
    Recent(usize),
    Row(Row),
}

struct Listing<'a> {
    all: Vec<&'a smooth_platform::apps::App>,
    entries: Vec<Entry>,
}

fn pick(all: &[&smooth_platform::apps::App], ids: &[String], most: usize) -> Vec<usize> {
    let mut out: Vec<usize> = vec![];
    for id in ids {
        if let Some(i) = all.iter().position(|a| a.id == *id) {
            if !out.contains(&i) {
                out.push(i);
                if out.len() >= most {
                    break;
                }
            }
        }
    }
    out
}

fn listing(st: &State) -> Listing<'_> {
    let all = listed(st);
    let mut entries: Vec<Entry> = vec![];
    if st.cfg.tiles.show_suggested {
        let mut pop = pick(&all, &st.cfg.tiles.popular, SUGGEST);
        if pop.is_empty() {
            // Until something was launched, what the user keeps on the bar says which apps matter.
            pop = pick(&all, st.pins(), SUGGEST);
        }
        if !pop.is_empty() {
            entries.push(Entry::Head(tr("Suggested")));
            entries.extend(pop.into_iter().map(Entry::App));
        }
    }
    if st.cfg.tiles.show_recent_installed {
        let fresh = pick(&all, &st.cfg.tiles.recent, FRESH);
        if !fresh.is_empty() {
            entries.push(Entry::Head(tr("Recently installed")));
            entries.extend(fresh.into_iter().map(Entry::App));
        }
    }
    if st.cfg.tiles.show_recent_docs {
        let docs: Vec<usize> = st
            .recent
            .iter()
            .enumerate()
            .filter(|(_, (_, p))| {
                !p.is_empty() && (!st.cfg.tiles.hide_recent_folders || !std::path::Path::new(p).is_dir())
            })
            .take(SUGGEST)
            .map(|(i, _)| i)
            .collect();
        if !docs.is_empty() {
            entries.push(Entry::Head(tr("Recent documents")));
            entries.extend(docs.into_iter().map(Entry::Recent));
        }
    }
    let names: Vec<(String, String)> = all
        .iter()
        .map(|a| (st.app_name(&a.id), if st.cfg.tiles.hide_folders_in_all_apps { String::new() } else { a.folder.clone() }))
        .collect();
    let apps: Vec<(&str, &str)> = names.iter().map(|(n, f)| (n.as_str(), f.as_str())).collect();
    for row in applist::rows_with(&apps, &st.open_folders, &smooth_platform::apps::initial) {
        entries.push(Entry::Row(row));
    }
    let hidden: Vec<usize> = st.apps.iter().enumerate().filter(|(_, a)| st.cfg.search.hidden.contains(&a.id)).map(|(i, _)| i).collect();
    if st.cfg.tiles.show_hidden_items && !hidden.is_empty() {
        entries.push(Entry::Head(tr("Show hidden items list")));
        entries.extend(hidden.into_iter().map(Entry::App));
    }
    Listing { all, entries }
}

fn entry_h(e: &Entry) -> f32 {
    match e {
        Entry::Head(_) => HEAD_H,
        Entry::App(_) | Entry::Recent(_) => ROW_H,
        Entry::Row(Row::Letter(_)) => LETTER_H,
        Entry::Row(_) => ROW_H,
    }
}

fn list_h(st: &State) -> f32 {
    listing(st).entries.iter().map(entry_h).sum()
}

fn app_row(ui: &mut Ui, r: Rect, app: &smooth_platform::apps::App) {
    let (st, c) = (ui.st, ui.c);
    let name = st.app_name(&app.id);
    let s = ui.spot(r, &name, 12.0, Act::Launch(app.id.clone()));
    s.alt = Act::Open(What::Menu(Menu::StartApp(app.id.clone())));
    if st.tiles() {
        // The app can be held and dropped on the wall of tiles.
        s.tile = Some(Tile::App(app.id.clone()));
    }
    let big = st.cfg.tiles.large_icons_in_list;
    let pic = rect(r.x + 13.0, r.cy() - if big { 20.0 } else { 16.0 }, if big { 40.0 } else { 32.0 }, if big { 40.0 } else { 32.0 });
    ui.picture(&IconRef::App(app.id.clone()), pic);
    let tx = if big { 62.0 } else { 54.0 };
    ui.text(&name, rect(r.x + tx, r.y, r.w - tx - 10.0, r.h), if big { 16.0 } else { 15.0 }, 400, c.text);
}

/// The app list: suggested and recently installed apps above all apps, which are always shown here. It begins at the
/// top edge of the menu; there is no permanent search field in this style, typing turns the menu into search.
fn list_view(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let bg = ui.spot(a, "", 0.0, Act::None);
    bg.glow = None;
    bg.alt = Act::Open(What::Menu(Menu::AppListSettings));
    let l = listing(st);
    for e in l.entries {
        match e {
            Entry::Head(title) => {
                let r = a.cut_top(HEAD_H);
                ui.text(title, rect(r.x + 13.0, r.y, r.w - 26.0, r.h), 13.0, 600, c.text.alpha(0.96));
            }
            Entry::App(i) => {
                let r = a.cut_top(ROW_H).inset(0.0, 1.0);
                app_row(ui, r, l.all[i]);
            }
            Entry::Recent(i) => {
                let r = a.cut_top(ROW_H).inset(0.0, 1.0);
                if let Some((title, path)) = st.recent.get(i) {
                    let s = ui.spot(r, title, 12.0, Act::Url(path.clone()));
                    s.alt = Act::Open(What::Menu(Menu::File(path.clone())));
                    let pic = rect(r.x + 13.0, r.cy() - 16.0, 32.0, 32.0);
                    ui.picture(&IconRef::File(path.clone()), pic);
                    ui.text(title, rect(r.x + 54.0, r.y, r.w - 64.0, r.h), 15.0, 400, c.text);
                }
            }
            Entry::Row(Row::Letter(letter)) => {
                let r = a.cut_top(LETTER_H);
                ui.text(&letter.to_string(), rect(r.x + 13.0, r.y, 60.0, r.h), 14.0, 600, c.text.alpha(0.95));
            }
            Entry::Row(Row::Folder { name, open, .. }) => {
                let r = a.cut_top(ROW_H).inset(0.0, 1.0);
                let s = ui.spot(r, &name, 12.0, Act::AppFolder(name.clone()));
                s.alt = Act::Open(What::Menu(Menu::AppListSettings));
                s.tip = Some(name.clone());
                let pic = rect(r.x + 13.0, r.cy() - 16.0, 32.0, 32.0);
                ui.p.icon(g::FOLDER, pic, 24.0, c.accent);
                ui.p.icon(if open { g::UP } else { g::DOWN }, rect(r.right() - 36.0, r.y, 24.0, r.h), 11.0, c.dim);
                ui.text(&name, rect(r.x + 54.0, r.y, r.w - 96.0, r.h), 15.0, 600, c.text);
            }
            Entry::Row(Row::App { at, inside }) => {
                let r = a.cut_top(ROW_H).inset(0.0, 1.0);
                let by = if inside { 28.0 } else { 0.0 };
                let r = rect(r.x + by, r.y, r.w - by, r.h);
                app_row(ui, r, l.all[at]);
            }
        }
    }
}

// ── The rail of places on the far left ─────────────────────────────────────────────────────────────────────────

fn run_dialog() -> Act {
    Act::Url("explorer.exe shell:::{2559a1f3-21d7-11d4-bdaf-00c04f60b9f0}".into())
}

/// A path or `shell:` name for places that Windows itself can describe to its context menu.
fn rail_shell_target(id: &str) -> Option<&'static str> {
    Some(match id {
        "documents" => "shell:Personal",
        "downloads" => "shell:Downloads",
        "pictures" => "shell:My Pictures",
        "music" => "shell:My Music",
        "this_pc" | "explorer" => "shell:MyComputerFolder",
        "control" => "shell:ControlPanelFolder",
        "command" => "C:\\Windows\\System32\\cmd.exe",
        "terminal" => "C:\\Windows\\System32\\wt.exe",
        _ => return None,
    })
}

pub(super) fn rail_place(st: &State, id: &str) -> (char, String, Act) {
    match id {
        "documents" => (g::FILE, tr("Documents").into(), Act::Url("shell:Personal".into())),
        "downloads" => (g::DOWNLOAD, tr("Downloads").into(), Act::Url("shell:Downloads".into())),
        "pictures" => (g::PICTURE, tr("Pictures").into(), Act::Url("shell:My Pictures".into())),
        "command" => ('\u{E756}', tr("Command prompt").into(), Act::Jump("cmd.exe".into(), String::new())),
        "control" => (g::SLIDERS, tr("Control Panel").into(), Act::Url("control.exe".into())),
        "settings" => (g::SETTINGS, tr("Settings").into(), Act::Url("ms-settings:".into())),
        "run" => (g::BOLT, tr("Run").into(), run_dialog()),
        "all_apps" => (g::APPS, tr("All apps").into(), Act::TileApps(!st.tile_apps)),
        "this_pc" => (g::SCREEN, tr("This PC").into(), Act::Url("shell:MyComputerFolder".into())),
        "music" => (g::GLOBE, tr("Music").into(), Act::Url("shell:My Music".into())),
        "terminal" => ('\u{E756}', tr("Terminal").into(), Act::Jump("wt.exe".into(), String::new())),
        "windows_update" => (g::REFRESH, tr("Windows Update").into(), Act::Url("ms-settings:windowsupdate".into())),
        "explorer" => (g::FOLDER, tr("File Explorer").into(), Act::Url("explorer.exe".into())),
        _ => (g::APPS, id.to_string(), Act::None),
    }
}

/// The narrow column: the user avatar above the places, the power button at the bottom, stacked bottom-up at 57.
fn rail(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let bottom = a.bottom();
    let name = Some(st.cfg.general.name.trim()).filter(|n| !n.is_empty()).unwrap_or(&st.user);

    // Right-clicking the empty part of the rail adds one of the standard locations.
    let bg = ui.spot(a, "", 0.0, Act::None);
    bg.glow = None;
    bg.alt = Act::Open(What::Menu(Menu::RailAdd));

    // The power button at the very bottom.
    let pcy = bottom - 30.5;
    let pb = rect(RAIL_CX - 18.0, pcy - 18.0, 36.0, 36.0);
    ui.p.icon(g::POWER, pb, 19.0, c.text.alpha(0.88));
    let ps = ui.spot(pb, tr("Power"), 16.0, Act::Open(What::Menu(Menu::Power)));
    ps.tip = Some(tr("Power").into());

    // The Windows 10 style rail, ordered top to bottom above the power button.
    let items = st.cfg.tiles.rail_items();
    let mut above = pcy - 57.0;
    let mut placed: Vec<(usize, String, f32)> = vec![];
    for (i, id) in items.iter().enumerate().rev() {
        let cy = above;
        above -= if id == "|" { 17.0 } else { 57.0 };
        placed.push((i, id.clone(), cy));
    }
    let avatar_cy = above;
    for (i, id, cy) in placed {
        if id == "|" {
            let line = rect(RAIL_CX - 12.0, cy - 0.5, 24.0, 1.0);
            ui.p.fill(line, 0.5, c.text.alpha(0.25));
            let s = ui.spot(rect(RAIL_CX - 16.0, cy - 6.0, 32.0, 12.0), "分隔符", 12.0, Act::None);
            s.alt = Act::Open(What::Menu(Menu::RailItem(i)));
            continue;
        }
        let (glyph, label, act) = rail_place(st, &id);
        let b = rect(RAIL_CX - 18.0, cy - 18.0, 36.0, 36.0);
        let on = matches!(act, Act::TileApps(true));
        if on {
            ui.p.fill(b, 10.0, c.accent.alpha(0.20));
        }
        ui.p.icon(glyph, b, 19.0, if on { c.accent } else { c.text.alpha(0.90) });
        let s = ui.spot(b, &label, 17.0, act);
        s.tip = Some(label);
        s.alt = match rail_shell_target(&id) {
            Some(target) => Act::ShellMenu(target.to_string()),
            None => Act::Open(What::Menu(Menu::RailItem(i))),
        };
        s.role = Role::Toggle(on);
    }

    // The avatar sits above the top place; the username and icon can be hidden.
    if !st.cfg.tiles.rail_hide_user {
        let acy = avatar_cy;
        let pic = rect(RAIL_CX - 15.0, acy - 15.0, 30.0, 30.0);
        let picture = st.cfg.tiles.rail_user_picture.then(|| st.user_picture.as_ref().and_then(|p| st.icon(p))).flatten();
        match picture {
            Some(bm) => ui.p.image(&bm, pic, 15.0, 1.0),
            None => {
                ui.p.fill(pic, 15.0, c.accent);
                let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
                ui.center(&initial, pic, 13.5, 600, c.on_accent);
            }
        }
        let s = ui.spot(pic.inset(-3.0, -3.0), name, 13.0, Act::Url("ms-settings:yourinfo".into()));
        s.tip = Some(tr("Account settings").into());
        s.alt = Act::Open(What::Menu(Menu::RailUser));
    }
}

// ── Sizes ────────────────────────────────────────────────────────────────────────────────────────────────────────

/// How high the wall of boxes is.
/// The widest group in the wall, so its columns and the menu width grow with each group's width.
pub fn wall_cols(st: &State) -> usize {
    let base = cols(st);
    let mut most = base;
    if let Some(groups) = st.cfg.bar.start_groups.as_ref() {
        for g in &groups.list {
            most = most.max(g.cols());
        }
    }
    most.clamp(6, 16)
}

fn wall_h(st: &State) -> f32 {
    let Some(groups) = st.cfg.bar.start_groups.as_ref() else { return LEAST };
    let bs = beds(groups);
    if bs.is_empty() {
        return LEAST;
    }
    let (_, _, heights) = layout(&bs, wall_cols(st));
    heights.into_iter().fold(0.0, f32::max).max(LEAST)
}

fn columns(st: &State) -> usize {
    st.cfg.bar.start_groups.as_ref().map(|g| col_count(&beds(g))).unwrap_or(2)
}

fn room_of(st: &State, ctx: Ctx) -> f32 {
    ctx.h - if st.cfg.search.start_at == StartAt::Middle {
        (2.0 * crate::layout::strip(st)).max(120.0)
    } else {
        // The bar stays at the bottom of the screen and the menu rises above it.
        let bar = st.cfg.bar.distance + crate::views::bar::pill_height(st, ctx.monitor) + if st.cfg.bar.magnify { 16.0 } else { 10.0 };
        (bar + 18.0).max(24.0)
    }
}

/// The lowest and highest the menu can be dragged to: enough for the rail and a little of the wall, up to the screen.
pub fn height_limits(st: &State, ctx: Ctx) -> (f32, f32) {
    let room = room_of(st, ctx).max(1.0);
    (280.0f32.min(room), room)
}

/// The width of the menu with `c` small tile columns in each group.
fn wall_left(st: &State) -> f32 {
    if st.cfg.tiles.show_app_list { WALL_X } else { 68.0 }
}

pub fn width_for(st: &State, c: usize) -> f32 {
    wall_left(st) + wall_w(columns(st), c.clamp(6, 16)) + RIGHT_MARGIN
}

/// The group width, in small tile columns, that comes closest to a menu width: dragging an edge snaps to whole columns.
pub fn cols_for_width(st: &State, width: f32) -> usize {
    let n = columns(st) as f32;
    let slot = (width - wall_left(st) - RIGHT_MARGIN - (n - 1.0) * COL_GAP) / n;
    let c = ((slot - SLOT_PAD + CELL_GAP) / CELL_STEP).round();
    (c as isize).clamp(6, 16) as usize
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let w = width_for(st, wall_cols(st));
    let (least, most) = height_limits(st, ctx);
    let h = st.cfg.tiles.height.unwrap_or(DEFAULT_H).clamp(least, most);
    (w.min(ctx.w - 24.0), h)
}

pub fn draw(ui: &mut Ui) {
    let (st, _c) = (ui.st, ui.c);
    let full = ui.p.area();
    if !st.draft(Field::Search).trim().is_empty() {
        let mut a = full.inset(18.0, 18.0);
        ui.field(a.cut_top(44.0), Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
        a.cut_top(10.0);
        return super::start::results(ui, a);
    }
    let rail_rect = rect(0.0, 0.0, 54.0, full.h);
    rail(ui, rail_rect);
    // The list of apps scrolls on its own, without carrying the tiles with it.
    if st.cfg.tiles.show_app_list {
        let list = rect(LIST_X, 0.0, LIST_W, full.h);
        ui.out.side = Some((list, list_h(st).max(full.h)));
    } else {
        ui.out.side = None;
    }
    let wall_x = wall_left(st).min(full.w);
    let wall_rect = rect(wall_x, 0.0, (full.w - wall_x).max(0.0), full.h);
    ui.out.body = Some((wall_rect, wall_h(st).max(full.h)));
}

/// The body is the wall of boxes; the list of apps is the side that scrolls on its own.
pub fn body(ui: &mut Ui) {
    let a = ui.p.area();
    wall(ui, a);
}

/// The apps of the left column: what is suggested, what is new, and all of them from A to Z.
pub fn list_body(ui: &mut Ui) {
    let a = ui.p.area();
    let width = a.w.min(LIST_W);
    list_view(ui, rect(a.x, a.y, width, a.h));
}

/// The wall of boxes: what the panel shows to the right of the app list.
fn wall(ui: &mut Ui, a: Rect) {
    let st = ui.st;
    // Right-clicking the empty wall offers what can be put on it.
    let bg = ui.spot(a, "", 0.0, Act::None);
    bg.glow = None;
    bg.alt = Act::Open(What::Menu(Menu::TileBlank));
    let Some(groups) = st.cfg.bar.start_groups.as_ref() else { return };
    let bs = beds(groups);
    if bs.is_empty() {
        let mut hint = a;
        ui.text(tr("Right-click an app to pin it here"), hint.cut_top(CELL).inset(6.0, 0.0), 13.0, 400, ui.c.faint);
        return;
    }
    let c = wall_cols(st);
    let (n, columns, _) = layout(&bs, c);
    let mut x = a.x;
    for column in columns.iter().take(n) {
        let mut y = a.y;
        for &i in column {
            let b = &bs[i];
            let bc = b.cols().min(c).max(6);
            let h = b.height(bc);
            draw_bed(ui, rect(x, y, slot_w(bc), h), b, groups);
            y += h;
        }
        x += slot_w(c) + COL_GAP;
    }
}

/// A box: the chips of its tabs (or its name), and inside the tiles of the tab that is open.
fn draw_bed(ui: &mut Ui, r: Rect, b: &Bed, groups: &Groups) {
    let (c, active) = (ui.c, b.active());
    let bold = if ui.st.cfg.tiles.bold_group { 700 } else { 600 };
    let head = rect(r.x, r.y, r.w, GROUP_HEAD);
    let tint = b.tint();
    // The open tab is painted together with the body as one shape so its colour joins the group with no seam.
    let mut active_tab: Option<(Rect, bool)> = None;
    if b.tabs.len() > 1 {
        let mut x = r.x;
        for tab in &b.tabs {
            let renaming = ui.st.rename == Some(tab.id) && ui.st.field == Some(Field::GroupName);
            let w = if renaming {
                (r.w * 0.5).clamp(110.0, 220.0).min(r.w)
            } else {
                (ui.p.measure(&tab.name, 13.0, 500) + 28.0).min(r.w)
            };
            let chip = rect(x, r.y + TAB_TOP, w, TAB_H);
            let on = tab.id == active.id;
            ui.out.tile_tabs.push(TileTab { group: tab.id, chip });
            if on {
                active_tab = Some((chip, renaming));
            } else {
                let fill = tab_fill(ui, tab, false);
                ui.p.fill(chip, 7.0, fill);
                // A tab of a group that is closed lights up while a tile is held over it to open it.
                if ui.st.tile_drag.as_ref().is_some_and(|d| d.tab == Some(tab.id)) {
                    ui.p.stroke(chip.inset(0.5, 0.5), 7.0, 1.5, Color::WHITE.alpha(0.9));
                }
                if renaming {
                    ui.edit(chip.inset(7.0, 0.0), Field::GroupName, tr("Rename"), 13.0);
                } else {
                    ui.center(&tab.name, chip, 13.0, 500, Color::WHITE.alpha(0.92));
                    let s = ui.spot(chip, &tab.name, 10.0, Act::TileTab(tab.id));
                    s.role = Role::Radio(false);
                    s.alt = Act::Open(What::Menu(Menu::TileGroup(tab.id)));
                    s.tip = Some(tab.name.clone());
                }
            }
            x += w + TAB_GAP;
        }
    } else {
        let editing = ui.st.rename == Some(active.id) && ui.st.field == Some(Field::GroupName);
        let w = if editing {
            (ui.p.measure(&active.name, 14.0, bold) + 18.0).clamp(120.0, 240.0).min(head.w)
        } else {
            (ui.p.measure(&active.name, 14.0, bold) + 18.0).min(head.w)
        };
        let title = rect(head.x, r.y + 8.0, w, 32.0);
        if editing {
            ui.p.fill(title, 6.0, c.card);
            ui.edit(title.inset(2.0, 0.0), Field::GroupName, tr("Rename"), 14.0);
        } else {
            let s = ui.spot(title, &active.name, 10.0, Act::Open(What::Menu(Menu::TileGroup(active.id))));
            s.alt = Act::Open(What::Menu(Menu::TileGroup(active.id)));
            ui.text(&active.name, rect(head.x + 2.0, r.y + 8.0, head.w - 4.0, 32.0), 14.0, bold, c.text.alpha(0.96));
        }
    }

    if ui.st.filter_group == Some(active.id) {
        let fr = rect(r.x + 4.0, r.y + 8.0, (r.w - 8.0).min(220.0), 24.0);
        ui.p.fill(fr, 6.0, ui.c.card);
        ui.edit(fr.inset(6.0, 0.0), Field::GroupFilter, tr("Filter group"), 13.0);
    }

    let body = rect(r.x, r.y + GROUP_HEAD, r.w, (r.h - GROUP_HEAD).max(0.0));
    // Right-clicking empty space inside a group belongs to that group, not the wall behind it.
    let bed = ui.spot(body, "", 0.0, Act::None);
    bed.glow = None;
    bed.alt = Act::Open(What::Menu(Menu::TileGroup(active.id)));
    let has_box = tint.is_some();
    if let Some((col, alpha)) = tint {
        let fill = col.alpha(alpha);
        if let Some((chip, _)) = active_tab {
            // Tab and body share one fill operation: rounded tab on top, square join, rounded group below.
            // Carry the tab down past the body's full corner radius so the joined edge stays straight.
            let tab = rect(chip.x, chip.y, chip.w, (body.y + BED_R - chip.y).max(chip.h));
            ui.p.fill_pair(body, BED_R, tab, 7.0, fill);
        } else {
            ui.p.fill(body, BED_R, fill);
        }
    }
    if has_box {
        // The box a held tile would drop into is outlined.
        if ui.st.tile_drag.as_ref().is_some_and(|d| matches!(d.over, Some((gid, _)) if gid == active.id)) {
            ui.p.stroke(body.inset(1.0, 1.0), BED_R, 1.5, c.accent.alpha(0.8));
        }
    }
    if let Some((chip, renaming)) = active_tab {
        if !has_box {
            ui.p.fill(chip, 7.0, tab_fill(ui, active, true));
        }
        if renaming {
            ui.edit(chip.inset(7.0, 0.0), Field::GroupName, tr("Rename"), 13.0);
        } else {
            ui.center(&active.name, chip, 13.0, bold, Color::WHITE);
            let s = ui.spot(chip, &active.name, 10.0, Act::TileTab(active.id));
            s.role = Role::Radio(true);
            s.alt = Act::Open(What::Menu(Menu::TileGroup(active.id)));
            s.tip = Some(active.name.clone());
        }
    }
    let bc = b.cols();
    let rows = b.rows(bc);
    let (gx, gy) = if has_box { (body.x + INNER_X, body.y + INNER_Y) } else { (body.x, body.y) };
    let frame = if has_box { body } else { rect(r.x, body.y, grid_w(bc), rows_h(rows) - CELL_GAP) };
    grid(ui, rect(gx, gy, grid_w(bc), rows_h(rows)), active, None, groups, Some(frame), has_box);
}

/// The fill of a tab chip: the colour of that group at its own strength, a little brighter when open.
fn tab_fill(ui: &Ui, tab: &TileGroup, on: bool) -> Color {
    if let Some(c) = tab.color {
        let (col, raw) = unpack_color(c);
        let a = (raw.max(0.25) * if on { 1.25 } else { 1.0 }).clamp(0.12, 1.0);
        return if on { col.mix(Color::WHITE, 0.06).alpha(a) } else { col.alpha(a) };
    }
    if on {
        Color::WHITE.alpha(0.28)
    } else {
        ui.c.track
    }
}

/// The tiles of a group in their cells. The held one leaves its place, and the place it would go to is marked.
fn grid(ui: &mut Ui, origin: Rect, g: &TileGroup, folder: Option<u32>, groups: &Groups, frame: Option<Rect>, boxed: bool) {
    let st = ui.st;
    let pins: Vec<Pin> = match folder {
        Some(id) => g.pins.folder(id).map(|f| f.apps.iter().cloned().map(Pin::App).collect()).unwrap_or_default(),
        None => g.pins.0.clone(),
    };
    // The drag inside a folder sheet still goes through the pins of Start; the wall has drags of its own.
    let drag = st.pin_drag.as_ref().filter(|d| folder.is_some() && d.board == Some(g.id) && d.folder == folder);
    let held = st.tile_drag.as_ref().filter(|_| folder.is_none());
    let c = cols(st).min(g.cols()).max(6);
    let group_filter = if folder.is_none() && st.filter_group == Some(g.id) {
        let q = st.group_filter_text.trim().to_lowercase();
        (!q.is_empty()).then_some(q)
    } else {
        None
    };
    let (slots, rows) = if folder.is_some() { start::spread(&pins, c) } else { start::group_slots(g, c) };
    let at = rect(origin.x, origin.y, grid_w(c), rows_h(rows) - CELL_GAP);
    let mut cells: Vec<Rect> = vec![Rect::default(); pins.len()];
    for s in &slots {
        let r = cell_rect(s).offset(origin.x, origin.y);
        if s.pin < cells.len() {
            cells[s.pin] = r;
        }
        // While a tile is held, the cells are those of its group alone: the drag counts them from its own group.
        if drag.is_some() || !st.pin_drag.as_ref().is_some_and(|d| d.board.is_some()) {
            if s.pin < ui.out.pin_cells.len() {
                ui.out.pin_cells[s.pin] = r;
            } else {
                ui.out.pin_cells.resize(s.pin, Rect::default());
                ui.out.pin_cells.push(r);
            }
        }
        if r.bottom() > at.bottom() + 0.5 || r.right() > at.right() + 0.5 {
            continue;
        }
        if drag.is_some_and(|d| d.from == s.pin) {
            continue;
        }
        if held.is_some_and(|d| d.from == Some((g.id, s.pin))) {
            continue;
        }
        let Some(pin) = pins.get(s.pin) else { continue };
        if let Some(q) = &group_filter {
            let title = match pin {
                Pin::App(id) | Pin::Medium { medium: id } | Pin::Wide { wide: id } | Pin::Large { app: id } => st.app_name(id),
                Pin::Folder(f) => f.name.clone(),
                Pin::Url(u) => u.name.clone(),
            };
            let key = match pin {
                Pin::App(id) | Pin::Medium { medium: id } | Pin::Wide { wide: id } | Pin::Large { app: id } => format!("app:{id}"),
                Pin::Folder(f) => format!("folder:{}", f.id),
                Pin::Url(u) => format!("url:{}", u.id),
            };
            let shown = st.cfg.tiles.labels.get(&key).filter(|v| !v.is_empty()).cloned().unwrap_or(title);
            if !shown.to_lowercase().contains(q.as_str()) {
                continue;
            }
        }
        paint(ui, r, pin, groups, g, boxed);
    }
    if let Some(frame) = frame {
        let grid = rect(origin.x, origin.y, grid_w(c), rows_h(rows));
        ui.out.tile_beds.push(TileBed { group: g.id, frame, grid, cols: c as u8, cells: cells.clone() });
    }
    if let Some(d) = drag {
        match d.target {
            Target::Insert => {
                if let Some(r) = ui.out.pin_cells.get(d.gap) {
                    ui.chosen(r.inset(3.0, 3.0), 10.0, 0.14);
                }
            }
            Target::Group(i) | Target::Wait(i) => {
                if let Some(r) = ui.out.pin_cells.get(i) {
                    ui.p.stroke(r.inset(2.0, 2.0), 10.0, 2.0, ui.c.accent);
                }
            }
            _ => {}
        }
    }
    if let Some(d) = held {
        if let Some((_, col, row)) = d.place.filter(|(gid, _, _)| *gid == g.id) {
            let big = d.from.and_then(|(fg, i)| groups.group(fg).and_then(|gg| gg.pins.0.get(i))).is_some_and(|p| p.large());
            let size = if big { 125.0 } else { CELL };
            let r = rect(origin.x + f32::from(col) * CELL_STEP, origin.y + f32::from(row) * CELL_STEP, size, size);
            ui.p.stroke(r.inset(2.0, 2.0), 10.0, 2.0, ui.c.accent);
        } else if let Some((_, to)) = d.over.filter(|(gid, _)| *gid == g.id) {
            // The place is counted without the held tile; the cells still show it, so count it back in.
            let from = d.from.filter(|(fg, _)| *fg == g.id).map(|(_, i)| i);
            let orig = match from {
                Some(s) if to >= s => to + 1,
                _ => to,
            };
            if cells.is_empty() {
                ui.p.stroke(rect(at.x, at.y, grid_w(c), CELL), 12.0, 2.0, ui.c.accent);
            } else if let Some(r) = cells.get(orig) {
                ui.p.fill(rect(r.x - CELL_GAP / 2.0 - 1.5, r.y, 3.0, r.h), 1.5, ui.c.accent);
            } else if let Some(r) = cells.last() {
                ui.p.fill(rect(r.right() + CELL_GAP / 2.0 - 1.5, r.y, 3.0, r.h), 1.5, ui.c.accent);
            }
        }
    }
}

/// A tile as Smooth draws it: only its icon; in a plain group a small or large tile stands on a faint rounded square
/// of its own, in a box of tabs the tiles are bare icons.
fn paint(ui: &mut Ui, r: Rect, pin: &Pin, groups: &Groups, group: &TileGroup, boxed: bool) {
    let st = ui.st;
    let dims = pin.dims();
    let large = dims.1 > 1 || dims.0 > 1;
    let tile = match pin {
        Pin::App(id) | Pin::Medium { medium: id } | Pin::Wide { wide: id } | Pin::Large { app: id } => Tile::App(id.clone()),
        Pin::Folder(f) => Tile::Folder(f.id),
        Pin::Url(u) => Tile::Url(u.id),
    };
    let alt = match &tile {
        Tile::App(_) => Act::Open(What::Menu(Menu::StartTile(tile.clone()))),
        _ => Act::None,
    };
    let key = tile.key();
    let mut label = match pin {
        Pin::App(id) | Pin::Medium { medium: id } | Pin::Wide { wide: id } | Pin::Large { app: id } => st.app_name(id),
        Pin::Folder(f) => f.name.clone(),
        Pin::Url(u) => u.name.clone(),
    };
    if let Some(custom) = st.cfg.tiles.labels.get(&key).filter(|s| !s.is_empty()) {
        label = custom.clone();
    }
    let s = ui.spot(r, &label, 16.0, Act::StartTile(tile));
    s.alt = alt;
    if !boxed {
        let alpha = if st.pal.dark { 0.1 } else { 0.28 };
        ui.p.fill(r, TILE_R, Color::WHITE.alpha(alpha));
    }
    let tint = st.cfg.tiles.tile_colors.get(&key).copied();
    let stretched = st.cfg.tiles.tile_stretched.contains(&key);
    if let Some(bm) = st.cfg.bar.icons.get(&format!("tileimg:{key}")).and_then(|p| st.icon(p)) {
        if stretched {
            ui.p.image(&bm, r, TILE_R, 0.92);
        } else {
            let side = (r.w.min(r.h) * 0.82).max(1.0);
            ui.p.image(&bm, rect(r.cx() - side / 2.0, r.cy() - side / 2.0, side, side), TILE_R, 0.92);
        }
    }
    let group_hide = group.hide_text == Some(true);
    let hide_text = group_hide || group.hidden_text.contains(&key);
    let hide_caption = group_hide || group.hidden_caption.contains(&key);
    let caption_large = large;
    let show_label = !label.is_empty() && if caption_large { !hide_caption } else { !hide_text };
    let editing = st.field == Some(Field::TileName) && st.rename_tile.as_deref() == Some(key.as_str());
    let size = if large { 44.0 } else { 29.0 };
    // Without a caption the icon sits in the middle of the tile instead of leaving room below.
    let dy = if show_label || editing { if large { 4.0 } else { 6.0 } } else { 0.0 };
    let icon = rect(r.cx() - size / 2.0, r.cy() - size / 2.0 - dy, size, size);
    let tinted = tint.and_then(|v| {
        let src = match pin {
            Pin::App(id) | Pin::Medium { medium: id } | Pin::Wide { wide: id } | Pin::Large { app: id } => st.app_icon(id),
            Pin::Folder(f) => st.cfg.bar.icons.get(&format!("folder:{}", f.id)).and_then(|p| st.icon(p)),
            Pin::Url(_) => None,
        }?;
        Some(st.tint_icon(&key, &src, v))
    });
    let has_tinted = tinted.is_some();
    if let Some(bm) = tinted {
        ui.p.image_fit(&bm, icon, 1.0);
    } else {
        match pin {
            Pin::App(id) | Pin::Medium { medium: id } | Pin::Wide { wide: id } | Pin::Large { app: id } => ui.picture(&IconRef::App(id.clone()), icon),
            Pin::Folder(f) => {
                let custom = st.cfg.bar.icons.get(&format!("folder:{}", f.id)).and_then(|p| st.icon(p));
                if let Some(bm) = custom {
                    ui.p.image(&bm, icon, 6.0, 1.0);
                } else if let Some(f) = groups.folder(f.id).or_else(|| st.start_folder_of(f.id)) {
                    super::start::folder_icon(ui, icon, f.apps.iter().map(String::as_str));
                } else {
                    ui.p.icon(g::FOLDER, icon, 28.0, ui.c.accent);
                }
            }
            Pin::Url(_) => super::start::url_icon(ui, icon),
        }
    }
    if !has_tinted && tint.is_some() {
        if let Some(v) = tint {
            let (col, a) = unpack_color(v);
            ui.p.fill(icon.inset(-2.0, -2.0), 8.0, col.alpha((a.max(0.25) * 0.38).min(0.6)));
        }
    }
    if editing {
        ui.edit(rect(r.x + 4.0, r.bottom() - 22.0, r.w - 8.0, 18.0), Field::TileName, tr("Rename"), 11.0);
    } else if show_label && r.h >= 40.0 {
        let invert = group.invert_text == Some(true);
        let col = if invert {
            if st.pal.dark { Color::BLACK } else { Color::WHITE }
        } else {
            ui.c.text
        };
        let shadow = group.text_shadows == Some(true);
        if caption_large {
            let tr_area = rect(r.x + 8.0, r.bottom() - 21.0, r.w - 16.0, 16.0);
            if shadow {
                ui.text(&label, tr_area.offset(1.0, 1.0), 11.0, 600, Color::BLACK.alpha(0.55));
            }
            ui.text(&label, tr_area, 11.0, 600, col);
        } else {
            let tr_area = rect(r.x + 2.0, r.bottom() - 16.0, r.w - 4.0, 14.0);
            if shadow {
                ui.center(&label, tr_area.offset(1.0, 1.0), 9.5, 500, Color::BLACK.alpha(0.55));
            }
            ui.center(&label, tr_area, 9.5, 500, col);
        }
    }
}

/// The sheet of a folder: its name, renamed in place, and its apps as tiles of a grid of their own.
pub fn folder_size(st: &State, ctx: Ctx) -> (f32, f32) {
    let count = st.start_folder().map_or(0, |f| f.apps.len());
    let cols = cols(st);
    let rows = count.div_ceil(cols).clamp(1, 3) as f32;
    let height = 80.0 + rows * CELL_STEP;
    (2.0 * PAD + cols as f32 * CELL_STEP - CELL_GAP, height.min(size(st, ctx).1 - 32.0))
}

pub fn folder(ui: &mut Ui) {
    let Some(f) = ui.st.start_folder() else { return };
    let mut a = ui.p.area().inset(PAD, PAD);
    let header = a.cut_top(38.0);
    if ui.st.field == Some(Field::FolderName) {
        ui.field(header.inset(24.0, 0.0), Field::FolderName, tr("Folder name"), None, 16.0);
    } else {
        let width = (ui.p.measure(&f.name, 16.0, 600) + 32.0).clamp(72.0, header.w);
        let title = header.center(width, header.h);
        ui.spot(title, &f.name, 12.0, Act::EditFolder(f.id)).tip = Some(tr("Rename").into());
        ui.center(&f.name, title.inset(8.0, 0.0), 16.0, 600, ui.c.text);
    }
    a.cut_top(6.0);
    let rows = f.apps.len().div_ceil(cols(ui.st)).max(1) as f32;
    ui.out.body = Some((a, rows * CELL_STEP));
}

pub fn folder_body(ui: &mut Ui) {
    let Some(f) = ui.st.start_folder() else { return };
    let Some(groups) = ui.st.cfg.bar.start_groups.as_ref() else { return };
    let Some(g) = groups.list.iter().find(|g| g.pins.folder(f.id).is_some()) else { return };
    let a = ui.p.area();
    let cols = cols(ui.st);
    grid(ui, rect(a.x, a.y, grid_w(cols), CELL_STEP * 3.0), g, Some(f.id), groups, None, false);
}