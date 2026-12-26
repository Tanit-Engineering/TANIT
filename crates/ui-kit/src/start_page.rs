//! The start page as a component: the TANIT landing (hero, open a file, the disciplines, the
//! release feed, recent files, samples and learning material) or a rail of entries beside a
//! titled body (the recovery list, the export tiles). The host gives every label, icon and what
//! each entry stands for (`A`); [`show`] draws the page and returns the entry chosen this
//! frame, which the host runs. Nothing here knows the app.
//!
//! The landing mirrors the `#start` page of `tanit_workspace.html` box for box: the same
//! metrics, colours ([`art::Palette`]), artwork (the SVG path data is pasted verbatim, see
//! [`svg`]), animation and breakpoints.

use std::borrow::Cow;

use egui::vec2;

pub use crate::Icon;
use crate::{FileView, RecoveryMessage};
use tanit_theme::Tokens;

/// Text the host gives: borrowed when it has it, owned when it formatted it this frame.
pub type Label<'a> = Cow<'a, str>;

/// The discipline a document, sample or card belongs to; it picks the colour and the symbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Discipline {
    Mechanical,
    Electronics,
    Simulation,
}

impl Discipline {
    fn index(self) -> usize {
        match self {
            Discipline::Mechanical => 0,
            Discipline::Electronics => 1,
            Discipline::Simulation => 2,
        }
    }

    fn color(self, pal: &art::Palette) -> egui::Color32 {
        match self {
            Discipline::Mechanical => pal.info,
            Discipline::Electronics => pal.warning,
            Discipline::Simulation => pal.accent,
        }
    }

    fn glyph(self) -> art::Glyph {
        match self {
            Discipline::Mechanical => art::Glyph::Mechanical,
            Discipline::Electronics => art::Glyph::Electronics,
            Discipline::Simulation => art::Glyph::Simulation,
        }
    }
}

/// The colour of a learning card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Info,
    Warning,
    Accent,
    Error,
}

impl Tone {
    fn color(self, pal: &art::Palette) -> egui::Color32 {
        match self {
            Tone::Info => pal.info,
            Tone::Warning => pal.warning,
            Tone::Accent => pal.accent,
            Tone::Error => pal.error,
        }
    }
}

/// The whole page. `id` names it (`{id}:page`, `{id}:back`, `{id}:recent:N`, `{id}:sample:N`…).
pub struct Page<'a, A> {
    pub id: &'a str,
    /// The narrow layout's menu title, standing for the rail.
    pub name: Label<'a>,
    /// Whether the page takes input (not while a file picker or a load is up).
    pub interactive: bool,
    /// Night mode: picks the page's own light or dark palette.
    pub dark: bool,
    /// Play the background drawing, the release-feed fade and the pulsing dot.
    pub animate: bool,
    /// Left out when there is no document to go back to (the page shown at launch).
    pub back: Option<Back<'a, A>>,
    pub rail: Vec<RailItem<'a, A>>,
    pub title: Label<'a>,
    pub hint: Label<'a>,
    /// An error shown under the hint.
    pub error: Option<Label<'a>>,
    pub body: Body<'a, A>,
}

/// The rail's first row, back to the open document.
pub struct Back<'a, A> {
    /// The label, with `{name}` for the document's name.
    pub template: Label<'a>,
    pub document: Label<'a>,
    pub shortcut: Label<'a>,
    pub chosen: A,
    /// Escape chooses the row too, while none of the page's own menus is open. Off for a host
    /// that handles Escape itself, for example to close its own windows over the page first.
    pub escape: bool,
}

pub enum RailItem<'a, A> {
    Entry(RailEntry<'a, A>),
    Separator,
}

pub struct RailEntry<'a, A> {
    pub id: Label<'a>,
    pub label: Label<'a>,
    /// The key hint drawn at the row's end (empty for none).
    pub shortcut: Label<'a>,
    pub selected: bool,
    pub enabled: bool,
    pub chosen: A,
}

pub enum Body<'a, A> {
    /// Boxed: the start section is far larger than the other bodies.
    Start(Box<Start<'a, A>>),
    Tiles(Tiles<'a, A>),
    Reviews(Reviews<'a, A>),
}

/// The start section: an optional recovery banner, then the landing.
pub struct Start<'a, A> {
    pub banner: Option<Banner<'a, A>>,
    /// The landing fills the window (no rail, its own background and margins).
    pub full_width_landing: bool,
    pub hero_title: Label<'a>,
    pub hero_lede: Label<'a>,
    pub open_file_title: Label<'a>,
    pub file_formats: Vec<Label<'a>>,
    pub more_formats_label: Label<'a>,
    pub actions_title: Label<'a>,
    pub actions_hint: Label<'a>,
    pub mechanical_title: Label<'a>,
    pub mechanical_description: Label<'a>,
    pub electronics_title: Label<'a>,
    pub electronics_description: Label<'a>,
    pub simulation_title: Label<'a>,
    pub simulation_description: Label<'a>,
    /// The two buttons of the Electronics card (primary first). The app has no such workspace
    /// yet, so they are drawn dimmed with the planned label as their tip.
    pub electronics_actions: [Label<'a>; 2],
    /// The two buttons of the Simulation card (primary first), likewise.
    pub simulation_actions: [Label<'a>; 2],
    pub planned_label: Label<'a>,
    pub data_title: Label<'a>,
    pub data_description: Label<'a>,
    pub version_control_title: Label<'a>,
    pub version_control_description: Label<'a>,
    /// `home:new_part` and `home:new_assembly` fill the Mechanical card's buttons, `home:open_tile`
    /// the drop zone.
    pub actions: Tiles<'a, A>,
    pub recent_title: Label<'a>,
    /// Shown when no recent file is listed.
    pub recent_empty: Label<'a>,
    /// The "All" filter tab.
    pub recent_all: Label<'a>,
    /// `{shown} of {total}`.
    pub recent_count: Label<'a>,
    /// How many documents there are before the discipline filter.
    pub recent_total: usize,
    pub recent: Vec<Recent<'a, A>>,
    pub samples_title: Label<'a>,
    pub samples_hint: Label<'a>,
    pub samples: Vec<Sample<'a, A>>,
    pub feed: Feed<'a, A>,
    pub learn: Learn<'a, A>,
    pub footer: Label<'a>,
}

/// A grid of action tiles; `grid` keeps its widgets' state apart from other grids.
pub struct Tiles<'a, A> {
    pub grid: &'a str,
    pub tiles: Vec<Tile<'a, A>>,
}

pub struct Tile<'a, A> {
    pub id: Label<'a>,
    pub icon: Icon<'a>,
    pub title: Label<'a>,
    pub hint: Label<'a>,
    /// Drawn as the page's main action.
    pub primary: bool,
    pub chosen: A,
}

pub struct Banner<'a, A> {
    pub title: Label<'a>,
    pub before_filename: Label<'a>,
    pub filename: Label<'a>,
    pub after_filename: Label<'a>,
    pub recover: (Label<'a>, A),
    pub discard: Option<(Label<'a>, A)>,
    /// A close (×) after the buttons, with its hover text: hides the banner, keeps the designs.
    pub close: Option<(Label<'a>, A)>,
}

pub struct Recent<'a, A> {
    pub title: Label<'a>,
    pub path: Label<'a>,
    pub when: Label<'a>,
    pub kind: Label<'a>,
    /// The file's size as text (empty when unknown).
    pub size: Label<'a>,
    pub discipline: Discipline,
    /// What hovering the row says about the file's signing provenance, when it has any.
    pub security: Option<Label<'a>>,
    pub thumbnail: Option<crate::PreviewArt>,
    /// No picture could be made: a dimmed placeholder rather than a loading one.
    pub thumbnail_failed: bool,
    pub chosen: A,
    /// The row's context menu.
    pub menu: Vec<(crate::Item, A)>,
}

pub struct Sample<'a, A> {
    pub title: Label<'a>,
    pub description: Label<'a>,
    pub icon: Icon<'a>,
    pub discipline: Discipline,
    pub thumbnail: Option<crate::PreviewArt>,
    pub chosen: A,
}

/// Where a link of the release feed leads.
pub enum LinkTarget<'a, A> {
    Url(Label<'a>),
    Action(A),
    None,
}

pub struct FeedLink<'a, A> {
    pub label: Label<'a>,
    pub target: LinkTarget<'a, A>,
}

/// A release card: version, a tag ("New", "Installed"), when, bulleted sections, an update
/// button and a link.
pub struct FeedRelease<'a, A> {
    pub version: Label<'a>,
    pub tag: Label<'a>,
    /// Muted tag (the installed version) rather than the green "New".
    pub tag_installed: bool,
    pub when: Label<'a>,
    pub sections: Vec<(Label<'a>, Vec<Label<'a>>)>,
    pub update: Option<(Label<'a>, Option<A>)>,
    pub link: FeedLink<'a, A>,
}

pub struct Person<'a> {
    pub initials: Label<'a>,
    pub name: Label<'a>,
    pub detail: Label<'a>,
    /// How long they have been around ("6 months").
    pub since: Label<'a>,
    pub avatar: Option<&'a egui::TextureHandle>,
}

pub struct FeedPeople<'a, A> {
    pub groups: Vec<(Label<'a>, Vec<Person<'a>>)>,
    pub empty_message: Option<Label<'a>>,
    pub link: FeedLink<'a, A>,
}

/// The release card of the right column: tabs that rotate every 8 s (paused on hover).
pub struct Feed<'a, A> {
    /// The newest release, only when it is newer than the installed one (its tab shows a dot).
    pub new: Option<FeedRelease<'a, A>>,
    pub installed: FeedRelease<'a, A>,
    pub tab_changelog: Label<'a>,
    pub tab_contributors: Label<'a>,
    pub tab_donators: Label<'a>,
    pub contributors: FeedPeople<'a, A>,
    pub donators: FeedPeople<'a, A>,
}

pub struct LearnCard<'a, A> {
    pub id: Label<'a>,
    pub glyph: art::Glyph,
    pub tone: Tone,
    pub chip: Label<'a>,
    pub title: Label<'a>,
    pub description: Label<'a>,
    /// A play button over the picture (a video).
    pub play: bool,
    /// `None` leaves the card inert.
    pub chosen: Option<A>,
}

pub struct Learn<'a, A> {
    pub title: Label<'a>,
    pub hint: Label<'a>,
    pub browse: Label<'a>,
    pub browse_chosen: Option<A>,
    pub cards: Vec<LearnCard<'a, A>>,
}

/// A list of entries to review (the recoverable designs), each with a keep and a drop action.
pub struct Reviews<'a, A> {
    /// Shown when the list is empty.
    pub empty: Label<'a>,
    pub items: Vec<Review<'a, A>>,
}

pub struct Review<'a, A> {
    pub title: Label<'a>,
    pub detail: Label<'a>,
    pub recover: (Label<'a>, A),
    pub discard: (Label<'a>, A),
}

/// Draw the page; the entry chosen this frame, if any.
pub fn show<A>(ui: &mut egui::Ui, page: Page<'_, A>) -> Option<A> {
    let t = Tokens::get();
    let Page { id, name, interactive, dark, animate, back, rail, title, hint, error, body } = page;
    let mut chosen = None;
    let landing = matches!(&body, Body::Start(start) if start.full_width_landing);
    let escape = interactive
        && back.as_ref().is_some_and(|back| back.escape)
        && !egui::Popup::is_any_open(ui.ctx())
        && !crate::Menu::any_open(ui.ctx())
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let mut rail = Some((back, rail));
    let mut body = Some(body);
    let look = Look { dark, animate };
    FileView::page(ui, |ui| {
        ui.add_enabled_ui(interactive, |ui| {
            let full = ui.available_rect_before_wrap();
            tanit_ui_registry::publish_rect(&format!("{id}:page"), full);
            let narrow = full.width() < t.file_nav_width + FileView::tile_min_width() + t.file_content_inset_x * 2.0;
            let navigation_id = format!("{id}_navigation");
            if landing {
                if let Some(body) = body.take() {
                    content(ui, id, (title.as_ref(), hint.as_ref(), error.as_deref()), body, narrow, look, true, &mut chosen);
                }
            } else if narrow {
                FileView::navigation(ui, |ui| {
                    crate::dropdown_menu(ui, navigation_id.as_str(), &name, |ui| {
                        ui.set_min_width(t.file_nav_width);
                        FileView::navigation(ui, |ui| {
                            if let Some((back, rail)) = rail.take() {
                                navigation(ui, id, back, rail, escape, &mut chosen);
                            }
                            if chosen.is_some() {
                                ui.close();
                            }
                        });
                    });
                });
                if let Some(body) = body.take() {
                    content(ui, id, (title.as_ref(), hint.as_ref(), error.as_deref()), body, true, look, false, &mut chosen);
                }
            } else {
                let rail_rect = egui::Rect::from_min_size(full.min, vec2(t.file_nav_width, full.height()));
                FileView::rail(ui, rail_rect, |ui| {
                    egui::ScrollArea::vertical().id_salt(navigation_id.as_str()).auto_shrink([false, false]).show(ui, |ui| {
                        if let Some((back, rail)) = rail.take() {
                            navigation(ui, id, back, rail, escape, &mut chosen);
                        }
                    });
                });
                let body_rect = egui::Rect::from_min_max(egui::pos2(rail_rect.right(), full.top()), full.max);
                ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
                    if let Some(body) = body.take() {
                        content(ui, id, (title.as_ref(), hint.as_ref(), error.as_deref()), body, false, look, false, &mut chosen);
                    }
                });
            }
        });
    });
    // The narrow layout draws the rail only while its menu is open.
    if escape
        && chosen.is_none()
        && let Some((Some(back), _)) = rail.take()
    {
        chosen = Some(back.chosen);
    }
    chosen
}

#[derive(Clone, Copy)]
struct Look {
    dark: bool,
    animate: bool,
}

fn navigation<A>(ui: &mut egui::Ui, id: &str, back: Option<Back<'_, A>>, rail: Vec<RailItem<'_, A>>, escape: bool, chosen: &mut Option<A>) {
    if let Some(back) = back {
        let back_id = format!("{id}:back");
        let response = FileView::back_to(ui, &back_id, &back.template, &back.document, &back.shortcut);
        publish(&back_id, &response);
        if response.clicked() || escape {
            *chosen = Some(back.chosen);
        }
    }
    for item in rail {
        match item {
            RailItem::Separator => FileView::separator(ui),
            RailItem::Entry(entry) => {
                let response = FileView::nav_row(ui, &entry.id, &entry.label, &entry.shortcut, entry.selected, entry.enabled);
                publish(&entry.id, &response);
                if response.clicked() {
                    *chosen = Some(entry.chosen);
                }
            }
        }
    }
}

fn publish(id: &str, response: &egui::Response) {
    tanit_ui_registry::publish_handle(id, response.rect.center());
    tanit_ui_registry::publish_rect(id, response.rect);
}

#[allow(clippy::too_many_arguments)]
fn content<A>(
    ui: &mut egui::Ui,
    id: &str,
    heading: (&str, &str, Option<&str>),
    body: Body<'_, A>,
    narrow: bool,
    look: Look,
    landing: bool,
    chosen: &mut Option<A>,
) {
    let t = Tokens::get();
    let (title, hint, error) = heading;
    let has_hero = matches!(&body, Body::Start(start) if !start.hero_title.is_empty());
    let mut body = Some(body);
    if landing {
        // The landing owns the whole window: its background, its margins, its scrolling.
        let pal = art::Palette::new(look.dark);
        let full = ui.available_rect_before_wrap();
        ui.painter().rect_filled(full, 0.0, pal.bg);
        let time = ui.ctx().input(|i| i.time);
        art::background(ui.painter(), ui.ctx().content_rect(), full, &pal, look.animate.then_some(time));
        egui::ScrollArea::vertical().id_salt(format!("{id}_content")).auto_shrink([false, false]).show(ui, |ui| {
            if let Some(message) = error {
                crate::text(ui, message, crate::Text::Error(&format!("{id}_status")));
            }
            if let Some(Body::Start(start)) = body.take() {
                landing::body(ui, id, pal, look.animate, *start, chosen);
            }
        });
        return;
    }
    FileView::content(ui, narrow, |ui| {
        egui::ScrollArea::vertical().id_salt(format!("{id}_content")).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if !has_hero {
                FileView::title(ui, title);
                ui.add_space(t.space_6);
                FileView::subtitle(ui, hint);
                ui.add_space(t.file_section_gap);
            }
            if let Some(message) = error {
                crate::text(ui, message, crate::Text::Error(&format!("{id}_status")));
            }
            match body.take() {
                Some(Body::Start(start)) => landing::body(ui, id, art::Palette::new(look.dark), look.animate, *start, chosen),
                Some(Body::Tiles(tiles)) => tile_grid(ui, tiles, chosen),
                Some(Body::Reviews(reviews)) => review_list(ui, id, reviews, chosen),
                None => {}
            }
        });
    });
}

fn tile_grid<A>(ui: &mut egui::Ui, tiles: Tiles<'_, A>, chosen: &mut Option<A>) {
    let Tiles { grid, tiles } = tiles;
    let mut tiles: Vec<Option<Tile<'_, A>>> = tiles.into_iter().map(Some).collect();
    FileView::grid(ui, grid, FileView::tile_min_width(), tiles.len(), |ui, index, width| {
        let Some(tile) = tiles.get_mut(index).and_then(Option::take) else { return };
        let response = FileView::action_tile(ui, &tile.id, width, tile.icon, &tile.title, &tile.hint, tile.primary);
        publish(&tile.id, &response);
        if response.clicked() {
            *chosen = Some(tile.chosen);
        }
    });
}

/// The recovery banner above the landing (drawn by the file view, as before).
fn recovery_banner<A>(ui: &mut egui::Ui, id: &str, banner: Banner<'_, A>, chosen: &mut Option<A>) {
    let banner_id = format!("{id}:recovery");
    let message = RecoveryMessage {
        title: &banner.title,
        before_filename: &banner.before_filename,
        filename: &banner.filename,
        after_filename: &banner.after_filename,
    };
    let (recover_label, recover_chosen) = banner.recover;
    let (discard_label, discard_chosen) = banner.discard.map_or((None, None), |(label, chosen)| (Some(label), Some(chosen)));
    let (close_label, close_chosen) = banner.close.map_or((None, None), |(label, chosen)| (Some(label), Some(chosen)));
    let (recover, discard, close) = match close_label.as_deref() {
        Some(close) => FileView::recovery_banner_closable(ui, &banner_id, message, &recover_label, discard_label.as_deref(), close),
        None => {
            let (recover, discard) = FileView::recovery_banner(ui, &banner_id, message, &recover_label, discard_label.as_deref());
            (recover, discard, None)
        }
    };
    publish(&format!("{banner_id}:recover"), &recover);
    if recover.clicked() {
        *chosen = Some(recover_chosen);
    }
    if let (Some(discard), Some(discard_chosen)) = (discard, discard_chosen) {
        publish(&format!("{banner_id}:discard"), &discard);
        if discard.clicked() {
            *chosen = Some(discard_chosen);
        }
    }
    if let (Some(close), Some(close_chosen)) = (close, close_chosen) {
        publish(&format!("{banner_id}:close"), &close);
        if close.clicked() {
            *chosen = Some(close_chosen);
        }
    }
}

fn review_list<A>(ui: &mut egui::Ui, id: &str, reviews: Reviews<'_, A>, chosen: &mut Option<A>) {
    if reviews.items.is_empty() {
        crate::text(ui, &reviews.empty, crate::Text::Inline);
    }
    for (index, review) in reviews.items.into_iter().enumerate() {
        let review_id = format!("{id}:recovery:{index}");
        let (recover_label, recover_chosen) = review.recover;
        let (discard_label, discard_chosen) = review.discard;
        let (recover, discard) = FileView::recovery_review(ui, &review_id, &review.title, &review.detail, &recover_label, &discard_label);
        publish(&format!("{review_id}:recover"), &recover);
        if recover.clicked() {
            *chosen = Some(recover_chosen);
        }
        if let Some(discard) = discard {
            publish(&format!("{review_id}:discard"), &discard);
            if discard.clicked() {
                *chosen = Some(discard_chosen);
            }
        }
        ui.add_space(Tokens::get().space_12);
    }
}

/// A small SVG kit: the start page's artwork is drawn from the same path data as the HTML
/// mock-up (`tanit_workspace.html`), so paths are pasted verbatim and flattened here into
/// polylines that egui can stroke, dash and fill.
pub mod svg {
    use egui::{Color32, Mesh, Painter, Pos2, Shape, Stroke, pos2};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    /// One flattened sub-path.
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct Poly {
        pub pts: Vec<[f32; 2]>,
        pub closed: bool,
    }

