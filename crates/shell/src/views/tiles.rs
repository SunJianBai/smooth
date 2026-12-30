//! Start with tiles in groups, as the Start menu of Windows 10 had them: a narrow column of places on the left, and on
//! the right a wall of boxes. A box either holds one group or is a set of tabs, one page per group, with the tabs as
//! coloured chips above it. Boxes stand in columns the way Start11 lays them out; tiles are dragged inside their group.
use crate::state::*;
use crate::ui::*;
use smooth_core::applist::{self, Row};
use smooth_core::color::{rgb, Color};
use smooth_core::config::StartAt;
use smooth_core::i18n::tr;
use smooth_core::start::{self, Groups, Pin, Slot, Target, Tile, TileGroup};
use smooth_core::{rect, Rect};

const PAD: f32 = 16.0;
const FIELD: f32 = 48.0;
const GAP: f32 = 14.0;
/// The column of places and the user.
const LEFT: f32 = 196.0;
/// A small tile; a large one takes two by two.
pub const CELL: f32 = 68.0;
const CELL_GAP: f32 = 6.0;
/// The space between the edge of a box and its tiles.
const BOX_PAD: f32 = 10.0;
const BOX_R: f32 = 16.0;
/// The row of tabs or the name of a box above it.
const TAB_H: f32 = 32.0;
const BOX_GAP: f32 = 14.0;
const COL_GAP: f32 = 18.0;
/// The power button and the settings at the bottom of the column.
const FOOT: f32 = 40.0;
const ROW_H: f32 = 40.0;
const LETTER_H: f32 = 28.0;
/// Never lower than this, whatever there is to show.
const LEAST: f32 = 440.0;

pub fn cols() -> usize {
    start::GROUP_COLS
}
fn grid_w() -> f32 {
    cols() as f32 * CELL + (cols() - 1) as f32 * CELL_GAP
}
fn box_w() -> f32 {
    grid_w() + 2.0 * BOX_PAD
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
    fn tint(&self) -> Option<(Color, f32)> {
        self.color.map(|v| (rgb(v & 0xffffff), ((((v >> 24) & 0xff) as f32) / 255.0).clamp(0.12, 0.6)))
    }
    fn height(&self) -> f32 {
        let (_, rows) = start::spread(&self.active().pins.0, cols());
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
    most.clamp(2, 3)
}

/// Which box stands in which column, in the order of each column. Boxes without a column of their own go to the
/// shortest column, the way a new one is put down where there is room.
fn layout(beds: &[Bed]) -> (usize, Vec<Vec<usize>>, Vec<f32>) {
    let n = col_count(beds);
    let mut cols: Vec<Vec<usize>> = vec![vec![]; n];
    let mut heights = vec![0.0f32; n];
    let mut loose = vec![];
    for (i, b) in beds.iter().enumerate() {
        match b.col {
            Some(c) if (c as usize) < n => {
                cols[c as usize].push(i);
                heights[c as usize] += b.height() + BOX_GAP;
            }
            _ => loose.push(i),
        }
    }
    for i in loose {
        let c = (0..n).min_by(|a, b| heights[*a].total_cmp(&heights[*b])).unwrap_or(0);
        cols[c].push(i);
        heights[c] += beds[i].height() + BOX_GAP;
    }
    (n, cols, heights)
}

fn wall_w(n: usize) -> f32 {
    n as f32 * box_w() + (n - 1) as f32 * COL_GAP
}

fn listed(st: &State) -> Vec<&smooth_platform::apps::App> {
    let mut v: Vec<_> = st.apps.iter().filter(|a| !st.cfg.search.hidden.contains(&a.id)).collect();
    v.sort_by(|a, b| st.app_name(&a.id).to_lowercase().cmp(&st.app_name(&b.id).to_lowercase()));
    v
}
fn rows(st: &State) -> Vec<Row> {
    let names: Vec<(String, String)> = listed(st).iter().map(|a| (st.app_name(&a.id), if st.cfg.search.folders { a.folder.clone() } else { String::new() })).collect();
    let apps: Vec<(&str, &str)> = names.iter().map(|(n, f)| (n.as_str(), f.as_str())).collect();
    applist::rows(&apps, &st.open_folders)
}

/// How high the wall of boxes is.
pub fn height(st: &State) -> f32 {
    if st.tile_apps {
        return rows(st).iter().map(|r| if matches!(r, Row::Letter(_)) { LETTER_H } else { ROW_H }).sum();
    }
    let Some(groups) = st.cfg.bar.start_groups.as_ref() else { return 300.0 };
    let bs = beds(groups);
    let (_, _, heights) = layout(&bs);
    heights.into_iter().fold(0.0, f32::max).max(LEAST)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = st.cfg.bar.start_groups.as_ref().map(|g| col_count(&beds(g))).unwrap_or(2);
    let w = 2.0 * PAD + LEFT + GAP + wall_w(n);
    let room = ctx.h - if st.cfg.search.start_at == StartAt::Middle { (2.0 * crate::layout::strip(st)).max(120.0) } else { 24.0 };
    (w.min(ctx.w - 24.0), (PAD + FIELD + GAP + height(st) + PAD).min(room))
}

/// The left column: the way to all apps and to what is new, and at the bottom the user, the places and the power button.
fn column(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(FOOT);
    a.cut_bottom(10.0);
    let all = if st.tile_apps { tr("Back to tiles") } else { tr("All apps") };
    let mut places: Vec<(char, &'static str, &'static str, Act)> = vec![(if st.tile_apps { g::LEFT } else { g::APPS }, all, all, Act::TileApps(!st.tile_apps))];
    if !st.tile_apps {
        places.push((g::ADD, tr("New group"), tr("New group"), Act::NewGroup));
        places.push((g::GLOBE, tr("Web page"), tr("A tile that opens a page of the web"), Act::NewUrl(st.tile_group().map_or(0, |g| g.id))));
    }
    for (glyph, label, tip, act) in places {
        let b = a.cut_top(36.0);
        ui.p.icon(glyph, b.center(36.0, 36.0), 14.0, c.dim);
        let s = ui.spot(b.inset(4.0, 0.0), label, 14.0, act);
        s.tip = Some(tip.into());
        ui.text(label, rect(b.x + 46.0, b.y, b.w - 50.0, b.h), 13.0, 500, c.text);
        a.cut_top(6.0);
    }

    // The user, then the places, then Windows' settings and the power button.
    let me = foot.cut_left(LEFT - 4.0 * 40.0 - 4.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    let name = Some(st.cfg.general.name.trim()).filter(|n| !n.is_empty()).unwrap_or(&st.user);
    match st.user_picture.as_ref().and_then(|p| st.icon(p)) {
        Some(bm) => ui.p.image(&bm, pic, 15.0, 1.0),
        None => {
            ui.p.fill(pic, 15.0, c.accent);
            let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
            ui.center(&initial, pic, 13.5, 600, c.on_accent);
        }
    }
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    let mut buttons = vec![(g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())), (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power)))];
    if st.cfg.search.places {
        buttons.extend([(g::FILE, tr("Documents"), "shell:Personal"), (g::DOWNLOAD, tr("Downloads"), "shell:Downloads")].map(|(gl, l, at)| (gl, l, Act::Url(at.into()))));
    }
    for (gl, l, act) in buttons {
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
}

