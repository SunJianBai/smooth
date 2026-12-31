//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::config::{AtRest, Bar, Calendar, Config, DateShows, Detail, Engine, TilesCfg};
use smooth_core::i18n::tr;
use smooth_core::jumps;
use smooth_core::removal::{self, Remove};
use smooth_core::start::{Pin, Tile};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};
use smooth_platform::stats::{may_end, Process};
use crate::views::tiles::rail_place;
use smooth_platform::util;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// And one below it that says more.
const NOTE: char = '\u{1}';
const NOTE_H: f32 = 22.0;
/// Leaves the place of the icon empty.
const NONE: char = '\0';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
pub fn ending(st: &State, p: &Process) -> String {
    tr("End {}?").replace("{}", &st.app_name(&p.exe))
}
/// What can be done with a program from a list of the hungriest: nothing with most of what belongs to Windows.
pub fn program(p: &Process) -> Option<Act> {
    p.exe.contains('\\').then(|| Act::Open(What::Menu(Menu::Program(p.clone()))))
}
/// The name of a location in the far-left rail.
fn rail_label(id: &str) -> String {
    match id {
        "documents" => tr("Documents").into(),
        "downloads" => tr("Downloads").into(),
        "pictures" => tr("Pictures").into(),
        "command" => tr("Command prompt").into(),
        "control" => tr("Control Panel").into(),
        "settings" => tr("Settings").into(),
        "run" => tr("Run").into(),
        "all_apps" => tr("All apps").into(),
        "this_pc" => tr("This PC").into(),
        "music" => tr("Music").into(),
        "terminal" => tr("Terminal").into(),
        "windows_update" => tr("Windows Update").into(),
        "explorer" => tr("File Explorer").into(),
        "|" => tr("Separator").into(),
        _ => id.to_string(),
    }
}
fn items(st: &State, ctx: Ctx, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    let says = |glyph, label| Some(Item { glyph, label, act: Act::None, bad: false });
    match m {
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, ctx.monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            // Above the rest, as on the taskbar of Windows. The other lines need about 400 pixels.
            let most = (((ctx.h - 480.0) / ROW) as usize).clamp(3, 12);
            for group in jumps::fit(&st.jumps, most, &["New window", tr("New window")]) {
                let glyph = if group.title.is_empty() { g::RIGHT } else { g::CLOCK };
                if !group.title.is_empty() {
                    v.push(i(QUESTION, &group.title, Act::None));
                }
                let act = |j: &jumps::Jump| if j.exe.is_empty() { Act::Document(id.clone(), j.args.clone()) } else { Act::Jump(j.exe.clone(), j.args.clone()) };
                v.extend(group.jumps.iter().map(|j| i(glyph, &j.label, act(j))));
                v.push(None);
            }
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if st.in_tray {
                let (k, on) = (id.clone(), st.cfg.bar.by_tray.contains(id));
                let act = Act::Set(std::rc::Rc::new(move |c: &mut Config| if on { c.bar.by_tray.retain(|x| *x != k) } else { c.bar.by_tray.push(k.clone()) }));
                v.push(i(if on { g::CHECK } else { NONE }, tr("Open by its tray icon"), act));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())));
            if st.cfg.bar.icons.contains_key(id) {
                v.push(i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())));
            }
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
                // Last, where Windows has it.
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
            }
            v
        }
        Menu::One(id, window) => {
            let mut v = items(st, ctx, &Menu::App(id.clone()));
            if st.windows_on(id, ctx.monitor).len() > 1 {
                v.push(i(g::CLOSE, tr("Close window"), Act::CloseWindow(*window)));
            }
            v
        }
        Menu::StartApp(id) => {
            let mut v = vec![
                i(g::PIN, tr("Pin to Start"), Act::Open(What::Menu(Menu::PinToGroups(id.clone())))),
                i(g::MORE, tr("More"), Act::Open(What::Menu(Menu::AppMore(id.clone())))),
            ];
            if matches!(st.app(id).map(|a| &a.remove), Some(Remove::Entry(_) | Remove::Package(_) | Remove::Steam(_))) {
                v.push(bad(g::DELETE, tr("Uninstall"), Act::Open(What::Menu(Menu::Uninstall(id.clone())))));
            }
            v.push(None);
            let toggles = |v: &mut Vec<Option<Item>>| {
                let row = |label: &str, on: bool, act: Act| Some(Item { glyph: if on { g::CHECK } else { NONE }, label: label.into(), act, bad: false });
                v.push(row(tr("Show suggested apps"), st.cfg.tiles.show_suggested, Act::Set(std::rc::Rc::new(|c: &mut Config| c.tiles.show_suggested ^= true))));
                v.push(row(tr("Show recently installed apps"), st.cfg.tiles.show_recent_installed, Act::Set(std::rc::Rc::new(|c: &mut Config| c.tiles.show_recent_installed ^= true))));
                v.push(row(tr("Enable all app search"), st.cfg.search.all_apps, Act::Set(std::rc::Rc::new(|c: &mut Config| c.search.all_apps ^= true))));
                v.push(row(tr("Show flat list without folders"), st.cfg.tiles.hide_folders_in_all_apps, Act::Set(std::rc::Rc::new(|c: &mut Config| c.tiles.hide_folders_in_all_apps ^= true))));
                v.push(row(tr("Show hidden items list"), st.cfg.tiles.show_hidden_items, Act::Set(std::rc::Rc::new(|c: &mut Config| c.tiles.show_hidden_items ^= true))));
            };
            toggles(&mut v);
            v
        }
        Menu::AppListSettings => {
            let mut v = vec![];
            let row = |label: &str, on: bool, act: Act| Some(Item { glyph: if on { g::CHECK } else { NONE }, label: label.into(), act, bad: false });
            v.push(row(tr("Show suggested apps"), st.cfg.tiles.show_suggested, Act::Set(std::rc::Rc::new(|c: &mut Config| c.tiles.show_suggested ^= true))));
            v.push(row(tr("Show recently installed apps"), st.cfg.tiles.show_recent_installed, Act::Set(std::rc::Rc::new(|c: &mut Config| c.tiles.show_recent_installed ^= true))));
            v.push(row(tr("Enable all app search"), st.cfg.search.all_apps, Act::Set(std::rc::Rc::new(|c: &mut Config| c.search.all_apps ^= true))));
            v.push(row(tr("Show flat list without folders"), st.cfg.tiles.hide_folders_in_all_apps, Act::Set(std::rc::Rc::new(|c: &mut Config| c.tiles.hide_folders_in_all_apps ^= true))));
            v.push(row(tr("Show hidden items list"), st.cfg.tiles.show_hidden_items, Act::Set(std::rc::Rc::new(|c: &mut Config| c.tiles.show_hidden_items ^= true))));
            v
        }
        Menu::AppMore(id) => {
            let mut v = vec![];
            let pinned = st.pins().iter().any(|p| p == id);
            v.push(if pinned { i(g::UNPIN, tr("Unpin from taskbar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to taskbar"), Act::Pin(id.clone())) });
            if !id.starts_with("steam:") {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            if st.app(id).is_some_and(|a| !a.target.is_empty()) {
                v.push(i(g::LINK, tr("Create shortcut on desktop"), Act::ShortcutDesktop(id.clone())));
            }
            v.push(i(g::HIDE, tr("Hide from apps"), Act::HideApp(id.clone())));
            v
        }
        Menu::PinToGroups(id) => {
            let mut v = vec![];
            let app = id.clone();
            v.push(i(g::ADD, tr("To new group"), Act::Set(std::rc::Rc::new(move |c: &mut Config| {
                if let Some(gs) = c.bar.start_groups.as_mut() {
                    let gid = gs.new_group(&tr("Group"));
                    if let Some(g) = gs.group_mut(gid) {
                        g.pins.set_pin(&app, true);
                    }
                    gs.open_tab(gid);
                }
            }))));
            if let Some(gs) = st.cfg.bar.start_groups.as_ref() {
                for g in &gs.list {
                    let gid = g.id;
                    let app = id.clone();
                    let has = g.pins.contains(id);
                    v.push(i(if has { g::CHECK } else { NONE }, &g.name, Act::Set(std::rc::Rc::new(move |c: &mut Config| {
                        if let Some(g) = c.bar.start_groups.as_mut().and_then(|gs| gs.group_mut(gid)) {
                            g.pins.set_pin(&app, true);
                            g.places = None;
                        }
                    }))));
                }
            }
            v
        }
        Menu::Stack(..) | Menu::UrlPrompt(_) => vec![],
        Menu::Letters => vec![],
        Menu::StartFolder(id) => {
            let mut v = vec![i(g::FOLDER, tr("Open folder"), Act::StartTile(smooth_core::start::Tile::Folder(*id))), i(g::EDIT, tr("Rename"), Act::EditFolder(*id))];
            if st.cfg.bar.start_groups.as_ref().and_then(|g| g.folder(*id)).is_some_and(|f| !f.apps.is_empty()) {
                v.push(i(g::WINDOW, tr("Launch all in folder"), Act::LaunchFolder(*id)));
            }
            v.push(i(g::FOLDER, tr("Change folder"), Act::ChangeFolder(*id)));
            v.push(i(g::REFRESH, tr("Reload contents"), Act::ReloadFolder(*id)));
            v.push(i(g::APPS, tr("Ungroup"), Act::Ungroup(*id)));
            v
        }
        Menu::StartTile(tile) => {
            let mut v = vec![];
            let groups = st.cfg.bar.start_groups.as_ref();
            let here = groups.and_then(|g| {
                let holds = |gr: &smooth_core::start::TileGroup| match tile {
                    Tile::App(id) => gr.pins.contains(id),
                    Tile::Folder(id) => gr.pins.folder(*id).is_some(),
                    Tile::Url(id) => gr.pins.0.iter().any(|p| matches!(p, Pin::Url(u) if u.id == *id)),
                };
                g.list.iter().find(|gr| gr.open && holds(gr)).or_else(|| g.list.iter().find(|gr| holds(gr)))
            });
            let Tile::App(id) = tile else { return vec![] };
            v.push(i(g::UNPIN, tr("Unpin from Start menu"), Act::StartPin(id.clone(), false)));
            let gid = here.map_or(0, |g| g.id);
            v.push(i(g::MORE, tr("Resize"), Act::Open(What::Menu(Menu::TileResize(gid, tile.clone())))));
            v.push(i(g::PICTURE, tr("Icon"), Act::Open(What::Menu(Menu::TileIcon(tile.clone())))));
            let tk = tile.key();
            let cur = st.cfg.tiles.labels.get(&tk).cloned().unwrap_or_else(|| st.app(id).map(|a| a.name.clone()).unwrap_or_else(|| id.clone()));
            v.push(i(g::EDIT, tr("Rename…"), Act::EditTile(tk, cur)));
            v.push(i(g::MORE, tr("More"), Act::Open(What::Menu(Menu::TileMore(tile.clone())))));
            if matches!(st.app(id).map(|a| &a.remove), Some(Remove::Entry(_) | Remove::Package(_) | Remove::Steam(_))) {
                v.push(bad(g::DELETE, tr("Uninstall"), Act::Open(What::Menu(Menu::Uninstall(id.clone())))));
            }
            if let Some(g) = here {
                v.push(i(g::SETTINGS, tr("Group settings"), Act::Open(What::Menu(Menu::TileGroup(g.id)))));
            }
            let id = match tile { Tile::App(id) => id, _ => unreachable!() };
            let most = (((ctx.h - 480.0) / ROW) as usize).clamp(3, 10);
            let tasks: Vec<_> = jumps::fit(&st.jumps, most, &[])
                .into_iter()
                .filter(|g| g.title.is_empty())
                .flat_map(|g| g.jumps)
                .collect();
            if !tasks.is_empty() {
                v.push(None);
                v.push(i(QUESTION, tr("Tasks"), Act::None));
                for j in tasks {
                    let act = if j.exe.is_empty() { Act::Document(id.clone(), j.args.clone()) } else { Act::Jump(j.exe.clone(), j.args.clone()) };
                    v.push(i(g::RIGHT, &j.label, act));
                }
            }
            v
        }
        Menu::TileMore(tile) => {
            let Tile::App(id) = tile else { return vec![] };
            let mut v = vec![];
            let pinned = st.pins().iter().any(|p| p == id);
            v.push(if pinned { i(g::UNPIN, tr("Unpin from taskbar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to taskbar"), Act::Pin(id.clone())) });
            if !id.starts_with("steam:") {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            if let Some(app) = st.app(id).filter(|a| !a.target.is_empty()) {
                v.push(i(g::FOLDER, tr("Open file location"), Act::Reveal(app.target.clone())));
                v.push(i(g::LINK, tr("Create shortcut on desktop"), Act::ShortcutDesktop(id.clone())));
            }
            v
        }
        Menu::TileResize(gid, tile) => {
            let gid = *gid;
            let tile = tile.clone();
            let cur = st
                .cfg
                .bar
                .start_groups
                .as_ref()
                .and_then(|gs| gs.group(gid))
                .and_then(|g| g.pins.0.iter().find(|p| p.matches(&tile)))
                .map_or(0, |p| match p {
                    Pin::Medium { .. } => 1,
                    Pin::Wide { .. } => 2,
                    Pin::Large { .. } => 3,
                    _ => 0,
                });
            let mut v = vec![];
            for (size, label) in [(0u8, tr("Small")), (1, tr("Medium")), (2, tr("Wide")), (3, tr("Large"))] {
                let t = tile.clone();
                v.push(i(if cur == size { g::CHECK } else { NONE }, label, Act::ResizeTileTo(gid, t, size)));
            }
            v
        }
        Menu::TileIcon(tile) => {
            let tk = tile.key();
            let imgkey = format!("tileimg:{tk}");
            let has_img = st.cfg.bar.icons.contains_key(&imgkey);
            let stretched = st.cfg.tiles.tile_stretched.contains(&tk);
            let set_stretch = {
                let tk = tk.clone();
                Act::Set(std::rc::Rc::new(move |c: &mut Config| {
                    if !c.tiles.tile_stretched.remove(&tk) {
                        c.tiles.tile_stretched.insert(tk.clone());
                    }
                }))
            };
            let reset = {
                let tk = tk.clone();
                Act::Set(std::rc::Rc::new(move |c: &mut Config| {
                    c.bar.icons.remove(&format!("tileimg:{tk}"));
                    c.tiles.tile_colors.remove(&tk);
                    c.tiles.tile_stretched.remove(&tk);
                }))
            };
            let mut v = vec![
                i(g::BRUSH, tr("Colour"), Act::Open(What::Menu(Menu::TilePalette(tile.clone())))),
                i(g::SLIDERS, tr("Transparency"), Act::Open(What::Menu(Menu::TileAlpha(tile.clone())))),
            ];
            if has_img {
                v.push(i(g::PICTURE, tr("Pick custom tile image..."), Act::ChooseIcon(imgkey)));
                v.push(i(if stretched { g::CHECK } else { NONE }, tr("Stretch to fill"), set_stretch));
                v.push(i(g::RESTART, tr("Reset to default"), reset));
            } else {
                v.push(i(g::PICTURE, tr("Pick custom tile image..."), Act::ChooseIcon(imgkey)));
            }
            v
        }
        Menu::TileGroup(id) => {
            let gid = *id;
            let reset_group = gid;
            vec![
                i(g::EDIT, tr("Rename"), Act::EditGroup(gid)),
                i(g::ADD, tr("New"), Act::Open(What::Menu(Menu::GroupNew(gid)))),
                i(g::DELETE, tr("Delete"), Act::Open(What::Menu(Menu::GroupDelete(gid)))),
                i(g::BRUSH, tr("Appearance"), Act::Open(What::Menu(Menu::GroupAppearance(gid)))),
                i(g::WINDOW, tr("Move"), Act::Open(What::Menu(Menu::GroupMove(gid)))),
                i(g::MORE, tr("Group widths"), Act::Open(What::Menu(Menu::GroupWidths(gid)))),
                i(g::REFRESH, tr("Refresh icons"), Act::RefreshIcons),
                i(g::REFRESH, tr("Reset icon positions"), Act::Set(std::rc::Rc::new(move |c: &mut Config| {
                    if let Some(g) = c.bar.start_groups.as_mut().and_then(|g| g.group_mut(reset_group)) {
                        g.places = None;
                    }
                }))),
            ]
        }
        Menu::GroupNew(gid) => {
            let gid = *gid;
            vec![
                i(g::ADD, tr("Group"), Act::Open(What::Menu(Menu::GroupNewGroups(gid)))),
                i(g::ADD, tr("Tab"), Act::Open(What::Menu(Menu::GroupNewTabs(gid)))),
                None,
                i(g::ADD, tr("Pin file..."), Act::AddTiles(gid)),
                i(g::FOLDER, tr("Pin folder..."), Act::AddFolderTile(gid)),
                i(g::GLOBE, tr("Pin website..."), Act::NewUrl(gid)),
            ]
        }
        Menu::GroupNewGroups(gid) => {
            let gid = *gid;
            vec![
                i(g::ADD, tr("Add group"), Act::NewGroup),
                i(g::FOLDER, tr("Add folder as group"), Act::Open(What::Menu(Menu::GroupFolderAs(gid, false)))),
            ]
        }
        Menu::GroupNewTabs(gid) => {
            let gid = *gid;
            vec![
                i(g::ADD, tr("Add blank tab"), Act::NewTab(gid)),
                i(g::FOLDER, tr("Add a folder as tab"), Act::Open(What::Menu(Menu::GroupFolderAs(gid, true)))),
            ]
        }
        Menu::GroupFolderAs(gid, tab) => {
            let gid = *gid;
            let tab = *tab;
            vec![i(g::FOLDER, tr("Add folder..."), if tab { Act::AddFolderTab(gid) } else { Act::AddFolderGroup(gid) })]
        }
        Menu::GroupDelete(gid) => {
            let gid = *gid;
            let multi = st.cfg.bar.start_groups.as_ref().is_some_and(|gs| {
                let tabs = gs.group(gid).and_then(|g| g.bed).map_or(1, |b| gs.list.iter().filter(|x| x.bed == Some(b)).count());
                tabs > 1
            });
            let mut v = vec![bad(g::DELETE, tr("Delete group and all tabs"), Act::DeleteGroupTabs(gid))];
            if multi {
                v.push(bad(g::DELETE, tr("Delete this tab"), Act::RemoveTab(gid)));
            }
            v
        }
        Menu::GroupMove(gid) => {
            let gid = *gid;
            let mut v = vec![];
            if let Some(groups) = st.cfg.bar.start_groups.as_ref() {
                let tabs: Vec<u32> = match groups.group(gid).and_then(|g| g.bed) {
                    Some(bed) => groups.list.iter().filter(|x| x.bed == Some(bed)).map(|x| x.id).collect(),
                    None => vec![gid],
                };
                let k = tabs.iter().position(|x| *x == gid).unwrap_or(0);
                let multi = tabs.len() > 1;
                v.push(i(if multi && k > 0 { g::LEFT } else { NONE }, tr("Move tab left"), if multi && k > 0 { Act::MoveTab(gid, -1) } else { Act::None }));
                v.push(i(if multi && k + 1 < tabs.len() { g::RIGHT } else { NONE }, tr("Move tab right"), if multi && k + 1 < tabs.len() { Act::MoveTab(gid, 1) } else { Act::None }));
                v.push(i(if multi { g::BACK } else { NONE }, tr("Detach tab from tab group"), if multi { Act::DetachTab(gid) } else { Act::None }));
            }
            v
        }
        Menu::GroupAppearance(gid) => {
            let gid = *gid;
            let group = st.cfg.bar.start_groups.as_ref().and_then(|gs| gs.group(gid));
            let has_color = group.and_then(|g| g.color).is_some();
            let shadows = group.and_then(|g| g.text_shadows).unwrap_or(false);
            let invert = group.and_then(|g| g.invert_text).unwrap_or(false);
            let hide_text = group.and_then(|g| g.hide_text).unwrap_or(false);
            let multi = group.and_then(|g| g.bed).is_some_and(|b| st.cfg.bar.start_groups.as_ref().is_some_and(|gs| gs.list.iter().filter(|x| x.bed == Some(b)).count() > 1));
            let toggle = |on: bool, set: fn(&mut smooth_core::start::TileGroup, bool)| -> Act {
                Act::Set(std::rc::Rc::new(move |c: &mut Config| {
                    if let Some(g) = c.bar.start_groups.as_mut().and_then(|ga| ga.group_mut(gid)) {
                        set(g, !on);
                    }
                }))
            };
            vec![
                i(g::BRUSH, tr("Group colour"), Act::Open(What::Menu(Menu::GroupPalette(gid)))),
                i(g::BRUSH, tr("Transparency"), if has_color { Act::Open(What::Menu(Menu::GroupAlpha(gid))) } else { Act::None }),
                i(g::MORE, if multi { tr("Current tab row count") } else { tr("Group row count") }, Act::Open(What::Menu(Menu::GroupRows(gid)))),
                None,
                i(if shadows { g::CHECK } else { NONE }, tr("Enable text shadows"), toggle(shadows, |g, v| g.text_shadows = Some(v))),
                i(if invert { g::CHECK } else { NONE }, tr("Invert text colour"), toggle(invert, |g, v| g.invert_text = Some(v))),
                i(if hide_text { g::CHECK } else { NONE }, tr("Hide icon text"), toggle(hide_text, |g, v| g.hide_text = Some(v))),
            ]
        }
        Menu::GroupAlpha(gid) => {
            let gid = *gid;
            let now = st.cfg.bar.start_groups.as_ref().and_then(|gs| gs.group(gid)).and_then(|g| g.color).map_or(0.2, |c| ((c >> 24) & 0xff) as f32 / 255.0);
            let set = |alpha: f32| -> Act {
                Act::Set(std::rc::Rc::new(move |c: &mut Config| {
                    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
                    if let Some(g) = c.bar.start_groups.as_mut().and_then(|gs| gs.group_mut(gid)) {
                        if let Some(col) = g.color {
                            g.color = Some((a << 24) | (col & 0x00ff_ffff));
                        }
                    }
                }))
            };
            [
                ("Solid", 1.0f32),
                ("10%", 0.9),
                ("20%", 0.8),
                ("33%", 0.67),
                ("50%", 0.5),
                ("66%", 0.34),
                ("80%", 0.2),
                ("90%", 0.1),
            ]
            .into_iter()
            .map(|(label, alpha)| i(if (now - alpha).abs() < 0.025 { g::CHECK } else { NONE }, tr(label), set(alpha)))
            .collect()
        }
        Menu::TileAlpha(tile) => {
            let tk = tile.key();
            let now = st.cfg.tiles.tile_colors.get(&tk).map_or(1.0, |c| ((c >> 24) & 0xff) as f32 / 255.0);
            let mut v = vec![];
            for (label, alpha) in [("Solid", 1.0f32), ("10%", 0.9), ("20%", 0.8), ("33%", 0.67), ("50%", 0.5), ("66%", 0.34), ("80%", 0.2), ("90%", 0.1)] {
                let tk = tk.clone();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut Config| {
                    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
                    let base = c.tiles.tile_colors.get(&tk).copied().unwrap_or(0x00ff_ffff);
                    c.tiles.tile_colors.insert(tk.clone(), (a << 24) | (base & 0x00ff_ffff));
                }));
                v.push(i(if (now - alpha).abs() < 0.025 { g::CHECK } else { NONE }, tr(label), act));
            }
            v
        }
        Menu::GroupPalette(_) | Menu::GroupCustomColor(_) | Menu::TilePalette(_) | Menu::TileCustomColor(_) => vec![],
        Menu::RailItem(index) => {
            let index = *index;
            let items = st.cfg.tiles.rail_items();
            let mut v = vec![];
            if let Some(id) = items.get(index).filter(|id| id.as_str() != "|") {
                let (_, label, act) = rail_place(st, id);
                v.push(i(g::WINDOW, &label, act));
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Remove from this list"), Act::Set(std::rc::Rc::new(move |c: &mut Config| {
                let mut list = c.tiles.rail_items();
                if index < list.len() {
                    list.remove(index);
                    c.tiles.rail = Some(list);
                }
            }))));
            v
        }
        Menu::RailAdd => {
            let now = st.cfg.tiles.rail_items();
            let mut v = vec![];
            for id in TilesCfg::RAIL_ALL {
                if !now.iter().any(|x| x == id) {
                    let id = id.to_string();
                    let label = rail_label(&id);
                    v.push(i(g::ADD, &label, Act::Set(std::rc::Rc::new(move |c: &mut Config| {
                        let mut list = c.tiles.rail_items();
                        if !list.contains(&id) {
                            list.push(id.clone());
                            c.tiles.rail = Some(list);
                        }
                    }))));
                }
            }
            if !v.is_empty() {
                v.push(None);
            }
            v.push(i(g::REFRESH, tr("Reset default"), Act::Set(std::rc::Rc::new(|c: &mut Config| c.tiles.rail = None))));
            v
        }
        Menu::RailUser => {
            let hide_user = st.cfg.tiles.rail_hide_user;
            let picture = st.cfg.tiles.rail_user_picture;
            vec![
                i(if hide_user { g::CHECK } else { NONE }, tr("Hide username and icon from menu"), Act::Set(std::rc::Rc::new(move |c: &mut Config| c.tiles.rail_hide_user ^= true))),
                i(if picture { g::CHECK } else { NONE }, tr("Show user picture"), Act::Set(std::rc::Rc::new(move |c: &mut Config| c.tiles.rail_user_picture ^= true))),
            ]
        }
        Menu::GroupRows(gid) => {
            let gid = *gid;
            let now = st.cfg.bar.start_groups.as_ref().and_then(|gs| gs.group(gid)).and_then(|g| g.rows);
            let set = |to: Option<u8>| -> Act {
                Act::Set(std::rc::Rc::new(move |c: &mut Config| {
                    if let Some(g) = c.bar.start_groups.as_mut().and_then(|ga| ga.group_mut(gid)) {
                        g.rows = to;
                        g.places = None;
                    }
                }))
            };
            let mut v = vec![i(if now.is_none() { g::CHECK } else { NONE }, tr("Automatic"), set(None))];
            for n in (1u8..=10).chain([12, 14, 16, 18, 20]) {
                let label = if n == 1 { tr("1 row").to_string() } else { tr("{} rows").replacen("{}", &n.to_string(), 1) };
                v.push(i(if now == Some(n) { g::CHECK } else { NONE }, &label, set(Some(n))));
            }
            v
        }
        Menu::GroupWidths(gid) => {
            let gid = *gid;
            let now = st.cfg.bar.start_groups.as_ref().and_then(|gs| gs.group(gid)).map_or(st.cfg.tiles.cols as u8, |g| g.width.unwrap_or(st.cfg.tiles.cols as u8));
            [6u8, 8, 10, 12, 14, 16]
                .into_iter()
                .map(|n| {
                    let label = tr("{} small icons wide").replacen("{}", &n.to_string(), 1);
                    i(if now == n { g::CHECK } else { NONE }, &label, Act::Set(std::rc::Rc::new(move |c: &mut Config| {
                        if let Some(gs) = c.bar.start_groups.as_mut() {
                            gs.set_width(gid, n);
                        }
                    })))
                })
                .collect()
        }
        Menu::TileBlank => {
            let gid = st.tile_group().map(|g| g.id).or_else(|| st.cfg.bar.start_groups.as_ref().and_then(|gs| gs.list.first().map(|g| g.id)));
            let mut v = vec![];
            if let Some(gid) = gid {
                v.push(i(g::ADD, tr("New"), Act::Open(What::Menu(Menu::GroupNew(gid)))));
                v.push(i(g::REFRESH, tr("Refresh icons"), Act::RefreshIcons));
                let reset = gid;
                v.push(i(g::REFRESH, tr("Reset icon positions"), Act::Set(std::rc::Rc::new(move |c: &mut Config| {
                    if let Some(g) = c.bar.start_groups.as_mut().and_then(|g| g.group_mut(reset)) {
                        g.places = None;
                    }
                }))));
            } else {
                v.push(i(g::ADD, tr("New group"), Act::NewGroup));
            }
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::Program(p) => {
            let mut v = vec![i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.exe.clone()))];
            if may_end(p) {
                v.extend([None, bad(g::STOP, tr("End task"), Act::Open(What::Menu(Menu::End(p.clone()))))]);
            }
            v
        }
        Menu::Reset(p) => {
            let (what, keys) = super::settings::reset(*p);
            let does = Act::Set(std::rc::Rc::new(move |c| *c = c.reset(&keys)));
            vec![says(QUESTION, what.into()), says(NOTE, tr("What you pinned, hid or named stays").into()), None, bad(g::RESTART, tr("Reset"), does), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::End(p) => {
            let lost = says(NOTE, tr("What is not saved in it is lost").into());
            vec![says(QUESTION, ending(st, p)), lost, None, bad(g::STOP, tr("End task"), Act::EndProgram(p.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))];
            // The search finds files that are on no list.
            if st.recent.iter().any(|r| r.1.eq_ignore_ascii_case(path)) {
                v.extend([None, i(g::CLOSE, tr("Remove from the list"), Act::Unlist(path.clone()))]);
            }
            v
        }
        Menu::Bar => {
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update Smooth-S"), Act::Open(What::Update)), None];
            }
            if !super::bar::opens_quick(st) {
                v.extend([i(g::WIFI[4], tr("Quick settings"), Act::Open(What::Quick(Quick::Main))), None]);
            }
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::ISLANDS, tr("What is on the bar"), Act::Open(What::Settings(Page::Islands))),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url(smooth_platform::util::system("taskmgr.exe"))),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::Language => {
            let now = st.cfg.general.language.as_str();
            let line = |code: &str, label: &str| {
                let chosen = code.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut Config| c.general.language = chosen.clone()));
                i(if now == code { g::CHECK } else { NONE }, label, act)
            };
            let mut v = vec![line(smooth_core::i18n::AUTO, tr("Auto"))];
            v.extend(smooth_core::i18n::locales().iter().map(|l| line(l.code, l.name())));
            v
        }
        Menu::Calendar => {
            let line = |of: Calendar| {
                i(if st.cfg.general.calendar == of { g::CHECK } else { NONE }, super::settings::calendar_name(of), Act::Set(std::rc::Rc::new(move |c: &mut Config| c.general.calendar = of)))
            };
            Calendar::MAIN.map(line).into()
        }
        Menu::SecondCalendar => {
            let line = |of: Calendar| {
                i(
                    if st.cfg.general.second_calendar == of { g::CHECK } else { NONE },
                    super::settings::calendar_name(of),
                    Act::Set(std::rc::Rc::new(move |c: &mut Config| c.general.second_calendar = of)),
                )
            };
            Calendar::ALL.iter().filter(|of| **of != st.cfg.general.calendar).map(|of| line(*of)).collect()
        }
        Menu::Fonts => {
            let now = st.cfg.look.font.as_str();
            let line = |font: &str, label: &str| {
                let chosen = font.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut Config| c.look.font = chosen.clone()));
                i(if now.eq_ignore_ascii_case(font) { g::CHECK } else { NONE }, label, act)
            };
            // The one in use comes first, even if it is not installed any more.
            let used = Some(now).filter(|n| !n.is_empty()).map(|n| line(n, n));
            let others = st.fonts.iter().filter(|f| !f.eq_ignore_ascii_case(now)).map(|f| line(f, f));
            [line("", tr("Like Windows"))].into_iter().chain(used).chain([None]).chain(others).collect()
        }
        Menu::Engine => {
            let now = st.cfg.search.engine;
            let line = |e: Engine, label: &str| i(if now == e { g::CHECK } else { NONE }, label, Act::Set(std::rc::Rc::new(move |c: &mut Config| c.search.engine = e)));
            Engine::KNOWN.iter().map(|k| line(k.0, k.1)).chain([None, line(Engine::Own, tr("Another one"))]).collect()
        }
        Menu::System => {
            let tools = ["Installed apps", "Power options", "Event Viewer", "About this PC", "Device Manager", "Network connections", "Disk Management", "Computer Management"];
            let mut v: Vec<_> = tools.into_iter().filter_map(search::tool).map(|(glyph, label, act)| i(glyph, label, act)).collect();
            v.extend([
                i(g::CODE, tr("Terminal"), Act::Terminal(false)),
                i(g::SHIELD, tr("Terminal (Admin)"), Act::Terminal(true)),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url(util::system("taskmgr.exe"))),
                i(g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
                i(g::FOLDER, tr("File Explorer"), Act::Url(util::files())),
                i(g::SEARCH, tr("Search"), Act::Open(What::Start)),
                i(g::WINDOW, tr("Run"), Act::RunDialog),
                None,
                i(g::POWER, tr("Shut down or sign out"), Act::Open(What::Menu(Menu::Power))),
                i(g::HIDE, tr("Show desktop"), Act::ShowDesktop),
            ]);
            v
        }
        Menu::Screens => {
            let now = st.only().map(|d| &d.key);
            let line = |key: Option<&String>, label: &str| i(if now == key { g::CHECK } else { NONE }, label, Act::Only(key.cloned()));
            [line(None, tr("All screens"))].into_iter().chain(st.choice().iter().map(|d| line(Some(&d.key), &d.name))).collect()
        }
        Menu::Date => {
            let line = |d: DateShows| {
                let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.status.date = d));
                i(if st.cfg.status.date == d { g::CHECK } else { NONE }, &super::settings::date_name(st, d), act)
            };
            DateShows::ALL.iter().map(|d| line(*d)).collect()
        }
        Menu::Keyboard => {
            let now = &st.keyboard;
            let mut v: Vec<_> = if st.input.choices.is_empty() {
                now.layouts.iter().map(|l| i(if l.id == now.id { g::CHECK } else { NONE }, &l.name, Act::Keyboard(l.id))).collect()
            } else {
                st.input.choices.iter().map(|k| i(if k.key == st.input.active.key { g::CHECK } else { g::KEYBOARD }, &k.label, Act::ChooseKeyboard(k.key))).collect()
            };
            v.extend([None, i(g::SETTINGS, tr("Language settings"), Act::Url("ms-settings:regionlanguage".into()))]);
            v
        }
        Menu::AtRest => {
            let now = st.cfg.pill.at_rest;
            let line = |(which, label): (AtRest, &str)| i(if now == which { g::CHECK } else { NONE }, label, Act::Set(std::rc::Rc::new(move |c| c.pill.at_rest = which)));
            super::settings::at_rest().map(line).into()
        }
        Menu::Desktops => {
            let desks = &st.desks;
            let mut v: Vec<_> = (0..desks.all.len()).map(|n| i(if n == desks.shown { g::CHECK } else { NONE }, &super::bar::desk_name(st, n), Act::Desktop(n))).collect();
            v.extend([None, i(g::ADD, tr("New desktop"), Act::NewDesktop)]);
            if desks.all.len() > 1 {
                v.push(i(g::CLOSE, tr("Close desktop"), Act::CloseDesktop));
            }
            v.extend([i(g::TASK_VIEW, tr("Task View"), Act::TaskView), None, i(g::ISLANDS, tr("What is on the bar"), Act::Open(What::Settings(Page::Islands)))]);
            v
        }
        Menu::Drive => {
            let bar = &st.cfg.bar;
            let line = |to: String, label: &str, now| i(if now { g::CHECK } else { NONE }, label, Act::Set(std::rc::Rc::new(move |c| c.bar.drive = to.clone())));
            let shown = bar.drives(&st.stats.disks, |d| d.letter);
            let all = bar.drive == Bar::ALL_DRIVES;
            let mut v: Vec<_> = st.stats.disks.iter().map(|d| line(d.letter.into(), &d.name(), !all && shown.contains(d))).collect();
            v.push(line(Bar::ALL_DRIVES.into(), tr("All together"), all));
            v
        }
        Menu::RecycleBin => {
            vec![i(g::FOLDER, tr("Open"), Act::Url(super::bar::BIN.into())), None, bad(g::DELETE, tr("Empty Recycle Bin"), Act::EmptyRecycleBin)]
        }
        Menu::Adapter => {
            let now = &st.cfg.bar.adapter;
            let line = |id: &str, label: &str| {
                let to = id.to_string();
                i(if now == id { g::CHECK } else { NONE }, label, Act::Set(std::rc::Rc::new(move |c| c.bar.adapter = to.clone())))
            };
            std::iter::once(line("", tr("Automatic"))).chain(st.adapters.iter().map(|a| line(&a.id, &a.name))).collect()
        }
        Menu::Card => {
            let now = &st.cfg.bar.card;
            let line = |to: &str, label: &str| {
                let to = to.to_string();
                i(if *now == to { g::CHECK } else { NONE }, label, Act::Set(std::rc::Rc::new(move |c| c.bar.card = to.clone())))
            };
            std::iter::once(line("", tr("Automatic"))).chain(st.cards().iter().map(|c| line(c, c))).collect()
        }
        Menu::Limits => {
            let now = st.cfg.ai.detail;
            let line = |(which, label): (Detail, &str)| i(if now == which { g::CHECK } else { NONE }, label, Act::Set(std::rc::Rc::new(move |c| c.ai.detail = which)));
            super::settings::details().map(line).into()
        }
        Menu::Power => {
            let mut v = vec![i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)), i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep))];
            if st.can_hibernate {
                v.push(i(g::HIBERNATE, tr("Hibernate"), Act::Session(Session::Hibernate)));
            }
            v.extend([
                i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
                None,
                i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
                i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
            ]);
            v
        }
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone())), i(g::HIDE, tr("Hide this icon"), super::quick::toggle_hidden(key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Sender(id, flash) => {
            let mut v = vec![i(if st.cfg.alerts.muted.contains(id) { g::CHECK } else { g::MUTE }, &tr("Keep {} quiet").replace("{}", &st.app_name(id)), Act::Hush(id.clone(), false))];
            if *flash {
                v.push(i(g::HIDE, tr("Ignore when it flashes"), Act::Hush(id.clone(), true)));
            }
            v
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.color().is_some() => v.extend(x.color().into_iter().flat_map(|c| [c.css_rgb(), c.css_hsl()]).map(|t| i(g::COPY, &t, Act::Copy(t.clone())))),
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))]);
                    if st.reads == Some(true) {
                        v.push(i(g::TEXT, tr("Copy the text in it"), Act::Words(p.clone())));
                    }
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

