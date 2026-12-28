//! The app's menus: the list policy for the framework command palette, and the menu bar that
//! macOS shows at the top of the screen.
//!
//! The bar ([`SlideApp::menu_bar`]) is one definition of what each menu holds. Every item runs a
//! command of the app's catalogue through the command board, so a click and the command's own key
//! run the same code; its label, shortcut, enabled and checked state are the command's. The
//! ribbon stays the home of every other command. Only macOS has an application menu bar: elsewhere
//! [`SlideApp::install_native_menu`] does not exist and the window shows the ribbon alone.

use crate::SlideApp;
use crate::app::catalog::UI_COMMANDS;
use craft::keymap::CommandRef;
use craft::menu::{Chord, Document, Gate, Item, ItemRole, ItemState, Layout, LayoutOptions, Menu, MenuBar, MenuRole, Node};
use craft::ui::menu::HelpEntry;
use craft::ui::runtime::commands::{FireSource, fire, resolve};
use deckcraft_engine::cmd::needs_arguments;
use serde_json::json;

/// The app's name in the menus the layout writes (About, Hide, Quit).
pub(crate) const APP_NAME: &str = deckcraft_engine::brand::NAME;

/// An open presentation in the Window menu, `{"index": n}` in the session's document list.
pub(crate) const DOCUMENT: &str = "window.document";