pub fn draw(ui: &mut Ui) {
    let (st, _c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    ui.field(a.cut_top(FIELD), Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    a.cut_top(GAP);
    column(ui, a.cut_left(LEFT));
    a.cut_left(GAP);
    let wall = height(st);
    ui.out.body = Some((a, wall));
}

/// The wall of boxes, or the list of all apps: what the body of the panel shows.
pub fn body(ui: &mut Ui) {
    if ui.st.tile_apps {
        return list(ui, ui.p.area());
    }
    let Some(groups) = ui.st.cfg.bar.start_groups.as_ref().cloned() else { return };
    let bs = beds(&groups);
    if bs.is_empty() {
        let mut a = ui.p.area();
        ui.text(tr("Right-click an app to pin it here"), a.cut_top(CELL).inset(6.0, 0.0), 13.0, 400, ui.c.faint);
        return;
    }
    let (n, columns, _) = layout(&bs);
    let mut a = ui.p.area();
    let top = a.y;
    let mut x = a.x;
    for column in columns.iter().take(n) {
        let mut y = top;
        for &i in column {
            let b = &bs[i];
            let h = b.height();
            draw_bed(ui, rect(x, y, box_w(), h), b, &groups);
            y += h + BOX_GAP;
        }
        x += box_w() + COL_GAP;
    }
    a.cut_top(0.0);
}

/// A box: the chips of its tabs (or its name), and inside the tiles of the tab that is open.
fn draw_bed(ui: &mut Ui, r: Rect, b: &Bed, groups: &Groups) {
    let (c, active) = (ui.c, b.active());
    let head = rect(r.x, r.y, r.w, TAB_H);
    if b.tabs.len() > 1 {
        let mut x = r.x;
        for tab in &b.tabs {
            let w = ui.p.measure(&tab.name, 12.5, 600) + 24.0;
            let chip = rect(x, head.y + 3.0, w, TAB_H - 6.0);
            let on = tab.id == active.id;
            let fill = match tab.color.map(|v| rgb(v & 0xffffff)) {
                Some(col) if on => col.mix(Color::WHITE, 0.25).alpha(0.92),
                Some(col) => col.alpha(0.5),
                None if on => c.accent.alpha(0.9),
                None => c.track,
            };
            ui.p.fill(chip, 8.0, fill);
            ui.center(&tab.name, chip, 12.5, if on { 600 } else { 500 }, Color::WHITE.alpha(if on { 1.0 } else { 0.82 }));
            let s = ui.spot(chip, &tab.name, 10.0, Act::TileTab(tab.id));
            s.role = Role::Radio(on);
            s.tip = Some(tab.name.clone());
            x += w + 4.0;
        }
    } else {
        ui.text(&active.name, rect(head.x + 4.0, head.y, head.w - 8.0, head.h - 2.0), 13.0, 600, c.text);
    }
    let body = rect(r.x, r.y + TAB_H, r.w, r.h - TAB_H);
    let fill = match b.tint() {
        Some((col, alpha)) => col.alpha(alpha),
        None => c.card,
    };
    ui.p.fill(body, BOX_R, fill);
    let mut inner = rect(body.x + BOX_PAD, body.y + BOX_PAD, grid_w(), body.h - 2.0 * BOX_PAD);
    grid(ui, &mut inner, active, None, groups);
}

/// The tiles of a group in their cells. The held one leaves its place, and the place it would go to is marked.
fn grid(ui: &mut Ui, a: &mut Rect, g: &TileGroup, folder: Option<u32>, groups: &Groups) {
    let st = ui.st;
    let pins: Vec<Pin> = match folder {
        Some(id) => g.pins.folder(id).map(|f| f.apps.iter().cloned().map(Pin::App).collect()).unwrap_or_default(),
        None => g.pins.0.clone(),
    };
    let drag = st.pin_drag.as_ref().filter(|d| d.board == Some(g.id) && d.folder == folder);
    let (slots, rows) = start::spread(&pins, cols());
    let rows = rows.max(1);
    let at = rect(a.x, a.y, grid_w(), rows as f32 * CELL + (rows - 1) as f32 * CELL_GAP);
    for s in &slots {
        let r = cell_rect(s).offset(at.x, at.y);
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
        let Some(pin) = pins.get(s.pin) else { continue };
        paint(ui, r, pin, groups);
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
        ui.p.fill(r.inset(1.0, 1.0), 10.0, Color::WHITE.alpha(if st.pal.dark { 0.09 } else { 0.35 }));
    }
    let size = if large { 46.0 } else { 34.0 };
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
        let name = rect(r.x + 10.0, r.bottom() - 25.0, r.w - 20.0, 18.0);
        ui.text(&label, name, 12.5, 600, ui.c.text);
    } else {
        let name = rect(r.x + 2.0, r.bottom() - 17.0, r.w - 4.0, 15.0);
        ui.center(&label, name, 10.5, 400, ui.c.text.alpha(0.92));
    }
}

/// The sheet of a folder: its name, renamed in place, and its apps as tiles of a grid of their own.
pub fn folder_size(st: &State, ctx: Ctx) -> (f32, f32) {
    let count = st.start_folder().map_or(0, |f| f.apps.len());
    let cols = cols();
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
    let rows = f.apps.len().div_ceil(cols()).max(1) as f32;
    ui.out.body = Some((a, rows * CELL + (rows - 1.0) * CELL_GAP));
}

pub fn folder_body(ui: &mut Ui) {
    let Some(f) = ui.st.start_folder() else { return };
    let Some(groups) = ui.st.cfg.bar.start_groups.as_ref() else { return };
    let Some(g) = groups.list.iter().find(|g| g.pins.folder(f.id).is_some()) else { return };
    let mut a = ui.p.area();
    grid(ui, &mut a, g, Some(f.id), groups);
}

/// All apps below one another, with their letters, as in the Start panel.
fn list(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let all = listed(st);
    for row in rows(st) {
        let h = if matches!(row, Row::Letter(_)) { LETTER_H } else { ROW_H };
        let r = a.cut_top(h).inset(2.0, 1.0);
        let (pic, text) = (rect(r.x + 10.0, r.cy() - 13.0, 26.0, 26.0), rect(r.x + 46.0, r.y, r.w - 56.0, r.h));
        match row {
            Row::Letter(l) => {
                ui.text(&l.to_string(), rect(r.x + 12.0, r.y, 40.0, r.h), 12.5, 600, c.dim);
            }
            Row::Folder { name, open, .. } => {
                let s = ui.spot(r, &name, 12.0, Act::AppFolder(name.clone()));
                s.tip = Some(name.clone());
                ui.p.icon(g::FOLDER, pic, 20.0, c.accent);
                ui.p.icon(if open { g::UP } else { g::DOWN }, rect(r.right() - 34.0, r.y, 24.0, r.h), 11.0, c.dim);
                ui.text(&name, text, 13.0, 600, c.text);
            }
            Row::App { at, inside } => {
                let app = &all[at];
                let by = if inside { 32.0 } else { 0.0 };
                let r = rect(r.x + by, r.y, r.w - by, r.h);
                ui.spot(r, &st.app_name(&app.id), 12.0, Act::Launch(app.id.clone())).alt = Act::Open(What::Menu(Menu::StartApp(app.id.clone())));
                ui.picture(&IconRef::App(app.id.clone()), pic.offset(by, 0.0));
                ui.text(&st.app_name(&app.id), text.offset(by, 0.0), 13.0, 400, c.text);
            }
        }
    }
}