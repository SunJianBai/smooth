//! Start with tiles in groups, as the Start menu of Windows 10 had them: a narrow column of places on the left, the
//! groups of tiles on the right. Tiles are dragged inside their group; a group is named, moved and filled from its heading.
use crate::state::*;
use crate::ui::*;
use smooth_core::applist::{self, Row};
use smooth_core::config::StartAt;
use smooth_core::i18n::tr;
use smooth_core::start::{self, Pin, Slot, Target, Tile, TileGroup};
use smooth_core::{rect, Rect};

const PAD: f32 = 16.0;
const FIELD: f32 = 48.0;
const GAP: f32 = 14.0;
/// The column of places and the user.
const LEFT: f32 = 196.0;
/// A small tile; a large one takes two by two.
pub const CELL: f32 = 74.0;
const CELL_GAP: f32 = 6.0;
const HEAD: f32 = 32.0;
const GROUP_GAP: f32 = 20.0;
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
/// The rect of a tile in the grid of its group, counted in cells.
fn cell_rect(s: &Slot) -> Rect {
    rect(s.col as f32 * (CELL + CELL_GAP), s.row as f32 * (CELL + CELL_GAP), s.w as f32 * CELL + (s.w - 1) as f32 * CELL_GAP, s.h as f32 * CELL + (s.h - 1) as f32 * CELL_GAP)
}
fn grid_height(g: &TileGroup) -> f32 {
    let (_, rows) = start::spread(&g.pins.0, cols());
    let rows = rows.max(1);
    rows as f32 * CELL + (rows - 1) as f32 * CELL_GAP
}
/// How high the groups are, all of them.
pub fn height(st: &State) -> f32 {
    if st.tile_apps {
        return rows(st).iter().map(|r| if matches!(r, Row::Letter(_)) { LETTER_H } else { ROW_H }).sum();
    }
    let Some(groups) = st.cfg.bar.start_groups.as_ref() else { return 300.0 };
    groups.list.iter().map(|g| HEAD + grid_height(g) + GROUP_GAP).sum::<f32>()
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

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let w = 2.0 * PAD + LEFT + GAP + grid_w();
    let room = ctx.h - if st.cfg.search.start_at == StartAt::Middle { (2.0 * crate::layout::strip(st)).max(120.0) } else { 24.0 };
    (w.min(ctx.w - 24.0), (PAD + FIELD + GAP + height(st).max(LEAST) + PAD).min(room))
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
    ui.out.body = Some((a, height(st)));
}

/// The groups, or the list of all apps: what the body of the panel shows.
pub fn body(ui: &mut Ui) {
    if ui.st.tile_apps {
        return list(ui, ui.p.area());
    }
    let Some(groups) = ui.st.cfg.bar.start_groups.as_ref().cloned() else { return };
    let mut a = ui.p.area();
    if groups.list.is_empty() {
        ui.text(tr("Right-click an app to pin it here"), a.cut_top(CELL).inset(6.0, 0.0), 13.0, 400, ui.c.faint);
    }
    for (n, g) in groups.list.iter().enumerate() {
        group(ui, &mut a, g, n == 0, n + 1 == groups.list.len());
        a.cut_top(GROUP_GAP);
    }
}

/// One group: its heading with the means to move it, and the grid of its tiles.
fn group(ui: &mut Ui, a: &mut Rect, g: &TileGroup, first: bool, last: bool) {
    let (st, c) = (ui.st, ui.c);
    let mut head = a.cut_top(HEAD);
    let mut tools = head.cut_right(78.0);
    head.cut_right(4.0);
    for (on, glyph, tip, act) in [
        (!first, g::LEFT, tr("Move group left"), Act::MoveGroup(g.id, -1)),
        (!last, g::RIGHT, tr("Move group right"), Act::MoveGroup(g.id, 1)),
        (true, g::MORE, tr("More"), Act::Open(What::Menu(Menu::TileGroup(g.id)))),
    ] {
        let b = tools.cut_left(26.0);
        ui.icon_button(b.center(20.0, 20.0), glyph, tip, if on { act } else { Act::None }).tip = on.then(|| tip.into());
    }
    if st.rename == Some(g.id) && st.field == Some(Field::GroupName) {
        ui.field(head.inset(0.0, 1.0), Field::GroupName, tr("Group name"), None, 14.0);
    } else {
        let width = (ui.p.measure(&g.name, 13.0, 600) + 24.0).clamp(60.0, head.w);
        let title = head.center(width, head.h);
        let s = ui.spot(title.inset(-4.0, 0.0), &g.name, 10.0, Act::EditGroup(g.id));
        s.alt = Act::Open(What::Menu(Menu::TileGroup(g.id)));
        s.tip = Some(tr("Rename").into());
        ui.text(&g.name, title.inset(6.0, 0.0), 13.0, 600, c.text);
    }
    grid(ui, a, g, None);
}

/// The tiles of a group in their cells. The held one leaves its place, and the place it would go to is marked.
fn grid(ui: &mut Ui, a: &mut Rect, g: &TileGroup, folder: Option<u32>) {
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
        paint(ui, r, pin);
    }
    if let Some(d) = drag {
        match d.target {
            Target::Insert => {
                if let Some(r) = ui.out.pin_cells.get(d.gap) {
                    ui.chosen(r.inset(3.0, 3.0), 12.0, 0.14);
                }
            }
            Target::Group(i) | Target::Wait(i) => {
                if let Some(r) = ui.out.pin_cells.get(i) {
                    ui.p.stroke(r.inset(2.0, 2.0), 12.0, 2.0, ui.c.accent);
                }
            }
            _ => {}
        }
    }
    a.cut_top(at.h);
}

fn paint(ui: &mut Ui, r: Rect, pin: &Pin) {
    let st = ui.st;
    let large = pin.large();
    ui.plate(r, 12.0, ui.c.card);
    let q = r.inset(6.0, 5.0);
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
    let icon = if large { q.center(q.w.min(q.h) * 0.40, q.w.min(q.h) * 0.40).offset(0.0, -12.0) } else { q.center(40.0, 40.0).offset(0.0, -5.0) };
    match pin {
        Pin::App(id) => ui.picture(&IconRef::App(id.clone()), icon),
        Pin::Large { app } => ui.picture(&IconRef::App(app.clone()), icon),
        Pin::Folder(f) => {
            if let Some(f) = st.start_folder_of(f.id) {
                super::start::folder_icon(ui, icon, f.apps.iter().map(String::as_str));
            }
        }
        Pin::Url(_) => super::start::url_icon(ui, icon),
    }
    let name = if large { rect(r.x + 10.0, r.bottom() - 26.0, r.w - 20.0, 18.0) } else { rect(r.x + 4.0, r.bottom() - 22.0, r.w - 8.0, 18.0) };
    if large {
        ui.text(&label, name, 12.5, 600, ui.c.text);
    } else {
        ui.center(&label, name, 11.5, 400, ui.c.text);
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
    grid(ui, &mut a, g, Some(f.id));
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
