//! The "How to use" panel (R-045): every field the GUI draws has its help in English, Spanish and French, no help
//! entry is orphaned, the registry matches the GUI source, the panel opens and closes with Escape (recorded), and
//! the quick guides' field reference is generated from the same data.
//!
//! Regenerate the guides' blocks after changing the help data:
//! `RAKVOR_BLESS_DOCS=1 cargo test -p rv-rsmf-gui --test help`.

use eframe::egui;
use rv_rsmf_gui::app::HashInvApp;
use rv_rsmf_gui::help::{self, Catalog};
use rv_rsmf_gui::help_fields::SCREENS;
use std::path::{Path, PathBuf};

const LANGS: &[&str] = &["en", "es", "fr"];
const CATALOG: Catalog = |l| rv_rsmf_core::i18n::catalog(l).root();

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn frame(app: &mut HashInvApp, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::Pos2 {
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 900.0),
        )),
        focused: true,
        events,
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw, |ui| app.draw(ui));
    // Nothing is rendered: drop the font textures on purpose.
    out.textures_delta.clear();
    let label = CATALOG(&app.state().ui_lang)["help"]["panel"]["open"]
        .as_str()
        .unwrap();
    out.shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == label => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .expect("top bar help button")
}

#[test]
fn help_data_is_complete_in_every_language_and_nothing_is_orphaned() {
    let problems = help::problems(CATALOG, SCREENS, LANGS);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    const EXTRA: &[help::Screen] = &[help::Screen {
        id: "other",
        fields: &[help::field("no_such_field", "start")],
    }];
    let p = help::problems(CATALOG, EXTRA, LANGS);
    assert!(
        p.iter()
            .any(|l| l.contains("no_such_field.meaning is missing"))
    );
    assert!(p.iter().any(|l| l.contains("help.main is orphaned")));
}

#[test]
fn registry_matches_the_gui_source() {
    let app = std::fs::read_to_string(root().join("src/gui/src/app.rs")).unwrap();
    let problems = help::source_problems(SCREENS, &[&app]);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    let bad = "x.field_tip(r, \"main\", \"nope\")";
    assert!(!help::source_problems(SCREENS, &[&app, bad]).is_empty());
}

#[test]
fn every_input_drawn_has_help_and_required_fields_are_marked() {
    let mut a = HashInvApp::with_inputs([PathBuf::from("a.bin")]);
    let ctx = egui::Context::default();
    frame(&mut a, &ctx, vec![]);
    let drawn = a.help().drawn();
    for (s, id) in &drawn {
        assert!(
            SCREENS
                .iter()
                .any(|x| x.id == s && x.fields.iter().any(|f| f.id == id)),
            "drawn but not registered: {s}.{id}"
        );
    }
    for must in [
        "input_path",
        "preview",
        "timezone",
        "date_order",
        "remove_input",
        "case_dir",
        "hashes",
        "out_dir",
        "sign_pass",
        "tsa_url",
        "start",
    ] {
        assert!(
            drawn.contains(&("main".to_string(), must.to_string())),
            "{must} not drawn: {drawn:?}"
        );
    }
    for lang in LANGS {
        let mut h = help::Help::new(CATALOG, SCREENS);
        h.set_lang(lang);
        let ui = &CATALOG(lang)["ui"];
        for id in ["evidence", "hashes", "out_dir"] {
            assert_eq!(
                h.field_label("main", id),
                format!("{}{}", ui[id].as_str().unwrap(), help::REQUIRED_MARK)
            );
        }
        assert_eq!(
            h.field_label("main", "examiner"),
            ui["examiner"].as_str().unwrap()
        );
    }
}

#[test]
fn the_panel_opens_and_escape_closes_it_recorded() {
    let mut a = HashInvApp::with_inputs([PathBuf::from("a.bin")]);
    let ctx = egui::Context::default();
    frame(&mut a, &ctx, vec![]);
    let pos = frame(&mut a, &ctx, vec![]);
    for pressed in [true, false] {
        frame(
            &mut a,
            &ctx,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
    assert_eq!(a.help().shown_screen(), "main");
    frame(&mut a, &ctx, vec![]);
    assert!(a.help().is_open());
    frame(
        &mut a,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }],
    );
    assert!(!a.help().is_open());
    let config = a.state().to_config().unwrap();
    let actions: Vec<_> = config
        .preamble
        .iter()
        .filter(|(name, _)| name.starts_with("ui_help_"))
        .map(|(name, details)| {
            assert_eq!(details["screen"], "main");
            assert!(details["at_utc"].is_string());
            name.as_str()
        })
        .collect();
    assert_eq!(actions, ["ui_help_opened", "ui_help_closed"]);
}

fn guide_path(lang: &str) -> PathBuf {
    match lang {
        "en" => root().join("docs/quick-guide.md"),
        l => root().join(format!("docs/quick-guide.{l}.md")),
    }
}

#[test]
fn quick_guides_field_reference_is_generated_from_the_help_data() {
    let bless = std::env::var_os("RAKVOR_BLESS_DOCS").is_some();
    for lang in LANGS {
        let p = guide_path(lang);
        // A Windows checkout may hold CRLF copies: compare the text, not the line endings.
        let doc = std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n");
        let block = help::markdown(CATALOG, SCREENS, lang);
        let want = help::replace_block(&doc, &block).unwrap_or_else(|| {
            panic!(
                "{}: no {} ... {} block",
                p.display(),
                help::BEGIN,
                help::END
            )
        });
        if bless {
            std::fs::write(&p, &want).unwrap();
        } else {
            assert!(
                doc == want,
                "{} is out of date: run RAKVOR_BLESS_DOCS=1 cargo test -p rv-rsmf-gui --test help",
                p.display()
            );
        }
    }
}

/// The panel's own controls are drawn in help.rs (not scanned by the docs test): the guides name them.
#[test]
fn quick_guides_name_the_help_button_and_close() {
    for lang in LANGS {
        let doc = std::fs::read_to_string(guide_path(lang)).unwrap();
        for k in ["open", "close", "guide_open"] {
            let label = CATALOG(lang)["help"]["panel"][k].as_str().unwrap();
            assert!(
                doc.contains(&format!("**{label}**")),
                "{lang} quick guide lacks **{label}**"
            );
        }
    }
}