/// The letters stand in rows, so that they are close to each other.
const LETTER: f32 = 38.0;
const LETTERS: usize = 7;

fn letters(ui: &mut Ui) {
    let mut a = ui.p.area().inset(7.0, 7.0);
    let all = crate::views::start::letters(ui.st);
    for row in all.chunks(LETTERS) {
        let mut line = a.cut_top(LETTER);
        for (l, _) in row {
            let (r, l) = (line.cut_left(LETTER), l.to_string());
            ui.spot(r.inset(1.0, 1.0), &l, 11.0, Act::Letter(l.chars().next().unwrap_or_default()));
            ui.center(&l, r, 14.0, 600, ui.c.text);
        }
    }
}

/// So much of a list without end is seen at once. The half row says that there is more.
const SEEN: f32 = 10.5 * ROW;
fn scrolls(m: &Menu) -> bool {
    *m == Menu::Fonts
}
/// The languages are read down one column after the other, so that all of them are seen at once.
fn columns(m: &Menu) -> usize {
    match m {
        Menu::Language => 3,
        _ => 1,
    }
}
fn tall(i: &Option<Item>, row: f32) -> f32 {
    match i {
        None => GAP,
        Some(i) if i.glyph == NOTE => NOTE_H,
        Some(_) => row,
    }
}
fn height(items: &[Option<Item>], row: f32) -> f32 {
    items.iter().map(|i| tall(i, row)).sum()
}
/// Less where a long menu would not fit above the bar otherwise.
fn row_height(ctx: Ctx, items: &[Option<Item>]) -> f32 {
    let rows = items.iter().flatten().count().max(1);
    let room = ctx.h - 90.0 - (items.len() - rows) as f32 * GAP;
    (room / rows as f32).floor().clamp(20.0, ROW)
}

