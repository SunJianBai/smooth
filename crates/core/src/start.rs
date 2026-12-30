//! The pinned grid in Start. Folder ids survive a rename, a move and changes to shortcuts.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StartPins(pub Vec<Pin>);

/// An app is still a string, so old lists of ids work as they are. A large tile and a page of the web are tiles of the
/// Start menu of the Windows 10 kind.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Pin {
    App(String),
    Folder(Folder),
    /// A medium tile (1 × 1, with a caption in its own style).
    Medium { medium: String },
    /// A wide tile (2 × 1).
    Wide { wide: String },
    Large { app: String },
    Url(UrlTile),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UrlTile {
    pub id: u32,
    pub name: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    pub id: u32,
    pub name: String,
    pub apps: Vec<String>,
    /// Source folder when this folder tile is shown as a live folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl Pin {
    /// The app it stands for, if any.
    pub fn app(&self) -> Option<&str> {
        match self {
            Pin::App(a) | Pin::Medium { medium: a } | Pin::Wide { wide: a } | Pin::Large { app: a } => Some(a),
            _ => None,
        }
    }
    /// A large tile takes four cells.
    pub fn large(&self) -> bool {
        matches!(self, Pin::Large { .. })
    }
    /// The cells a tile takes in the small-icon grid.
    pub fn dims(&self) -> (usize, usize) {
        match self {
            Pin::App(_) | Pin::Medium { .. } => (1, 1),
            Pin::Wide { .. } => (2, 1),
            Pin::Large { .. } => (2, 2),
            Pin::Folder(_) | Pin::Url(_) => (1, 1),
        }
    }
    /// A name to show under the tile when the app has no name of its own yet.
    pub fn title(&self) -> Option<&str> {
        match self {
            Pin::Url(u) => Some(&u.name),
            _ => None,
        }
    }
}

/// The pinned tiles of Start in groups, as the Start menu of Windows 10 has them. Each group is a list of its own; a tile
/// can be dragged inside its group, into another group, or in from the list of all apps.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Groups {
    pub list: Vec<TileGroup>,
    /// The next free number for a folder or a tile of the web.
    pub next: u32,
}

/// A tile held over the wall of tiles of Start: which tile, where it came from, and where letting go would put it.
#[derive(Clone, Debug, PartialEq)]
pub struct TileDrag {
    /// The group and the place the tile would leave; `None` for an app dragged in from the list of all apps.
    pub from: Option<(u32, usize)>,
    pub tile: Tile,
    /// The group and the place in it (counted without the tile) that it would take.
    pub over: Option<(u32, usize)>,
    /// The exact top-left small cell of the group under the pointer, for free placement.
    pub place: Option<(u32, u8, u8)>,
    /// How many small icon columns the wall is set to.
    pub cols: u8,
    /// The tab of a box under the pointer that is not open: its box shows that group after a moment.
    pub tab: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TileGroup {
    pub id: u32,
    pub name: String,
    pub pins: StartPins,
    /// The box of tabs that this group is a page of; a group of its own has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bed: Option<u32>,
    /// Whether this is the tab of its box that is open.
    #[serde(default, skip_serializing_if = "is_false")]
    pub open: bool,
    /// The column of the wall of boxes, counted from the left; chosen when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub col: Option<u8>,
    /// The tint of the box and its tab as `0xAABBGGRR`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<u32>,
    /// Where each pin sits in the small-cell grid of the group, in the order of the pins. Empty follows the row-by-row
    /// spread; kept for layouts that leave holes or use exact column and row positions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub places: Option<Vec<[u8; 2]>>,
    /// "Do not auto arrange icons": `Some(true)` packs tiles automatically; otherwise manual places are kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_arrange: Option<bool>,
    /// How many small icon columns this group shows: 6, 8, 10, 12, 14 or 16.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u8>,
    /// Group layout: how many tile rows the group occupies; `None` follows its tiles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_shadows: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invert_text: Option<bool>,
    /// Hide every icon label in this group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hide_text: Option<bool>,
    /// Tiles of this group whose icon text or caption is hidden, keyed by `Tile::key`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_text: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_caption: Vec<String>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl TileGroup {
    pub fn new(id: u32, name: &str, pins: StartPins) -> Self {
        Self { id, name: name.into(), pins, bed: None, open: false, col: None, color: None, places: None, auto_arrange: None, width: None, rows: None, text_shadows: None, invert_text: None, hide_text: None, hidden_text: vec![], hidden_caption: vec![] }
    }
    pub fn cols(&self) -> usize {
        match self.width.unwrap_or(6) {
            6 => 6,
            8 => 8,
            10 => 10,
            12 => 12,
            14 => 14,
            16 => 16,
            _ => 6,
        }
    }
}

/// Somewhere a large tile and a small tile cannot both sit in the same small cells.
fn clashes(taken: &[Vec<bool>], row: usize, col: usize, w: usize, h: usize) -> bool {
    (0..h).any(|y| (0..w).any(|x| taken[row + y][col + x]))
}

/// The grid of a group when its pins have explicit places, as long as they fit the columns and do not overlap.
pub fn placed(g: &TileGroup, cols: usize) -> Option<(Vec<Slot>, usize)> {
    if g.auto_arrange == Some(true) {
        return None;
    }
    let places = g.places.as_ref()?;
    if places.len() != g.pins.0.len() || places.is_empty() || cols == 0 {
        return None;
    }
    let mut slots = Vec::with_capacity(places.len());
    let mut taken: Vec<Vec<bool>> = vec![];
    let mut rows = 0usize;
    for (pin, (p, place)) in g.pins.0.iter().zip(places).enumerate() {
        let (w, h) = p.dims();
        let (col, row) = (place[0] as usize, place[1] as usize);
        if col + w > cols {
            return None;
        }
        if taken.len() < row + h {
            taken.resize(row + h, vec![false; cols]);
        }
        if clashes(&taken, row, col, w, h) {
            return None;
        }
        for y in 0..h {
            for x in 0..w {
                taken[row + y][col + x] = true;
            }
        }
        rows = rows.max(row + h);
        slots.push(Slot { pin, col, row, w, h });
    }
    Some((slots, rows))
}

/// The grid of a group: its explicit places when it has them, the packed spread otherwise.
pub fn group_slots(g: &TileGroup, cols: usize) -> (Vec<Slot>, usize) {
    placed(g, cols).unwrap_or_else(|| spread(&g.pins.0, cols))
}

fn pin_size(p: &Pin) -> (usize, usize) {
    p.dims()
}

fn grid_places_of(g: &TileGroup, cols: usize) -> Vec<[u8; 2]> {
    let slots = if let Some((slots, _)) = placed(g, cols) { slots } else { spread(&g.pins.0, cols).0 };
    slots.iter().map(|s| [s.col as u8, s.row as u8]).collect()
}

fn mark_area(taken: &mut Vec<Vec<bool>>, col: usize, row: usize, w: usize, h: usize, cols: usize) {
    if taken.len() < row + h {
        taken.resize(row + h, vec![false; cols]);
    }
    for y in 0..h {
        for x in 0..w {
            if col + x < cols {
                taken[row + y][col + x] = true;
            }
        }
    }
}

fn area_free(taken: &mut Vec<Vec<bool>>, col: usize, row: usize, w: usize, h: usize, cols: usize) -> bool {
    if col + w > cols {
        return false;
    }
    if taken.len() < row + h {
        taken.resize(row + h, vec![false; cols]);
    }
    (0..h).all(|y| (0..w).all(|x| !taken[row + y][col + x]))
}

/// Where a pin is in a grid: which pin, which cell, and how many cells it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub pin: usize,
    pub col: usize,
    pub row: usize,
    pub w: usize,
    pub h: usize,
}

