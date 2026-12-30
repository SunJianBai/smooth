//! Start in the style of the Windows 10 menu of Start11: a narrow rail of places on the left, the list of all apps beside
//! it with what is suggested and what is new above the letters, and on the right a wall of boxes. A box either holds one
//! group of tiles or is a set of tabs, one page per group, with the tabs as coloured chips above it. Tiles are dragged
//! inside their group.
use crate::state::*;
use crate::ui::*;
use smooth_core::applist::{self, Row};
use smooth_core::color::{rgb, Color};
use smooth_core::config::{StartAt, TilesCfg};
use smooth_core::i18n::tr;
use smooth_core::start::{self, Groups, Pin, Slot, Target, Tile, TileGroup};
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
/// The narrow column of places beside the app list.
const RAIL: f32 = 46.0;
/// The list of apps.
const LIST: f32 = 244.0;
const GAP: f32 = 14.0;
const FIELD: f32 = 40.0;
/// A small tile; a large one takes two by two.
pub const CELL: f32 = 68.0;
const CELL_GAP: f32 = 6.0;
/// The space between the edge of a box and its tiles.
const BOX_PAD: f32 = 12.0;
const BOX_R: f32 = 14.0;
/// The row of tabs or the name of a box above it.
const TAB_H: f32 = 34.0;
const BOX_GAP: f32 = 12.0;
const COL_GAP: f32 = 20.0;
const ROW_H: f32 = 40.0;
const HEAD_H: f32 = 34.0;
const LETTER_H: f32 = 30.0;
/// How many apps the menu suggests, and how many it counts as just installed.
const SUGGEST: usize = 6;
const FRESH: usize = 5;
/// No taller than the Windows 10 menu of Start11.
const TALLEST: f32 = 780.0;
/// The lowest the boxes go while there is anything in them.
const LEAST: f32 = 320.0;

pub fn cols(st: &State) -> usize {
    st.cfg.tiles.cols.clamp(4, 12)
}
fn grid_w(c: usize) -> f32 {
    c as f32 * CELL + (c - 1) as f32 * CELL_GAP
}
fn box_w(c: usize) -> f32 {
    grid_w(c) + 2.0 * BOX_PAD
}
/// The rect of a tile in the grid of its group, counted in cells.
fn cell_rect(s: &Slot) -> Rect {
    rect(s.col as f32 * (CELL + CELL_GAP), s.row as f32 * (CELL + CELL_GAP), s.w as f32 * CELL + (s.w - 1) as f32 * CELL_GAP, s.h as f32 * CELL + (s.h - 1) as f32 * CELL_GAP)
}

/// One box of the wall: a single group, or the groups that share it as tabs.
struct Bed<'a> {
    bed: Option<u32>,
    col: Option<u8>,
    color: Option<u32>,
    tabs: Vec<&'a TileGroup>,
}

impl<'a> Bed<'a> {
    fn active(&self) -> &'a TileGroup {
        self.tabs.iter().find(|g| g.open).copied().unwrap_or(self.tabs[0])
    }
    /// The colour of the box and how strong it is, as the settings say. `None`: the plain card colour.
    fn tint(&self, tiles: &TilesCfg) -> Option<(Color, f32)> {
        let hue = tiles.box_color.or(self.color.map(|v| v & 0xffffff))?;
        Some((rgb(hue & 0xffffff), tiles.box_alpha))
    }
    fn height(&self, c: usize) -> f32 {
        let (_, rows) = start::spread(&self.active().pins.0, c);
        let rows = rows.max(1) as f32;
        TAB_H + 2.0 * BOX_PAD + rows * CELL + (rows - 1.0) * CELL_GAP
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
            out.push(Bed { bed: Some(b), col: g.col, color: g.color, tabs: vec![g] });
        } else {
            out.push(Bed { bed: None, col: g.col, color: g.color, tabs: vec![g] });
        }
    }
    out
}

fn col_count(beds: &[Bed]) -> usize {
    let most = beds.iter().filter_map(|b| b.col).map(|c| c as usize + 1).max().unwrap_or(0);
    most.max(2).min(3)
}