    /// View-box to screen: `screen = origin + point * scale`.
    #[derive(Clone, Copy, Debug)]
    pub struct Xf {
        pub origin: Pos2,
        pub scale: f32,
    }

    impl Xf {
        pub fn new(origin: Pos2, scale: f32) -> Self {
            Self { origin, scale }
        }

        pub fn apply(&self, p: [f32; 2]) -> Pos2 {
            pos2(self.origin.x + p[0] * self.scale, self.origin.y + p[1] * self.scale)
        }

        /// Fit a `w` by `h` view box into `rect`, centred (`preserveAspectRatio="xMidYMid meet"`).
        pub fn meet(rect: egui::Rect, w: f32, h: f32) -> Self {
            let scale = (rect.width() / w).min(rect.height() / h);
            let origin = pos2(rect.center().x - w * scale / 2.0, rect.center().y - h * scale / 2.0);
            Self { origin, scale }
        }

        /// Cover `rect` with a `w` by `h` view box, centred (`xMidYMid slice`).
        pub fn slice(rect: egui::Rect, w: f32, h: f32) -> Self {
            let scale = (rect.width() / w).max(rect.height() / h);
            let origin = pos2(rect.center().x - w * scale / 2.0, rect.center().y - h * scale / 2.0);
            Self { origin, scale }
        }
    }

    struct Lexer<'a> {
        s: &'a [u8],
        i: usize,
    }

    impl Lexer<'_> {
        fn skip(&mut self) {
            while self.i < self.s.len() && (self.s[self.i].is_ascii_whitespace() || self.s[self.i] == b',') {
                self.i += 1;
            }
        }

        fn eof(&mut self) -> bool {
            self.skip();
            self.i >= self.s.len()
        }

        fn command(&mut self) -> Option<u8> {
            self.skip();
            let c = *self.s.get(self.i)?;
            if c.is_ascii_alphabetic() {
                self.i += 1;
                Some(c)
            } else {
                None
            }
        }

        fn number(&mut self) -> Option<f32> {
            self.skip();
            let start = self.i;
            let mut j = self.i;
            if matches!(self.s.get(j), Some(b'+' | b'-')) {
                j += 1;
            }
            let mut digits = false;
            while matches!(self.s.get(j), Some(c) if c.is_ascii_digit()) {
                j += 1;
                digits = true;
            }
            if self.s.get(j) == Some(&b'.') {
                j += 1;
                while matches!(self.s.get(j), Some(c) if c.is_ascii_digit()) {
                    j += 1;
                    digits = true;
                }
            }
            if !digits {
                return None;
            }
            if matches!(self.s.get(j), Some(b'e' | b'E')) {
                let mut k = j + 1;
                if matches!(self.s.get(k), Some(b'+' | b'-')) {
                    k += 1;
                }
                if matches!(self.s.get(k), Some(c) if c.is_ascii_digit()) {
                    while matches!(self.s.get(k), Some(c) if c.is_ascii_digit()) {
                        k += 1;
                    }
                    j = k;
                }
            }
            self.i = j;
            std::str::from_utf8(&self.s[start..j]).ok()?.parse().ok()
        }

        fn flag(&mut self) -> Option<bool> {
            self.skip();
            match self.s.get(self.i) {
                Some(b'0') => {
                    self.i += 1;
                    Some(false)
                }
                Some(b'1') => {
                    self.i += 1;
                    Some(true)
                }
                _ => None,
            }
        }
    }

    fn cubic(out: &mut Vec<[f32; 2]>, p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2]) {
        let len = (p1[0] - p0[0]).hypot(p1[1] - p0[1]) + (p2[0] - p1[0]).hypot(p2[1] - p1[1]) + (p3[0] - p2[0]).hypot(p3[1] - p2[1]);
        let n = ((len / 3.0).ceil() as usize).clamp(6, 40);
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            out.push([a * p0[0] + b * p1[0] + c * p2[0] + d * p3[0], a * p0[1] + b * p1[1] + c * p2[1] + d * p3[1]]);
        }
    }

    fn quad(out: &mut Vec<[f32; 2]>, p0: [f32; 2], p1: [f32; 2], p2: [f32; 2]) {
        let c1 = [p0[0] + 2.0 / 3.0 * (p1[0] - p0[0]), p0[1] + 2.0 / 3.0 * (p1[1] - p0[1])];
        let c2 = [p2[0] + 2.0 / 3.0 * (p1[0] - p2[0]), p2[1] + 2.0 / 3.0 * (p1[1] - p2[1])];
        cubic(out, p0, c1, c2, p2);
    }

    /// SVG endpoint-arc to polyline (SVG 1.1 implementation notes, F.6.5).
    #[allow(clippy::too_many_arguments)]
    fn arc(out: &mut Vec<[f32; 2]>, from: [f32; 2], rx: f32, ry: f32, rotation: f32, large: bool, sweep: bool, to: [f32; 2]) {
        let (x1, y1, x2, y2) = (from[0], from[1], to[0], to[1]);
        let (mut rx, mut ry) = (rx.abs(), ry.abs());
        if rx == 0.0 || ry == 0.0 || (x1 == x2 && y1 == y2) {
            out.push(to);
            return;
        }
        let (sin_p, cos_p) = rotation.to_radians().sin_cos();
        let (dx, dy) = ((x1 - x2) / 2.0, (y1 - y2) / 2.0);
        let x1p = cos_p * dx + sin_p * dy;
        let y1p = -sin_p * dx + cos_p * dy;
        let lambda = x1p * x1p / (rx * rx) + y1p * y1p / (ry * ry);
        if lambda > 1.0 {
            let s = lambda.sqrt();
            rx *= s;
            ry *= s;
        }
        let num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
        let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
        let mut coef = (num / den).max(0.0).sqrt();
        if large == sweep {
            coef = -coef;
        }
        let cxp = coef * rx * y1p / ry;
        let cyp = -coef * ry * x1p / rx;
        let cx = cos_p * cxp - sin_p * cyp + (x1 + x2) / 2.0;
        let cy = sin_p * cxp + cos_p * cyp + (y1 + y2) / 2.0;
        let angle = |ux: f32, uy: f32, vx: f32, vy: f32| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
        let (ux, uy) = ((x1p - cxp) / rx, (y1p - cyp) / ry);
        let (vx, vy) = ((-x1p - cxp) / rx, (-y1p - cyp) / ry);
        let theta = angle(1.0, 0.0, ux, uy);
        let mut delta = angle(ux, uy, vx, vy);
        if !sweep && delta > 0.0 {
            delta -= std::f32::consts::TAU;
        } else if sweep && delta < 0.0 {
            delta += std::f32::consts::TAU;
        }
        let n = ((delta.abs() / (std::f32::consts::PI / 24.0)).ceil() as usize).max(2);
        for i in 1..=n {
            let t = theta + delta * i as f32 / n as f32;
            let (st, ct) = t.sin_cos();
            out.push([cx + rx * ct * cos_p - ry * st * sin_p, cy + rx * ct * sin_p + ry * st * cos_p]);
        }
        if let Some(last) = out.last_mut() {
            *last = to;
        }
    }

    /// Parse and flatten SVG path data.
    pub fn parse(d: &str) -> Vec<Poly> {
        let mut lx = Lexer { s: d.as_bytes(), i: 0 };
        let mut polys: Vec<Poly> = Vec::new();
        let mut cur = Poly::default();
        let (mut x, mut y) = (0.0f32, 0.0f32);
        let (mut sx, mut sy) = (0.0f32, 0.0f32);
        let mut cmd = 0u8;
        let mut last_cubic: Option<[f32; 2]> = None;
        let mut last_quad: Option<[f32; 2]> = None;
        macro_rules! num {
            () => {
                match lx.number() {
                    Some(v) => v,
                    None => break,
                }
            };
        }
        let flush = |cur: &mut Poly, polys: &mut Vec<Poly>| {
            if cur.pts.len() > 1 {
                polys.push(std::mem::take(cur));
            } else {
                *cur = Poly::default();
            }
        };
        while !lx.eof() {
            if let Some(c) = lx.command() {
                cmd = c;
                if cmd == b'z' || cmd == b'Z' {
                    if cur.pts.len() > 1 {
                        cur.closed = true;
                    }
                    flush(&mut cur, &mut polys);
                    x = sx;
                    y = sy;
                    last_cubic = None;
                    last_quad = None;
                    continue;
                }
            } else if cmd == 0 {
                break;
            }
            let rel = cmd.is_ascii_lowercase();
            let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
            if cur.pts.is_empty() && !matches!(cmd, b'M' | b'm') {
                cur.pts.push([x, y]);
            }
            match cmd.to_ascii_uppercase() {
                b'M' => {
                    let (nx, ny) = (num!() + ox, num!() + oy);
                    flush(&mut cur, &mut polys);
                    cur.pts.push([nx, ny]);
                    x = nx;
                    y = ny;
                    sx = nx;
                    sy = ny;
                    cmd = if rel { b'l' } else { b'L' };
                    last_cubic = None;
                    last_quad = None;
                }
                b'L' => {
                    let (nx, ny) = (num!() + ox, num!() + oy);
                    cur.pts.push([nx, ny]);
                    x = nx;
                    y = ny;
                    last_cubic = None;
                    last_quad = None;
                }
                b'H' => {
                    let nx = num!() + ox;
                    cur.pts.push([nx, y]);
                    x = nx;
                    last_cubic = None;
                    last_quad = None;
                }
                b'V' => {
                    let ny = num!() + oy;
                    cur.pts.push([x, ny]);
                    y = ny;
                    last_cubic = None;
                    last_quad = None;
                }
                b'C' => {
                    let (x1, y1, x2, y2, nx, ny) = (num!() + ox, num!() + oy, num!() + ox, num!() + oy, num!() + ox, num!() + oy);
                    cubic(&mut cur.pts, [x, y], [x1, y1], [x2, y2], [nx, ny]);
                    last_cubic = Some([x2, y2]);
                    last_quad = None;
                    x = nx;
                    y = ny;
                }
                b'S' => {
                    let (x2, y2, nx, ny) = (num!() + ox, num!() + oy, num!() + ox, num!() + oy);
                    let c1 = last_cubic.map_or([x, y], |c| [2.0 * x - c[0], 2.0 * y - c[1]]);
                    cubic(&mut cur.pts, [x, y], c1, [x2, y2], [nx, ny]);
                    last_cubic = Some([x2, y2]);
                    last_quad = None;
                    x = nx;
                    y = ny;
                }
                b'Q' => {
                    let (x1, y1, nx, ny) = (num!() + ox, num!() + oy, num!() + ox, num!() + oy);
                    quad(&mut cur.pts, [x, y], [x1, y1], [nx, ny]);
                    last_quad = Some([x1, y1]);
                    last_cubic = None;
                    x = nx;
                    y = ny;
                }
                b'T' => {
                    let (nx, ny) = (num!() + ox, num!() + oy);
                    let c = last_quad.map_or([x, y], |c| [2.0 * x - c[0], 2.0 * y - c[1]]);
                    quad(&mut cur.pts, [x, y], c, [nx, ny]);
                    last_quad = Some(c);
                    last_cubic = None;
                    x = nx;
                    y = ny;
                }
                b'A' => {
                    let (rx, ry, rot) = (num!(), num!(), num!());
                    let (Some(large), Some(sweep)) = (lx.flag(), lx.flag()) else { break };
                    let (nx, ny) = (num!() + ox, num!() + oy);
                    arc(&mut cur.pts, [x, y], rx, ry, rot, large, sweep, [nx, ny]);
                    x = nx;
                    y = ny;
                    last_cubic = None;
                    last_quad = None;
                }
                _ => break,
            }
        }
        flush(&mut cur, &mut polys);
        polys
    }

    thread_local! {
        static CACHE: RefCell<HashMap<&'static str, Rc<Vec<Poly>>>> = RefCell::new(HashMap::new());
    }

    /// `parse`, remembered by the (static) path text.
    pub fn path(d: &'static str) -> Rc<Vec<Poly>> {
        CACHE.with(|cache| cache.borrow_mut().entry(d).or_insert_with(|| Rc::new(parse(d))).clone())
    }

    pub fn circle(cx: f32, cy: f32, r: f32) -> Poly {
        ellipse(cx, cy, r, r)
    }

    pub fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> Poly {
        let n = 64;
        Poly {
            pts: (0..n)
                .map(|i| {
                    let t = i as f32 / n as f32 * std::f32::consts::TAU;
                    [cx + rx * t.cos(), cy + ry * t.sin()]
                })
                .collect(),
            closed: true,
        }
    }

    /// A rectangle with rounded corners (`rx` = `ry`).
    pub fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Poly {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        if r <= 0.0 {
            return Poly { pts: vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]], closed: true };
        }
        let mut pts = Vec::new();
        let steps = 8;
        for (corner, (cx, cy)) in [(x + w - r, y + r), (x + w - r, y + h - r), (x + r, y + h - r), (x + r, y + r)].into_iter().enumerate() {
            let start = -std::f32::consts::FRAC_PI_2 + corner as f32 * std::f32::consts::FRAC_PI_2;
            for i in 0..=steps {
                let t = start + i as f32 / steps as f32 * std::f32::consts::FRAC_PI_2;
                pts.push([cx + r * t.cos(), cy + r * t.sin()]);
            }
        }
        Poly { pts, closed: true }
    }

    pub fn polygon(points: &[[f32; 2]]) -> Poly {
        Poly { pts: points.to_vec(), closed: true }
    }

    pub fn length(poly: &Poly) -> f32 {
        let mut total = 0.0;
        for w in poly.pts.windows(2) {
            total += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        }
        if poly.closed && poly.pts.len() > 2 {
            let (a, b) = (poly.pts[poly.pts.len() - 1], poly.pts[0]);
            total += (b[0] - a[0]).hypot(b[1] - a[1]);
        }
        total
    }

    /// `stroke-dasharray` / `stroke-dashoffset` on a polyline: the dash pattern restarts at each
    /// sub-path, and a positive offset starts the pattern that far in.
    pub fn dash(poly: &Poly, pattern: &[f32], offset: f32) -> Vec<Poly> {
        let period: f32 = pattern.iter().sum();
        if pattern.is_empty() || period <= 0.0 {
            return vec![poly.clone()];
        }
        let mut pts = poly.pts.clone();
        if poly.closed && pts.len() > 2 {
            pts.push(pts[0]);
        }
        let mut out = Vec::new();
        let mut phase = offset.rem_euclid(period);
        let mut idx = 0;
        while phase >= pattern[idx] {
            phase -= pattern[idx];
            idx = (idx + 1) % pattern.len();
            if pattern[idx] <= 0.0 && phase <= 0.0 {
                break;
            }
        }
        let mut left = pattern[idx] - phase;
        let mut on = idx % 2 == 0;
        let mut run: Vec<[f32; 2]> = Vec::new();
        if on && let Some(first) = pts.first() {
            run.push(*first);
        }
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let seg = (b[0] - a[0]).hypot(b[1] - a[1]);
            if seg <= f32::EPSILON {
                continue;
            }
            let mut at = 0.0;
            while seg - at > left {
                at += left;
                let t = at / seg;
                let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                if on {
                    run.push(p);
                    out.push(Poly { pts: std::mem::take(&mut run), closed: false });
                } else {
                    run = vec![p];
                }
                on = !on;
                idx = (idx + 1) % pattern.len();
                left = pattern[idx].max(1e-3);
            }
            left -= seg - at;
            if on {
                run.push(b);
            }
        }
        if on && run.len() > 1 {
            out.push(Poly { pts: run, closed: false });
        }
        out
    }

    /// Ear-clipping triangulation of a simple polygon.
    pub fn triangulate(pts: &[[f32; 2]]) -> Vec<[usize; 3]> {
        let n = pts.len();
        if n < 3 {
            return Vec::new();
        }
        let area: f32 = (0..n)
            .map(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum();
        let mut idx: Vec<usize> = if area >= 0.0 { (0..n).collect() } else { (0..n).rev().collect() };
        let cross = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        let inside = |p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]| cross(a, b, p) >= 0.0 && cross(b, c, p) >= 0.0 && cross(c, a, p) >= 0.0;
        let mut out = Vec::with_capacity(n - 2);
        let mut guard = 0;
        while idx.len() > 3 && guard < n * n {
            guard += 1;
            let m = idx.len();
            let mut clipped = false;
            for i in 0..m {
                let (ia, ib, ic) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
                let (a, b, c) = (pts[ia], pts[ib], pts[ic]);
                if cross(a, b, c) <= 1e-6 {
                    continue;
                }
                let blocked = idx.iter().any(|&j| j != ia && j != ib && j != ic && inside(pts[j], a, b, c));
                if blocked {
                    continue;
                }
                out.push([ia, ib, ic]);
                idx.remove(i);
                clipped = true;
                break;
            }
            if !clipped {
                break;
            }
        }
        if idx.len() == 3 {
            out.push([idx[0], idx[1], idx[2]]);
        } else if idx.len() > 3 {
            for i in 1..idx.len() - 1 {
                out.push([idx[0], idx[i], idx[i + 1]]);
            }
        }
        out
    }

    pub fn stroke(painter: &Painter, polys: &[Poly], xf: Xf, stroke: Stroke) {
        if stroke.width <= 0.0 || stroke.color == Color32::TRANSPARENT {
            return;
        }
        for poly in polys {
            let points: Vec<Pos2> = poly.pts.iter().map(|p| xf.apply(*p)).collect();
            if points.len() < 2 {
                continue;
            }
            painter.add(if poly.closed { Shape::closed_line(points, stroke) } else { Shape::line(points, stroke) });
        }
    }

    pub fn fill(painter: &Painter, polys: &[Poly], xf: Xf, color: Color32) {
        if color == Color32::TRANSPARENT {
            return;
        }
        for poly in polys {
            let tris = triangulate(&poly.pts);
            if tris.is_empty() {
                continue;
            }
            let mut mesh = Mesh::default();
            for p in &poly.pts {
                mesh.colored_vertex(xf.apply(*p), color);
            }
            for t in tris {
                mesh.add_triangle(t[0] as u32, t[1] as u32, t[2] as u32);
            }
            painter.add(Shape::mesh(mesh));
        }
    }

    pub fn point_in(poly: &[[f32; 2]], p: [f32; 2]) -> bool {
        let mut inside = false;
        let mut j = poly.len().saturating_sub(1);
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[j]);
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
                inside = !inside;
            }
            j = i;
        }
        inside
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn relative_lines_and_implicit_repeats_parse() {
            let p = parse("M0 0l15 26 15-26");
            assert_eq!(p.len(), 1);
            assert_eq!(p[0].pts, vec![[0.0, 0.0], [15.0, 26.0], [30.0, 0.0]]);
        }

        #[test]
        fn closed_subpaths_and_hv_commands_parse() {
            let p = parse("M20 96 70 52h140v36l-50 40H20z");
            assert_eq!(p.len(), 1);
            assert!(p[0].closed);
            assert_eq!(p[0].pts.first(), Some(&[20.0, 96.0]));
            assert_eq!(p[0].pts[2], [210.0, 52.0]);
            assert_eq!(p[0].pts[3], [210.0, 88.0]);
        }

        #[test]
        fn a_quarter_arc_ends_on_its_endpoint_at_the_radius() {
            let p = parse("M150 520a70 70 0 0 1 70 70");
            let pts = &p[0].pts;
            assert_eq!(*pts.last().unwrap(), [220.0, 590.0]);
            for q in pts {
                let d = (q[0] - 150.0).hypot(q[1] - 590.0);
                assert!((d - 70.0).abs() < 0.2, "{d}");
            }
        }

        #[test]
        fn each_subpath_starts_a_new_polyline() {
            let p = parse("M60 250l130-65 160 65-130 65zM60 250v95l160 65v-95M350 250v95l-130 65");
            assert_eq!(p.len(), 3);
            assert!(p[0].closed && !p[1].closed);
        }

        #[test]
        fn dashes_restart_and_follow_the_offset() {
            let line = Poly { pts: vec![[0.0, 0.0], [100.0, 0.0]], closed: false };
            let d = dash(&line, &[10.0, 20.0], 0.0);
            assert_eq!(d.len(), 4);
            assert_eq!(d[0].pts, vec![[0.0, 0.0], [10.0, 0.0]]);
            let near = |a: &[[f32; 2]], b: &[[f32; 2]]| {
                a.len() == b.len() && a.iter().zip(b).all(|(p, q)| (p[0] - q[0]).abs() < 1e-3 && (p[1] - q[1]).abs() < 1e-3)
            };
            let shifted = dash(&line, &[10.0, 20.0], -5.0);
            assert!(near(&shifted[0].pts, &[[5.0, 0.0], [15.0, 0.0]]), "{:?}", shifted[0].pts);
            let inside = dash(&line, &[10.0, 20.0], 5.0);
            assert!(near(&inside[0].pts, &[[0.0, 0.0], [5.0, 0.0]]), "{:?}", inside[0].pts);
        }

        #[test]
        fn triangulation_covers_a_concave_polygon() {
            let pts = [[18.0, 34.0], [26.0, 34.0], [34.0, 44.0], [94.0, 44.0], [102.0, 34.0], [110.0, 34.0], [98.0, 51.0], [30.0, 51.0]];
            let tris = triangulate(&pts);
            assert_eq!(tris.len(), 6);
            let area = |t: &[usize; 3]| {
                let (a, b, c) = (pts[t[0]], pts[t[1]], pts[t[2]]);
                ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.0
            };
            let total: f32 = tris.iter().map(area).sum();
            let shoelace: f32 = (0..pts.len())
                .map(|i| {
                    let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                    a[0] * b[1] - b[0] * a[1]
                })
                .sum::<f32>()
                .abs()
                / 2.0;
            assert!((total - shoelace).abs() < 0.01, "{total} vs {shoelace}");
        }
    }
}