/// Lay the pins out row by row. A large tile needs four free cells together; where none are at the end of a row it moves on to
/// the next one and leaves the cell free.
pub fn spread(pins: &[Pin], cols: usize) -> (Vec<Slot>, usize) {
    let mut taken: Vec<Vec<bool>> = vec![];
    let mut out = vec![];
    let free = |taken: &Vec<Vec<bool>>, col: usize, row: usize, w: usize, h: usize| (0..h).all(|y| (0..w).all(|x| !taken[row + y][col + x]));
    for (pin, p) in pins.iter().enumerate() {
        let (w, h) = p.dims();
        let mut found = None;
        'rows: for row in 0.. {
            if row + h > taken.len() {
                taken.resize(row + h, vec![false; cols]);
            }
            for col in 0..=cols.saturating_sub(w) {
                if free(&taken, col, row, w, h) {
                    found = Some((col, row));
                    break 'rows;
                }
            }
        }
        let (col, row) = found.unwrap_or((0, 0));
        for y in 0..h {
            for x in 0..w {
                taken[row + y][col + x] = true;
            }
        }
        out.push(Slot { pin, col, row, w, h });
    }
    (out, taken.len())
}

/// How many small tiles fit in a row of a group of the Windows 10 style.
pub const GROUP_COLS: usize = 6;

impl Groups {
    pub fn group(&self, id: u32) -> Option<&TileGroup> {
        self.list.iter().find(|g| g.id == id)
    }
    pub fn group_mut(&mut self, id: u32) -> Option<&mut TileGroup> {
        self.list.iter_mut().find(|g| g.id == id)
    }
    pub fn set_width(&mut self, id: u32, width: u8) -> bool {
        let width = match width {
            6 | 8 | 10 | 12 | 14 | 16 => width,
            _ => return false,
        };
        let Some(g) = self.group_mut(id) else { return false };
        g.width = Some(width);
        g.places = None;
        true
    }
    pub fn set_color(&mut self, id: u32, color: Option<u32>) -> bool {
        let Some(g) = self.group_mut(id) else { return false };
        g.color = color;
        true
    }
    pub fn set_color_alpha(&mut self, id: u32, alpha: u8) -> bool {
        let Some(g) = self.group_mut(id) else { return false };
        let Some(col) = g.color else { return false };
        g.color = Some(((alpha as u32) << 24) | (col & 0x00ff_ffff));
        true
    }
    /// The group a drag or a folder view is about; the open one otherwise.
    pub fn current(&self, id: Option<u32>) -> Option<&TileGroup> {
        id.and_then(|id| self.group(id)).or_else(|| self.shown())
    }
    /// The group whose tab is open, or the first one.
    pub fn shown(&self) -> Option<&TileGroup> {
        self.list.iter().find(|g| g.open).or_else(|| self.list.first())
    }
    /// Open the tab of that group in its box; its neighbours close.
    pub fn open_tab(&mut self, id: u32) {
        let Some(bed) = self.group(id).map(|g| g.bed) else { return };
        for g in &mut self.list {
            if g.id == id {
                g.open = true;
            } else if g.bed.is_none() || (bed.is_some() && g.bed == bed) {
                g.open = false;
            }
        }
    }
    pub fn folder(&self, id: u32) -> Option<&Folder> {
        self.list.iter().find_map(|g| g.pins.folder(id))
    }
    pub fn folder_mut(&mut self, id: u32) -> Option<&mut Folder> {
        self.list.iter_mut().find_map(|g| g.pins.folder_mut(id))
    }
    /// A number nobody has yet.
    pub fn fresh(&mut self) -> u32 {
        self.next = (1..).find(|n| !self.list.iter().any(|g| g.id == *n || g.pins.folder(*n).is_some() || g.pins.0.iter().any(|p| matches!(p, Pin::Url(u) if u.id == *n)))).unwrap();
        self.next += 1;
        self.next - 1
    }
    pub fn new_group(&mut self, base: &str) -> u32 {
        let mut name = base.to_owned();
        let mut n = 2;
        while self.list.iter().any(|g| g.name == name) {
            name = format!("{base} ({n})");
            n += 1;
        }
        let id = self.fresh();
        self.list.push(TileGroup::new(id, &name, StartPins::default()));
        id
    }
    pub fn rename_group(&mut self, id: u32, name: &str) {
        if let Some(g) = self.group_mut(id).filter(|_| !name.trim().is_empty()) {
            g.name = name.trim().into();
        }
    }
    pub fn move_group(&mut self, id: u32, by: isize) {
        if let Some(i) = self.list.iter().position(|g| g.id == id) {
            let to = (i as isize + by).clamp(0, self.list.len() as isize - 1) as usize;
            crate::layout::move_item(&mut self.list, i, to);
        }
    }
    /// Takes the group away; what was in it goes to the group before, or to the first one when it was the first.
    pub fn remove_group(&mut self, id: u32) {
        if self.list.len() < 2 {
            return;
        }
        let Some(i) = self.list.iter().position(|g| g.id == id) else { return };
        let gone = self.list.remove(i);
        let to = if i == 0 { 0 } else { i - 1 };
        self.list[to].pins.0.extend(gone.pins.0);
        self.list[to].pins.repair();
    }
    /// "Delete group and all tabs": if the group is a page of a tab box, every tab of that box goes; a group
    /// of its own goes by itself. What was pinned in them is removed from Start.
    pub fn delete_group(&mut self, id: u32) {
        if self.list.len() < 2 {
            return;
        }
        let bed = self.group(id).and_then(|g| g.bed);
        let open = self.list.iter().find(|g| g.id == id).is_some_and(|g| g.open);
        match bed {
            Some(b) => self.list.retain(|g| g.bed != Some(b)),
            None => self.list.retain(|g| g.id != id),
        }
        if self.list.is_empty() {
            let fresh = Self::seeded(StartPins::default(), "Pinned");
            self.list = fresh.list;
            self.next = fresh.next;
        } else if open && !self.list.iter().any(|g| g.open) {
            self.list[0].open = true;
        }
    }
    /// "Hide from this group": takes one tile out of a single group.
    pub fn hide_tile(&mut self, group: u32, tile: &Tile) {
        let Some(g) = self.group_mut(group) else { return };
        let before = g.pins.0.len();
        g.pins.0.retain(|p| !p.matches(tile));
        if g.pins.0.len() != before {
            g.places = None;
        }
    }
    /// Where a tile of the wall is: its group and its place in the list of that group.
    pub fn find_tile(&self, tile: &Tile) -> Option<(u32, usize)> {
        self.list.iter().find_map(|g| g.pins.0.iter().position(|p| p.matches(tile)).map(|i| (g.id, i)))
    }
    /// Whether the app is anywhere on the wall, in a group or inside a folder of one.
    pub fn holds(&self, id: &str) -> bool {
        self.list.iter().any(|g| g.pins.contains(id))
    }
    /// Puts a new app tile in a group at a place, if the app is not on the wall yet.
    pub fn insert_app(&mut self, group: u32, id: &str, at: usize) -> bool {
        if self.holds(id) {
            return false;
        }
        let Some(g) = self.group_mut(group) else { return false };
        let at = at.min(g.pins.0.len());
        g.pins.0.insert(at, Pin::App(id.to_string()));
        true
    }
    /// Carries out what a held tile was let go for: another place in its group, another group, or the wall for an app
    /// of the list of all apps. When the drop has a cell under the pointer, free placement is used.
    pub fn place(&mut self, drag: &TileDrag) -> bool {
        if let Some((to, col, row)) = drag.place {
            return self.place_free(drag, to, col, row);
        }
        let Some((to, at)) = drag.over else { return false };
        if self.group(to).is_none() {
            return false;
        }
        // Letting go over a tab or a box of a group that has free positions adds the tile at the bottom of
        // its grid without packing the rest of the group again.
        if let Some(g) = self.group(to).filter(|g| g.places.is_some()) {
            let cols = (drag.cols as usize).clamp(6, 16);
            let places = grid_places_of(g, cols);
            let row = places.iter().enumerate().map(|(i, pl)| pl[1] as usize + pin_size(&g.pins.0[i]).1).max().unwrap_or(0).min(250) as u8;
            let mut d = drag.clone();
            d.place = Some((to, 0, row));
            return self.place_free(&d, to, 0, row);
        }
        let pin = match drag.from {
            Some((from, from_at)) => {
                let Some(g) = self.group_mut(from) else { return false };
                if g.pins.0.get(from_at).is_none_or(|p| !p.matches(&drag.tile)) {
                    return false;
                }
                let pin = g.pins.0.remove(from_at);
                g.places = None;
                pin
            }
            // A tab that is not open may have been opened for the drop; what it holds counts.
            None => match &drag.tile {
                Tile::App(id) if !self.holds(id) => Pin::App(id.clone()),
                _ => return false,
            },
        };
        let Some(g) = self.group_mut(to) else { return false };
        let at = at.min(g.pins.0.len());
        g.pins.0.insert(at, pin);
        g.places = None;
        true
    }