/// Which box stands in which column, in the order of each column. Boxes without a column of their own go to the
/// shortest column, the way a new one is put down where there is room.
fn layout(beds: &[Bed], c: usize) -> (usize, Vec<Vec<usize>>, Vec<f32>) {
    let n = col_count(beds);
    let mut cols: Vec<Vec<usize>> = vec![vec![]; n];
    let mut heights = vec![0.0f32; n];
    let mut loose = vec![];
    for (i, b) in beds.iter().enumerate() {
        match b.col {
            Some(col) if (col as usize) < n => {
                cols[col as usize].push(i);
                heights[col as usize] += b.height(c) + BOX_GAP;
            }
            _ => loose.push(i),
        }
    }
    for i in loose {
        let k = (0..n).min_by(|a, b| heights[*a].total_cmp(&heights[*b])).unwrap_or(0);
        cols[k].push(i);
        heights[k] += beds[i].height(c) + BOX_GAP;
    }
    (n, cols, heights)
}

fn wall_w(n: usize, c: usize) -> f32 {
    n as f32 * box_w(c) + (n - 1) as f32 * COL_GAP
}

// ── The list of apps on the left ────────────────────────────────────────────────────────────────────────────────

fn listed(st: &State) -> Vec<&smooth_platform::apps::App> {
    let mut v: Vec<_> = st.apps.iter().filter(|a| !st.cfg.search.hidden.contains(&a.id)).collect();
    v.sort_by(|a, b| st.app_name(&a.id).to_lowercase().cmp(&st.app_name(&b.id).to_lowercase()));
    v
}