const SWATCHES: [u32; 23] = [
    0xF2F2F2, 0xCFCFCF, 0x9E9E9E, 0x666666, 0x333333, 0x000000,
    0xD13438, 0xE74C3C, 0xE67E22, 0xF1C40F, 0x2ECC71, 0x1ABC9C,
    0x16A085, 0x3498DB, 0x0078D7, 0x2B579A, 0x6C5CE7, 0x7719AA,
    0xAB002B, 0xFF7FB6, 0x7FD2FF, 0x8E44AD, 0x34495E,
];

/// Pack an `0xRRGGBB` colour into Smooth's `0xAABBGGRR` storage order.
pub(crate) fn pack_color(rgb: u32, alpha: u32) -> u32 {
    let r = (rgb >> 16) & 0xff;
    let g = (rgb >> 8) & 0xff;
    let b = rgb & 0xff;
    (alpha << 24) | (b << 16) | (g << 8) | r
}
fn hsv_rgb(h: f32, s: f32, v: f32) -> u32 {
    let c = v * s;
    let hp = (h.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u8 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (((r * 255.0) as u32) << 16) | (((g * 255.0) as u32) << 8) | ((b * 255.0) as u32)
}

fn palette_act(m: &Menu, st: &State, rgb: Option<u32>) -> Act {
    match m {
        Menu::GroupPalette(gid) | Menu::GroupCustomColor(gid) => {
            let gid = *gid;
            let current = st.cfg.bar.start_groups.as_ref().and_then(|gs| gs.group(gid)).and_then(|g| g.color);
            Act::Set(std::rc::Rc::new(move |c: &mut Config| {
                if let Some(gs) = c.bar.start_groups.as_mut() {
                    match rgb {
                        None => { gs.set_color(gid, None); }
                        Some(rgb) => {
                            let a = current.map(|v| (v >> 24) & 0xff).unwrap_or(0x33);
                            gs.set_color(gid, Some(pack_color(rgb, a)));
                        }
                    }
                }
            }))
        }
        Menu::TilePalette(tile) | Menu::TileCustomColor(tile) => {
            let tk = tile.key();
            let current = st.cfg.tiles.tile_colors.get(&tk).copied();
            Act::Set(std::rc::Rc::new(move |c: &mut Config| match rgb {
                None => { c.tiles.tile_colors.remove(&tk); }
                Some(rgb) => {
                    let a = current.map(|v| (v >> 24) & 0xff).unwrap_or(0xff);
                    c.tiles.tile_colors.insert(tk.clone(), pack_color(rgb, a));
                }
            }))
        }
        _ => Act::None,
    }
}

fn palette_size(m: &Menu) -> Option<(f32, f32)> {
    match m {
        Menu::GroupPalette(_) | Menu::TilePalette(_) => Some((6.0 * 26.0 + 16.0, 4.0 * 26.0 + 40.0)),
        Menu::GroupCustomColor(_) | Menu::TileCustomColor(_) => Some((6.0 * 26.0 + 16.0, 8.0 * 26.0 + 94.0)),
        _ => None,
    }
}

/// Read `#RRGGBB`, `RRGGBB`, `0xRRGGBB` or three decimal components `R,G,B`.
pub(crate) fn parse_colour(text: &str) -> Option<u32> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    if t.contains(',') {
        let mut v = [0u32; 3];
        for (i, part) in t.split(',').take(3).enumerate() {
            if i == 0 { v[0] = part.trim().parse().ok()?; }
            else if i == 1 { v[1] = part.trim().parse().ok()?; }
            else { v[2] = part.trim().parse().ok()?; }
        }
        if t.split(',').count() != 3 || v.iter().any(|x| *x > 255) {
            return None;
        }
        return Some((v[0] << 16) | (v[1] << 8) | v[2]);
    }
    let hex = t.trim_start_matches('#').trim_start_matches("0x").trim_start_matches("0X");
    if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        u32::from_str_radix(hex, 16).ok()
    } else {
        None
    }
}