    /// Free placement: the tile goes to the cell under the pointer, keeping its exact grid position. Tiles already
    /// there move to the tile's old cell if it fits (a swap), otherwise to the nearest free cells.
    fn place_free(&mut self, drag: &TileDrag, to: u32, col: u8, row: u8) -> bool {
        if self.group(to).is_none() {
            return false;
        }
        let cols = (drag.cols as usize).clamp(6, 16);
        let mut old_place = None;
        let pin = match drag.from {
            Some((from, from_at)) => {
                let Some(g) = self.group_mut(from) else { return false };
                if g.pins.0.get(from_at).is_none_or(|p| !p.matches(&drag.tile)) {
                    return false;
                }
                let mut places = grid_places_of(g, cols);
                let old = places.get(from_at).copied();
                let pin = g.pins.0.remove(from_at);
                if from_at < places.len() {
                    places.remove(from_at);
                }
                g.places = Some(places);
                g.auto_arrange = Some(false);
                if from == to {
                    old_place = old;
                }
                pin
            }
            None => match &drag.tile {
                Tile::App(id) if !self.holds(id) => Pin::App(id.clone()),
                _ => return false,
            },
        };
        let Some(g) = self.group_mut(to) else { return false };
        let mut pins = g.pins.0.clone();
        let mut places = grid_places_of(g, cols);
        let (w, h) = pin_size(&pin);
        let max_col = cols.saturating_sub(w);
        let tc = (col as usize).min(max_col);
        let tr = row as usize;
        let overlap = |pl: [u8; 2], p: &Pin| -> bool {
            let (pw, ph) = pin_size(p);
            let c = pl[0] as usize;
            let r = pl[1] as usize;
            c < tc + w && tc < c + pw && r < tr + h && tr < r + ph
        };
        let occupied: Vec<usize> = places.iter().enumerate().filter(|(i, pl)| overlap(**pl, &pins[*i])).map(|(i, _)| i).collect();
        let mut taken: Vec<Vec<bool>> = vec![vec![false; cols]; tr + h];
        for (i, pl) in places.iter().enumerate() {
            if occupied.contains(&i) {
                continue;
            }
            let (pw, ph) = pin_size(&pins[i]);
            mark_area(&mut taken, pl[0] as usize, pl[1] as usize, pw, ph, cols);
        }
        mark_area(&mut taken, tc, tr, w, h, cols);
        for (k, &i) in occupied.iter().enumerate() {
            let (pw, ph) = pin_size(&pins[i]);
            let mut found = None;
            if k == 0 {
                if let Some(op) = old_place {
                    let (oc, orow) = (op[0] as usize, op[1] as usize);
                    if orow + ph <= taken.len().max(orow + ph)
                        && oc + pw <= cols
                        && area_free(&mut taken, oc, orow, pw, ph, cols)
                    {
                        found = Some((oc, orow));
                    }
                }
            }
            if found.is_none() {
                let rows = taken.len().max(tr + h) + 24;
                'search: for r in 0..rows {
                    if r + ph > taken.len() {
                        taken.resize(r + ph, vec![false; cols]);
                    }
                    for c in 0..=cols.saturating_sub(pw) {
                        if area_free(&mut taken, c, r, pw, ph, cols) {
                            found = Some((c, r));
                            break 'search;
                        }
                    }
                }
            }
            let (c, r) = found.unwrap_or((0, taken.len()));
            if r + ph > taken.len() {
                taken.resize(r + ph, vec![false; cols]);
            }
            mark_area(&mut taken, c, r, pw, ph, cols);
            places[i] = [c as u8, r as u8];
        }
        pins.push(pin);
        places.push([tc as u8, tr as u8]);
        g.pins.0 = pins;
        g.places = Some(places);
        g.auto_arrange = Some(false);
        true
    }
    /// A tile goes to another group, at the end of it.
    pub fn move_to(&mut self, from: u32, tile: &Tile, to: u32) {
        if from == to {
            return;
        }
        let pin = self.group_mut(from).and_then(|g| {
            let p = g.pins.take(tile);
            if p.is_some() {
                g.places = None;
            }
            p
        });
        if let Some(p) = pin {
            if let Some(g) = self.group_mut(to) {
                g.pins.0.push(p);
                g.pins.repair();
                g.places = None;
            }
        }
    }
    /// Small becomes large and the other way round.
    pub fn resize(&mut self, group: u32, tile: &Tile) -> bool {
        let Some(g) = self.group_mut(group) else { return false };
        let Some(p) = g.pins.0.iter_mut().find(|p| p.matches(tile)) else { return false };
        *p = match p {
            Pin::App(a) => Pin::Large { app: a.clone() },
            Pin::Large { app } => Pin::App(app.clone()),
            _ => return false,
        };
        true
    }
    /// Tile size: 0 small, 1 medium, 2 wide, 3 large.
    pub fn set_size(&mut self, group: u32, tile: &Tile, size: u8) -> bool {
        let Some(g) = self.group_mut(group) else { return false };
        let Some(p) = g.pins.0.iter_mut().find(|p| p.matches(tile)) else { return false };
        let Some(app) = p.app().map(str::to_string) else { return false };
        *p = match size {
            0 => Pin::App(app),
            1 => Pin::Medium { medium: app },
            2 => Pin::Wide { wide: app },
            _ => Pin::Large { app },
        };
        g.places = None;
        true
    }
    pub fn add_url(&mut self, group: u32, name: &str, url: &str) {
        let id = self.fresh();
        let name = if name.trim().is_empty() { url.trim().trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').to_owned() } else { name.trim().to_owned() };
        if let Some(g) = self.group_mut(group) {
            g.pins.0.push(Pin::Url(UrlTile { id, name, url: url.trim().into() }));
        }
    }
    pub fn rename_url(&mut self, id: u32, name: &str) {
        for g in &mut self.list {
            if let Some(Pin::Url(u)) = g.pins.0.iter_mut().find(|p| matches!(p, Pin::Url(u) if u.id == id)) {
                if !name.trim().is_empty() {
                    u.name = name.trim().into();
                }
            }
        }
    }
    /// The first group, made of what Start had pinned before.
    pub fn seeded(pins: StartPins, name: &str) -> Self {
        Self { list: vec![TileGroup { open: true, ..TileGroup::new(1, name, pins) }], next: 2 }
    }
    /// A new tab in the box that group is in; a group of its own becomes the first tab of a box.
    pub fn new_tab(&mut self, id: u32) -> Option<u32> {
        let at = self.list.iter().position(|g| g.id == id)?;
        let bed = match self.list[at].bed {
            Some(b) => b,
            None => {
                let b = self.list.iter().filter_map(|g| g.bed).max().unwrap_or(0) + 1;
                self.list[at].bed = Some(b);
                b
            }
        };
        let base = crate::i18n::tr("New tab");
        let mut name = base.to_owned();
        let mut n = 2;
        while self.list.iter().any(|g| g.bed == Some(bed) && g.name == name) {
            name = format!("{base} ({n})");
            n += 1;
        }
        let nid = self.fresh();
        let mut g = TileGroup::new(nid, &name, StartPins::default());
        g.bed = Some(bed);
        let pos = self.list.iter().rposition(|g| g.bed == Some(bed)).map_or(self.list.len(), |i| i + 1);
        self.list.insert(pos, g);
        self.open_tab(nid);
        Some(nid)
    }
    /// Moves a tab of a box to the left or the right among the tabs of that box.
    pub fn move_tab(&mut self, id: u32, by: isize) {
        let Some(bed) = self.group(id).and_then(|g| g.bed) else { return };
        let tabs: Vec<usize> = self.list.iter().enumerate().filter(|(_, g)| g.bed == Some(bed)).map(|(i, _)| i).collect();
        let Some(k) = tabs.iter().position(|&i| self.list[i].id == id) else { return };
        let to = (k as isize + by).clamp(0, tabs.len() as isize - 1) as usize;
        if k == to {
            return;
        }
        let g = self.list.remove(tabs[k]);
        let at = tabs[to].min(self.list.len());
        self.list.insert(at, g);
    }
    /// A tab leaves its box and becomes a group of its own, if more than one tab is left in the box.
    pub fn detach_tab(&mut self, id: u32) {
        let Some(bed) = self.group(id).and_then(|g| g.bed) else { return };
        if self.list.iter().filter(|g| g.bed == Some(bed)).count() < 2 {
            return;
        }
        if let Some(g) = self.group_mut(id) {
            g.bed = None;
        }
    }
    /// Takes a tab away with what is on it, keeping the rest of its box and the other groups.
    pub fn remove_tab(&mut self, id: u32) {
        if self.list.len() < 2 {
            return;
        }
        let Some(i) = self.list.iter().position(|g| g.id == id) else { return };
        let (bed, open) = (self.list[i].bed, self.list[i].open);
        self.list.remove(i);
        if open {
            if let Some(g) = self.list.iter_mut().find(|g| bed.is_none_or(|b| g.bed == Some(b))) {
                g.open = true;
            }
        }
    }
    /// Every tile of the group becomes large, or every one small again.
    pub fn resize_all(&mut self, id: u32) {
        let Some(g) = self.group_mut(id) else { return };
        let to_large = g.pins.0.iter().any(|p| matches!(p, Pin::App(_) | Pin::Medium { .. } | Pin::Wide { .. }));
        g.pins.0 = std::mem::take(&mut g.pins.0)
            .into_iter()
            .map(|p| match p {
                Pin::App(a) | Pin::Medium { medium: a } | Pin::Wide { wide: a } if to_large => Pin::Large { app: a },
                Pin::Large { app } if !to_large => Pin::App(app),
                p => p,
            })
            .collect();
        g.pins.repair();
        g.places = None;
    }
    /// Puts the tiles of the group in the order of their names.
    pub fn sort_group(&mut self, id: u32, key: impl Fn(&Pin) -> String) {
        let Some(g) = self.group_mut(id) else { return };
        g.pins.0.sort_by_cached_key(|p| key(p).to_lowercase());
        g.places = None;
    }
}