/// One row of a menu: a command, with parameters where one command serves several rows.
enum Row {
    Separator,
    /// A command of the catalogue and its English label (the command's own, so its translation is
    /// found).
    Command(&'static str, &'static str),
    /// The same with fixed parameters, as JSON.
    With(&'static str, &'static str, &'static str),
}
use Row::{Command as C, Separator as S, With as W};

const FILE: &[Row] = &[
    C("file.new", "New Presentation"),
    C("app.openDialog", "Open…"),
    S,
    C("app.closePresentation", "Close"),
    C("file.save", "Save"),
    C("app.saveAsDialog", "Save As…"),
    C("app.exportDialog", "Export…"),
    S,
    W("app.backstage", r#"{"page":"print"}"#, "Print…"),
];
const EDIT: &[Row] = &[
    C("edit.undo", "Undo"),
    C("edit.redo", "Redo"),
    S,
    C("edit.cut", "Cut"),
    C("edit.copy", "Copy"),
    C("edit.paste", "Paste"),
    C("edit.pasteText", "Paste and Match Formatting"),
    C("app.pasteSpecial", "Paste Special…"),
    C("edit.delete", "Delete"),
    C("edit.duplicate", "Duplicate"),
    C("edit.select_all", "Select All"),
    S,
    C("app.find", "Find…"),
    C("app.replace", "Replace…"),
];
const VIEW: &[Row] = &[
    C("view.normal", "Normal"),
    C("view.outline", "Outline View"),
    C("view.sorter", "Slide Sorter"),
    C("view.notesPage", "Notes Page"),
    C("view.reading", "Reading View"),
    S,
    C("view.notes", "Notes"),
    C("view.ruler", "Ruler"),
    C("view.gridlines", "Gridlines"),
    C("view.guides", "Guides"),
    S,
    C("view.zoomIn", "Zoom In"),
    C("view.zoomOut", "Zoom Out"),
    C("view.fit", "Fit to Window"),
    C("view.zoomDialog", "Zoom…"),
    S,
    C("view.collapseRibbon", "Collapse the Ribbon"),
    C("view.dark", "Dark Mode"),
    C("app.palette", "Command Palette"),
];
const INSERT: &[Row] = &[
    C("app.insertPictureDialog", "Picture from File…"),
    C("app.insertAudioDialog", "Audio from File…"),
    C("app.insertVideoDialog", "Video from File…"),
    C("app.reuseSlidesDialog", "Reuse Slides…"),
    S,
    W("app.dialog", r#"{"id":"hyperlink"}"#, "Hyperlink…"),
];
const SLIDE: &[Row] = &[
    C("slide.new", "New Slide"),
    C("slide.duplicate", "Duplicate Slide"),
    C("slide.delete", "Delete Slide"),
    C("slide.hide", "Hide Slide"),
    S,
    C("slide.first", "First Slide"),
    C("slide.previous", "Previous Slide"),
    C("slide.next", "Next Slide"),
    C("slide.last", "Last Slide"),
];
const ARRANGE: &[Row] = &[
    C("arrange.bringToFront", "Bring to Front"),
    C("arrange.bringForward", "Bring Forward"),
    C("arrange.sendBackward", "Send Backward"),
    C("arrange.sendToBack", "Send to Back"),
    S,
    C("arrange.group", "Group"),
    C("arrange.ungroup", "Ungroup"),
    C("arrange.regroup", "Regroup"),
    S,
    C("arrange.rotateLeft", "Rotate Left 90°"),
    C("arrange.rotateRight", "Rotate Right 90°"),
    C("arrange.flipHorizontal", "Flip Horizontal"),
    C("arrange.flipVertical", "Flip Vertical"),
];
const SHOW: &[Row] = &[
    C("show.fromStart", "Play from Start"),
    C("show.fromCurrent", "Play from Current Slide"),
    C("show.setup", "Set Up Slide Show…"),
    S,
    C("show.presenter", "Presenter View"),
    C("show.keepCursor", "Keep Mouse Cursor Visible"),
    C("animation.preview", "Preview Animations"),
];
const HELP: &[Row] = &[
    C("app.whatsNew", "What's New"),
    C("app.checkUpdates", "Check for Updates…"),
    S,
    C("app.feedback", "Send Feedback…"),
    C("app.shareTinta", "Share Tinta Office"),
];

/// UI commands the palette leaves out: run with `{}` they only report a setting. Interface
/// Language is picked in Preferences…, which the palette lists.
const PALETTE_HIDDEN: &[&str] = &["app.language"];

/// Engine commands the palette leaves out: automation and inspection queries that return raw JSON
/// or bytes instead of acting in the UI. They stay registered for the CLI and MCP server.
const PALETTE_HIDDEN_ENGINE: &[&str] = &[
    "commands.list",
    "document.inspect",
    "file.list",
    "file.recovery.list",
    "file.render",
    "file.saveBytes",
    "file.templates",
    "slide.actions",
    "slide.inspect",
];

/// A palette entry shown in the interface language and found by that label or the English one.
fn entry(id: &'static str, label: &'static str) -> HelpEntry {
    let shown = crate::i18n::t(label);
    let entry = HelpEntry::new(CommandRef::new(id), shown);
    if shown == label { entry } else { entry.with_english(label) }
}

/// Lists enabled engine commands and UI commands that can run without arguments.
/// A UI command hides an engine row with the same label so file actions open their pickers.
/// Built each frame the palette is open, so labels follow the interface language.
pub(crate) fn palette_entries(session: &crate::Session) -> Vec<HelpEntry> {
    session
        .commands()
        .into_iter()
        .filter(|row| {
            row.enabled
                && !needs_arguments(row.params)
                && !PALETTE_HIDDEN_ENGINE.contains(&row.id)
                && !UI_COMMANDS.iter().any(|ui| ui.label == row.label)
        })
        .map(|row| entry(row.id, row.label).with_path(row.menu.iter().map(|segment| crate::i18n::t(segment))))
        .chain(UI_COMMANDS.iter().filter(|row| !needs_arguments(row.params) && !PALETTE_HIDDEN.contains(&row.id)).map(|row| entry(row.id, row.label)))
        .collect()
}

fn translate(english: &'static str) -> String {
    crate::i18n::t(english).to_owned()
}

/// The layout's own labels (About, Quit, Window…) through the app's translations.
pub(crate) fn layout_options() -> LayoutOptions<'static> {
    LayoutOptions::new(APP_NAME).label(&translate)
}

impl Row {
    fn command(&self) -> Option<(CommandRef, &'static str)> {
        match *self {
            Row::Separator => None,
            Row::Command(id, label) => Some((CommandRef::new(id), label)),
            Row::With(id, params, label) => serde_json::from_str(params).ok().map(|params| (CommandRef::with_params(id, params), label)),
        }
    }
}

/// The key equivalent shown for Select All, whose engine command's own binding the catalogue hands to the framework's id.
const SELECT_ALL: &str = "Cmd+A";

impl SlideApp {
    /// The key a command runs on, as the catalogue binds it: the first single press that works
    /// everywhere in the app (the text editor's own keys are not the menu's).
    fn menu_shortcut(&self, command: &CommandRef) -> Option<Chord> {
        if command.id == "edit.select_all" {
            return Chord::parse(SELECT_ALL).ok();
        }
        let def = self.catalog.defs().iter().find(|def| def.command.key_text() == command.key_text())?;
        def.defaults
            .iter()
            .find(|binding| binding.scope.is_none() && !binding.trigger.is_double() && !binding.trigger.is_hold())
            .map(|binding| binding.trigger.chord)
    }

    fn menu_nodes(&self, rows: &[Row]) -> Vec<Node> {
        let mut nodes: Vec<Node> = rows
            .iter()
            .map(|row| match row.command() {
                None => Node::Separator,
                Some((command, label)) => {
                    let mut item = Item::new(command.clone(), translate(label));
                    if let Some(chord) = self.menu_shortcut(&command) {
                        item = item.shortcut(chord);
                    }
                    item.into()
                }
            })
            .collect();
        craft::menu::tidy(&mut nodes);
        nodes
    }

    /// The open presentations, in tab order, for the Window menu.
    fn menu_documents(&self) -> Vec<Document> {
        let active = self.session.active_index();
        self.session
            .documents()
            .iter()
            .enumerate()
            .map(|(index, doc)| {
                Document::new(CommandRef::with_params(DOCUMENT, json!({ "index": index })), doc.title()).active(active == Some(index))
            })
            .collect()
    }

    /// The app's menus for this frame, before the platform layout.
    pub fn menu_bar(&self) -> MenuBar {
        let mut bar = MenuBar::new(vec![
            Menu::new(translate("File"), self.menu_nodes(FILE)).role(MenuRole::File).english("File"),
            Menu::new(translate("Edit"), self.menu_nodes(EDIT)).role(MenuRole::Edit).english("Edit"),
            Menu::new(translate("View"), self.menu_nodes(VIEW)).role(MenuRole::View).english("View"),
            Menu::new(translate("Insert"), self.menu_nodes(INSERT)).english("Insert"),
            Menu::new(translate("Slide"), self.menu_nodes(SLIDE)).english("Slide"),
            Menu::new(translate("Arrange"), self.menu_nodes(ARRANGE)).english("Arrange"),
            Menu::new(translate("Slide Show"), self.menu_nodes(SHOW)).english("Slide Show"),
            Menu::new(translate("Window"), Vec::new()).role(MenuRole::Window).english("Window"),
            Menu::new(translate("Help"), self.menu_nodes(HELP)).role(MenuRole::Help).english("Help"),
        ])
        .documents(self.menu_documents());
        // About and Preferences are the app menu's own items on macOS.
        let mut app_items = vec![
            Item::new(CommandRef::new("app.about"), translate("About DeckCraft")).role(ItemRole::About).into(),
            Item::new(CommandRef::new("app.preferences"), translate("Preferences…")).role(ItemRole::Settings).into(),
        ];
        if let Some(chord) = self.menu_shortcut(&CommandRef::new("app.preferences"))
            && let Some(Node::Item(item)) = app_items.get_mut(1)
        {
            item.shortcut = Some(chord);
        }
        bar.menus.insert(0, Menu::new(APP_NAME, app_items).role(MenuRole::App));
        bar
    }

    /// The macOS layout of [`menu_bar`](Self::menu_bar) with the state the menus show: each item's
    /// enabled and checked state is its command's, read from the board.
    pub(crate) fn native_bar(&self, ctx: &egui::Context) -> Layout {
        let mut layout = craft::menu::mac_layout(&self.menu_bar(), &layout_options());
        let mut bar = craft::ui::contract::Tracked::new(std::mem::take(&mut layout.bar));
        craft::menu::apply_state(&mut bar, |command| {
            let resolved = resolve(ctx, command.clone());
            ItemState::default().enabled(resolved.enabled).checked(resolved.checked)
        });
        layout.bar = bar.into_inner();
        layout
    }

    /// Install the native menu bar (macOS), once, from the eframe app creator. `false` when
    /// AppKit refused it: the window then has the ribbon alone.
    #[cfg(target_os = "macos")]
    pub fn install_native_menu(&mut self, ctx: &egui::Context) -> bool {
        crate::i18n::set_current(crate::i18n::Lang::from_pref(&self.ui.language));
        let bar = self.native_bar(ctx).bar;
        // The Window menu lists the open presentations itself, so AppKit's window list stays off.
        self.native_menu = craft::menu::mac::install_with(ctx, &bar, craft::menu::mac::MacOptions::default().window_list(false));
        self.native_menu.is_some()
    }
}

/// The native menu's turn in each pass: its gate, its clicks fired as commands, then its bar
/// brought in step with the app, last, after this pass's changes.
pub(crate) fn frame(app: &mut SlideApp, ctx: &egui::Context) {
    if app.native_menu.is_none() {
        return;
    }
    let typing = craft::ui::runtime::windows::WindowHost::of(ctx).typing();
    let gate = Gate::default().modal(crate::dialogs::modal_open(ctx) || app.palette_open).text_editing(typing);
    let clicks = app.native_menu.as_mut().map(|native| {
        // Menu events since the last pass, before the gate: clicks wait for `take_clicks`, key
        // equivalents become the key presses they were.
        native.poll(ctx);
        native.set_gate(gate);
        native.take_clicks(ctx)
    });
    for command in clicks.unwrap_or_default() {
        fire(ctx, command, FireSource::Menu);
    }
    let layout = app.native_bar(ctx);
    let key = layout.bar.clone();
    if let Some(native) = app.native_menu.as_mut() {
        for clash in native.sync_with(&key, move || layout) {
            log::info!("menu shortcut {:?} kept by {} over {} ({})", clash.shortcut, clash.command.id, clash.system, clash.resolution);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_has_one_export_entry_that_opens_the_dialog() {
        let session = deckcraft_engine::Session::with_new();
        let entries = palette_entries(&session);
        let export = UI_COMMANDS.iter().find(|row| row.id == "app.exportDialog").unwrap();
        let exports: Vec<_> = entries.iter().filter(|entry| entry.label().as_str() == export.label).collect();
        assert_eq!(exports.len(), 1);
        assert_eq!(exports[0].command().id, export.id);
        for row in UI_COMMANDS {
            if needs_arguments(row.params) || PALETTE_HIDDEN.contains(&row.id) {
                assert!(!entries.iter().any(|entry| entry.command().id == row.id));
                continue;
            }
            // Tinta Office: the palette shows labels with this build's name ("About Tinta Presenta").
            let label = deckcraft_engine::brand::rebrand(row.label);
            let same: Vec<_> = entries.iter().filter(|entry| entry.label().as_str() == label).collect();
            assert_eq!(same.len(), 1, "{label}");
            assert_eq!(same[0].command().id, row.id);
        }
        for row in session.commands() {
            let listed = entries.iter().any(|entry| entry.command().id == row.id);
            if needs_arguments(row.params)
                || !row.enabled
                || PALETTE_HIDDEN_ENGINE.contains(&row.id)
                || UI_COMMANDS.iter().any(|ui| ui.label == row.label)
            {
                assert!(!listed, "{}", row.id);
            }
        }
    }

    /// Interface Language only reported the setting when the palette ran it, so choosing it did
    /// nothing; the language is picked in Preferences….
    #[test]
    fn palette_offers_preferences_rather_than_the_language_query() {
        let session = deckcraft_engine::Session::with_new();
        let entries = palette_entries(&session);
        assert!(entries.iter().all(|entry| entry.command().id != "app.language"));
        assert!(entries.iter().any(|entry| entry.command().id == "app.preferences"));
    }

    use craft::menu::Target;
    use deckcraft_engine::Session;
    use egui_kittest::Harness;

    use crate::Services;

    const MENUS: &[(&str, &[Row])] = &[
        ("File", FILE),
        ("Edit", EDIT),
        ("View", VIEW),
        ("Insert", INSERT),
        ("Slide", SLIDE),
        ("Arrange", ARRANGE),
        ("Slide Show", SHOW),
        ("Help", HELP),
    ];

    fn app(documents: usize) -> Harness<'static, SlideApp> {
        let mut session = Session::with_new();
        for _ in 1..documents {
            session.execute("file.new", &json!({})).unwrap();
        }
        let mut h = crate::test_harness::harness(session, Services::default());
        h.run_steps(2);
        h
    }

    /// A row naming a command the app lacks, or giving it another label, would be a dead or
    /// untranslated menu item.
    #[test]
    fn every_menu_row_runs_a_command_the_app_has_under_its_own_label() {
        let session = Session::with_new();
        let rows = session.commands();
        for (menu, list) in MENUS {
            for row in list.iter() {
                let Some((command, label)) = row.command() else { continue };
                let engine = crate::app::catalog::edit_command_of(&command.id);
                let ui = UI_COMMANDS.iter().find(|ui| ui.id == command.id);
                let own = match ui {
                    Some(ui) => Some((ui.label, ui.params)),
                    None => rows.iter().find(|r| r.id == engine).map(|r| (r.label, r.params)),
                };
                let (own_label, params) = own.unwrap_or_else(|| panic!("{menu}: no command `{}`", command.id));
                // A row with fixed parameters is one use of the command and names it its own way.
                if command.params.is_object() {
                    continue;
                }
                assert_eq!(own_label, label, "{menu}: `{}`", command.id);
                assert!(!needs_arguments(params), "{menu}: `{}` needs arguments", command.id);
            }
        }
    }

    #[test]
    fn the_mac_bar_has_the_app_menu_and_the_system_items_around_ours() {
        let h = app(1);
        let layout = craft::menu::layout(&h.state().menu_bar(), Target::Mac, &layout_options());
        let titles: Vec<&str> = layout.bar.menus.iter().map(|m| m.title.as_str()).collect();
        assert_eq!(titles.first().copied(), Some(APP_NAME));
        for title in ["File", "Edit", "View", "Slide Show", "Window", "Help"] {
            assert!(titles.contains(&title), "{title} in {titles:?}");
        }
        let items = layout.bar.items();
        let find = |id: &str| items.iter().find(|item| item.command.id == id);
        // Preferences moved into the app menu keeps its key; Quit is the system's, so the close prompt runs.
        assert!(find("app.preferences").is_some_and(|item| item.shortcut.is_some()));
        assert!(items.iter().any(|item| craft::menu::Builtin::of(&item.command) == Some(craft::menu::Builtin::Quit)));
        // Save carries the key the catalogue binds, shown beside it.
        assert!(find("file.save").is_some_and(|item| item.shortcut.is_some()));
        assert!(find("edit.select_all").is_some_and(|item| item.shortcut.is_some()));
    }

    #[test]
    fn menu_items_follow_the_commands_state() {
        let mut empty = crate::test_harness::harness(Session::new(), Services::default());
        empty.run_steps(2);
        let ctx = empty.ctx.clone();
        let layout = empty.state().native_bar(&ctx);
        let items = layout.bar.items();
        let state = |id: &str| items.iter().find(|item| item.command.id == id).map(|item| item.enabled);
        // With no presentation open, the start screen's commands work and the editing ones are off.
        assert_eq!(state("app.openDialog"), Some(true));
        assert_eq!(state("slide.new"), Some(false));
    }

    #[test]
    fn the_window_menu_lists_the_open_presentations_and_brings_one_forward() {
        let mut h = app(2);
        let docs = h.state().menu_bar().documents;
        assert_eq!(docs.len(), 2);
        assert!(docs[1].active && !docs[0].active, "the newest presentation is the active one");
        h.state_mut().run(DOCUMENT, json!({ "index": 0 })).unwrap();
        assert_eq!(h.state().session.active_index(), Some(0));
        assert!(h.state().menu_bar().documents[0].active);
        assert!(h.state_mut().run(DOCUMENT, json!({ "index": 5 })).is_err());
    }

    /// Internal inspection and render queries stay registered for CLI/MCP callers, but do not
    /// clutter the user-facing Command Palette.
    #[test]
    fn palette_hides_internal_debug_commands_but_engine_keeps_them() {
        let mut session = deckcraft_engine::Session::with_new();
        let entries = palette_entries(&session);
        for id in ["file.render", "slide.inspect", "slide.actions", "document.inspect", "commands.list"] {
            assert!(entries.iter().all(|entry| entry.command().id != id), "{id} should be hidden from the palette");
            assert!(session.commands().iter().any(|row| row.id == id), "{id} must stay registered in the engine");
        }
        assert!(session.execute("file.render", &serde_json::json!({})).is_ok());
        assert!(session.execute("slide.inspect", &serde_json::json!({})).is_ok());
        assert!(session.execute("slide.actions", &serde_json::json!({})).is_ok());
    }
}