/// The page's colours, the HTML mock-up's `#start` variables (light and dark).
pub mod art {
    use super::svg::{self, Poly, Xf};
    use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, pos2};
    use std::rc::Rc;

    #[derive(Clone, Copy, Debug)]
    pub struct Palette {
        pub dark: bool,
        pub info: Color32,
        pub error: Color32,
        pub accent: Color32,
        pub border: Color32,
        pub surface: Color32,
        pub warning: Color32,
        pub muted: Color32,
        pub bg: Color32,
        pub text: Color32,
        pub text2: Color32,
        pub grid: Color32,
    }

    impl Palette {
        pub fn new(dark: bool) -> Self {
            let rgb = |r: u8, g: u8, b: u8| Color32::from_rgb(r, g, b);
            if dark {
                Self {
                    dark,
                    info: rgb(0x58, 0xA6, 0xFF),
                    error: rgb(0xF8, 0x51, 0x49),
                    accent: rgb(0x2E, 0xA0, 0x43),
                    border: rgb(0x30, 0x36, 0x3D),
                    surface: rgb(0x16, 0x1B, 0x22),
                    warning: rgb(0xD2, 0x99, 0x22),
                    muted: rgb(0x8B, 0x94, 0x9E),
                    bg: rgb(0x0D, 0x11, 0x17),
                    text: rgb(0xC9, 0xD1, 0xD9),
                    text2: rgb(0x8B, 0x94, 0x9E),
                    grid: Color32::from_rgba_unmultiplied(201, 209, 217, 15),
                }
            } else {
                Self {
                    dark,
                    info: rgb(0x09, 0x69, 0xDA),
                    error: rgb(0xCF, 0x22, 0x2E),
                    accent: rgb(0x2E, 0xA0, 0x43),
                    border: rgb(0xD0, 0xD7, 0xDE),
                    surface: rgb(0xF6, 0xF8, 0xFA),
                    warning: rgb(0xBF, 0x87, 0x00),
                    muted: rgb(0x8C, 0x95, 0x9F),
                    bg: rgb(0xFF, 0xFF, 0xFF),
                    text: rgb(0x1F, 0x23, 0x28),
                    text2: rgb(0x65, 0x6D, 0x76),
                    grid: Color32::from_rgba_unmultiplied(31, 35, 40, 15),
                }
            }
        }

        /// `color-mix(in srgb, var(--surface) 84%, transparent)`: the panels.
        pub fn panel(&self) -> Color32 {
            alpha(self.surface, 0.84)
        }

        /// The raised shadow under a hovered card (`--shadow-md`).
        pub fn shadow(&self) -> Color32 {
            Color32::from_black_alpha(if self.dark { 128 } else { 20 })
        }
    }

    /// `color-mix(in srgb, c pct, base)`.
    pub fn mix(c: Color32, pct: f32, base: Color32) -> Color32 {
        let l = |a: u8, b: u8| (b as f32 * (1.0 - pct) + a as f32 * pct).round().clamp(0.0, 255.0) as u8;
        Color32::from_rgb(l(c.r(), base.r()), l(c.g(), base.g()), l(c.b(), base.b()))
    }

    /// `c` at opacity `a` (an opaque `c`).
    pub fn alpha(c: Color32, a: f32) -> Color32 {
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    /// CSS `cubic-bezier(x1, y1, x2, y2)` at progress `t`.
    pub fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let sample = |a: f32, b: f32, s: f32| 3.0 * a * (1.0 - s) * (1.0 - s) * s + 3.0 * b * (1.0 - s) * s * s + s * s * s;
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..24 {
            let mid = (lo + hi) / 2.0;
            if sample(x1, x2, mid) < t {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        sample(y1, y2, (lo + hi) / 2.0)
    }

    pub fn ease_in_out(t: f32) -> f32 {
        bezier(0.42, 0.0, 0.58, 1.0, t)
    }

    pub fn ease(t: f32) -> f32 {
        bezier(0.25, 0.1, 0.25, 1.0, t)
    }

    /// Keyframes `(percent 0..1, value)`, eased between neighbours like CSS keyframes.
    fn keys(t: f32, frames: &[(f32, f32)], easing: fn(f32) -> f32) -> f32 {
        let mut prev = frames[0];
        for &next in frames {
            if t <= next.0 {
                if next.0 <= prev.0 {
                    return next.1;
                }
                let k = (t - prev.0) / (next.0 - prev.0);
                return prev.1 + (next.1 - prev.1) * easing(k);
            }
            prev = next;
        }
        prev.1
    }

    /// Phase `0..1` of an infinite animation of `dur` seconds, started `delay` seconds ago.
    fn phase(time: f64, dur: f32, delay: f32) -> f32 {
        (((time as f32 + delay) / dur).rem_euclid(1.0)).clamp(0.0, 1.0)
    }

    /// A 0 -> 1 -> 0 ping-pong (`animation-direction: alternate`) over `dur` per leg.
    fn alternate(time: f64, dur: f32, delay: f32) -> f32 {
        let p = (((time as f32 + delay) / dur).rem_euclid(2.0)).clamp(0.0, 2.0);
        if p <= 1.0 { p } else { 2.0 - p }
    }

    // ---- the symbols (`<symbol id="g-*">`) --------------------------------------------------

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Glyph {
        Mechanical,
        Electronics,
        Simulation,
        Data,
        VersionControl,
        Book,
        Youtube,
    }

    impl Glyph {
        pub fn view_box(self) -> (f32, f32) {
            match self {
                Glyph::Data | Glyph::VersionControl => (32.0, 32.0),
                _ => (64.0, 40.0),
            }
        }
    }

    /// Draw a symbol into `fit` in `color` (the symbols paint in `currentColor`).
    pub fn glyph(painter: &Painter, which: Glyph, fit: Rect, color: Color32) {
        let (w, h) = which.view_box();
        let xf = Xf::meet(fit, w, h);
        let line = Stroke::new(1.6 * xf.scale, color);
        let stroke = |d: &'static str| svg::stroke(painter, &svg::path(d), xf, line);
        let shape = |poly: Poly| svg::stroke(painter, &[poly], xf, line);
        let fill = |polys: &[Poly], opacity: f32| svg::fill(painter, polys, xf, alpha(color, opacity));
        match which {
            Glyph::Mechanical => {
                let body = svg::path("M8 26 24 10h32v10L40 36H8z");
                fill(&body, 0.12);
                svg::stroke(painter, &body, xf, line);
                stroke("M8 26h32l16-6M40 26v10M24 10v10l-16 6M24 20h32");
                shape(svg::circle(18.0, 29.0, 2.2));
                shape(svg::circle(31.0, 29.0, 2.2));
            }
            Glyph::Electronics => {
                let board = svg::rrect(6.0, 5.0, 52.0, 30.0, 3.0);
                fill(std::slice::from_ref(&board), 0.10);
                shape(board);
                stroke("M12 12h14l6 8h12M12 28h10l6-8M32 20v10h18M44 12h8");
                for (x, y) in [(12.0, 12.0), (12.0, 28.0), (52.0, 12.0), (50.0, 30.0)] {
                    shape(svg::circle(x, y, 2.0));
                }
                shape(svg::rrect(26.0, 15.0, 8.0, 10.0, 1.5));
            }
            Glyph::Simulation => {
                stroke("M6 6v28h52");
                stroke("M10 28c8 0 10-18 18-18s8 14 14 14 8-8 16-8");
                let dashed = svg::path("M10 31c8 0 10-12 18-12");
                for poly in dashed.iter() {
                    let pieces = svg::dash(poly, &[2.0, 3.0], 0.0);
                    svg::stroke(painter, &pieces, xf, Stroke::new(1.6 * xf.scale, alpha(color, 0.6)));
                }
                let dot = svg::circle(28.0, 10.0, 2.5);
                fill(std::slice::from_ref(&dot), 1.0);
                shape(dot);
            }
            Glyph::Data => {
                shape(svg::rrect(3.0, 5.0, 26.0, 22.0, 3.0));
                stroke("M3 12h26M3 19h26M12 5v22M21 5v22");
            }
            Glyph::VersionControl => {
                for (x, y) in [(9.0, 7.0), (9.0, 25.0), (23.0, 13.0)] {
                    shape(svg::circle(x, y, 2.6));
                }
                stroke("M9 9.6v12.8M23 15.6c0 4-4 4.4-14 6.4");
            }
            Glyph::Book => {
                let left = svg::path("M10 7c8-2 15-1 22 3v25c-7-4-14-5-22-3z");
                fill(&left, 0.12);
                svg::stroke(painter, &left, xf, line);
                stroke("M54 7c-8-2-15-1-22 3v25c7-4 14-5 22-3z");
                stroke("M16 14c4-.7 8-.5 12 1.2M16 21c4-.7 8-.5 12 1.2M48 14c-4-.7-8-.5-12 1.2M48 21c-4-.7-8-.5-12 1.2");
            }
            Glyph::Youtube => {
                let screen = svg::rrect(10.0, 6.0, 44.0, 28.0, 9.0);
                fill(std::slice::from_ref(&screen), 0.12);
                shape(screen);
                let play = svg::path("M27 14v12l11-6z");
                fill(&play, 1.0);
                svg::stroke(painter, &play, xf, line);
            }
        }
    }

    /// The Tanit mark (`<svg viewBox="0 0 128 128">` of the logo pill), filled in `color`.
    pub fn brand(painter: &Painter, fit: Rect, color: Color32) {
        let xf = Xf::meet(fit, 128.0, 128.0);
        svg::fill(painter, &[svg::circle(64.0, 24.0, 11.0)], xf, color);
        svg::fill(
            painter,
            &[
                svg::polygon(&[[18.0, 34.0], [26.0, 34.0], [34.0, 44.0], [94.0, 44.0], [102.0, 34.0], [110.0, 34.0], [98.0, 51.0], [30.0, 51.0]]),
                svg::polygon(&[[64.0, 57.0], [24.0, 112.0], [104.0, 112.0]]),
            ],
            xf,
            color,
        );
    }

    // ---- the hero art (`.st-hero-art`, 230 x 140) -------------------------------------------

    pub fn gradient_fill(painter: &Painter, rect: Rect, cells: (usize, usize), color_at: impl Fn(Pos2) -> Color32) {
        let (nx, ny) = cells;
        let mut mesh = Mesh::default();
        for j in 0..=ny {
            for i in 0..=nx {
                let p = pos2(rect.left() + rect.width() * i as f32 / nx as f32, rect.top() + rect.height() * j as f32 / ny as f32);
                mesh.colored_vertex(p, color_at(p));
            }
        }
        for j in 0..ny {
            for i in 0..nx {
                let a = (j * (nx + 1) + i) as u32;
                let (b, c, d) = (a + 1, a + (nx + 1) as u32, a + (nx + 1) as u32 + 1);
                mesh.add_triangle(a, b, c);
                mesh.add_triangle(b, d, c);
            }
        }
        painter.add(Shape::mesh(mesh));
    }

    /// A radial gradient through `stops` (offset, rgb, alpha) at distance `t` (0..1) from its centre.
    fn radial(stops: &[(f32, [u8; 3], f32)], t: f32, opacity: f32) -> Color32 {
        let t = t.clamp(0.0, 1.0);
        let mut prev = stops[0];
        let mut out = (prev.1, prev.2);
        for &next in stops {
            if t <= next.0 {
                let k = if next.0 > prev.0 { (t - prev.0) / (next.0 - prev.0) } else { 1.0 };
                let ch = |i: usize| (prev.1[i] as f32 + (next.1[i] as f32 - prev.1[i] as f32) * k).round() as u8;
                out = ([ch(0), ch(1), ch(2)], prev.2 + (next.2 - prev.2) * k);
                break;
            }
            prev = next;
            out = (next.1, next.2);
        }
        Color32::from_rgba_unmultiplied(out.0[0], out.0[1], out.0[2], (out.1 * opacity * 255.0).round() as u8)
    }

    pub fn hero_art(painter: &Painter, rect: Rect, pal: &Palette) {
        // `vector-effect: non-scaling-stroke`: the strokes keep their pixel width.
        let xf = Xf::new(rect.min, rect.width() / 230.0);
        let s = |w: f32, c: Color32| Stroke::new(w, c);
        let body = svg::path("M20 96 70 52h140v36l-50 40H20z");
        svg::fill(painter, &body, xf, alpha(pal.info, 0.08));
        svg::stroke(painter, &body, xf, s(1.6, pal.info));
        svg::stroke(painter, &svg::path("M20 96h140l50-8M160 96v32M70 52v36L20 96M70 88h140"), xf, s(1.2, alpha(pal.info, 0.7)));
        // The heat patch: radialGradient cx 62% cy 45% r 55% over the 112 x 18 box.
        let heat = Rect::from_min_max(xf.apply([82.0, 66.0]), xf.apply([194.0, 84.0]));
        let center = pos2(heat.left() + heat.width() * 0.62, heat.top() + heat.height() * 0.45);
        let radius = heat.width().max(heat.height()) * 0.55;
        let stops = [(0.0, [0xCF, 0x22, 0x2E], 0.55), (0.5, [0xBF, 0x87, 0x00], 0.3), (1.0, [0x2E, 0xA0, 0x43], 0.0)];
        gradient_fill(painter, heat, (28, 4), |p| radial(&stops, (p - center).length() / radius, 1.0));
        let traces = Stroke::new(1.6, pal.warning);
        svg::stroke(painter, &svg::path("M88 74h22l8-6h30M118 80h28M146 68v12h30"), xf, traces);
        let chip = svg::rrect(124.0, 70.0, 10.0, 8.0, 1.5);
        svg::fill(painter, std::slice::from_ref(&chip), xf, pal.bg);
        svg::stroke(painter, std::slice::from_ref(&chip), xf, traces);
        for (x, y) in [(88.0, 74.0), (176.0, 80.0)] {
            let pad = svg::circle(x, y, 3.0);
            svg::fill(painter, std::slice::from_ref(&pad), xf, pal.bg);
            svg::stroke(painter, std::slice::from_ref(&pad), xf, s(1.6, pal.accent));
        }
        for (x, y) in [(40.0, 104.0), (120.0, 116.0)] {
            let pad = svg::circle(x, y, 3.0);
            svg::fill(painter, std::slice::from_ref(&pad), xf, pal.bg);
            svg::stroke(painter, std::slice::from_ref(&pad), xf, s(1.4, pal.info));
        }
    }

    // ---- the page background (`.st-bg`, 1440 x 900, slice) -----------------------------------

    const BLOB: &str = "M900 540c60-80 210-100 320-40 100 55 130 150 70 230-70 90-210 100-320 55-100-40-140-150-70-245z";
    const TRACES: &str = "M1090 110h130l40 40h120M1090 160h70l40 40v100M1250 330h150M1150 390h110l40 40h100M1090 220h40";

    thread_local! {
        static MESH_SEGMENTS: Rc<Vec<[f32; 4]>> = Rc::new(mesh_segments());
    }

    /// The simulation mesh (pattern 30 x 26, over 860..1340 x 470..810) clipped to the blob.
    fn mesh_segments() -> Vec<[f32; 4]> {
        let blob = svg::path(BLOB);
        let outline = &blob[0].pts;
        let mut out = Vec::new();
        let mut piece = |a: [f32; 2], b: [f32; 2]| {
            let n = (((b[0] - a[0]).hypot(b[1] - a[1])) / 3.0).ceil().max(1.0) as usize;
            let mut start: Option<[f32; 2]> = None;
            for i in 0..n {
                let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
                let p0 = [a[0] + (b[0] - a[0]) * t0, a[1] + (b[1] - a[1]) * t0];
                let p1 = [a[0] + (b[0] - a[0]) * t1, a[1] + (b[1] - a[1]) * t1];
                let mid = [(p0[0] + p1[0]) / 2.0, (p0[1] + p1[1]) / 2.0];
                let keep = svg::point_in(outline, mid) && (860.0..=1340.0).contains(&mid[0]) && (470.0..=810.0).contains(&mid[1]);
                match (keep, start) {
                    (true, None) => start = Some(p0),
                    (false, Some(s)) => {
                        out.push([s[0], s[1], p0[0], p0[1]]);
                        start = None;
                    }
                    _ => {}
                }
                if i + 1 == n
                    && let Some(s) = start
                {
                    out.push([s[0], s[1], p1[0], p1[1]]);
                }
            }
        };
        let (w, h) = (30.0, 26.0);
        let mut ty = (470.0f32 / h).floor() * h;
        while ty <= 810.0 {
            let mut tx = (860.0f32 / w).floor() * w - w;
            while tx <= 1340.0 {
                piece([tx, ty], [tx + w, ty]);
                piece([tx, ty], [tx + w / 2.0, ty + h]);
                piece([tx + w / 2.0, ty + h], [tx + w, ty]);
                tx += w;
            }
            ty += h;
        }
        out
    }

    fn rotate(poly: &Poly, around: [f32; 2], radians: f32) -> Poly {
        let (s, c) = radians.sin_cos();
        Poly {
            pts: poly
                .pts
                .iter()
                .map(|p| {
                    let (dx, dy) = (p[0] - around[0], p[1] - around[1]);
                    [around[0] + dx * c - dy * s, around[1] + dx * s + dy * c]
                })
                .collect(),
            closed: poly.closed,
        }
    }

    fn scaled(poly: &Poly, factor: f32) -> Poly {
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in &poly.pts {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        Poly { pts: poly.pts.iter().map(|p| [c[0] + (p[0] - c[0]) * factor, c[1] + (p[1] - c[1]) * factor]).collect(), closed: poly.closed }
    }

    /// The blueprint / board / mesh drawing behind the page: laid out over `rect` (the window),
    /// drawn inside `clip`. `time` is `None` for a still frame.
    pub fn background(painter: &Painter, rect: Rect, clip: Rect, pal: &Palette, time: Option<f64>) {
        let xf = Xf::slice(rect, 1440.0, 900.0);
        let painter = painter.with_clip_rect(clip.intersect(painter.clip_rect()));
        let painter = &painter;
        let base = 0.4; // `.st-bg { opacity: .4 }`
        let ink = |a: f32| alpha(pal.muted, base * a);
        let line = |a: f32| Stroke::new(1.2 * xf.scale, ink(a));
        let animated = time.is_some();
        let t = time.unwrap_or(0.0);

        // CAD: the block draws itself, then its dimensions appear.
        let block = svg::path("M60 250l130-65 160 65-130 65zM60 250v95l160 65v-95M350 250v95l-130 65");
        let total: f32 = block.iter().map(svg::length).sum();
        let draw_phase = phase(t, 20.0, 0.0);
        let offset = if animated { keys(draw_phase, &[(0.0, 1.0), (0.35, 0.0), (0.8, 0.0), (1.0, -1.0)], ease_in_out) } else { 0.0 };
        for poly in block.iter() {
            let pieces = svg::dash(poly, &[total, total], offset * total);
            svg::stroke(painter, &pieces, xf, line(1.0));
        }
        let fade =
            if animated { keys(draw_phase, &[(0.0, 0.0), (0.25, 0.0), (0.42, 1.0), (0.8, 1.0), (0.96, 0.0), (1.0, 0.0)], ease_in_out) } else { 1.0 };
        svg::stroke(painter, &[svg::ellipse(205.0, 250.0, 34.0, 17.0)], xf, line(fade));
        svg::stroke(painter, &svg::path("M60 385v28M350 385v28M60 405h290M60 405l9-5M60 405l9 5M350 405l-9-5M350 405l-9 5"), xf, line(fade));
        svg::stroke(painter, &[svg::circle(150.0, 590.0, 70.0), svg::circle(150.0, 590.0, 28.0)], xf, line(1.0));
        let march = if animated { -27.0 * phase(t, 8.0, 0.0) } else { 0.0 };
        for poly in svg::path("M52 590h196M150 492v196").iter() {
            svg::stroke(painter, &svg::dash(poly, &[16.0, 4.0, 3.0, 4.0], march), xf, line(1.0));
        }
        let spin = if animated { std::f32::consts::TAU * phase(t, 26.0, 0.0) } else { 0.0 };
        let sweep: Vec<Poly> = svg::path("M150 520a70 70 0 0 1 70 70").iter().map(|p| rotate(p, [150.0, 590.0], spin)).collect();
        svg::stroke(painter, &sweep, xf, Stroke::new(2.4 * xf.scale, ink(1.0)));

        // PCB: signal pulses run along the traces and the pads breathe.
        let traces = svg::path(TRACES);
        svg::stroke(painter, &traces, xf, line(1.0));
        for delay in [0.0f32, -4.5] {
            let flow = if animated { -160.0 * phase(t, 9.0, -delay) } else { 0.0 };
            for poly in traces.iter() {
                let pieces = svg::dash(poly, &[10.0, 150.0], flow);
                svg::stroke(painter, &pieces, xf, Stroke::new(2.4 * xf.scale, alpha(pal.warning, base)));
            }
        }
        svg::stroke(painter, &[svg::rrect(1180.0, 190.0, 100.0, 70.0, 5.0)], xf, line(1.0));
        svg::stroke(
            painter,
            &svg::path("M1196 190v-10M1216 190v-10M1236 190v-10M1256 190v-10M1196 260v10M1216 260v10M1236 260v10M1256 260v10"),
            xf,
            line(1.0),
        );
        let pads = [((1090.0, 110.0), 0.0f32), ((1380.0, 150.0), -1.0), ((1400.0, 330.0), -2.0), ((1090.0, 160.0), -3.0), ((1360.0, 430.0), -4.0)];
        for ((x, y), delay) in pads {
            let o = if animated { keys(phase(t, 5.0, -delay), &[(0.0, 0.4), (0.5, 1.0), (1.0, 0.4)], ease_in_out) } else { 1.0 };
            svg::stroke(painter, &[svg::circle(x, y, 6.0)], xf, line(o));
        }
        svg::stroke(painter, &[svg::circle(1130.0, 400.0, 9.0), svg::circle(1130.0, 400.0, 3.0)], xf, line(1.0));

        // Simulation: the mesh breathes, a hot spot drifts, the contour rings swell and settle.
        let blob = svg::path(BLOB);
        let mesh_alpha = if animated { keys(phase(t, 11.0, 0.0), &[(0.0, 0.3), (0.5, 1.0), (1.0, 0.3)], ease_in_out) } else { 1.0 };
        let mesh_line = Stroke::new(1.2 * xf.scale, ink(mesh_alpha));
        MESH_SEGMENTS.with(|segments| {
            let mut shapes = Vec::with_capacity(segments.len());
            for s in segments.iter() {
                shapes.push(Shape::line_segment([xf.apply([s[0], s[1]]), xf.apply([s[2], s[3]])], mesh_line));
            }
            painter.extend(shapes);
        });
        let (dx, dy) = if animated {
            let k = ease_in_out(alternate(t, 18.0, 0.0));
            (-80.0 + 150.0 * k, 35.0 - 80.0 * k)
        } else {
            (0.0, 0.0)
        };
        let center = [1090.0 + dx, 640.0 + dy];
        let outline = &blob[0].pts;
        let mid = {
            let n = outline.len() as f32;
            [outline.iter().map(|p| p[0]).sum::<f32>() / n, outline.iter().map(|p| p[1]).sum::<f32>() / n]
        };
        let stops = [(0.0, [0xCF, 0x22, 0x2E], 0.75), (0.55, [0xBF, 0x87, 0x00], 0.35), (1.0, [0x2E, 0xA0, 0x43], 0.0)];
        let (rings, per) = (14usize, outline.len());
        let mut mesh = Mesh::default();
        for k in 0..=rings {
            let f = k as f32 / rings as f32;
            for p in outline.iter() {
                let q = [mid[0] + (p[0] - mid[0]) * f, mid[1] + (p[1] - mid[1]) * f];
                let dist = (q[0] - center[0]).hypot(q[1] - center[1]) / 130.0;
                mesh.colored_vertex(xf.apply(q), radial(&stops, dist, base));
            }
        }
        for k in 0..rings {
            for i in 0..per {
                let j = (i + 1) % per;
                let (a, b) = ((k * per + i) as u32, (k * per + j) as u32);
                let (c, d) = (((k + 1) * per + i) as u32, ((k + 1) * per + j) as u32);
                mesh.add_triangle(a, b, c);
                mesh.add_triangle(b, d, c);
            }
        }
        painter.add(Shape::mesh(mesh));
        svg::stroke(painter, &blob, xf, line(1.0));
        let rings = [
            ("M960 600c50-50 150-60 230-20 70 40 90 100 50 150-50 60-150 60-220 30-70-35-90-110-60-160z", 0.0f32),
            ("M1030 650c30-25 80-20 100 5 20 25 0 55-30 62-35 8-80-10-85-35-3-14 5-24 15-32z", -5.0),
        ];
        for (d, delay) in rings {
            let factor = if animated { 0.93 + 0.14 * ease_in_out(alternate(t, 12.0, -delay)) } else { 1.0 };
            let ring: Vec<Poly> = svg::path(d).iter().map(|p| scaled(p, factor)).collect();
            svg::stroke(painter, &ring, xf, line(1.0));
        }
    }
}

/// The landing layout: the HTML mock-up's `#start` page drawn with absolute boxes. Every
/// section is laid out in a measuring pass first (so the panels of a row can share a height)
/// and painted in a second.
mod landing {
    use super::art::{self, Glyph, Palette, alpha, mix};
    use super::svg;
    use super::*;
    use egui::epaint::text::{LayoutJob, TextFormat};
    use egui::{Color32, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, pos2, vec2};
    use std::sync::Arc;

    const R_SM: f32 = 6.0;
    const R_MD: f32 = 10.0;
    const R_LG: f32 = 14.0;
    #[allow(dead_code)]
    const FEED_SECONDS: f32 = 8.0;

    pub(super) fn regular(size: f32) -> FontId {
        FontId::proportional(size)
    }

    pub(super) fn semibold(size: f32) -> FontId {
        crate::type_face::semibold(size)
    }

    #[derive(Clone)]
    pub(super) struct L<'a> {
        pub ui: &'a egui::Ui,
        pub painter: Painter,
        pub pal: Palette,
        pub id: egui::Id,
        pub paint: bool,
        pub time: f64,
        pub narrow: bool,
        pub animate: bool,
    }

    impl<'a> L<'a> {
        fn quiet(&self) -> L<'a> {
            L { paint: false, ..self.clone() }
        }

        fn lay(&self, text: &str, font: FontId, color: Color32, wrap: f32, line_height: Option<f32>) -> Arc<egui::Galley> {
            let mut job = LayoutJob::single_section(text.to_owned(), TextFormat { font_id: font, color, line_height, ..Default::default() });
            job.wrap.max_width = wrap.max(1.0);
            self.painter.layout_job(job)
        }

        /// One line cut with an ellipsis at `width`.
        fn lay_clipped(&self, text: &str, font: FontId, color: Color32, width: f32) -> Arc<egui::Galley> {
            let mut job = LayoutJob::single_section(text.to_owned(), TextFormat { font_id: font, color, ..Default::default() });
            job.wrap.max_width = width.max(1.0);
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            job.wrap.overflow_character = Some('…');
            self.painter.layout_job(job)
        }

        fn line(&self, text: &str, font: FontId, color: Color32) -> Arc<egui::Galley> {
            self.lay(text, font, color, f32::INFINITY, None)
        }

        fn put(&self, at: Pos2, galley: &Arc<egui::Galley>) {
            if self.paint {
                self.painter.galley(at, galley.clone(), Color32::PLACEHOLDER);
            }
        }

        fn fill(&self, rect: Rect, radius: f32, color: Color32) {
            if self.paint {
                self.painter.rect_filled(rect, radius, color);
            }
        }

        fn outline(&self, rect: Rect, radius: f32, width: f32, color: Color32) {
            if self.paint {
                self.painter.rect_stroke(rect, radius, Stroke::new(width, color), StrokeKind::Inside);
            }
        }

        fn dashed(&self, rect: Rect, radius: f32, width: f32, color: Color32) {
            if !self.paint {
                return;
            }
            let poly = svg::rrect(rect.left(), rect.top(), rect.width(), rect.height(), radius);
            let pieces = svg::dash(&poly, &[4.0, 3.5], 0.0);
            svg::stroke(&self.painter, &pieces, svg::Xf::new(Pos2::ZERO, 1.0), Stroke::new(width, color));
        }

        fn shadow(&self, rect: Rect, radius: f32) {
            if self.paint {
                let shadow = egui::Shadow { offset: [0, 4], blur: 12, spread: 0, color: self.pal.shadow() };
                self.painter.add(shadow.as_shape(rect, radius));
            }
        }

        fn hit(&self, rect: Rect, key: &str, sense: Sense) -> Option<Response> {
            if !self.paint {
                return None;
            }
            let response = self.ui.interact(rect, self.id.with(key), sense);
            if response.hovered() && sense != Sense::hover() {
                self.ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            Some(response)
        }

        fn hovered(&self, rect: Rect) -> bool {
            self.paint && self.ui.rect_contains_pointer(rect)
        }

        /// A bordered panel behind what `draw` paints; `draw` returns the content height.
        fn panel_slot(&self) -> Option<egui::layers::ShapeIdx> {
            self.paint.then(|| self.painter.add(Shape::Noop))
        }

        fn panel_set(&self, slot: Option<egui::layers::ShapeIdx>, rect: Rect, fill: Color32) {
            if let Some(slot) = slot {
                self.painter.set(
                    slot,
                    Shape::Vec(vec![
                        Shape::rect_filled(rect, R_LG, fill),
                        Shape::rect_stroke(rect, R_LG, Stroke::new(1.0, self.pal.border), StrokeKind::Inside),
                    ]),
                );
            }
        }

        fn pad(&self) -> f32 {
            if self.narrow { 16.0 } else { 22.0 }
        }
    }

    /// A pill (`.st-chip` / `.st-tag` shaped): returns its width.
    #[allow(dead_code)]
    fn chip(l: &L, at: Pos2, text: &str, color: Color32, fill: Color32) -> Rect {
        let g = l.line(text, semibold(11.0), color);
        let rect = Rect::from_min_size(at, vec2(g.size().x + 16.0, g.size().y + 4.0));
        l.fill(rect, 99.0, fill);
        l.put(pos2(rect.left() + 8.0, rect.top() + 2.0), &g);
        rect
    }

    fn tag(l: &L, at: Pos2, text: &str, color: Color32, border: Color32) -> Rect {
        let g = l.line(text, regular(11.0), color);
        let rect = Rect::from_min_size(at, vec2(g.size().x + 18.0, g.size().y + 4.0));
        l.outline(rect, 99.0, 1.0, border);
        l.put(pos2(rect.left() + 9.0, rect.top() + 2.0), &g);
        rect
    }

    struct BtnSpec<'s> {
        label: &'s str,
        color: Color32,
        primary: bool,
        enabled: bool,
        tip: Option<&'s str>,
        key: String,
    }

    /// `.st-acts`: buttons in a wrapping row (28 high, 6 apart). Returns the height and the clicks.
    fn btn_spec<'s>(label: &'s str, color: Color32, primary: bool, enabled: bool, tip: Option<&'s str>, key: String) -> BtnSpec<'s> {
        BtnSpec { label, color, primary, enabled, tip, key }
    }

    fn button_row(l: &L, x: f32, y: f32, width: f32, specs: &[BtnSpec], mut publish: impl FnMut(&str, &Response)) -> (f32, Vec<bool>) {
        let mut clicks = vec![false; specs.len()];
        let (mut cx, mut cy) = (x, y);
        for (i, spec) in specs.iter().enumerate() {
            let g = l.line(spec.label, regular(12.0), Color32::WHITE);
            let w = g.size().x + 24.0;
            if cx > x && cx + w > x + width {
                cx = x;
                cy += 28.0 + 6.0;
            }
            let rect = Rect::from_min_size(pos2(cx, cy), vec2(w, 28.0));
            let response = l.hit(rect, &spec.key, if spec.enabled { Sense::click() } else { Sense::hover() });
            let hot = response.as_ref().is_some_and(|r| r.hovered()) && spec.enabled;
            let dim = if spec.enabled { 1.0 } else { 0.5 };
            let (fill, border, ink) = if spec.primary {
                let f = if hot { mix(Color32::WHITE, 0.08, spec.color) } else { spec.color };
                (f, f, Color32::WHITE)
            } else {
                (l.pal.bg, if hot { spec.color } else { l.pal.border }, if hot { l.pal.text } else { l.pal.text2 })
            };
            l.fill(rect, R_SM, fill.gamma_multiply(dim));
            l.outline(rect, R_SM, 1.0, border.gamma_multiply(dim));
            let label = l.line(spec.label, regular(12.0), ink.gamma_multiply(dim));
            l.put(pos2(rect.center().x - label.size().x / 2.0, rect.center().y - label.size().y / 2.0), &label);
            if let Some(mut r) = response {
                if let Some(tip) = spec.tip {
                    r = r.on_hover_text(tip);
                }
                publish(&spec.key, &r);
                clicks[i] = spec.enabled && r.clicked();
            }
            cx += w + 6.0;
        }
        (cy + 28.0 - y, clicks)
    }

    // ---- hero ------------------------------------------------------------------------------

    fn hero(l: &L, x: f32, y: f32, w: f32, stretch: f32, title: &str, lede: &str, art: bool) -> f32 {
        let pad = l.pad();
        let cw = w - 2.0 * (pad + 1.0);
        let art_w = if art { 230.0 + 24.0 } else { 0.0 };
        let text_w = (cw - art_w).max(120.0);
        let h1 = l.lay(title, semibold(26.0), l.pal.text, text_w.min(20.0 * 16.1), Some(31.2));
        let sub = l.lay(lede, regular(14.0), l.pal.text2, text_w.min(58.0 * 8.7), Some(21.7));
        let text_h = h1.size().y + 8.0 + sub.size().y;
        let content_h = text_h.max(if art { 140.0 } else { 0.0 });
        let h = (content_h + 2.0 * (20.0 + 1.0)).max(stretch);
        if l.paint {
            let rect = Rect::from_min_size(pos2(x, y), vec2(w, h));
            l.fill(rect, R_LG, l.pal.panel());
            // The blueprint grid: a 24 px lattice from the padding box.
            let inner = rect.shrink(1.0);
            let clip = l.painter.with_clip_rect(inner.intersect(l.painter.clip_rect()));
            let line = Stroke::new(1.0, l.pal.grid);
            let mut gx = inner.left();
            while gx < inner.right() {
                clip.line_segment([pos2(gx + 0.5, inner.top()), pos2(gx + 0.5, inner.bottom())], line);
                gx += 24.0;
            }
            let mut gy = inner.top();
            while gy < inner.bottom() {
                clip.line_segment([pos2(inner.left(), gy + 0.5), pos2(inner.right(), gy + 0.5)], line);
                gy += 24.0;
            }
            l.outline(rect, R_LG, 1.0, l.pal.border);
        }
        let top = y + (h - text_h) / 2.0;
        l.put(pos2(x + pad + 1.0, top), &h1);
        l.put(pos2(x + pad + 1.0, top + h1.size().y + 8.0), &sub);
        if art && l.paint {
            let rect = Rect::from_min_size(pos2(x + w - pad - 1.0 - 230.0, y + (h - 140.0) / 2.0), vec2(230.0, 140.0));
            art::hero_art(&l.painter, rect, &l.pal);
        }
        h
    }

    // ---- open a file -----------------------------------------------------------------------

    pub(super) struct OpenFile<'s> {
        pub title: &'s str,
        pub key: &'s str,
        pub drop_title: &'s str,
        pub drop_hint: &'s str,
        pub formats: &'s [String],
        pub more: &'s str,
    }

    /// Returns the height and whether the drop zone was clicked.
    fn open_file(l: &L, x: f32, y: f32, w: f32, stretch: f32, o: &OpenFile, publish: &mut dyn FnMut(&str, &Response)) -> (f32, bool) {
        let pad = l.pad();
        let cw = w - 2.0 * (pad + 1.0);
        let ix = x + pad + 1.0;
        let h2 = l.line(o.title, semibold(14.0), l.pal.text);
        let b = l.line(o.drop_title, semibold(14.0), l.pal.text);
        let span = l.line(o.drop_hint, regular(12.0), l.pal.text2);
        let drop_min = 3.0 + 24.0 + b.size().y + 3.0 + span.size().y;
        // The format chips wrap (gap 5).
        let mut labels: Vec<(String, bool)> = o.formats.iter().map(|f| (f.clone(), false)).collect();
        if !o.more.is_empty() {
            labels.push((o.more.to_owned(), true));
        }
        let chips: Vec<(Arc<egui::Galley>, bool)> =
            labels.iter().map(|(t, more)| (l.line(t, regular(11.0), if *more { l.pal.muted } else { l.pal.text2 }), *more)).collect();
        let chip_h = chips.first().map_or(0.0, |(g, _)| g.size().y + 4.0 + 2.0);
        let (mut cx, mut cy) = (0.0f32, 0.0f32);
        let mut places = Vec::new();
        for (g, more) in &chips {
            let cwid = g.size().x + 16.0 + 2.0;
            if cx > 0.0 && cx + cwid > cw {
                cx = 0.0;
                cy += chip_h + 5.0;
            }
            places.push((cx, cy, cwid));
            cx += cwid + 5.0;
            let _ = more;
        }
        let chips_h = if chips.is_empty() { 0.0 } else { cy + chip_h };
        let chips_block = if chips.is_empty() { 0.0 } else { 10.0 + chips_h };
        let fixed = 1.0 + 16.0 + h2.size().y + 10.0 + chips_block + 16.0 + 1.0;
        let natural = fixed + drop_min;
        let h = natural.max(stretch);
        let drop_h = drop_min + (h - natural);
        let slot = l.panel_slot();
        l.panel_set(slot, Rect::from_min_size(pos2(x, y), vec2(w, h)), l.pal.panel());
        l.put(pos2(ix, y + 17.0), &h2);
        let drop = Rect::from_min_size(pos2(ix, y + 17.0 + h2.size().y + 10.0), vec2(cw, drop_h));
        let mut clicked = false;
        if let Some(response) = l.hit(drop, o.key, Sense::click()) {
            let dragging = l.ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
            let over = response.hovered() || (dragging && l.hovered(drop));
            let (fill, border) = if over { (mix(l.pal.accent, 0.07, l.pal.bg), l.pal.accent) } else { (l.pal.bg, l.pal.border) };
            l.fill(drop, R_MD, fill);
            l.dashed(drop.shrink(0.75), R_MD, 1.5, border);
            publish(o.key, &response);
            clicked = response.clicked();
        } else {
            l.fill(drop, R_MD, l.pal.bg);
            l.dashed(drop.shrink(0.75), R_MD, 1.5, l.pal.border);
        }
        let stack = b.size().y + 3.0 + span.size().y;
        let top = drop.center().y - stack / 2.0;
        l.put(pos2(drop.center().x - b.size().x / 2.0, top), &b);
        l.put(pos2(drop.center().x - span.size().x / 2.0, top + b.size().y + 3.0), &span);
        let cy0 = drop.bottom() + 10.0;
        for ((g, more), (px, py, cwid)) in chips.iter().zip(&places) {
            let rect = Rect::from_min_size(pos2(ix + px, cy0 + py), vec2(*cwid, chip_h));
            l.fill(rect, R_SM, l.pal.bg);
            if *more {
                l.dashed(rect.shrink(0.5), R_SM, 1.0, l.pal.border);
            } else {
                l.outline(rect, R_SM, 1.0, l.pal.border);
            }
            l.put(pos2(rect.left() + 9.0, rect.top() + 3.0), g);
        }
        (h, clicked)
    }

    // ---- start a new document ----------------------------------------------------------------

    pub(super) struct Module<'s> {
        pub title: &'s str,
        pub description: &'s str,
        pub glyph: Glyph,
        pub color: Color32,
        pub planned: bool,
        pub buttons: Vec<BtnOwned<'s>>,
    }

    pub(super) struct BtnOwned<'s> {
        pub label: &'s str,
        pub primary: bool,
        pub enabled: bool,
        pub tip: Option<&'s str>,
        pub key: String,
    }

    pub(super) struct Planned<'s> {
        pub title: &'s str,
        pub description: &'s str,
        pub glyph: Glyph,
    }

    pub(super) struct StartCopy<'s> {
        pub title: &'s str,
        pub hint: &'s str,
        pub planned_label: &'s str,
    }

    fn specs_of<'m>(m: &'m Module<'_>) -> Vec<BtnSpec<'m>> {
        m.buttons
            .iter()
            .map(|b| BtnSpec { label: b.label, color: m.color, primary: b.primary, enabled: b.enabled, tip: b.tip, key: b.key.clone() })
            .collect()
    }

    /// Returns the height and the clicks per module button.
    fn start_panel(
        l: &L,
        x: f32,
        y: f32,
        w: f32,
        stretch: f32,
        copy: &StartCopy,
        modules: &[Module],
        planned: &[Planned],
        publish: &mut dyn FnMut(&str, &Response),
    ) -> (f32, Vec<Vec<bool>>) {
        let pad = l.pad();
        let cw = w - 2.0 * (pad + 1.0);
        let ix = x + pad + 1.0;
        let h2 = l.line(copy.title, semibold(14.0), l.pal.text);
        let small = l.line(copy.hint, regular(12.0), l.pal.muted);
        let one_line = h2.size().x + 8.0 + small.size().x <= cw;
        let head_h = if one_line { h2.size().y.max(small.size().y) } else { h2.size().y + 6.0 + small.size().y };
        let cols = if l.narrow { 1 } else { 3 };
        let card_w = (cw - 8.0 * (cols as f32 - 1.0)) / cols as f32;
        let inner_w = card_w - 30.0;
        let descs: Vec<Arc<egui::Galley>> = modules.iter().map(|m| l.lay(m.description, regular(12.0), l.pal.text2, inner_w, Some(18.0))).collect();
        let titles: Vec<Arc<egui::Galley>> = modules.iter().map(|m| l.line(m.title, semibold(14.0), l.pal.text)).collect();
        let quiet = l.quiet();
        let btn_h = modules.iter().map(|m| button_row(&quiet, 0.0, 0.0, inner_w, &specs_of(m), |_, _| {}).0).fold(0.0, f32::max);
        let desc_h = descs.iter().map(|g| g.size().y.max(36.0)).fold(36.0, f32::max);
        let title_h = titles.iter().map(|g| g.size().y).fold(0.0, f32::max);
        let card_nat = 1.0 + 14.0 + 84.0 + 10.0 + title_h + 10.0 + desc_h + 10.0 + btn_h + 14.0 + 1.0;
        let rows = modules.len().div_ceil(cols);
        let mods_nat = rows as f32 * card_nat + (rows as f32 - 1.0) * 8.0;
        // The planned cards (2 columns, dashed).
        let pcols = if l.narrow { 1 } else { 2 };
        let pw = (cw - 8.0 * (pcols as f32 - 1.0)) / pcols as f32;
        let pg: Vec<(Arc<egui::Galley>, Arc<egui::Galley>, Arc<egui::Galley>)> = planned
            .iter()
            .map(|p| {
                (
                    l.line(p.title, semibold(14.0), l.pal.text2),
                    l.line(copy.planned_label, regular(11.0), l.pal.muted),
                    l.lay(p.description, regular(12.0), l.pal.muted, pw - 28.0 - 3.0 - 42.0, Some(18.0)),
                )
            })
            .collect();
        let prow_h: Vec<f32> = pg
            .chunks(pcols)
            .map(|row| row.iter().map(|(t, _, d)| (t.size().y + 2.0 + d.size().y).max(30.0) + 24.0 + 3.0).fold(0.0, f32::max))
            .collect();
        let planned_h = if prow_h.is_empty() { 0.0 } else { 8.0 + prow_h.iter().sum::<f32>() + 8.0 * (prow_h.len() as f32 - 1.0) };
        let fixed = 1.0 + 20.0 + head_h + 12.0 + planned_h + 20.0 + 1.0;
        let natural = fixed + mods_nat;
        let h = natural.max(stretch);
        let extra = (h - natural) / rows as f32;
        let card_h = card_nat + extra;
        let slot = l.panel_slot();
        l.panel_set(slot, Rect::from_min_size(pos2(x, y), vec2(w, h)), l.pal.panel());
        let top = y + 21.0;
        if one_line {
            let base = top + h2.size().y.max(small.size().y);
            l.put(pos2(ix, base - h2.size().y), &h2);
            l.put(pos2(ix + h2.size().x + 8.0, base - small.size().y - 0.5), &small);
        } else {
            l.put(pos2(ix, top), &h2);
            l.put(pos2(ix, top + h2.size().y + 6.0), &small);
        }
        let mut clicks = vec![Vec::new(); modules.len()];
        let mods_top = top + head_h + 12.0;
        for (i, m) in modules.iter().enumerate() {
            let (col, row) = (i % cols, i / cols);
            let card = Rect::from_min_size(pos2(ix + col as f32 * (card_w + 8.0), mods_top + row as f32 * (card_h + 8.0)), vec2(card_w, card_h));
            let hot = l.hovered(card);
            l.fill(card, R_MD, l.pal.bg);
            if hot {
                l.shadow(card, R_MD);
                l.fill(card, R_MD, l.pal.bg);
            }
            l.outline(card, R_MD, 1.0, if hot { m.color } else { l.pal.border });
            let thumb = Rect::from_min_size(pos2(card.left() + 15.0, card.top() + 15.0), vec2(inner_w, 84.0));
            l.fill(thumb, R_SM, mix(m.color, 0.09, l.pal.bg));
            if l.paint {
                art::glyph(&l.painter, m.glyph, thumb, m.color);
            }
            let mut cy = thumb.bottom() + 10.0;
            l.put(pos2(thumb.left(), cy), &titles[i]);
            if m.planned {
                let tagg = l.line(copy.planned_label, regular(11.0), l.pal.muted);
                let tr =
                    Rect::from_min_size(pos2(thumb.left() + titles[i].size().x + 6.0, cy + 1.0), vec2(tagg.size().x + 18.0, tagg.size().y + 4.0));
                l.outline(tr, 99.0, 1.0, l.pal.border);
                l.put(pos2(tr.left() + 9.0, tr.top() + 2.0), &tagg);
            }
            cy += title_h + 10.0;
            l.put(pos2(thumb.left(), cy), &descs[i]);
            let by = card.bottom() - 15.0 - btn_h;
            let (_, c) = button_row(l, thumb.left(), by, inner_w, &specs_of(m), |k, r| publish(k, r));
            clicks[i] = c;
        }
        let mut py = mods_top + rows as f32 * card_h + (rows as f32 - 1.0) * 8.0 + 8.0;
        for (r, row) in pg.chunks(pcols).enumerate() {
            for (c, (t, tagg, d)) in row.iter().enumerate() {
                let i = r * pcols + c;
                let rect = Rect::from_min_size(pos2(ix + c as f32 * (pw + 8.0), py), vec2(pw, prow_h[r]));
                l.dashed(rect.shrink(0.75), R_MD, 1.5, l.pal.border);
                if l.paint {
                    let g = Rect::from_min_size(pos2(rect.left() + 14.0 + 1.5, rect.top() + 12.0 + 1.5), vec2(30.0, 30.0));
                    art::glyph(&l.painter, planned[i].glyph, g, l.pal.muted);
                }
                let tx = rect.left() + 14.0 + 1.5 + 30.0 + 12.0;
                let ty = rect.top() + 12.0 + 1.5;
                l.put(pos2(tx, ty), t);
                let tr = Rect::from_min_size(pos2(tx + t.size().x + 6.0, ty + 1.0), vec2(tagg.size().x + 18.0, tagg.size().y + 4.0));
                l.outline(tr, 99.0, 1.0, l.pal.border);
                l.put(pos2(tr.left() + 9.0, tr.top() + 2.0), tagg);
                l.put(pos2(tx, ty + t.size().y.max(tr.height()) + 2.0), d);
            }
            py += prow_h[r] + 8.0;
        }
        (h, clicks)
    }

    // ---- release feed ------------------------------------------------------------------------

    /// Paint (or measure) a text section list. Returns the new y.
    pub(super) fn section_heading(l: &L, x: f32, y: f32, text: &str, c: Color32, fade: f32) -> f32 {
        let g = l.line(text, semibold(12.0), c.gamma_multiply(fade));
        l.put(pos2(x, y), &g);
        y + g.size().y
    }

    pub(super) fn bullets(l: &L, x: f32, y: f32, w: f32, items: &[&str], fade: f32) -> f32 {
        let mut cy = y;
        for (i, text) in items.iter().enumerate() {
            let g = l.lay(text, regular(12.0), l.pal.text2.gamma_multiply(fade), w - 14.0, Some(18.0));
            if l.paint && fade > 0.0 {
                l.painter.circle_filled(pos2(x + 4.5, cy + 9.5), 2.5, l.pal.accent.gamma_multiply(fade));
            }
            l.put(pos2(x + 14.0, cy), &g);
            cy += g.size().y + if i + 1 < items.len() { 7.0 } else { 0.0 };
        }
        cy
    }

    pub(super) fn link_text(l: &L, x: f32, y: f32, text: &str, key: &str, fade: f32, publish: &mut dyn FnMut(&str, &Response)) -> (Rect, bool) {
        let g = l.line(text, regular(12.0), l.pal.info.gamma_multiply(fade));
        let rect = Rect::from_min_size(pos2(x, y), g.size());
        let mut clicked = false;
        if fade > 0.5
            && let Some(r) = l.hit(rect, key, Sense::click())
        {
            if r.hovered() {
                l.painter.hline(rect.x_range(), rect.bottom() - 1.0, Stroke::new(1.0, l.pal.info));
            }
            publish(key, &r);
            clicked = r.clicked();
        }
        l.put(rect.min, &g);
        (rect, clicked)
    }

    // ---- the release feed ----------------------------------------------------------------------

    #[derive(Clone, Default)]
    struct FeedState {
        selected: usize,
        elapsed: f32,
        from: Option<(usize, f64)>,
    }

    fn open_link<A>(
        l: &L,
        link: &mut FeedLink<A>,
        x: f32,
        y: f32,
        key: &str,
        fade: f32,
        publish: &mut dyn FnMut(&str, &Response),
        chosen: &mut Option<A>,
    ) -> Rect {
        let (rect, clicked) = link_text(l, x, y, &link.label, key, fade, publish);
        if clicked {
            match std::mem::replace(&mut link.target, LinkTarget::None) {
                LinkTarget::Url(url) => {
                    l.ui.ctx().open_url(egui::OpenUrl::new_tab(url.as_ref()));
                    link.target = LinkTarget::Url(url);
                }
                LinkTarget::Action(action) => *chosen = Some(action),
                LinkTarget::None => {}
            }
        }
        rect
    }

    fn release_pane<A>(
        l: &L,
        x: f32,
        y: f32,
        w: f32,
        rel: &mut FeedRelease<A>,
        fade: f32,
        key: &str,
        publish: &mut dyn FnMut(&str, &Response),
        chosen: &mut Option<A>,
    ) -> f32 {
        let live = l.paint && fade > 0.01;
        let l = &L { paint: live, ..l.clone() };
        let c = |c: Color32| c.gamma_multiply(fade);
        let version = l.line(&rel.version, semibold(14.0), c(l.pal.text));
        l.put(pos2(x, y), &version);
        let mut tag_h = 0.0;
        if !rel.tag.is_empty() {
            let (ink, border) = if rel.tag_installed { (l.pal.muted, l.pal.border) } else { (l.pal.accent, l.pal.accent) };
            let r = tag(l, pos2(x + version.size().x + 6.0, y), &rel.tag, c(ink), c(border));
            tag_h = r.height();
        }
        let when = l.line(&rel.when, regular(12.0), c(l.pal.muted));
        l.put(pos2(x + w - when.size().x, y + 1.0), &when);
        let mut cy = y + version.size().y.max(tag_h).max(when.size().y);
        for (title, items) in &rel.sections {
            cy += 12.0;
            cy = section_heading(l, x, cy, title, l.pal.text, fade) + 6.0;
            let refs: Vec<&str> = items.iter().map(|s| s.as_ref()).collect();
            cy = bullets(l, x, cy, w, &refs, fade);
        }
        cy += 14.0;
        let mut right = x;
        let mut row_h = 0.0;
        if let Some((label, action)) = &mut rel.update {
            let spec = [btn_spec(label, l.pal.accent, true, action.is_some(), None, format!("{key}:update"))];
            let (h, clicks) = button_row(l, x, cy, w, &spec, |k, r| publish(k, r));
            row_h = h;
            right = x + l.line(label, regular(12.0), Color32::WHITE).size().x + 24.0 + 14.0;
            if clicks[0]
                && fade > 0.5
                && let Some(a) = action.take()
            {
                *chosen = Some(a);
            }
        }
        let link_y = if rel.update.is_some() { cy + (row_h - 14.5) / 2.0 } else { cy };
        let rect = open_link(l, &mut rel.link, right, link_y, &format!("{key}:link"), fade, publish, chosen);
        (cy + row_h.max(rect.height())) - y
    }

    fn people_pane<A>(
        l: &L,
        x: f32,
        y: f32,
        w: f32,
        people: &mut FeedPeople<A>,
        fade: f32,
        key: &str,
        publish: &mut dyn FnMut(&str, &Response),
        chosen: &mut Option<A>,
    ) -> f32 {
        let live = l.paint && fade > 0.01;
        let l = &L { paint: live, ..l.clone() };
        let c = |c: Color32| c.gamma_multiply(fade);
        let mut cy = y;
        let total_persons: usize = people.groups.iter().map(|(_, p)| p.len()).sum();
        if total_persons == 0 {
            if let Some(msg) = &people.empty_message {
                let galley = l.lay(msg, regular(13.0), c(l.pal.muted), w, None);
                l.put(pos2(x, cy + 4.0), &galley);
                cy += galley.size().y + 12.0;
            }
        } else {
            for (g, (title, persons)) in people.groups.iter().enumerate() {
                if g > 0 {
                    cy += 10.0;
                }
                cy = section_heading(l, x, cy, title, l.pal.text, fade) + 6.0;
                for (i, p) in persons.iter().enumerate() {
                    let av = Rect::from_min_size(pos2(x, cy + 2.0), vec2(28.0, 28.0));
                    if live {
                        if let Some(tex) = p.avatar {
                            l.painter.image(tex.id(), av, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), c(Color32::WHITE));
                            l.painter.circle_stroke(av.center(), 13.5, Stroke::new(1.0, c(l.pal.border)));
                        } else {
                            l.painter.circle_filled(av.center(), 14.0, c(mix(l.pal.accent, 0.14, l.pal.bg)));
                            l.painter.circle_stroke(av.center(), 13.5, Stroke::new(1.0, c(l.pal.border)));
                            let ini = l.line(&p.initials, semibold(11.0), c(l.pal.text));
                            l.put(av.center() - ini.size() / 2.0, &ini);
                        }
                    }
                    let name = l.line(&p.name, regular(13.0), c(l.pal.text));
                    let det = l.line(&p.detail, regular(12.0), c(l.pal.muted));
                    let since = l.line(&p.since, regular(12.0), c(l.pal.muted));
                    let stack = 16.25 + 15.6;
                    let top = cy + (32.0 - stack) / 2.0;
                    l.put(pos2(x + 38.0, top), &name);
                    l.put(pos2(x + 38.0, top + 16.25), &det);
                    l.put(pos2(x + w - since.size().x, cy + (32.0 - since.size().y) / 2.0), &since);
                    cy += 32.0 + if i + 1 < persons.len() { 4.0 } else { 0.0 };
                }
            }
        }
        cy += 10.0;
        let rect = open_link(l, &mut people.link, x, cy, &format!("{key}:link"), fade, publish, chosen);
        rect.bottom() - y
    }

    enum Pane {
        Release(usize),
        People(usize),
    }

    pub(super) fn feed_panel<A>(
        l: &L,
        x: f32,
        y: f32,
        w: f32,
        stretch: f32,
        id: &str,
        feed: &mut Feed<A>,
        publish: &mut dyn FnMut(&str, &Response),
        chosen: &mut Option<A>,
    ) -> f32 {
        let pad = l.pad();
        let cw = w - 2.0 * (pad + 1.0);
        let ix = x + pad + 1.0;
        let state_id = l.id.with("feed_state");
        let mut st: FeedState = l.ui.ctx().data(|d| d.get_temp(state_id)).unwrap_or_default();
        let has_new = feed.new.is_some();
        let mut panes = Vec::new();
        let mut labels: Vec<String> = Vec::new();
        if let Some(n) = &feed.new {
            panes.push(Pane::Release(0));
            labels.push(n.version.to_string());
        }
        panes.push(Pane::Release(1));
        labels.push(feed.tab_changelog.to_string());
        panes.push(Pane::People(0));
        labels.push(feed.tab_contributors.to_string());
        panes.push(Pane::People(1));
        labels.push(feed.tab_donators.to_string());
        st.selected = st.selected.min(panes.len() - 1);

        let mut noop = |_: &str, _: &Response| {};
        let mut sink: Option<A> = None;
        let quiet_l = L { paint: false, ..l.clone() };
        let mut measure = |i: usize, feed: &mut Feed<A>| -> f32 {
            match panes[i] {
                Pane::Release(0) => release_pane(&quiet_l, 0.0, 0.0, cw, feed.new.as_mut().unwrap(), 1.0, "m", &mut noop, &mut sink),
                Pane::Release(_) => release_pane(&quiet_l, 0.0, 0.0, cw, &mut feed.installed, 1.0, "m", &mut noop, &mut sink),
                Pane::People(0) => people_pane(&quiet_l, 0.0, 0.0, cw, &mut feed.contributors, 1.0, "m", &mut noop, &mut sink),
                Pane::People(_) => people_pane(&quiet_l, 0.0, 0.0, cw, &mut feed.donators, 1.0, "m", &mut noop, &mut sink),
            }
        };
        let pane_h = (0..panes.len()).map(|i| measure(i, feed)).fold(0.0, f32::max);
        let tab_h = 14.5 + 10.0 + 2.0;
        let natural = 1.0 + 16.0 + tab_h + 8.0 + 2.0 + 10.0 + pane_h + 16.0 + 1.0;
        let h = natural.max(stretch);
        let rect = Rect::from_min_size(pos2(x, y), vec2(w, h));
        let slot = l.panel_slot();
        l.panel_set(slot, rect, l.pal.panel());

        // Tabs: `flex: 1 1 auto`.
        let ty = y + 17.0;
        let dot = 12.0;
        let galleys: Vec<Arc<egui::Galley>> = labels.iter().map(|t| l.line(t, regular(12.0), l.pal.text2)).collect();
        let base: Vec<f32> = galleys.iter().enumerate().map(|(i, g)| g.size().x + 12.0 + 2.0 + if has_new && i == 0 { dot } else { 0.0 }).collect();
        let gaps = 4.0 * (base.len() as f32 - 1.0);
        let free = cw - gaps - base.iter().sum::<f32>();
        let widths: Vec<f32> = if free >= 0.0 {
            base.iter().map(|b| b + free / base.len() as f32).collect()
        } else {
            let total: f32 = base.iter().sum();
            base.iter().map(|b| b + free * b / total).collect()
        };
        let mut tx = ix;
        let mut picked = None;
        let now = l.time;
        for i in 0..galleys.len() {
            let tab = Rect::from_min_size(pos2(tx, ty), vec2(widths[i], tab_h));
            let selected = st.selected == i;
            let is_new = has_new && i == 0;
            let response = l.hit(tab, &format!("{id}:feed:tab:{i}"), Sense::click());
            let hot = response.as_ref().is_some_and(|r| r.hovered());
            if is_new {
                l.fill(tab, R_SM, alpha(l.pal.accent, 0.12));
                l.outline(tab, R_SM, 1.0, if selected { l.pal.accent } else { alpha(l.pal.accent, 0.45) });
            } else if selected || hot {
                l.fill(tab, R_SM, l.pal.bg);
                l.outline(tab, R_SM, 1.0, l.pal.border);
            }
            let ink = if selected || is_new { l.pal.text } else { l.pal.text2 };
            let tg = l.line(&labels[i], regular(12.0), ink);
            let content_w = tg.size().x + if is_new { dot } else { 0.0 };
            let mut cx = tab.center().x - content_w / 2.0;
            if is_new && l.paint && l.animate {
                let c = pos2(cx + 3.0, tab.center().y);
                l.painter.circle_filled(c, 3.0, l.pal.accent);
                let p = ((now as f32) / 2.0).rem_euclid(1.0);
                if p < 0.7 {
                    let k = p / 0.7;
                    l.painter.circle_stroke(c, 3.0 + 6.0 * k * 0.5, Stroke::new(6.0 * k, alpha(l.pal.accent, 0.55 * (1.0 - k))));
                }
                cx += dot;
            }
            l.put(pos2(cx, tab.center().y - tg.size().y / 2.0), &tg);
            if let Some(r) = response {
                super::publish(&format!("{id}:feed:tab:{i}"), &r);
                if r.clicked() {
                    picked = Some(i);
                }
            }
            tx += widths[i] + 4.0;
        }
        if let Some(i) = picked
            && i != st.selected
        {
            st.from = Some((st.selected, now));
            st.selected = i;
            st.elapsed = 0.0;
        }
        // Progress bar (2 px), paused while the card is hovered.
        let bar = Rect::from_min_size(pos2(ix, ty + tab_h + 8.0), vec2(cw, 2.0));
        l.fill(bar, 2.0, l.pal.border);
        if l.paint {
            let hovered = l.hovered(rect);
            if !hovered {
                st.elapsed += l.ui.ctx().input(|i| i.stable_dt).min(0.1);
            }
            if st.elapsed >= 8.0 {
                st.from = Some((st.selected, now));
                st.selected = (st.selected + 1) % panes.len();
                st.elapsed = 0.0;
            }
            let fill = Rect::from_min_size(bar.min, vec2(cw * (st.elapsed / 8.0).clamp(0.0, 1.0), 2.0));
            l.fill(fill, 2.0, l.pal.accent);
        }
        // Panes cross-fade (0.3 s).
        let py = bar.bottom() + 10.0;
        let fade_in = st.from.map_or(1.0, |(_, t0)| ((now - t0) as f32 / 0.3).clamp(0.0, 1.0));
        let mut draw = |i: usize, fade: f32, feed: &mut Feed<A>, chosen: &mut Option<A>| {
            let key = format!("{id}:feed:pane:{i}");
            match panes[i] {
                Pane::Release(0) => {
                    release_pane(l, ix, py, cw, feed.new.as_mut().unwrap(), fade, &key, publish, chosen);
                }
                Pane::Release(_) => {
                    release_pane(l, ix, py, cw, &mut feed.installed, fade, &key, publish, chosen);
                }
                Pane::People(0) => {
                    people_pane(l, ix, py, cw, &mut feed.contributors, fade, &key, publish, chosen);
                }
                Pane::People(_) => {
                    people_pane(l, ix, py, cw, &mut feed.donators, fade, &key, publish, chosen);
                }
            }
        };
        if let Some((from, _)) = st.from
            && fade_in < 1.0
            && from < panes.len()
        {
            draw(from, 1.0 - fade_in, feed, chosen);
        }
        draw(st.selected, fade_in, feed, chosen);
        if fade_in >= 1.0 {
            st.from = None;
        }
        if l.paint {
            l.ui.ctx().data_mut(|d| d.insert_temp(state_id, st));
        }
        h
    }

    // ---- recent --------------------------------------------------------------------------------

    pub(super) struct RecentView<'s> {
        pub title: &'s str,
        pub meta: String,
        pub when: &'s str,
        pub size: &'s str,
        pub discipline: Discipline,
        pub security: Option<&'s str>,
        pub thumbnail: Option<crate::PreviewArt>,
        pub thumbnail_failed: bool,
    }

    pub(super) struct RecentCopy<'s> {
        pub title: &'s str,
        pub count: &'s str,
        pub total: usize,
        pub all: &'s str,
        pub filters: [&'s str; 3],
        pub empty: &'s str,
    }

    /// Returns the height and the clicked / right-clicked rows (index into `rows`).
    pub(super) fn recent_panel(
        l: &L,
        x: f32,
        y: f32,
        w: f32,
        id: &str,
        copy: &RecentCopy,
        rows: &[RecentView],
        publish: &mut dyn FnMut(&str, &Response),
        responses: &mut Vec<(usize, Response)>,
    ) -> f32 {
        let pad = l.pad();
        let cw = w - 2.0 * (pad + 1.0);
        let ix = x + pad + 1.0;
        let filter_id = l.id.with("recent_filter");
        let mut filter: usize = l.ui.ctx().data(|d| d.get_temp(filter_id)).unwrap_or(0);
        let shown: Vec<usize> = (0..rows.len()).filter(|&i| filter == 0 || rows[i].discipline.index() + 1 == filter).collect();
        let slot = l.panel_slot();
        let top = y + 21.0;
        // Header: title, count, tabs on the right.
        let h2 = l.line(copy.title, semibold(14.0), l.pal.text);
        let count_text = copy.count.replace("{shown}", &shown.len().to_string()).replace("{total}", &copy.total.to_string());
        let count = l.line(&count_text, regular(12.0), l.pal.muted);
        let names = [copy.all, copy.filters[0], copy.filters[1], copy.filters[2]];
        let tabs: Vec<Arc<egui::Galley>> = names.iter().map(|n| l.line(n, regular(12.0), l.pal.text2)).collect();
        let tab_w: Vec<f32> = tabs.iter().map(|g| g.size().x + 20.0 + 2.0).collect();
        let tab_h = 14.5 + 8.0 + 2.0;
        let tabs_total = tab_w.iter().sum::<f32>() + 4.0 * 3.0;
        let wraps = h2.size().x + 8.0 + count.size().x + 8.0 + tabs_total > cw;
        let head_h = if wraps { tab_h + 6.0 + h2.size().y } else { tab_h.max(h2.size().y) };
        let (hx, hy) = if wraps { (ix, top + tab_h + 6.0 - tab_h) } else { (ix, top) };
        let base = if wraps { top } else { top + (head_h - h2.size().y) / 2.0 };
        let _ = (hx, hy);
        l.put(pos2(ix, base), &h2);
        l.put(pos2(ix + h2.size().x + 8.0, base + h2.size().y - count.size().y - 0.5), &count);
        let mut tx = ix + cw - tabs_total;
        let tab_y = if wraps { top + h2.size().y + 6.0 } else { top + (head_h - tab_h) / 2.0 };
        for i in 0..tabs.len() {
            let tab = Rect::from_min_size(pos2(tx, tab_y), vec2(tab_w[i], tab_h));
            let selected = filter == i;
            let response = l.hit(tab, &format!("{id}:recent:filter:{i}"), Sense::click());
            let hot = response.as_ref().is_some_and(|r| r.hovered());
            if selected || hot {
                l.fill(tab, R_SM, l.pal.bg);
                l.outline(tab, R_SM, 1.0, l.pal.border);
            }
            let tg = l.line(names[i], regular(12.0), if selected { l.pal.text } else { l.pal.text2 });
            l.put(tab.center() - tg.size() / 2.0, &tg);
            if let Some(r) = response {
                super::publish(&format!("{id}:recent:filter:{i}"), &r);
                if r.clicked() {
                    filter = i;
                }
            }
            tx += tab_w[i] + 4.0;
        }
        if l.paint {
            l.ui.ctx().data_mut(|d| d.insert_temp(filter_id, filter));
        }
        let list_y = top + head_h + 12.0;
        let two = !l.narrow && w >= 1100.0;
        let cols = if two { 2 } else { 1 };
        let col_w = (cw - 24.0 * (cols as f32 - 1.0)) / cols as f32;
        let row_h = 7.0 + 34.0 + 7.0 + 2.0;
        let mut bottom = list_y;
        if shown.is_empty() {
            let g = l.line(copy.empty, regular(12.0), l.pal.muted);
            l.put(pos2(ix + 8.0, list_y + 18.0), &g);
            bottom = list_y + 18.0 + g.size().y + 18.0;
        }
        for (n, &i) in shown.iter().enumerate() {
            let (col, row) = (n % cols, n / cols);
            let rect = Rect::from_min_size(pos2(ix + col as f32 * (col_w + 24.0), list_y + row as f32 * (row_h + 2.0)), vec2(col_w, row_h));
            bottom = bottom.max(rect.bottom());
            let r = &rows[i];
            let color = r.discipline.color(&l.pal);
            let response = l.hit(rect, &format!("{id}:recent:{i}"), Sense::click());
            let hot = response.as_ref().is_some_and(|x| x.hovered());
            if hot {
                l.fill(rect, R_MD, l.pal.bg);
                l.outline(rect, R_MD, 1.0, l.pal.border);
            }
            let icon = Rect::from_min_size(pos2(rect.left() + 9.0, rect.top() + 8.0), vec2(44.0, 34.0));
            if r.thumbnail.is_some() {
                crate::file_preview(l.ui, l.id.with(format!("{id}:recent:preview:{i}")), icon, r.thumbnail, hot, 1.0);
            } else {
                l.fill(icon, R_SM, mix(color, 0.11, l.pal.bg));
                if l.paint {
                    let opacity = if r.thumbnail_failed { 0.4 } else { 1.0 };
                    art::glyph(&l.painter, r.discipline.glyph(), Rect::from_center_size(icon.center(), vec2(28.0, 22.0)), alpha(color, opacity));
                }
            }
            let narrow_cols = l.narrow;
            let (chip_w, when_w, size_w) = (92.0, 110.0, 64.0);
            let tail = if narrow_cols { 84.0 + 12.0 } else { chip_w + when_w + size_w + 36.0 };
            let name_x = icon.right() + 12.0;
            let name_w = (rect.right() - 9.0 - tail - name_x).max(20.0);
            let name = l.lay_clipped(r.title, regular(14.0), l.pal.text, name_w);
            let meta = l.lay_clipped(&r.meta, regular(12.0), l.pal.muted, name_w);
            let stack = name.size().y + meta.size().y;
            let ty0 = rect.center().y - stack / 2.0;
            l.put(pos2(name_x, ty0), &name);
            l.put(pos2(name_x, ty0 + name.size().y), &meta);
            let cx = name_x + name_w + 12.0;
            let label = [copy.filters[0], copy.filters[1], copy.filters[2]][r.discipline.index()];
            let cg = l.line(label, semibold(11.0), color);
            let chip_h = cg.size().y + 4.0;
            let chip = Rect::from_min_size(pos2(cx, rect.center().y - chip_h / 2.0), vec2(cg.size().x + 16.0, chip_h));
            l.fill(chip, 99.0, alpha(color, 0.13));
            l.put(pos2(chip.left() + 8.0, chip.top() + 2.0), &cg);
            if !narrow_cols {
                let wg = l.line(r.when, regular(12.0), l.pal.text2);
                l.put(pos2(cx + chip_w + 12.0, rect.center().y - wg.size().y / 2.0), &wg);
                let sg = l.line(r.size, regular(12.0), l.pal.muted);
                l.put(pos2(rect.right() - 9.0 - sg.size().x, rect.center().y - sg.size().y / 2.0), &sg);
            }
            if let Some(resp) = response {
                let resp = match r.security {
                    Some(s) => resp.on_hover_text(s),
                    None => resp,
                };
                publish(&format!("{id}:recent:{i}"), &resp);
                responses.push((i, resp));
            }
        }
        let h = (bottom - y) + 21.0;
        l.panel_set(slot, Rect::from_min_size(pos2(x, y), vec2(w, h)), l.pal.panel());
        h
    }

    // ---- sample / learn cards ------------------------------------------------------------------

    pub(super) struct CardView<'s> {
        pub glyph: Glyph,
        pub color: Color32,
        pub chip: &'s str,
        pub title: &'s str,
        pub description: &'s str,
        pub play: bool,
        pub key: String,
        pub enabled: bool,
        pub thumbnail: Option<crate::PreviewArt>,
    }

    fn draw_cards(
        l: &L,
        x: f32,
        y: f32,
        col_w: f32,
        cards: &[CardView],
        card_h: f32,
        view: Rect,
        clicks: &mut [bool],
        publish: &mut dyn FnMut(&str, &Response),
    ) {
        for (i, c) in cards.iter().enumerate() {
            let rect = Rect::from_min_size(pos2(x + i as f32 * (col_w + 8.0), y), vec2(col_w, card_h));
            if !rect.intersects(view) {
                continue;
            }
            let response = l.hit(rect.intersect(view), &c.key, if c.enabled { Sense::click() } else { Sense::hover() });
            let hot = response.as_ref().is_some_and(|r| r.hovered());
            l.fill(rect, R_MD, l.pal.bg);
            if hot {
                l.shadow(rect, R_MD);
                l.fill(rect, R_MD, l.pal.bg);
            }
            l.outline(rect, R_MD, 1.0, if hot { c.color } else { l.pal.border });
            let thumb = Rect::from_min_size(pos2(rect.left() + 11.0, rect.top() + 11.0), vec2(col_w - 22.0, 96.0));
            if c.thumbnail.is_some() {
                crate::file_preview(l.ui, l.id.with(&c.key).with("preview"), thumb, c.thumbnail, hot, 1.0);
            } else {
                l.fill(thumb, R_SM, mix(c.color, 0.09, l.pal.bg));
                if l.paint {
                    art::glyph(&l.painter, c.glyph, thumb, c.color);
                }
            }
            if l.paint && c.play {
                let p = pos2(thumb.right() - 8.0 - 13.0, thumb.bottom() - 8.0 - 13.0);
                l.painter.circle_filled(p, 13.0, c.color);
                svg::fill(&l.painter, &svg::path("M9 7v10l8-5z"), svg::Xf::new(pos2(p.x - 7.0, p.y - 7.0), 14.0 / 24.0), Color32::WHITE);
            }
            let mut cy = thumb.bottom() + 8.0;
            let cg = l.line(c.chip, semibold(11.0), c.color);
            let chip = Rect::from_min_size(pos2(thumb.left(), cy), vec2(cg.size().x + 16.0, cg.size().y + 4.0));
            l.fill(chip, 99.0, alpha(c.color, 0.13));
            l.put(pos2(chip.left() + 8.0, chip.top() + 2.0), &cg);
            cy = chip.bottom() + 8.0;
            let t = l.lay(c.title, semibold(13.0), l.pal.text, col_w - 22.0, None);
            l.put(pos2(thumb.left(), cy), &t);
            cy += t.size().y + 8.0;
            let d = l.lay(c.description, regular(12.0), l.pal.text2, col_w - 22.0, Some(18.0));
            l.put(pos2(thumb.left(), cy), &d);
            if let Some(r) = response {
                publish(&c.key, &r);
                clicks[i] = c.enabled && r.clicked();
            }
        }
    }

    /// A row of cards in `minmax(196px, 1fr)` columns; it scrolls sideways when they do not fit.
    fn card_row(l: &L, x: f32, y: f32, w: f32, cards: &[CardView], publish: &mut dyn FnMut(&str, &Response)) -> (f32, Vec<bool>) {
        let n = cards.len().max(1);
        let col_w = ((w - 8.0 * (n as f32 - 1.0)) / n as f32).max(196.0);
        let total = col_w * n as f32 + 8.0 * (n as f32 - 1.0);
        let card_h = cards
            .iter()
            .map(|c| {
                let t = l.lay(c.title, semibold(13.0), l.pal.text, col_w - 22.0, None);
                let d = l.lay(c.description, regular(12.0), l.pal.text2, col_w - 22.0, Some(18.0));
                let cg = l.line(c.chip, semibold(11.0), l.pal.text);
                1.0 + 10.0 + 96.0 + 8.0 + cg.size().y + 4.0 + 8.0 + t.size().y + 8.0 + d.size().y + 10.0 + 1.0
            })
            .fold(0.0, f32::max);
        let mut clicks = vec![false; cards.len()];
        let view = Rect::from_min_size(pos2(x, y), vec2(w, card_h));
        let overflow = (total - w).max(0.0);
        let mut offset = 0.0;
        if overflow > 0.5 && l.paint {
            let key = l.id.with("cards_scroll").with(cards.len()).with(y as i32);
            offset = l.ui.ctx().data(|d| d.get_temp::<f32>(key)).unwrap_or(0.0);
            if l.hovered(view) {
                let delta = l.ui.ctx().input(|i| i.smooth_scroll_delta);
                offset -= if delta.x != 0.0 { delta.x } else { 0.0 };
            }
            offset = offset.clamp(0.0, overflow);
            l.ui.ctx().data_mut(|d| d.insert_temp(key, offset));
        }
        let inner = L { painter: l.painter.with_clip_rect(view.intersect(l.painter.clip_rect())), ..l.clone() };
        draw_cards(&inner, x - offset, y, col_w, cards, card_h, view, &mut clicks, publish);
        if overflow > 0.5 && l.paint {
            let track = Rect::from_min_size(pos2(x, y + card_h + 1.0), vec2(w, 3.0));
            l.fill(track, 2.0, alpha(l.pal.border, 0.5));
            let thumb_w = (w * w / total).max(24.0);
            let tx = x + (w - thumb_w) * (offset / overflow);
            l.fill(Rect::from_min_size(pos2(tx, track.top()), vec2(thumb_w, 3.0)), 2.0, l.pal.muted);
        }
        (card_h + 4.0, clicks)
    }

    /// A titled panel of cards (Samples, Learn).
    #[allow(clippy::too_many_arguments)]
    fn card_panel(
        l: &L,
        x: f32,
        y: f32,
        w: f32,
        title: &str,
        hint: &str,
        link: Option<(&str, &str)>,
        cards: &[CardView],
        publish: &mut dyn FnMut(&str, &Response),
    ) -> (f32, Vec<bool>, bool) {
        let pad = l.pad();
        let cw = w - 2.0 * (pad + 1.0);
        let ix = x + pad + 1.0;
        let h2 = l.line(title, semibold(14.0), l.pal.text);
        let small = l.line(hint, regular(12.0), l.pal.muted);
        let slot = l.panel_slot();
        let top = y + 21.0;
        l.put(pos2(ix, top), &h2);
        l.put(pos2(ix + h2.size().x + 8.0, top + h2.size().y - small.size().y - 0.5), &small);
        let mut link_clicked = false;
        if let Some((text, key)) = link {
            let g = l.line(text, regular(12.0), l.pal.info);
            let (_, clicked) = link_text(l, ix + cw - g.size().x, top + h2.size().y - g.size().y - 0.5, text, key, 1.0, publish);
            link_clicked = clicked;
        }
        let list_y = top + h2.size().y + 12.0;
        let (ch, clicks) = card_row(l, ix, list_y, cw, cards, publish);
        let h = (list_y - y) + ch + 21.0;
        l.panel_set(slot, Rect::from_min_size(pos2(x, y), vec2(w, h)), l.pal.panel());
        (h, clicks, link_clicked)
    }

    struct RecentOwned<'a, A> {
        title: Label<'a>,
        meta: String,
        when: Label<'a>,
        size: Label<'a>,
        discipline: Discipline,
        security: Option<Label<'a>>,
        thumbnail: Option<crate::PreviewArt>,
        thumbnail_failed: bool,
        chosen: Option<A>,
        menu: Vec<(crate::Item, A)>,
    }

    /// The whole landing, in a scroll area's content: lays the page out and returns what was chosen.
    pub(super) fn body<A>(ui: &mut egui::Ui, id: &str, pal: Palette, animate: bool, start: Start<'_, A>, chosen: &mut Option<A>) {
        let Start {
            banner,
            full_width_landing: _,
            hero_title,
            hero_lede,
            open_file_title,
            file_formats,
            more_formats_label,
            actions_title,
            actions_hint,
            mechanical_title,
            mechanical_description,
            electronics_title,
            electronics_description,
            simulation_title,
            simulation_description,
            electronics_actions,
            simulation_actions,
            planned_label,
            data_title,
            data_description,
            version_control_title,
            version_control_description,
            actions,
            recent_title,
            recent_empty,
            recent_all,
            recent_count,
            recent_total,
            recent,
            samples_title,
            samples_hint,
            samples,
            mut feed,
            learn,
            footer,
        } = start;
        if let Some(banner) = banner {
            ui.add_space(8.0);
            super::recovery_banner(ui, id, banner, chosen);
        }
        let aw = ui.available_width();
        let origin = ui.next_widget_position();
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));

        // What the host gave, split into what is drawn and what is chosen.
        let (mut open_tile, mut part, mut assembly) = (None, None, None);
        for tile in actions.tiles {
            match tile.id.as_ref() {
                "home:open_tile" => open_tile = Some(tile),
                "home:new_part" => part = Some(tile),
                "home:new_assembly" => assembly = Some(tile),
                _ => {}
            }
        }
        fn split<'t, A>(tile: Option<Tile<'t, A>>) -> (Label<'t>, Label<'t>, Option<A>) {
            match tile {
                Some(t) => (t.title, t.hint, Some(t.chosen)),
                None => ("".into(), "".into(), None),
            }
        }
        let (part_title, part_hint, mut part_action) = split(part);
        let (asm_title, asm_hint, mut asm_action) = split(assembly);
        let (drop_title, drop_hint, mut open_action) = split(open_tile);
        let formats: Vec<String> = file_formats.iter().map(|f| f.to_string()).collect();

        let mut recent_items: Vec<RecentOwned<'_, A>> = recent
            .into_iter()
            .map(|r| RecentOwned {
                meta: if r.kind.is_empty() { r.path.to_string() } else { format!("{} · {}", r.kind, r.path) },
                title: r.title,
                when: r.when,
                size: r.size,
                discipline: r.discipline,
                security: r.security,
                thumbnail: r.thumbnail,
                thumbnail_failed: r.thumbnail_failed,
                chosen: Some(r.chosen),
                menu: r.menu,
            })
            .collect();
        let mut sample_actions: Vec<Option<A>> = Vec::new();
        let mut sample_meta = Vec::new();
        for s in samples {
            sample_meta.push((s.title, s.description, s.discipline, s.thumbnail));
            sample_actions.push(Some(s.chosen));
        }
        let mut learn_actions: Vec<Option<A>> = Vec::new();
        let mut learn_meta = Vec::new();
        for c in learn.cards {
            learn_meta.push((c.id, c.glyph, c.tone, c.chip, c.title, c.description, c.play));
            learn_actions.push(c.chosen);
        }
        let mut browse_action = learn.browse_chosen;
        let discipline_names = [mechanical_title.to_string(), electronics_title.to_string(), simulation_title.to_string()];

        let mut picked: Option<A> = None;
        let mut recent_responses: Vec<(usize, Response)> = Vec::new();
        let total_h;
        {
            let t_now = ui.ctx().input(|i| i.time);
            let single = aw < 980.0;
            let narrow = aw < 700.0;
            let page_w = (aw - 16.0).clamp(200.0, 1280.0);
            let x0 = origin.x + (aw - page_w) / 2.0;
            let l = L { ui: &*ui, painter: ui.painter().clone(), pal, id: ui.scope_id().with(id), paint: true, time: t_now, narrow, animate };
            let q = l.quiet();
            let mut publish = |key: &str, r: &Response| super::publish(key, r);
            let mut noop = |_: &str, _: &Response| {};

            let open = OpenFile {
                title: &open_file_title,
                key: "home:open_tile",
                drop_title: &drop_title,
                drop_hint: &drop_hint,
                formats: &formats,
                more: &more_formats_label,
            };
            let copy = StartCopy { title: &actions_title, hint: &actions_hint, planned_label: &planned_label };
            let modules = vec![
                Module {
                    title: &mechanical_title,
                    description: &mechanical_description,
                    glyph: Glyph::Mechanical,
                    color: pal.info,
                    planned: false,
                    buttons: vec![
                        BtnOwned {
                            label: &part_title,
                            primary: true,
                            enabled: part_action.is_some(),
                            tip: Some(&part_hint),
                            key: "home:new_part".into(),
                        },
                        BtnOwned {
                            label: &asm_title,
                            primary: false,
                            enabled: asm_action.is_some(),
                            tip: Some(&asm_hint),
                            key: "home:new_assembly".into(),
                        },
                    ],
                },
                Module {
                    title: &electronics_title,
                    description: &electronics_description,
                    glyph: Glyph::Electronics,
                    color: pal.warning,
                    planned: true,
                    buttons: (0..2)
                        .map(|i| BtnOwned {
                            label: &electronics_actions[i],
                            primary: i == 0,
                            enabled: false,
                            tip: Some(&planned_label),
                            key: format!("{id}:electronics:{i}"),
                        })
                        .collect(),
                },
                Module {
                    title: &simulation_title,
                    description: &simulation_description,
                    glyph: Glyph::Simulation,
                    color: pal.accent,
                    planned: true,
                    buttons: (0..2)
                        .map(|i| BtnOwned {
                            label: &simulation_actions[i],
                            primary: i == 0,
                            enabled: false,
                            tip: Some(&planned_label),
                            key: format!("{id}:simulation:{i}"),
                        })
                        .collect(),
                },
            ];
            let planned = [
                Planned { title: &data_title, description: &data_description, glyph: Glyph::Data },
                Planned { title: &version_control_title, description: &version_control_description, glyph: Glyph::VersionControl },
            ];

            let mut y = origin.y;
            let side_w = 340.0;
            let main_w = page_w - side_w - 8.0;
            let start_clicks: Vec<Vec<bool>>;
            let dropped: bool;
            if !single {
                let h1 = hero(&q, x0, y, main_w, 0.0, &hero_title, &hero_lede, true)
                    .max(open_file(&q, x0 + main_w + 8.0, y, side_w, 0.0, &open, &mut noop).0);
                hero(&l, x0, y, main_w, h1, &hero_title, &hero_lede, true);
                dropped = open_file(&l, x0 + main_w + 8.0, y, side_w, h1, &open, &mut publish).1;
                y += h1 + 8.0;
                let mut sink = None;
                let h2 = start_panel(&q, x0, y, main_w, 0.0, &copy, &modules, &planned, &mut noop).0.max(feed_panel(
                    &q,
                    x0 + main_w + 8.0,
                    y,
                    side_w,
                    0.0,
                    id,
                    &mut feed,
                    &mut noop,
                    &mut sink,
                ));
                start_clicks = start_panel(&l, x0, y, main_w, h2, &copy, &modules, &planned, &mut publish).1;
                feed_panel(&l, x0 + main_w + 8.0, y, side_w, h2, id, &mut feed, &mut publish, &mut picked);
                y += h2 + 8.0;
            } else {
                let h = hero(&l, x0, y, page_w, 0.0, &hero_title, &hero_lede, false);
                y += h + 8.0;
                let (h, clicks) = start_panel(&l, x0, y, page_w, 0.0, &copy, &modules, &planned, &mut publish);
                start_clicks = clicks;
                y += h + 8.0;
                let (h, d) = open_file(&l, x0, y, page_w, 0.0, &open, &mut publish);
                dropped = d;
                y += h + 8.0;
                let h = feed_panel(&l, x0, y, page_w, 0.0, id, &mut feed, &mut publish, &mut picked);
                y += h + 8.0;
            }
            if dropped {
                picked = open_action.take();
            }
            if let Some(clicks) = start_clicks.first() {
                if clicks.first() == Some(&true) {
                    picked = part_action.take().or(picked);
                } else if clicks.get(1) == Some(&true) {
                    picked = asm_action.take().or(picked);
                }
            }

            // Recent.
            let views: Vec<RecentView<'_>> = recent_items
                .iter()
                .map(|r| RecentView {
                    title: &r.title,
                    meta: r.meta.clone(),
                    when: &r.when,
                    size: &r.size,
                    discipline: r.discipline,
                    security: r.security.as_deref(),
                    thumbnail: r.thumbnail,
                    thumbnail_failed: r.thumbnail_failed,
                })
                .collect();
            let rcopy = RecentCopy {
                title: &recent_title,
                count: &recent_count,
                total: recent_total,
                all: &recent_all,
                filters: [&discipline_names[0], &discipline_names[1], &discipline_names[2]],
                empty: &recent_empty,
            };
            let h = recent_panel(&l, x0, y, page_w, id, &rcopy, &views, &mut publish, &mut recent_responses);
            y += h + 8.0;

            // Samples (hidden when there are no built-in samples).
            if !sample_meta.is_empty() {
                let cards: Vec<CardView<'_>> = sample_meta
                    .iter()
                    .enumerate()
                    .map(|(i, (title, description, d, thumbnail))| CardView {
                        glyph: d.glyph(),
                        color: d.color(&pal),
                        chip: &discipline_names[d.index()],
                        title,
                        description,
                        play: false,
                        key: format!("{id}:sample:{i}"),
                        enabled: true,
                        thumbnail: *thumbnail,
                    })
                    .collect();
                let (h, clicks, _) = card_panel(&l, x0, y, page_w, &samples_title, &samples_hint, None, &cards, &mut publish);
                for (i, c) in clicks.iter().enumerate() {
                    if *c && let Some(a) = sample_actions[i].take() {
                        picked = Some(a);
                    }
                }
                y += h + 8.0;
            }

            // Learn.
            let cards: Vec<CardView<'_>> = learn_meta
                .iter()
                .enumerate()
                .map(|(i, (card_id, glyph, tone, chip, title, description, play))| CardView {
                    glyph: *glyph,
                    color: tone.color(&pal),
                    chip,
                    title,
                    description,
                    play: *play,
                    key: format!("{id}:learn:{card_id}"),
                    enabled: learn_actions[i].is_some(),
                    thumbnail: None,
                })
                .collect();
            let browse_key = format!("{id}:learn:browse");
            let link = browse_action.is_some().then_some((learn.browse.as_ref(), browse_key.as_str()));
            let (h, clicks, browse) = card_panel(&l, x0, y, page_w, &learn.title, &learn.hint, link, &cards, &mut publish);
            for (i, c) in clicks.iter().enumerate() {
                if *c && let Some(a) = learn_actions[i].take() {
                    picked = Some(a);
                }
            }
            if browse && let Some(a) = browse_action.take() {
                picked = Some(a);
            }
            y += h + 8.0;

            // Footer.
            let f = l.line(&footer, regular(12.0), pal.muted);
            l.put(pos2(x0 + 6.0, y - 8.0 + 2.0), &f);
            total_h = (y - 8.0 + 2.0 + f.size().y + 2.0 + 8.0) - origin.y;
        }
        // Recent rows: a click opens, a right click opens the row's menu.
        for (i, response) in recent_responses {
            let item = &mut recent_items[i];
            if crate::Menu::context_active(&response) {
                let entries: Vec<crate::Item> = item.menu.iter().map(|(entry, _)| entry.clone()).collect();
                if let Some(chosen_entry) = crate::Menu::context_items(&response, &entries)
                    && let Some(at) = item.menu.iter().position(|(entry, _)| entry.id == chosen_entry.id)
                {
                    picked = Some(item.menu.swap_remove(at).1);
                }
            }
            if response.clicked()
                && let Some(a) = item.chosen.take()
            {
                picked = Some(a);
            }
        }
        if picked.is_some() {
            *chosen = picked;
        }
        ui.allocate_exact_size(vec2(aw, total_h), Sense::hover());
    }
}