/// A drag refers to an item, never to its position in a list that may change under the pointer.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Tile {
    App(String),
    Folder(u32),
    Url(u32),
}

impl Tile {
    /// Stable key used by per-group settings such as hidden icon text.
    pub fn key(&self) -> String {
        match self {
            Tile::App(id) => format!("app:{id}"),
            Tile::Folder(id) => format!("folder:{id}"),
            Tile::Url(id) => format!("url:{id}"),
        }
    }
}

/// A boundary before the given slot, or the shortcut at that slot in the displayed grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Between(usize),
    Over(usize),
}

impl Zone {
    /// Fractions of the cell width and height. Leave the gutters free for insertion.
    pub fn at(slot: usize, x: f32, y: f32) -> Self {
        if (0.25..=0.75).contains(&x) && (0.1..=0.9).contains(&y) {
            Self::Over(slot)
        } else {
            Self::Between(slot + usize::from(x > 0.5))
        }
    }
}

/// Indices in a target refer to the unmodified grid, even while the neighbours slide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Cancel,
    Insert,
    Wait(usize),
    Group(usize),
    Out,
}

pub struct Drag {
    pub folder: Option<u32>,
    /// The group of tiles of the Windows 10 kind of Start it is about, where tiles do not slide while one is held.
    pub board: Option<u32>,
    pub tiles: Vec<Tile>,
    pub from: usize,
    pub gap: usize,
    pub target: Target,
}