fn draw_palette(ui: &mut Ui, area: Rect, m: &Menu) {
    let c = ui.c;
    let selected = match m {
        Menu::GroupPalette(gid) | Menu::GroupCustomColor(gid) => ui.st.cfg.bar.start_groups.as_ref().and_then(|gs| gs.group(*gid)).and_then(|g| g.color),
        Menu::TilePalette(tile) | Menu::TileCustomColor(tile) => ui.st.cfg.tiles.tile_colors.get(&tile.key()).copied(),
        _ => None,
    };
    let selected_rgb = selected.map(|v| ((v & 0xff) << 16) | ((v >> 8) & 0xff00) | ((v >> 16) & 0xff));
    let custom = matches!(m, Menu::GroupCustomColor(_) | Menu::TileCustomColor(_));
    let colors: Vec<Option<u32>> = if custom {
        (0..48).map(|i| {
            let hue = (i % 6) as f32 * 60.0;
            let v = 1.0 - (i / 6) as f32 * 0.12;
            Some(hsv_rgb(hue, 0.82, v))
        }).collect()
    } else {
        let mut v = vec![None];
        v.extend(SWATCHES.iter().copied().map(Some));
        v
    };
    let mut idx = 0usize;
    for row in 0..colors.len().div_ceil(6) {
        for col in 0..6 {
            let Some(rgb) = colors.get(idx).copied() else { break };
            let cell = rect(area.x + 8.0 + col as f32 * 26.0, area.y + 8.0 + row as f32 * 26.0, 22.0, 22.0);
            match rgb {
                None => {
                    ui.p.fill(cell, 6.0, c.card);
                    ui.p.icon(g::DELETE, cell.inset(4.0, 4.0), 13.0, c.dim);
                }
                Some(rgb) => {
                    let colr = smooth_core::color::rgb(rgb);
                    ui.p.fill(cell, 6.0, colr);
                    if selected_rgb == Some(rgb) {
                        ui.p.stroke(cell.inset(-1.0, -1.0), 7.0, 1.5, c.accent);
                    }
                }
            }
            let act = palette_act(m, ui.st, rgb);
            let s = ui.spot(cell.inset(-2.0, -2.0), "", 6.0, act);
            s.tip = None;
            idx += 1;
        }
    }
    if !custom {
        let y = area.y + 8.0 + 4.0 * 26.0 + 4.0;
        let row = rect(area.x + 8.0, y, area.w - 16.0, 26.0);
        let next = match m {
            Menu::GroupPalette(gid) => Menu::GroupCustomColor(*gid),
            Menu::TilePalette(tile) => Menu::TileCustomColor(tile.clone()),
            _ => return,
        };
        ui.spot(row, tr("Pick a colour..."), 11.0, Act::Open(What::Menu(next)));
        ui.text(tr("Pick a colour..."), row.inset(6.0, 0.0), 12.0, 400, c.text);
        return;
    }
    let base = area.y + 8.0 + 8.0 * 26.0 + 4.0;
    let field = rect(area.x + 8.0, base, area.w - 16.0, 28.0);
    ui.p.fill(field, 7.0, c.card);
    ui.p.stroke(field.inset(0.5, 0.5), 7.0, 1.0, if ui.st.field == Some(Field::ColorHex) { c.accent } else { c.line.alpha(0.8) });
    ui.edit(field.inset(8.0, 0.0), Field::ColorHex, "#RRGGBB / R,G,B", 12.0);
    let typed = ui.st.draft(Field::ColorHex);
    let parsed = parse_colour(&typed);
    let (apply, cancel) = (
        rect(area.x + 8.0, base + 34.0, (area.w - 22.0) / 2.0, 28.0),
        rect(area.x + 14.0 + (area.w - 22.0) / 2.0, base + 34.0, (area.w - 22.0) / 2.0, 28.0),
    );
    let act = match parsed {
        Some(rgb) => palette_act(m, ui.st, Some(rgb)),
        None => Act::None,
    };
    ui.p.fill(apply, 7.0, if parsed.is_some() { c.accent } else { c.track });
    ui.center(tr("Apply"), apply, 12.0, 600, if parsed.is_some() { c.on_accent } else { c.faint });
    ui.spot(apply, tr("Apply"), 6.0, act);
    ui.p.fill(cancel, 7.0, c.track);
    ui.center(tr("Cancel"), cancel, 12.0, 500, c.text);
    ui.spot(cancel, tr("Cancel"), 6.0, Act::None);
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    if let Menu::Stack(pages) = m {
        let mut w = 0.0f32;
        let mut h = 0.0f32;
        for page in pages {
            let (pw, ph) = size(st, sh, ctx, page);
            w += pw;
            h = h.max(ph);
        }
        return (w, h.max(40.0));
    }
    if let Some((w, h)) = palette_size(m) {
        return (w, h);
    }
    if matches!(m, Menu::UrlPrompt(_)) {
        return (300.0, 82.0);
    }
    if *m == Menu::Letters {
        let n = crate::views::start::letters(st).len().max(1);
        return (n.min(LETTERS) as f32 * LETTER + 14.0, n.div_ceil(LETTERS) as f32 * LETTER + 14.0);
    }
    let v = items(st, ctx, m);
    let w = v.iter().flatten().map(|i| match i.glyph {
        QUESTION => sh.measure(&i.label, 13.0, 600, None).0 - 28.0,
        NOTE => sh.measure(&i.label, 12.0, 400, None).0 - 28.0,
        _ => sh.measure(&i.label, 13.0, 400, None).0,
    });
    let cols = columns(m);
    let w = w.fold(if cols > 1 { 0.0 } else { 120.0 }, f32::max).min(if matches!(m, Menu::App(_)) { 400.0 } else { 320.0 });
    let first = &v[..v.len().div_ceil(cols)];
    let h = if scrolls(m) { height(&v, ROW).min(SEEN) } else { height(first, row_height(ctx, first)) };
    ((w.ceil() + 54.0) * cols as f32 + 14.0, h + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    if let Menu::Stack(pages) = m {
        let full = ui.p.area();
        let mut x = full.x;
        for (i, page) in pages.iter().enumerate() {
            let (pw, _) = size(ui.st, ui.p.shared(), ui.ctx, page);
            let pane = rect(x, full.y, pw.min(full.right() - x).max(0.0), full.h);
            if i > 0 {
                ui.p.fill(rect(x - 0.5, full.y + 8.0, 1.0, full.h - 16.0), 0.0, ui.c.line);
            }
            draw_pane(ui, pane, page);
            x += pw;
        }
        return;
    }
    draw_pane(ui, ui.p.area(), m);
}
fn draw_pane(ui: &mut Ui, area: Rect, m: &Menu) {
    if let Some(_) = palette_size(m) {
        return draw_palette(ui, area, m);
    }
    if matches!(m, Menu::UrlPrompt(_)) {
        let a = area.inset(12.0, 10.0);
        ui.text(tr("Website address"), rect(a.x, a.y, a.w, 18.0), 12.0, 500, ui.c.dim);
        let field = rect(a.x, a.y + 24.0, a.w, 28.0);
        ui.p.fill(field, 7.0, ui.c.card);
        ui.p.stroke(field.inset(0.5, 0.5), 7.0, 1.0, ui.c.line.alpha(0.8));
        ui.edit(field.inset(8.0, 0.0), Field::UrlAddress, tr("Website address"), 13.0);
        return;
    }
    if *m == Menu::Letters {
        return letters(ui);
    }
    let mut a = area.inset(7.0, 7.0);
    let mut items = items(ui.st, ui.ctx, m);
    if scrolls(m) {
        ui.out.body = Some((a, height(&items, ROW)));
        return;
    }
    let (n, w) = (items.len().div_ceil(columns(m)), a.w / columns(m) as f32);
    let row = row_height(ui.ctx, &items[..n]);
    while !items.is_empty() {
        let rest = items.split_off(n.min(items.len()));
        rows(ui, a.cut_left(w), std::mem::replace(&mut items, rest), row);
    }
}
/// The rows of a menu that scrolls.
pub fn body(ui: &mut Ui, m: &Menu) {
    rows(ui, ui.p.area(), items(ui.st, ui.ctx, m), ROW);
}
fn rows(ui: &mut Ui, mut a: Rect, items: Vec<Option<Item>>, row: f32) {
    let c = ui.c;
    for i in items {
        let r = a.cut_top(tall(&i, row));
        let Some(i) = i else {
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        if i.glyph == NOTE {
            ui.text(&i.label, rect(r.x + 11.0, r.y - 5.0, r.w - 22.0, 18.0), 12.0, 400, c.dim);
            continue;
        }
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act.clone());
        let submenu = matches!(&i.act, Act::Open(What::Menu(m)) if m.is_submenu());
        let mut q = r.inset(11.0, 0.0);
        if submenu {
            q.w -= 22.0;
        }
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
        if submenu {
            let arrow = rect(r.right() - 27.0, r.cy() - 8.0, 16.0, 16.0);
            ui.p.icon(g::RIGHT, arrow, 15.0, c.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_typeface_in_use_comes_first_and_only_once() {
        let mut st = crate::ui::tests::state();
        st.fonts = ["Arial", "Consolas", "Georgia"].map(String::from).into();
        let mut list = |font: &str| {
            st.cfg.look.font = font.into();
            let all = items(&st, crate::ui::tests::screen(1080.0), &Menu::Fonts);
            let chosen: Vec<_> = all.iter().flatten().filter(|i| i.glyph == g::CHECK).map(|i| i.label.clone()).collect();
            (chosen, all.into_iter().flatten().skip(1).map(|i| i.label).collect::<Vec<_>>())
        };
        assert_eq!(list(""), (vec!["Like Windows".into()], vec!["Arial".into(), "Consolas".into(), "Georgia".into()]));
        assert_eq!(list("georgia"), (vec!["georgia".into()], vec!["georgia".into(), "Arial".into(), "Consolas".into()]));
        assert_eq!(list("Gone").1.len(), 4, "one that is not there any more can be seen and left");
    }
}