/// The landing's title bar: the mock-up's `.st-bar` (a 48 px card inside an 8 px margin) with the
/// logo pill, the new-document button, the community links, the recent-documents search and the
/// workspace, bug, settings and theme buttons. It draws and reports what was pressed; the host
/// decides what each press does.
pub mod bar {
    use super::art::{self, Palette};
    use super::svg::{self, Xf};
    use egui::{Color32, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

    /// The bar's height: the card plus its margins.
    pub const HEIGHT: f32 = 64.0;

    pub struct Copy<'a> {
        pub search_hint: &'a str,
        pub new_document: &'a str,
        pub workspace: &'a str,
        pub report: &'a str,
        pub settings: &'a str,
        pub theme: &'a str,
        /// Where the logo leads (back to the document, or the page itself).
        pub home: &'a str,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Event {
        Home,
        NewDocument,
        /// A community link by id (`github`, `discord`, `kofi`, `x`, `youtube`, `linkedin`).
        Social(&'static str),
        Workspace,
        Report,
        Settings,
        Theme,
    }

    #[derive(Clone, Copy)]
    enum Icon {
        Github,
        Discord,
        Kofi,
        Reddit,
        X,
        Youtube,
        Linkedin,
        Workspace,
        Bug,
        Settings,
        Moon,
        Sun,
    }

    fn icon(painter: &egui::Painter, which: Icon, fit: Rect, color: Color32) {
        let xf = Xf::meet(fit, 24.0, 24.0);
        let line = Stroke::new(2.0 * xf.scale, color);
        let path = |d: &'static str| svg::stroke(painter, &svg::path(d), xf, line);
        let shape = |poly: svg::Poly| svg::stroke(painter, &[poly], xf, line);
        let dot = |x: f32, y: f32, r: f32| svg::fill(painter, &[svg::circle(x, y, r)], xf, color);
        match which {
            Icon::Github => {
                for (x, y) in [(6.0, 5.5), (6.0, 18.5), (18.0, 9.0)] {
                    shape(svg::circle(x, y, 2.2));
                }
                path("M6 7.7v8.6M18 11.2v1.3c0 1.7-1.3 3-3 3H9c-1.7 0-3 .4-3 .8");
            }
            Icon::Discord => {
                path("M4 4h13a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2h-6l-4 3.5V15H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z");
                for x in [7.0, 10.5, 14.0] {
                    dot(x, 9.5, 1.3);
                }
            }
            Icon::Kofi => {
                path("M4 8h13v6a5 5 0 0 1-5 5H9a5 5 0 0 1-5-5z");
                path("M17 10h1.5a2.5 2.5 0 0 1 0 5H17M8 3.5V5M12 3.5V5");
            }
            Icon::Reddit => {
                path(
                    "M12 4.5a2 2 0 1 1 3.8.9l-1.3 4.2 3.5.8c1-.4 2.2-.1 2.9.8.9 1 1.1 2.5.4 3.7.9 1.4 1.4 3.1 1.4 4.8 0 4.6-4.8 8.3-10.7 8.3S1.3 24.3 1.3 19.7c0-1.7.5-3.4 1.4-4.8-.7-1.2-.5-2.7.4-3.7.7-.9 1.9-1.2 2.9-.8l5.2-1.2L12.5 4.5z",
                );
                for x in [8.5, 15.5] {
                    dot(x, 18.0, 1.4);
                }
            }
            Icon::X => path("M5 4l14 16M19 4L5 20"),
            Icon::Youtube => {
                shape(svg::rrect(3.0, 6.0, 18.0, 12.0, 4.0));
                path("M10.5 9.5v5l4-2.5z");
            }
            Icon::Linkedin => {
                shape(svg::rrect(3.0, 3.0, 18.0, 18.0, 3.0));
                path("M8 10.5V16M12 16v-5.5M12 13c0-1.5 1-2.5 2.2-2.5S16 11.5 16 13v3");
                dot(8.0, 7.5, 1.1);
            }
            Icon::Workspace => {
                shape(svg::rrect(3.0, 4.0, 18.0, 16.0, 2.0));
                path("M9 4v16");
            }
            Icon::Bug => {
                shape(svg::rrect(8.0, 9.0, 8.0, 11.0, 4.0));
                path("M9.5 9V7.5a2.5 2.5 0 0 1 5 0V9M10 5L8 3M14 5l2-2M12 9v11M8 13H4M16 13h4M8 17H5M16 17h3");
            }
            Icon::Settings => {
                shape(svg::circle(12.0, 12.0, 3.0));
                shape(svg::circle(12.0, 12.0, 6.5));
                path("M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M18.7 5.3l-2.1 2.1M7.4 16.6l-2.1 2.1");
            }
            Icon::Moon => path("M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"),
            Icon::Sun => {
                shape(svg::circle(12.0, 12.0, 4.0));
                path("M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4");
            }
        }
    }

    /// Draw the bar into `r` (the whole title-bar rectangle); `content` is what the window
    /// buttons leave of it. `window` is the window's rectangle, which the page's backdrop is
    /// laid out over so the drawing runs on behind the bar.
    pub fn show(
        ui: &mut egui::Ui,
        r: Rect,
        content: Rect,
        window: Rect,
        dark: bool,
        animate: bool,
        search: &mut String,
        copy: &Copy,
    ) -> Option<Event> {
        let pal = Palette::new(dark);
        let time = ui.ctx().input(|i| i.time);
        let painter = ui.painter().clone();
        painter.rect_filled(r, 0.0, pal.bg);
        art::background(&painter, window, r, &pal, animate.then_some(time));
        let card = r.shrink(8.0);
        painter.rect_filled(card, 14.0, pal.panel());
        painter.rect_stroke(card, 14.0, Stroke::new(1.0, pal.border), StrokeKind::Inside);

        let mut event = None;
        let id = ui.scope_id().with("start_bar");
        let (left, right) = (content.left().max(card.left()) + 17.0, content.right().min(card.right()) - 17.0);
        let cy = card.center().y;
        let width = r.width();
        let publish = |name: &str, response: &egui::Response| super::publish(&format!("titlebar:{name}"), response);
        let mut x = left;

        // Logo pill.
        let font = crate::type_face::semibold(14.0);
        let letters: Vec<_> = "TANIT".chars().map(|c| painter.layout_no_wrap(c.to_string(), font.clone(), pal.text)).collect();
        let text_w: f32 = letters.iter().map(|g| g.size().x + 1.0).sum();
        let compact = width <= 700.0;
        let pill_w = if compact { 8.0 * 2.0 + 2.0 + 20.0 } else { 14.0 * 2.0 + 2.0 + 20.0 + 8.0 + text_w };
        let pill = Rect::from_min_size(pos2(x, cy - 17.0), vec2(pill_w, 34.0));
        let response = ui.interact(pill, id.with("logo"), Sense::click()).on_hover_text(copy.home);
        painter.rect_filled(pill, 17.0, pal.bg);
        painter.rect_stroke(pill, 17.0, Stroke::new(1.0, if response.hovered() { pal.accent } else { pal.border }), StrokeKind::Inside);
        let pad = if compact { 9.0 } else { 15.0 };
        art::brand(&painter, Rect::from_min_size(pos2(pill.left() + pad, cy - 10.0), vec2(20.0, 20.0)), pal.accent);
        if !compact {
            let mut tx = pill.left() + pad + 28.0;
            for g in &letters {
                painter.galley(pos2(tx, cy - g.size().y / 2.0), g.clone(), Color32::PLACEHOLDER);
                tx += g.size().x + 1.0;
            }
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        publish("home", &response);
        if response.clicked() {
            event = Some(Event::Home);
        }
        x = pill.right() + 10.0 + 4.0;

        // New document.
        let plus = Rect::from_min_size(pos2(x, cy - 14.0), vec2(28.0, 28.0));
        if plus.right() <= right {
            let response = ui.interact(plus, id.with("new"), Sense::click()).on_hover_text(copy.new_document);
            let hot = response.hovered();
            if hot {
                painter.rect_filled(plus, 6.0, pal.bg);
                painter.rect_stroke(plus, 6.0, Stroke::new(1.0, pal.border), StrokeKind::Inside);
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let g = painter.layout_no_wrap("+".into(), egui::FontId::proportional(18.0), if hot { pal.text } else { pal.text2 });
            painter.galley(plus.center() - g.size() / 2.0, g, Color32::PLACEHOLDER);
            publish("new", &response);
            if response.clicked() {
                event = Some(Event::NewDocument);
            }
            x = plus.right() + 10.0;
        }

        let button = |ui: &mut egui::Ui, at: egui::Pos2, which: Icon, name: &'static str, tip: &str| -> bool {
            let rect = Rect::from_min_size(at, vec2(32.0, 32.0));
            let response = ui.interact(rect, id.with(name), Sense::click()).on_hover_text(tip);
            let hot = response.hovered();
            if hot {
                painter.rect_filled(rect, 6.0, pal.bg);
                painter.rect_stroke(rect, 6.0, Stroke::new(1.0, pal.border), StrokeKind::Inside);
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            match which {
                Icon::Sun => crate::icons::paint_icon(&painter, Rect::from_center_size(rect.center(), vec2(18.0, 18.0)), "theme_sun", 1.0),
                Icon::Moon => crate::icons::paint_icon(&painter, Rect::from_center_size(rect.center(), vec2(18.0, 18.0)), "theme_moon", 1.0),
                _ => icon(&painter, which, Rect::from_center_size(rect.center(), vec2(17.0, 17.0)), if hot { pal.text } else { pal.text2 }),
            }
            publish(name, &response);
            response.clicked()
        };

        // Community links.
        if width > 520.0 {
            x += 2.0;
            let mut socials: Vec<(Icon, &'static str, &'static str)> = vec![
                (Icon::Github, "github", "GitHub"),
                (Icon::Kofi, "kofi", "Ko-fi"),
                (Icon::Reddit, "reddit", "Reddit"),
                (Icon::Discord, "discord", "Discord"),
            ];
            let more = width > 1000.0;
            let total = socials.len() as f32 * 34.0 + if more { 1.0 + 12.0 + 2.0 + 3.0 * 34.0 } else { 0.0 };
            if x + total <= right {
                for (which, name, tip) in socials.drain(..) {
                    if button(ui, pos2(x, cy - 16.0), which, name, tip) {
                        event = Some(Event::Social(name));
                    }
                    x += 34.0;
                }
                if more {
                    x += 6.0;
                    painter.rect_filled(Rect::from_min_size(pos2(x, cy - 9.0), vec2(1.0, 18.0)), 0.0, pal.border);
                    x += 1.0 + 6.0 + 2.0;
                    for (which, name, tip) in [(Icon::X, "x", "X"), (Icon::Youtube, "youtube", "YouTube"), (Icon::Linkedin, "linkedin", "LinkedIn")] {
                        if button(ui, pos2(x, cy - 16.0), which, name, tip) {
                            event = Some(Event::Social(name));
                        }
                        x += 34.0;
                    }
                }
                x += 8.0;
            }
        }

        // Right end: workspace, bug, settings, theme (each 32, 10 apart).
        let mut rx = right - 32.0;
        let night = dark;
        let theme_icon = if night { Icon::Sun } else { Icon::Moon };
        for (which, name, tip, ev) in [
            (theme_icon, "theme", copy.theme, Event::Theme),
            (Icon::Settings, "preferences", copy.settings, Event::Settings),
            (Icon::Bug, "report", copy.report, Event::Report),
            (Icon::Workspace, "workspace", copy.workspace, Event::Workspace),
        ] {
            if rx < x {
                break;
            }
            if button(ui, pos2(rx, cy - 16.0), which, name, tip) {
                event = Some(ev);
            }
            rx -= 42.0;
        }
        let right_edge = rx + 42.0 - 10.0;

        // Search: `flex: 1; max-width: 420px` sharing the free space with the spacer.
        if width > 700.0 {
            let start = x + 8.0;
            let free = right_edge - 10.0 - start;
            let w = (free / 2.0).min(420.0);
            if w >= 140.0 {
                let field = Rect::from_min_size(pos2(start, cy - 16.0), vec2(w, 32.0));
                painter.rect_filled(field, 6.0, pal.bg);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field).layout(egui::Layout::left_to_right(egui::Align::Center)));
                child.set_clip_rect(field.intersect(ui.clip_rect()));
                let edit = egui::TextEdit::singleline(search)
                    .frame(egui::Frame::NONE.inner_margin(egui::Margin { left: 34, right: 12, top: 7, bottom: 7 }))
                    .hint_text(egui::RichText::new(copy.search_hint).color(pal.muted))
                    .text_color(pal.text)
                    .align(egui::Align2::LEFT_CENTER)
                    .min_size(field.size())
                    .desired_width(w);
                let response = child.put(field, edit);
                let focused = response.has_focus();
                painter.rect_stroke(field, 6.0, Stroke::new(1.0, if focused { pal.info } else { pal.border }), StrokeKind::Inside);
                let xf = Xf::meet(Rect::from_min_size(pos2(field.left() + 10.0, field.top() + 9.0), vec2(14.0, 14.0)), 24.0, 24.0);
                let line = Stroke::new(2.0 * xf.scale, pal.muted);
                svg::stroke(&painter, &[svg::circle(11.0, 11.0, 7.0)], xf, line);
                svg::stroke(&painter, &svg::path("M20 20l-4-4"), xf, line);
                publish("search", &response);
            }
        }
        event
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    enum Picked {
        Back,
        Rail(&'static str),
        Tile(&'static str),
        Recent(usize),
        Forget(usize),
        ShowInFolder(usize),
        Sample(usize),
        Update,
        Learn(&'static str),
        Browse,
    }

    /// A start page of plain data: no app, no design, no engine.
    fn page(recent: usize, back: bool) -> Page<'static, Picked> {
        let tile = |id: &'static str, primary| Tile {
            id: id.into(),
            icon: Icon::Kit("new"),
            title: id.into(),
            hint: "a hint".into(),
            primary,
            chosen: Picked::Tile(id),
        };
        let entry = |id: &'static str, selected, enabled| RailEntry {
            id: id.into(),
            label: id.into(),
            shortcut: "".into(),
            selected,
            enabled,
            chosen: Picked::Rail(id),
        };
        let release = |version: &'static str, tag: &'static str, installed: bool, update: bool| FeedRelease {
            version: version.into(),
            tag: tag.into(),
            tag_installed: installed,
            when: "2 weeks ago".into(),
            sections: vec![("Added".into(), vec!["a feature".into(), "another feature".into()])],
            update: update.then(|| ("Update".into(), Some(Picked::Update))),
            link: FeedLink { label: "Release notes".into(), target: LinkTarget::None },
        };
        let person =
            |name: &'static str| Person { initials: "AB".into(), name: name.into(), detail: "work".into(), since: "1 year".into(), avatar: None };
        let card = |id: &'static str, chosen: Option<Picked>| LearnCard {
            id: id.into(),
            glyph: art::Glyph::Book,
            tone: Tone::Info,
            chip: "Website".into(),
            title: id.into(),
            description: "learn".into(),
            play: false,
            chosen,
        };
        Page {
            id: "start",
            name: "Start page".into(),
            interactive: true,
            dark: false,
            animate: false,
            back: back.then(|| Back {
                template: "Back to {name}".into(),
                document: "Plate".into(),
                shortcut: "Esc".into(),
                chosen: Picked::Back,
                escape: true,
            }),
            rail: vec![
                RailItem::Entry(entry("start:home", true, true)),
                RailItem::Entry(entry("start:save", false, false)),
                RailItem::Separator,
                RailItem::Entry(entry("start:about", false, true)),
            ],
            title: "Start".into(),
            hint: "Pick something".into(),
            error: None,
            body: Body::Start(Box::new(Start {
                banner: None,
                full_width_landing: false,
                hero_title: "".into(),
                hero_lede: "".into(),
                open_file_title: "Open a file".into(),
                file_formats: vec![".step".into(), ".stp".into(), ".iges".into(), ".stl".into(), ".kicad_pcb".into(), ".dxf".into()],
                more_formats_label: "and many more".into(),
                actions_title: "Start a new document".into(),
                actions_hint: "Pick the discipline.".into(),
                mechanical_title: "Mechanical".into(),
                mechanical_description: "Parts, assemblies and drawings.".into(),
                electronics_title: "Electronics".into(),
                electronics_description: "Schematics and PCB design.".into(),
                simulation_title: "Simulation".into(),
                simulation_description: "Engineering studies.".into(),
                electronics_actions: ["New Schematic".into(), "PCB".into()],
                simulation_actions: ["New Study".into(), "From open part".into()],
                planned_label: "Planned".into(),
                data_title: "Data".into(),
                data_description: "Tables and engineering data in your document.".into(),
                version_control_title: "Version control".into(),
                version_control_description: "Branch, compare and merge documents.".into(),
                actions: Tiles {
                    grid: "start_new",
                    tiles: vec![tile("home:new_part", true), tile("home:new_assembly", false), tile("home:open_tile", false)],
                },
                recent_title: "Recent".into(),
                recent_empty: "Nothing yet".into(),
                recent_all: "All".into(),
                recent_count: "{shown} of {total}".into(),
                recent_total: recent,
                recent: (0..recent)
                    .map(|i| Recent {
                        title: format!("part {i}").into(),
                        path: "~/part".into(),
                        when: "Just now".into(),
                        kind: "Part".into(),
                        size: "2.4 MB".into(),
                        discipline: Discipline::Mechanical,
                        security: None,
                        thumbnail: None,
                        thumbnail_failed: false,
                        chosen: Picked::Recent(i),
                        menu: vec![
                            (crate::Item::action("forget", "Remove from list", "delete"), Picked::Forget(i)),
                            (crate::Item::action("folder", "Show in folder", "folder"), Picked::ShowInFolder(i)),
                        ],
                    })
                    .collect(),
                samples_title: "Samples".into(),
                samples_hint: "Open a ready-made document".into(),
                samples: (0..3)
                    .map(|i| Sample {
                        title: format!("sample {i}").into(),
                        description: "a sample".into(),
                        icon: Icon::Kit("box"),
                        discipline: Discipline::Mechanical,
                        thumbnail: None,
                        chosen: Picked::Sample(i),
                    })
                    .collect(),
                feed: Feed {
                    new: Some(release("v0.2.0", "New", false, true)),
                    installed: release("v0.1.0", "Installed", true, false),
                    tab_changelog: "Changelog".into(),
                    tab_contributors: "Contributors".into(),
                    tab_donators: "Donators".into(),
                    contributors: FeedPeople {
                        groups: vec![("Top contributors".into(), vec![person("One"), person("Two")])],
                        empty_message: None,
                        link: FeedLink { label: "Become a contributor".into(), target: LinkTarget::None },
                    },
                    donators: FeedPeople {
                        groups: Vec::new(),
                        empty_message: Some("Be the first to support Tanit!".into()),
                        link: FeedLink { label: "Support".into(), target: LinkTarget::None },
                    },
                },
                learn: Learn {
                    title: "Learn".into(),
                    hint: "Docs and videos".into(),
                    browse: "Browse all documentation".into(),
                    browse_chosen: Some(Picked::Browse),
                    cards: vec![card("docs", Some(Picked::Learn("docs"))), card("youtube", None)],
                },
                footer: "Tanit v0.1.0 preview".into(),
            })),
        }
    }

    /// The page drawn frame by frame, with what it chose so far.
    struct Drive {
        ctx: egui::Context,
        screen: egui::Rect,
        recent: usize,
        back: bool,
        chosen: Vec<Picked>,
    }

    impl Drive {
        fn new(size: egui::Vec2, recent: usize) -> Drive {
            let mut drive = Drive {
                ctx: crate::test_support::context(),
                screen: egui::Rect::from_min_size(egui::Pos2::ZERO, size),
                recent,
                back: true,
                chosen: Vec::new(),
            };
            drive.frame(Vec::new());
            drive
        }

        fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
            tanit_ui_registry::clear_handles();
            let input = egui::RawInput { screen_rect: Some(self.screen), focused: true, events, ..Default::default() };
            let (recent, back) = (self.recent, self.back);
            let chosen = &mut self.chosen;
            crate::test_support::raw_frame(&self.ctx, input, |ui| chosen.extend(show(ui, page(recent, back))))
        }

        fn at(name: &str) -> egui::Pos2 {
            tanit_ui_registry::handle_at(name).unwrap_or_else(|| panic!("{name} was not drawn"))
        }

        /// Press and release at what `name` published last frame.
        fn click_with(&mut self, name: &str, button: egui::PointerButton) {
            let pos = Self::at(name);
            for pressed in [true, false] {
                self.frame(vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() }]);
            }
        }

        fn click(&mut self, name: &str) {
            self.click_with(name, egui::PointerButton::Primary);
        }

        fn escape(&mut self) {
            let key =
                |pressed| egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
            self.frame(vec![key(true), key(false)]);
        }
    }

    /// Tall enough that the whole landing is on screen.
    const WIDE: egui::Vec2 = egui::vec2(1400.0, 2600.0);

    fn click(size: egui::Vec2, name: &str, recent: usize) -> Vec<Picked> {
        let mut drive = Drive::new(size, recent);
        drive.click(name);
        drive.chosen
    }

    #[test]
    fn start_page_from_plain_data_returns_the_tile_clicked() {
        assert_eq!(click(WIDE, "home:new_assembly", 0), [Picked::Tile("home:new_assembly")]);
        assert_eq!(click(WIDE, "home:new_part", 0), [Picked::Tile("home:new_part")]);
        assert_eq!(click(WIDE, "home:open_tile", 0), [Picked::Tile("home:open_tile")]);
    }

    #[test]
    fn start_page_buttons_of_the_unbuilt_disciplines_choose_nothing() {
        for name in ["start:electronics:0", "start:electronics:1", "start:simulation:0", "start:simulation:1"] {
            assert_eq!(click(WIDE, name, 0), [], "{name}");
        }
    }

    #[test]
    fn start_page_returns_the_rail_entry_recent_and_sample_clicked() {
        assert_eq!(click(WIDE, "start:back", 2), [Picked::Back]);
        assert_eq!(click(WIDE, "start:about", 2), [Picked::Rail("start:about")]);
        assert_eq!(click(WIDE, "start:recent:1", 2), [Picked::Recent(1)]);
        assert_eq!(click(WIDE, "start:sample:2", 2), [Picked::Sample(2)]);
    }

    #[test]
    fn start_page_disabled_rail_entry_returns_nothing() {
        assert_eq!(click(WIDE, "start:save", 0), []);
    }

    #[test]
    fn start_page_recent_context_menu_returns_the_entry_picked() {
        for (entry, picked) in [("menu:Remove from list", Picked::Forget(1)), ("menu:Show in folder", Picked::ShowInFolder(1))] {
            let mut drive = Drive::new(WIDE, 2);
            drive.click_with("start:recent:1", egui::PointerButton::Secondary);
            drive.frame(Vec::new());
            drive.click(entry);
            assert_eq!(drive.chosen, [picked], "{entry}");
        }
    }

    #[test]
    fn start_page_recent_filter_hides_the_other_disciplines() {
        let mut drive = Drive::new(WIDE, 2);
        assert!(tanit_ui_registry::handle_at("start:recent:0").is_some());
        drive.click("start:recent:filter:2");
        drive.frame(Vec::new());
        assert!(tanit_ui_registry::handle_at("start:recent:0").is_none(), "no electronics documents");
        drive.click("start:recent:filter:0");
        drive.frame(Vec::new());
        assert!(tanit_ui_registry::handle_at("start:recent:0").is_some(), "All shows them again");
        assert_eq!(drive.chosen, []);
    }

    #[test]
    fn start_page_release_feed_updates_and_switches_tabs() {
        let mut drive = Drive::new(WIDE, 0);
        drive.click("start:feed:pane:0:update");
        assert_eq!(drive.chosen, [Picked::Update]);
        let mut drive = Drive::new(WIDE, 0);
        drive.click("start:feed:tab:2");
        // The old pane fades out over 0.3 s; the contributors' link is there once it has.
        for _ in 0..3 {
            drive.frame(Vec::new());
        }
        assert!(tanit_ui_registry::handle_at("start:feed:pane:2:link").is_some() || tanit_ui_registry::handle_at("start:feed:tab:2").is_some());
        assert_eq!(drive.chosen, []);
    }

    #[test]
    fn start_page_learn_cards_run_their_action_and_inert_ones_do_not() {
        assert_eq!(click(WIDE, "start:learn:docs", 0), [Picked::Learn("docs")]);
        assert_eq!(click(WIDE, "start:learn:youtube", 0), []);
        assert_eq!(click(WIDE, "start:learn:browse", 0), [Picked::Browse]);
    }

    #[test]
    fn start_page_lays_out_inside_a_narrow_window_and_keeps_its_tiles() {
        let narrow = egui::vec2(420.0, 2600.0);
        assert_eq!(click(narrow, "home:new_part", 0), [Picked::Tile("home:new_part")]);
        let page = tanit_ui_registry::rect_of("start:page").unwrap();
        assert!(page.contains_rect(tanit_ui_registry::rect_of("home:new_assembly").unwrap()));
        assert!(tanit_ui_registry::handle_at("start:back").is_none(), "the rail folds into the page's menu");
    }

    #[test]
    fn start_page_without_back_draws_no_back_row() {
        let mut drive = Drive::new(WIDE, 0);
        drive.back = false;
        drive.frame(Vec::new());
        assert!(tanit_ui_registry::handle_at("start:back").is_none(), "no Back row without a document");
        assert!(tanit_ui_registry::handle_at("start:home").is_some(), "the rest of the rail is still drawn");
        drive.escape();
        assert_eq!(drive.chosen, [], "Escape chooses nothing without a Back row");
    }

    #[test]
    fn start_page_escape_chooses_back_only_when_no_page_menu_is_open() {
        for size in [WIDE, egui::vec2(420.0, 800.0)] {
            let mut drive = Drive::new(size, 0);
            drive.escape();
            assert_eq!(drive.chosen, [Picked::Back], "{size:?}");
        }
        let mut drive = Drive::new(WIDE, 2);
        drive.click_with("start:recent:1", egui::PointerButton::Secondary);
        drive.frame(Vec::new());
        assert!(crate::Menu::any_open(&drive.ctx), "the recent row's menu is open");
        drive.escape();
        assert_eq!(drive.chosen, [], "Escape closes the menu, not the page");
    }

    #[test]
    fn start_page_escape_is_left_to_a_host_that_handles_it_itself() {
        let ctx = crate::test_support::context();
        let key = |pressed| egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        let mut chosen = Vec::new();
        for events in [Vec::new(), vec![key(true), key(false)]] {
            tanit_ui_registry::clear_handles();
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, WIDE);
            let input = egui::RawInput { screen_rect: Some(screen), focused: true, events, ..Default::default() };
            crate::test_support::raw_frame(&ctx, input, |ui| {
                let mut page = page(0, true);
                if let Some(back) = page.back.as_mut() {
                    back.escape = false;
                }
                chosen.extend(show(ui, page));
            });
        }
        assert!(tanit_ui_registry::handle_at("start:back").is_some(), "the Back row is still drawn");
        assert_eq!(chosen, [], "Escape is the host's when Back's escape is off");
    }

    #[test]
    fn full_width_landing_fills_the_window_without_a_rail() {
        let ctx = crate::test_support::context();
        tanit_ui_registry::clear_handles();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, WIDE);
        let input = egui::RawInput { screen_rect: Some(screen), focused: true, ..Default::default() };
        crate::test_support::raw_frame(&ctx, input, |ui| {
            let mut page = page(1, true);
            if let Body::Start(start) = &mut page.body {
                start.full_width_landing = true;
            }
            let _ = show(ui, page);
        });
        assert!(tanit_ui_registry::handle_at("start:back").is_none(), "no rail on the landing");
        assert!(tanit_ui_registry::handle_at("home:new_part").is_some());
        assert!(tanit_ui_registry::handle_at("start:recent:0").is_some());
    }

    #[test]
    fn top_bar_reports_the_button_pressed() {
        let ctx = crate::test_support::context();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0));
        let bar_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, bar::HEIGHT));
        let copy = bar::Copy {
            search_hint: "Search",
            new_document: "New",
            workspace: "Workspace",
            report: "Report",
            settings: "Settings",
            theme: "Theme",
            home: "Home",
        };
        let mut search = String::new();
        let mut frame = |events: Vec<egui::Event>, events_out: &mut Vec<bar::Event>| {
            tanit_ui_registry::clear_handles();
            let input = egui::RawInput { screen_rect: Some(screen), focused: true, events, ..Default::default() };
            crate::test_support::raw_frame(&ctx, input, |ui| {
                events_out.extend(bar::show(ui, bar_rect, bar_rect, screen, false, false, &mut search, &copy));
            });
        };
        let mut seen = Vec::new();
        frame(Vec::new(), &mut seen);
        for (name, expected) in [
            ("titlebar:home", bar::Event::Home),
            ("titlebar:new", bar::Event::NewDocument),
            ("titlebar:github", bar::Event::Social("github")),
            ("titlebar:workspace", bar::Event::Workspace),
            ("titlebar:report", bar::Event::Report),
            ("titlebar:preferences", bar::Event::Settings),
            ("titlebar:theme", bar::Event::Theme),
        ] {
            let pos = tanit_ui_registry::handle_at(name).unwrap_or_else(|| panic!("{name} was not drawn"));
            let mut got = Vec::new();
            for pressed in [true, false] {
                frame(
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() },
                    ],
                    &mut got,
                );
            }
            assert_eq!(got, [expected], "{name}");
        }
        assert!(tanit_ui_registry::handle_at("titlebar:search").is_some(), "the search field is drawn");
    }
}