impl Drag {
    pub fn new(pins: &StartPins, folder: Option<u32>, pin: &Tile) -> Option<Self> {
        let tiles = pins.tiles(folder)?;
        let from = tiles.iter().position(|t| t == pin)?;
        Some(Self { folder, board: None, tiles, from, gap: from, target: Target::Cancel })
    }

    /// The held tile leaves a hole. All intervening tiles move one place towards its old position.
    pub fn position(&self, i: usize) -> usize {
        if i == self.from {
            return self.gap;
        }
        let compact = i - usize::from(i > self.from);
        compact + usize::from(compact >= self.gap)
    }

    /// The edges of each cell and the space between cells are insertion points.
    /// Keep a potential group under the pointer until it is armed or the pointer leaves.
    pub fn aim(&mut self, zone: Option<Zone>, outside_folder: bool) {
        let slot = match zone {
            None => {
                self.target = if self.folder.is_some() && outside_folder { Target::Out } else { Target::Cancel };
                self.gap = self.from;
                return;
            }
            Some(Zone::Between(edge)) => edge - usize::from(edge > self.gap),
            Some(Zone::Over(slot)) => {
                if slot != self.gap && slot < self.tiles.len() && self.folder.is_none() && matches!(self.tiles[self.from], Tile::App(_)) {
                    let compact = slot - usize::from(slot > self.gap);
                    let i = compact + usize::from(compact >= self.from);
                    self.target = if matches!(self.tiles[i], Tile::Folder(_)) || self.target == Target::Group(i) { Target::Group(i) } else { Target::Wait(i) };
                    return;
                }
                slot
            }
        };
        self.gap = slot.min(self.tiles.len() - 1);
        self.target = Target::Insert;
    }

    pub fn preview(&self, i: usize) -> Option<&str> {
        match &self.tiles[self.from] {
            Tile::App(id) if self.target == Target::Group(i) => Some(id),
            _ => None,
        }
    }

    pub fn arm(&mut self) {
        if let Target::Wait(i) = self.target {
            self.target = Target::Group(i);
        }
    }

    pub fn finish(self, pins: &mut StartPins, name: &str) -> bool {
        // The app index may have refreshed while the button was down.
        if pins.tiles(self.folder).as_ref() != Some(&self.tiles) {
            return false;
        }
        match self.target {
            Target::Cancel => false,
            Target::Out => match (self.folder, &self.tiles[self.from]) {
                (Some(id), Tile::App(app)) => pins.move_out(id, app),
                _ => false,
            },
            // Whoever lets go at once means the same as one who waits for the preview.
            Target::Group(i) | Target::Wait(i) => pins.group(&self.tiles[self.from], &self.tiles[i], name),
            Target::Insert => pins.shift(self.folder, &self.tiles[self.from], self.gap as isize - self.from as isize),
        }
    }
}

impl Pin {
    pub fn matches(&self, tile: &Tile) -> bool {
        match (self, tile) {
            (Pin::App(a) | Pin::Medium { medium: a } | Pin::Wide { wide: a } | Pin::Large { app: a }, Tile::App(b)) => a == b,
            (Pin::Folder(f), Tile::Folder(id)) => f.id == *id,
            (Pin::Url(u), Tile::Url(id)) => u.id == *id,
            _ => false,
        }
    }
}

impl StartPins {
    pub fn from_bar(ids: &[String]) -> Self {
        Self(ids.iter().cloned().map(Pin::App).collect())
    }

    pub fn folder(&self, id: u32) -> Option<&Folder> {
        self.folders().find(|f| f.id == id)
    }

    /// Pin a folder as a folder tile in a group.
    pub fn add_folder(&mut self, name: &str, apps: Vec<String>, path: Option<String>) -> u32 {
        let id = (1..).find(|&id| self.folder(id).is_none()).unwrap();
        let name = self.folder_name(name);
        self.0.push(Pin::Folder(Folder { id, name, apps, path }));
        id
    }

    pub fn folder_mut(&mut self, id: u32) -> Option<&mut Folder> {
        self.0.iter_mut().find_map(|p| match p {
            Pin::Folder(f) if f.id == id => Some(f),
            _ => None,
        })
    }

    pub fn contains(&self, id: &str) -> bool {
        self.0.iter().any(|p| match p {
            Pin::App(a) | Pin::Medium { medium: a } | Pin::Wide { wide: a } | Pin::Large { app: a } => a == id,
            Pin::Folder(f) => f.apps.iter().any(|a| a == id),
            Pin::Url(_) => false,
        })
    }

    pub fn set_pin(&mut self, id: &str, on: bool) {
        if on {
            if !self.contains(id) {
                self.0.push(Pin::App(id.into()));
            }
        } else {
            self.0.retain_mut(|p| match p {
                Pin::App(a) | Pin::Medium { medium: a } | Pin::Wide { wide: a } | Pin::Large { app: a } => a != id,
                Pin::Folder(f) => {
                    f.apps.retain(|a| a != id);
                    true
                }
                Pin::Url(_) => true,
            });
            self.dissolve();
        }
    }

    /// Take one pin out, to put it somewhere else.
    pub fn take(&mut self, tile: &Tile) -> Option<Pin> {
        let i = self.0.iter().position(|p| p.matches(tile))?;
        Some(self.0.remove(i))
    }