/// What the left column shows from top to bottom: headings for the apps that are suggested or just installed, then the
/// apps in the order of their names, with folders and their letters.
enum Entry {
    Head(&'static str),
    App(usize),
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
    if !st.tile_apps {
        let mut pop = pick(&all, &st.cfg.tiles.popular, SUGGEST);
        if pop.is_empty() {
            // Until something was launched, what the user keeps on the bar says which apps matter.
            pop = pick(&all, st.pins(), SUGGEST);
        }
        if !pop.is_empty() {
            entries.push(Entry::Head(tr("Suggested")));
            entries.extend(pop.into_iter().map(Entry::App));
        }
        let fresh = pick(&all, &st.cfg.tiles.recent, FRESH);
        if !fresh.is_empty() {
            entries.push(Entry::Head(tr("Recently installed")));
            entries.extend(fresh.into_iter().map(Entry::App));
        }
    }
    let names: Vec<(String, String)> = all.iter().map(|a| (st.app_name(&a.id), if st.tiles() || st.cfg.search.folders { a.folder.clone() } else { String::new() })).collect();
    let apps: Vec<(&str, &str)> = names.iter().map(|(n, f)| (n.as_str(), f.as_str())).collect();
    for row in applist::rows(&apps, &st.open_folders) {
        entries.push(Entry::Row(row));
    }
    Listing { all, entries }
}

fn entry_h(e: &Entry) -> f32 {
    match e {
        Entry::Head(_) => HEAD_H,
        Entry::App(_) => ROW_H,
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
    let pic = rect(r.x + 12.0, r.cy() - 14.0, 28.0, 28.0);
    ui.picture(&IconRef::App(app.id.clone()), pic);
    ui.text(&name, rect(r.x + 50.0, r.y, r.w - 60.0, r.h), 13.5, 400, c.text);
}

/// The app list: suggested and recently installed apps above all apps, which are always shown here.
fn list_view(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let l = listing(st);
    for e in l.entries {
        match e {
            Entry::Head(title) => {
                let r = a.cut_top(HEAD_H);
                ui.text(title, rect(r.x + 14.0, r.y + 12.0, r.w - 28.0, r.h - 12.0), 12.5, 600, c.dim);
            }
            Entry::App(i) => {
                let r = a.cut_top(ROW_H).inset(2.0, 1.0);
                app_row(ui, r, l.all[i]);
            }
            Entry::Row(Row::Letter(letter)) => {
                let r = a.cut_top(LETTER_H).inset(2.0, 1.0);
                ui.text(&letter.to_string(), rect(r.x + 14.0, r.y + 6.0, 40.0, r.h - 6.0), 12.0, 700, c.dim.alpha(0.85));
            }
            Entry::Row(Row::Folder { name, open, .. }) => {
                let r = a.cut_top(ROW_H).inset(2.0, 1.0);
                let s = ui.spot(r, &name, 12.0, Act::AppFolder(name.clone()));
                s.tip = Some(name.clone());
                let pic = rect(r.x + 12.0, r.cy() - 14.0, 28.0, 28.0);
                ui.p.icon(g::FOLDER, pic, 21.0, c.accent);
                ui.p.icon(if open { g::UP } else { g::DOWN }, rect(r.right() - 36.0, r.y, 24.0, r.h), 11.0, c.dim);
                ui.text(&name, rect(r.x + 50.0, r.y, r.w - 90.0, r.h), 13.5, 600, c.text);
            }
            Entry::Row(Row::App { at, inside }) => {
                let r = a.cut_top(ROW_H).inset(2.0, 1.0);
                let by = if inside { 30.0 } else { 0.0 };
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

/// The narrow column: the user at the top, the places of Start11 under it, and the power button at the bottom.
fn rail(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let name = Some(st.cfg.general.name.trim()).filter(|n| !n.is_empty()).unwrap_or(&st.user);
    let pic = rect(a.x + (a.w - 30.0) / 2.0, a.y + 2.0, 30.0, 30.0);
    match st.user_picture.as_ref().and_then(|p| st.icon(p)) {
        Some(bm) => ui.p.image(&bm, pic, 15.0, 1.0),
        None => {
            ui.p.fill(pic, 15.0, c.accent);
            let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
            ui.center(&initial, pic, 13.5, 600, c.on_accent);
        }
    }
    let s = ui.spot(pic.inset(-3.0, -3.0), name, 13.0, Act::Url("ms-settings:yourinfo".into()));
    s.tip = Some(tr("Account settings").into());
    a.cut_top(40.0);
    let foot = a.cut_bottom(38.0);
    let b = foot.center(34.0, 34.0);
    ui.p.icon(g::POWER, b, 15.0, c.text.alpha(0.85));
    ui.spot(b, tr("Power"), 16.0, Act::Open(What::Menu(Menu::Power))).tip = Some(tr("Power").into());

    // The places of Start11's Windows 10 style, in the order it puts them by default.
    let items: [(char, &'static str, Act); 9] = [
        (g::FILE, tr("Documents"), Act::Url("shell:Personal".into())),
        (g::DOWNLOAD, tr("Downloads"), Act::Url("shell:Downloads".into())),
        (g::PICTURE, tr("Pictures"), Act::Url("shell:My Pictures".into())),
        ('\u{E756}', tr("Command prompt"), Act::Jump("cmd.exe".into(), String::new())),
        (g::SLIDERS, tr("Control Panel"), Act::Url("control.exe".into())),
        (g::SETTINGS, tr("Settings"), Act::Url("ms-settings:".into())),
        (g::BOLT, tr("Run"), run_dialog()),
        (g::APPS, tr("All apps"), Act::TileApps(!st.tile_apps)),
        (g::SCREEN, tr("This PC"), Act::Url("shell:MyComputerFolder".into())),
    ];
    for (glyph, label, act) in items {
        if a.h < 40.0 {
            break;
        }
        let b = a.cut_top(40.0).center(36.0, 36.0);
        let on = matches!(act, Act::TileApps(true));
        if on {
            ui.p.fill(b, 10.0, c.accent.alpha(0.22));
        }
        ui.p.icon(glyph, b, 16.0, if on { c.accent } else { c.text.alpha(0.86) });
        let s = ui.spot(b, label, 17.0, act);
        s.tip = Some(label.into());
        s.role = Role::Toggle(on);
    }
}

// ── Sizes ────────────────────────────────────────────────────────────────────────────────────────────────────────

/// How high the wall of boxes is.
fn wall_h(st: &State) -> f32 {
    let Some(groups) = st.cfg.bar.start_groups.as_ref() else { return LEAST };
    let bs = beds(groups);
    if bs.is_empty() {
        return LEAST;
    }
    let (_, _, heights) = layout(&bs, cols(st));
    heights.into_iter().fold(0.0, f32::max).max(LEAST)
}

fn columns(st: &State) -> usize {
    st.cfg.bar.start_groups.as_ref().map(|g| col_count(&beds(g))).unwrap_or(2)
}

fn chrome() -> f32 {
    2.0 * PAD + FIELD + GAP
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
    ((chrome() + 120.0).min(room), room)
}

/// The width of the menu with `c` small tile columns in each group.
pub fn width_for(st: &State, c: usize) -> f32 {
    2.0 * PAD + RAIL + GAP + LIST + GAP + wall_w(columns(st), c.clamp(4, 12))
}

/// The group width, in small tile columns, that comes closest to a menu width: dragging an edge snaps to whole columns.
pub fn cols_for_width(st: &State, width: f32) -> usize {
    let n = columns(st) as f32;
    let walls = width - (2.0 * PAD + RAIL + GAP + LIST + GAP);
    let step = CELL + CELL_GAP;
    let c = ((walls - (n - 1.0) * COL_GAP - n * (2.0 * BOX_PAD - CELL_GAP)) / (n * step)).round();
    (c as isize).clamp(4, 12) as usize
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let w = width_for(st, cols(st));
    let room = room_of(st, ctx);
    let body = wall_h(st).max(list_h(st));
    let natural = (chrome() + body).min(room).min(TALLEST).max(chrome() + 160.0).min(room);
    let (least, most) = height_limits(st, ctx);
    let h = st.cfg.tiles.height.map_or(natural, |height| height.clamp(least, most));
    (w.min(ctx.w - 24.0), h)
}

pub fn draw(ui: &mut Ui) {
    let (st, _c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    // The rail and the list of apps stand on a shade of their own, apart from the tiles beside them.
    let shade = if st.pal.dark { Color::BLACK.alpha(0.22) } else { Color::WHITE.alpha(0.42) };
    ui.p.fill(rect(a.x, a.y, RAIL + GAP + LIST, a.h), 16.0, shade);
    let rail_rect = a.cut_left(RAIL);
    rail(ui, rail_rect);
    a.cut_left(GAP);
    let list = rect(a.x, a.y, LIST, a.h);
    ui.field(rect(list.x, list.y, list.w, FIELD), Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    let top = a.y + FIELD + GAP;
    let h = (a.bottom() - top).max(0.0);
    let wall_x = list.right() + GAP;
    let wall_rect = rect(wall_x, top, (a.right() - wall_x).max(0.0), h);
    // The list of apps and the wall of tiles scroll apart from each other.
    ui.out.side = Some((rect(list.x, top, LIST, h), list_h(st).max(h)));
    ui.out.body = Some((wall_rect, wall_h(st).max(h)));
}

/// The body is the wall of boxes; the list of apps is the side that scrolls on its own.
pub fn body(ui: &mut Ui) {
    let a = ui.p.area();
    wall(ui, a);
}

/// The apps of the left column: what is suggested, what is new, and all of them from A to Z.
pub fn list_body(ui: &mut Ui) {
    let a = ui.p.area();
    let width = a.w.min(LIST);
    list_view(ui, rect(a.x, a.y, width, a.h));
}

/// The wall of boxes: what the panel shows to the right of the app list.
fn wall(ui: &mut Ui, a: Rect) {
    let st = ui.st;
    // Right-clicking the empty wall offers what can be put on it.
    let bg = ui.spot(a, "", 0.0, Act::None);
    bg.glow = None;
    bg.alt = Act::Open(What::Menu(Menu::TileBlank));
    let Some(groups) = st.cfg.bar.start_groups.as_ref().cloned() else { return };
    let bs = beds(&groups);
    if bs.is_empty() {
        let mut hint = a;
        ui.text(tr("Right-click an app to pin it here"), hint.cut_top(CELL).inset(6.0, 0.0), 13.0, 400, ui.c.faint);
        return;
    }
    let c = cols(st);
    let (n, columns, _) = layout(&bs, c);
    let mut x = a.x;
    for column in columns.iter().take(n) {
        let mut y = a.y;
        for &i in column {
            let b = &bs[i];
            let h = b.height(c);
            draw_bed(ui, rect(x, y, box_w(c), h), b, &groups);
            y += h + BOX_GAP;
        }
        x += box_w(c) + COL_GAP;
    }
}

/// A box: the chips of its tabs (or its name), and inside the tiles of the tab that is open.
fn draw_bed(ui: &mut Ui, r: Rect, b: &Bed, groups: &Groups) {
    let (c, active) = (ui.c, b.active());
    let head = rect(r.x, r.y, r.w, TAB_H);
    if b.tabs.len() > 1 {
        let mut x = r.x;
        for tab in &b.tabs {
            let w = ui.p.measure(&tab.name, 13.0, 600) + 26.0;
            let chip = rect(x, head.y + 4.0, w, TAB_H - 8.0);
            let on = tab.id == active.id;
            let hue = tab.color.map(|v| v & 0xffffff).or(ui.st.cfg.tiles.box_color);
            let fill = match hue.map(rgb) {
                // The open tab is the brighter of the chips; the others keep their hue, a little deeper.
                Some(col) if on => col.mix(Color::WHITE, 0.22).alpha(0.95),
                Some(col) => col.alpha(0.62),
                None if on => c.accent.alpha(0.95),
                None => c.track,
            };
            ui.p.fill(chip, 9.0, fill);
            // A tab of a group that is closed lights up while a tile is held over it to open it.
            if ui.st.tile_drag.as_ref().is_some_and(|d| d.tab == Some(tab.id)) && !on {
                ui.p.stroke(chip.inset(0.5, 0.5), 9.0, 1.5, Color::WHITE.alpha(0.9));
            }
            ui.center(&tab.name, chip, 13.0, if on { 600 } else { 500 }, Color::WHITE.alpha(if on { 1.0 } else { 0.86 }));
            let s = ui.spot(chip, &tab.name, 10.0, Act::TileTab(tab.id));
            s.role = Role::Radio(on);
            s.alt = Act::Open(What::Menu(Menu::TileGroup(tab.id)));
            s.tip = Some(tab.name.clone());
            ui.out.tile_tabs.push(TileTab { group: tab.id, chip });
            x += w + 5.0;
        }
    } else {
        let w = (ui.p.measure(&active.name, 14.0, 600) + 18.0).min(head.w);
        let title = rect(head.x, head.y, w, head.h - 2.0);
        let s = ui.spot(title, &active.name, 10.0, Act::Open(What::Menu(Menu::TileGroup(active.id))));
        s.alt = Act::Open(What::Menu(Menu::TileGroup(active.id)));
        ui.text(&active.name, rect(head.x + 4.0, head.y, head.w - 8.0, head.h - 3.0), 14.0, 600, c.text.alpha(0.96));
    }
    let body = rect(r.x, r.y + TAB_H, r.w, r.h - TAB_H);
    let fill = match b.tint(&ui.st.cfg.tiles) {
        Some((col, alpha)) => col.alpha(alpha),
        None => c.card,
    };
    ui.p.fill(body, BOX_R, fill);
    let mut inner = rect(body.x + BOX_PAD, body.y + BOX_PAD, grid_w(cols(ui.st)), body.h - 2.0 * BOX_PAD);
    grid(ui, &mut inner, active, None, groups, Some(body));
    // The box a held tile would drop into is outlined.
    if ui.st.tile_drag.as_ref().is_some_and(|d| matches!(d.over, Some((gid, _)) if gid == active.id)) {
        ui.p.stroke(body.inset(1.0, 1.0), BOX_R, 1.5, c.accent.alpha(0.8));
    }
}

/// The tiles of a group in their cells. The held one leaves its place, and the place it would go to is marked.
fn grid(ui: &mut Ui, a: &mut Rect, g: &TileGroup, folder: Option<u32>, groups: &Groups, frame: Option<Rect>) {
    let st = ui.st;
    let pins: Vec<Pin> = match folder {
        Some(id) => g.pins.folder(id).map(|f| f.apps.iter().cloned().map(Pin::App).collect()).unwrap_or_default(),
        None => g.pins.0.clone(),
    };
    // The drag inside a folder sheet still goes through the pins of Start; the wall has drags of its own.
    let drag = st.pin_drag.as_ref().filter(|d| folder.is_some() && d.board == Some(g.id) && d.folder == folder);
    let held = st.tile_drag.as_ref().filter(|_| folder.is_none());
    let c = cols(st);
    let (slots, rows) = start::spread(&pins, c);
    let rows = rows.max(1);
    let at = rect(a.x, a.y, grid_w(c), rows as f32 * CELL + (rows - 1) as f32 * CELL_GAP);
    let mut cells: Vec<Rect> = vec![Rect::default(); pins.len()];
    for s in &slots {
        let r = cell_rect(s).offset(at.x, at.y);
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
        if drag.is_some_and(|d| d.from == s.pin) {
            continue;
        }
        if held.is_some_and(|d| d.from == Some((g.id, s.pin))) {
            continue;
        }
        let Some(pin) = pins.get(s.pin) else { continue };
        paint(ui, r, pin, groups);
    }
    if let Some(frame) = frame {
        ui.out.tile_beds.push(TileBed { group: g.id, frame, cells: cells.clone() });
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
        if let Some((_, to)) = d.over.filter(|(gid, _)| *gid == g.id) {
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
    a.cut_top(at.h);
}

/// A tile as Start11 draws it: a small one is its icon and its name, a large one stands on a faint square of its own.
fn paint(ui: &mut Ui, r: Rect, pin: &Pin, groups: &Groups) {
    let st = ui.st;
    let large = pin.large();
    let tile = match pin {
        Pin::App(id) | Pin::Large { app: id } => Tile::App(id.clone()),
        Pin::Folder(f) => Tile::Folder(f.id),
        Pin::Url(u) => Tile::Url(u.id),
    };
    let alt = match pin {
        Pin::App(id) | Pin::Large { app: id } => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
        Pin::Folder(f) => Act::Open(What::Menu(Menu::StartFolder(f.id))),
        Pin::Url(u) => Act::Open(What::Menu(Menu::StartTile(Tile::Url(u.id)))),
    };
    let label = match pin {
        Pin::App(id) => st.app_name(id),
        Pin::Large { app } => st.app_name(app),
        Pin::Folder(f) => f.name.clone(),
        Pin::Url(u) => u.name.clone(),
    };
    let s = ui.spot(r, &label, 16.0, Act::StartTile(tile));
    s.alt = alt;
    if large {
        // The square behind a large tile, as strong as the settings say.
        let alpha = if st.pal.dark { st.cfg.tiles.tile_alpha } else { (st.cfg.tiles.tile_alpha * 3.0).min(TilesCfg::TILE_ALPHA_MAX) };
        ui.p.fill(r.inset(1.0, 1.0), 10.0, Color::WHITE.alpha(alpha));
    }
    let size = if large { 48.0 } else { 36.0 };
    let icon = rect(r.x + (r.w - size) / 2.0, r.y + (if large { r.h * 0.42 } else { r.h * 0.40 }) - size / 2.0, size, size);
    match pin {
        Pin::App(id) => ui.picture(&IconRef::App(id.clone()), icon),
        Pin::Large { app } => ui.picture(&IconRef::App(app.clone()), icon),
        Pin::Folder(f) => {
            if let Some(f) = groups.folder(f.id).or_else(|| st.start_folder_of(f.id)) {
                super::start::folder_icon(ui, icon, f.apps.iter().map(String::as_str));
            }
        }
        Pin::Url(_) => super::start::url_icon(ui, icon),
    }
    if large {
        let name = rect(r.x + 10.0, r.bottom() - 27.0, r.w - 20.0, 20.0);
        ui.text(&label, name, 13.0, 600, ui.c.text);
    } else {
        let name = rect(r.x + 2.0, r.bottom() - 18.0, r.w - 4.0, 16.0);
        ui.center(&label, name, 11.0, 400, ui.c.text.alpha(0.94));
    }
}

/// The sheet of a folder: its name, renamed in place, and its apps as tiles of a grid of their own.
pub fn folder_size(st: &State, ctx: Ctx) -> (f32, f32) {
    let count = st.start_folder().map_or(0, |f| f.apps.len());
    let cols = cols(st);
    let rows = count.div_ceil(cols).clamp(1, 3) as f32;
    let height = 80.0 + rows * CELL + (rows - 1.0) * CELL_GAP;
    (2.0 * PAD + cols as f32 * CELL + (cols - 1) as f32 * CELL_GAP, height.min(size(st, ctx).1 - 32.0))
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
    ui.out.body = Some((a, rows * CELL + (rows - 1.0) * CELL_GAP));
}

pub fn folder_body(ui: &mut Ui) {
    let Some(f) = ui.st.start_folder() else { return };
    let Some(groups) = ui.st.cfg.bar.start_groups.as_ref() else { return };
    let Some(g) = groups.list.iter().find(|g| g.pins.folder(f.id).is_some()) else { return };
    let mut a = ui.p.area();
    grid(ui, &mut a, g, Some(f.id), groups, None);
}