    /// Move a tile by some places, up to the end of the grid.
    pub fn shift(&mut self, folder: Option<u32>, tile: &Tile, by: isize) -> bool {
        let Some((n, from)) = self.tiles(folder).and_then(|t| Some((t.len(), t.iter().position(|t| t == tile)?))) else { return false };
        let to = from.saturating_add_signed(by).min(n - 1);
        match folder.map(|id| self.folder_mut(id)) {
            None => crate::layout::move_item(&mut self.0, from, to),
            Some(Some(f)) => crate::layout::move_item(&mut f.apps, from, to),
            Some(None) => return false,
        }
        from != to
    }
    /// The app next to this one in the grid, for a folder of the two.
    pub fn neighbour(&self, id: &str) -> Option<&str> {
        let at = self.0.iter().position(|p| p.matches(&Tile::App(id.into())))?;
        [Some(at + 1), at.checked_sub(1)].into_iter().flatten().find_map(|i| match self.0.get(i)? {
            Pin::App(a) | Pin::Medium { medium: a } | Pin::Wide { wide: a } | Pin::Large { app: a } => Some(a.as_str()),
            _ => None,
        })
    }
    pub fn folders(&self) -> impl Iterator<Item = &Folder> {
        self.0.iter().filter_map(|p| match p {
            Pin::Folder(f) => Some(f),
            _ => None,
        })
    }

    /// A folder with a single app in it is only in the way, and one with none even more.
    fn dissolve(&mut self) {
        for p in &mut self.0 {
            if let Pin::Folder(f) = p {
                if f.apps.len() == 1 {
                    *p = Pin::App(f.apps.remove(0));
                }
            }
        }
        self.0.retain(|p| !matches!(p, Pin::Folder(f) if f.apps.is_empty()));
    }

    pub fn tiles(&self, folder: Option<u32>) -> Option<Vec<Tile>> {
        Some(if let Some(id) = folder {
            self.folder(id)?.apps.iter().cloned().map(Tile::App).collect()
        } else {
            self.0
                .iter()
                .map(|p| match p {
                    Pin::App(a) | Pin::Medium { medium: a } | Pin::Wide { wide: a } | Pin::Large { app: a } => Tile::App(a.clone()),
                    Pin::Folder(f) => Tile::Folder(f.id),
                    Pin::Url(u) => Tile::Url(u.id),
                })
                .collect()
        })
    }

    /// Use the same available name in the preview and on release.
    pub fn folder_name(&self, base: &str) -> String {
        let mut title = base.to_owned();
        let mut suffix = 2;
        while self.folders().any(|f| f.name == title) {
            title = format!("{base} ({suffix})");
            suffix += 1;
        }
        title
    }

    /// Keep the destination's place. The hovered shortcut is the first child.
    pub fn group(&mut self, from: &Tile, to: &Tile, name: &str) -> bool {
        let Tile::App(app) = from else { return false };
        let index = |t| self.0.iter().position(|p| p.matches(t));
        let (Some(i), Some(j)) = (index(from), index(to)) else { return false };
        if i == j {
            return false;
        }
        match &mut self.0[j] {
            Pin::Folder(f) => f.apps.push(app.clone()),
            Pin::App(other) | Pin::Medium { medium: other } | Pin::Wide { wide: other } | Pin::Large { app: other } => {
                let apps = vec![other.clone(), app.clone()];
                let id = (1..).find(|&id| self.folder(id).is_none()).unwrap();
                self.0[j] = Pin::Folder(Folder { id, name: self.folder_name(name), apps, path: None });
            }
            Pin::Url(_) => return false,
        }
        self.0.remove(i);
        true
    }

    pub fn rename(&mut self, id: u32, name: &str) {
        if let Some(f) = self.folder_mut(id).filter(|_| !name.trim().is_empty()) {
            f.name = name.trim().into();
        }
    }

    pub fn ungroup(&mut self, id: u32) {
        let Some(i) = self.0.iter().position(|p| p.matches(&Tile::Folder(id))) else { return };
        if let Pin::Folder(f) = self.0.remove(i) {
            self.0.splice(i..i, f.apps.into_iter().map(Pin::App));
        }
    }

    pub fn move_out(&mut self, folder: u32, app: &str) -> bool {
        let Some(i) = self.0.iter().position(|p| p.matches(&Tile::Folder(folder))) else { return false };
        let Pin::Folder(f) = &mut self.0[i] else { return false };
        let Some(j) = f.apps.iter().position(|a| a == app) else { return false };
        let id = f.apps.remove(j);
        self.0.insert(i + 1, Pin::App(id));
        self.dissolve();
        true
    }

    pub fn mend(&mut self, mut resolve: impl FnMut(&str) -> String) {
        for p in &mut self.0 {
            match p {
                Pin::App(a) | Pin::Medium { medium: a } | Pin::Wide { wide: a } | Pin::Large { app: a } => *a = resolve(a),
                Pin::Folder(f) => {
                    for a in &mut f.apps {
                        *a = resolve(a);
                    }
                }
                Pin::Url(_) => {}
            }
        }
        self.repair();
    }

    /// A shortcut and a program can turn out to refer to the same app.
    pub fn repair(&mut self) {
        let mut apps = HashSet::new();
        let mut folders = HashSet::new();
        let mut urls = HashSet::new();
        self.0.retain_mut(|p| match p {
            Pin::App(a) | Pin::Medium { medium: a } | Pin::Wide { wide: a } | Pin::Large { app: a } => apps.insert(a.clone()),
            Pin::Url(u) => {
                if !urls.insert(u.id) {
                    u.id = (1..).find(|id| urls.insert(*id)).unwrap();
                }
                true
            }
            Pin::Folder(f) => {
                if !folders.insert(f.id) {
                    f.id = (1..).find(|id| folders.insert(*id)).unwrap();
                }
                f.apps.retain(|a| apps.insert(a.clone()));
                true
            }
        });
        self.dissolve();
    }
}

/// A pin in the layout Windows writes: an app by its id, or the file of a shortcut.
#[derive(Clone, Debug, PartialEq)]
pub enum Exported {
    App(String),
    Link(String),
}

/// The pins in what `Export-StartLayout` writes, in their order. It puts the apps of a folder in a row and does not tell
/// that there was one. `None`: this is something else, such as the layout of Windows 10.
pub fn exported(json: &str) -> Option<Vec<Exported>> {
    let root: serde_json::Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).ok()?;
    let text = |pin: &serde_json::Value, key: &str| pin.get(key)?.as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let pin = |p| text(p, "desktopAppLink").map(Exported::Link).or_else(|| text(p, "packagedAppId").or_else(|| text(p, "desktopAppId")).map(Exported::App));
    Some(root.get("pinnedList")?.as_array()?.iter().filter_map(pin).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn app(s: &str) -> Tile {
        Tile::App(s.into())
    }

    fn pins() -> StartPins {
        StartPins::from_bar(&["a".into(), "b".into(), "c".into()])
    }

    #[test]
    fn moving_between_rows_does_not_arm_a_folder() {
        let mut p = pins();
        let mut d = Drag::new(&p, None, &app("a")).unwrap();
        d.aim(Some(Zone::at(1, 0.5, 0.5)), false);
        assert_eq!(d.target, Target::Wait(1));
        d.aim(Some(Zone::at(1, 0.5, 0.98)), false);
        d.arm();
        assert_eq!(d.target, Target::Insert);
        d.aim(Some(Zone::at(5, 0.5, 0.5)), false);
        assert_eq!(d.gap, 2);
        assert!(d.finish(&mut p, "Folder"));
        assert_eq!(p.tiles(None).unwrap(), ["b", "c", "a"].map(app));
    }

    #[test]
    fn moves_the_gap_in_both_directions_then_inserts() {
        let mut p = pins();
        let mut d = Drag::new(&p, None, &app("a")).unwrap();
        d.aim(Some(Zone::at(1, 0.95, 0.5)), false);
        assert_eq!([0, 1, 2].map(|i| d.position(i)), [1, 0, 2]);
        d.aim(Some(Zone::at(2, 0.05, 0.5)), false);
        assert_eq!(d.gap, 1);
        d.aim(Some(Zone::at(2, 0.95, 0.5)), false);
        assert!(d.finish(&mut p, "Folder"));
        assert_eq!(p.tiles(None).unwrap(), ["b", "c", "a"].map(app));
        let mut d = Drag::new(&p, None, &app("a")).unwrap();
        d.aim(Some(Zone::at(0, 0.0, 0.5)), false);
        assert!(d.finish(&mut p, "Folder"));
        assert_eq!(p, pins());
    }

    #[test]
    fn only_a_sustained_hover_groups_and_a_changed_grid_cancels() {
        let mut p = pins();
        let mut d = Drag::new(&p, None, &app("c")).unwrap();
        d.aim(Some(Zone::at(0, 0.5, 0.5)), false);
        assert_eq!(d.target, Target::Wait(0));
        d.arm();
        d.aim(Some(Zone::at(0, 0.52, 0.5)), false);
        assert_eq!(d.target, Target::Group(0));
        d.aim(Some(Zone::at(1, 0.5, 0.5)), false);
        assert_eq!(d.target, Target::Wait(1));
        d.aim(None, false);
        d.arm();
        assert!(!d.finish(&mut p, "Folder"));
        assert_eq!(p, pins());
        let mut d = Drag::new(&p, None, &app("c")).unwrap();
        d.aim(Some(Zone::at(0, 0.5, 0.5)), false);
        d.arm();
        p.set_pin("a", false);
        assert!(!d.finish(&mut p, "Folder"));
        assert!(p.folder(1).is_none());
    }

    #[test]
    fn hover_on_a_shifted_app_uses_the_visible_target() {
        let mut p = pins();
        let mut d = Drag::new(&p, None, &app("a")).unwrap();
        d.aim(Some(Zone::at(2, 0.98, 0.5)), false);
        d.aim(Some(Zone::at(0, 0.5, 0.5)), false);
        d.arm();
        assert!(d.finish(&mut p, "Tools"));
        assert_eq!(p.folder(1).unwrap().apps, ["b", "a"]);
        let mut d = Drag::new(&p, None, &app("c")).unwrap();
        d.aim(Some(Zone::at(0, 0.5, 0.5)), false);
        assert_eq!(d.target, Target::Group(0));
        assert!(d.finish(&mut p, "Tools"));
        let mut d = Drag::new(&p, Some(1), &app("c")).unwrap();
        d.aim(Some(Zone::at(0, 0.5, 0.5)), false);
        d.arm();
        assert!(d.finish(&mut p, "Tools"));
        assert_eq!(p.folder(1).unwrap().apps, ["c", "b", "a"]);
        let mut d = Drag::new(&p, Some(1), &app("b")).unwrap();
        d.aim(None, true);
        assert!(d.finish(&mut p, "Tools"));
        p.ungroup(1);
        assert_eq!(p.tiles(None).unwrap(), ["c", "a", "b"].map(app));
    }

    #[test]
    fn reads_the_layout_windows_writes() {
        let json = r#"{"pinnedList":[{"desktopAppLink":"%APPDATA%\\Editor.lnk"},{"packagedAppId":"One!App"},{"secondaryTile":{}},{"desktopAppId":" MSEdge "},{"desktopAppId":""},null]}"#;
        let pins = [Exported::Link(r"%APPDATA%\Editor.lnk".into()), Exported::App("One!App".into()), Exported::App("MSEdge".into())];
        assert_eq!(exported(&format!("\u{feff}{json}")), Some(pins.into()));
        assert!(["", "{}", "<LayoutModificationTemplate/>", r#"{"pinnedList":1}"#].iter().all(|s| exported(s).is_none()));
    }
    #[test]
    fn letting_go_over_an_app_makes_a_folder_at_once() {
        let mut p = pins();
        let mut d = Drag::new(&p, None, &app("c")).unwrap();
        d.aim(Some(Zone::Over(0)), false);
        assert!(d.finish(&mut p, "Tools"));
        assert_eq!((p.tiles(None).unwrap(), &p.folder(1).unwrap().apps[..]), (vec![Tile::Folder(1), app("b")], &["a".to_string(), "c".into()][..]));
    }

    #[test]
    fn a_folder_with_one_app_left_is_that_app() {
        let folder = || {
            let mut p = pins();
            assert!(p.group(&app("b"), &app("a"), "Work"));
            p
        };
        let mut p = folder();
        assert!(p.move_out(1, "a"));
        assert_eq!(p.tiles(None).unwrap(), ["b", "a", "c"].map(app));
        let mut p = folder();
        p.set_pin("a", false);
        assert_eq!(p.tiles(None).unwrap(), ["b", "c"].map(app));
        // Both turn out to be one app, or the file was changed by hand.
        let mut p = folder();
        p.mend(|_| "x".into());
        assert_eq!(p.tiles(None).unwrap(), [app("x")]);
        let c = Config::parse("[bar]\nstart_pins = ['a', { id = 1, name = 'Work', apps = [] }, { id = 2, name = 'Play', apps = ['b'] }]");
        assert_eq!(c.bar.start_pins.unwrap().tiles(None).unwrap(), ["a", "b"].map(app));
    }

    #[test]
    fn the_keyboard_can_do_it_too() {
        let mut p = pins();
        assert_eq!([p.neighbour("a"), p.neighbour("c"), p.neighbour("d")], [Some("b"), Some("b"), None]);
        assert!(p.shift(None, &app("a"), 1) && p.shift(None, &app("a"), 6) && !p.shift(None, &app("a"), 1));
        assert_eq!(p.tiles(None).unwrap(), ["b", "c", "a"].map(app));
        assert!(p.shift(None, &app("a"), -6) && !p.shift(None, &app("d"), -1) && !p.shift(Some(3), &app("a"), 1));
        assert_eq!(p, pins());
        p.group(&app("b"), &app("a"), "Work");
        assert!(p.shift(Some(1), &app("b"), -1));
        assert_eq!((&p.folder(1).unwrap().apps[..], p.neighbour("c")), (&["b".to_string(), "a".into()][..], None));
    }

    #[test]
    fn unique_names_and_no_nested_folders() {
        let mut p = pins();
        p.set_pin("d", true);
        assert!(p.group(&app("a"), &app("c"), "Folder"));
        assert!(p.group(&app("d"), &app("b"), "Folder"));
        assert_eq!(p.folder(2).unwrap().name, "Folder (2)");
        assert!(!p.group(&Tile::Folder(2), &Tile::Folder(1), "Folder"));
        let mut d = Drag::new(&p, None, &Tile::Folder(2)).unwrap();
        d.aim(Some(Zone::at(1, 0.5, 0.5)), false);
        d.arm();
        assert!(d.finish(&mut p, "Folder"));
        assert_eq!(p.tiles(None).unwrap(), [Tile::Folder(1), Tile::Folder(2)]);
    }

    #[test]
    fn pins_are_unique_across_folders_and_can_be_removed_from_search() {
        let mut p = pins();
        p.group(&app("a"), &app("b"), "Work");
        p.set_pin("a", true);
        p.mend(|s| if s == "c" { "a".into() } else { s.into() });
        assert_eq!(p.0.len(), 1);
        p.set_pin("a", false);
        assert!(!p.contains("a") && p.contains("b"));
        p.set_pin("b", false);
        assert!(p.0.is_empty());
    }

    #[test]
    fn old_lists_and_folders_round_trip_in_toml() {
        let mut cfg = Config::parse(
            r#"[bar]
start_pins = ["a", "b", "c"]"#,
        );
        assert_eq!(cfg.bar.start_pins, Some(pins()));
        let p = cfg.bar.start_pins.as_mut().unwrap();
        p.group(&app("a"), &app("b"), "Work");
        p.rename(1, "  Работа  ");
        p.rename(1, " ");
        assert_eq!(p.folder(1).unwrap().name, "Работа");
        assert_eq!(Config::parse(&toml::to_string_pretty(&cfg).unwrap()), cfg);
        let p = cfg.bar.start_pins.as_mut().unwrap();
        p.group(&app("c"), &Tile::Folder(1), "Work");
        assert_eq!(Config::parse(&toml::to_string_pretty(&cfg).unwrap()), cfg);
        cfg.bar.start_pins.as_mut().unwrap().ungroup(1);
        assert_eq!(Config::parse(&toml::to_string_pretty(&cfg).unwrap()), cfg);
    }

    fn wall() -> Groups {
        let mut g = Groups::seeded(StartPins::from_bar(&["a".into(), "b".into(), "c".into()]), "One");
        let two = g.new_group("Two");
        g.group_mut(two).unwrap().pins.0.push(Pin::Large { app: "d".into() });
        g
    }
    fn names(pins: &[Pin]) -> Vec<&str> {
        pins.iter().map(|p| match p {
            Pin::App(a) | Pin::Medium { medium: a } | Pin::Wide { wide: a } | Pin::Large { app: a } => a.as_str(),
            _ => "?",
        }).collect()
    }
    #[test]
    fn a_tile_moves_within_its_group_and_to_another() {
        let mut g = wall();
        let two = g.list[1].id;
        // "a" (place 0) goes between "b" and "c": place 1 in the group without it.
        let d = TileDrag { from: Some((1, 0)), tile: app("a"), over: Some((1, 1)), place: None, cols: 6, tab: None };
        assert!(g.place(&d));
        assert_eq!(names(&g.group(1).unwrap().pins.0), ["b", "a", "c"]);
        // "b" leaves for the other group at its start, "c" goes to the end of it.
        let d = TileDrag { from: Some((1, 0)), tile: app("b"), over: Some((two, 0)), place: None, cols: 6, tab: None };
        assert!(g.place(&d));
        let d = TileDrag { from: Some((1, 1)), tile: app("c"), over: Some((two, 2)), place: None, cols: 6, tab: None };
        assert!(g.place(&d));
        assert_eq!(names(&g.group(1).unwrap().pins.0), ["a"]);
        let two_pins = &g.group(two).unwrap().pins.0;
        assert_eq!(names(two_pins), ["b", "d", "c"]);
        assert!(matches!(two_pins[1], Pin::Large { .. }));
        // What is no longer where the drag said is not moved.
        let d = TileDrag { from: Some((1, 0)), tile: app("b"), over: Some((two, 0)), place: None, cols: 6, tab: None };
        assert!(!g.place(&d));
        let d = TileDrag { from: Some((1, 0)), tile: app("a"), over: Some((99, 0)), place: None, cols: 6, tab: None };
        assert!(!g.place(&d));
        // A large tile keeps its size on the way.
        let d = TileDrag { from: Some((two, 1)), tile: app("d"), over: Some((1, 1)), place: None, cols: 6, tab: None };
        assert!(g.place(&d));
        assert!(matches!(g.group(1).unwrap().pins.0[1], Pin::Large { .. }));
    }
    #[test]
    fn an_app_dragged_in_lands_once_and_a_pinned_one_moves() {
        let mut g = wall();
        let d = TileDrag { from: None, tile: app("x"), over: Some((1, 1)), place: None, cols: 6, tab: None };
        assert!(g.place(&d));
        assert_eq!(names(&g.group(1).unwrap().pins.0), ["a", "x", "b", "c"]);
        // Already there: the same drag is refused, as is one that claims it came from the list.
        assert!(!g.place(&d));
        assert!(!g.insert_app(1, "x", 0));
        // From the list, but already pinned: it is the tile on the wall that moves.
        assert_eq!(g.find_tile(&app("x")), Some((1, 1)));
        let moved = TileDrag { from: g.find_tile(&app("x")), tile: app("x"), over: Some((2, 0)), place: None, cols: 6, tab: None };
        assert!(g.place(&moved));
        assert_eq!(g.find_tile(&app("x")), Some((g.list[1].id, 0)));
        // Inside a folder it is held, but has no place on the wall to move from.
        let two = g.list[1].id;
        g.group_mut(1).unwrap().pins.group(&app("a"), &app("b"), "Work");
        assert!(g.holds("b"));
        assert_eq!(g.find_tile(&app("b")), None);
        let d = TileDrag { from: None, tile: app("b"), over: Some((two, 0)), place: None, cols: 6, tab: None };
        assert!(!g.place(&d));
        assert!(g.insert_app(two, "y", 99));
        assert_eq!(g.group(two).unwrap().pins.0.last(), Some(&Pin::App("y".into())));
    }
}
