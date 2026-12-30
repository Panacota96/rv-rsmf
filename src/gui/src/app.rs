//! The window. Drawing only: rules live in `state.rs`, work lives in the core (on a worker thread).
//! Rakvor dark theme; interface language EN/ES/FR switchable at any time (texts from i18n "ui").

use crate::help::Help;
use crate::state::{COMMON_ZONES, GuiState, Phase};
use eframe::egui;
use rv_rsmf_core::analyzer::Severity;
use rv_rsmf_core::{
    Event, HashAlgo, RunConfig, RunSummary, TOOL_VERSION,
    model::SourceKind,
    sources::{CsvProfile, DateOrder},
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

// Rakvor palette
const NIGHT: egui::Color32 = egui::Color32::from_rgb(0x0D, 0x11, 0x17);
const NIGHT2: egui::Color32 = egui::Color32::from_rgb(0x1A, 0x1F, 0x26);
const BLUE: egui::Color32 = egui::Color32::from_rgb(0x2A, 0x5C, 0xFF);
const VIOLET: egui::Color32 = egui::Color32::from_rgb(0x6B, 0x00, 0xFF);
const CYAN: egui::Color32 = egui::Color32::from_rgb(0x00, 0xE5, 0xFF);
const MIST: egui::Color32 = egui::Color32::from_rgb(0xE6, 0xE6, 0xE6);
const AMBER: egui::Color32 = egui::Color32::from_rgb(0xFF, 0xB0, 0x40);
const RED: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x6B, 0x6B);
const GREEN: egui::Color32 = egui::Color32::from_rgb(0x4C, 0xD9, 0x7B);
const UI_LANGS: [(&str, &str); 3] = [("en", "English"), ("es", "Español"), ("fr", "Français")];

#[allow(clippy::large_enum_variant)] // events are small and short-lived; boxing adds nothing measurable
enum Msg {
    Event(Event),
    Done(Result<RunSummary, String>),
}

pub struct HashInvApp {
    state: GuiState,
    help: Help,
    rx: Option<Receiver<Msg>>,
    /// `RunFinished`, held back until the worker's result arrives: the window stays locked until then.
    final_event: Option<Event>,
    worker: Option<JoinHandle<()>>,
    cancel: Arc<AtomicBool>,
    closing: bool,
    run_error: bool,
    started: Option<Instant>,
    notice: Option<String>,
    /// The run just ended: bring its result or error into view once.
    reveal: bool,
    themed: bool,
    /// Case folder being typed; applied (and audited) when the field loses focus.
    case_entry: String,
    /// Chat-export text fields being typed; applied (and audited) when the field loses focus.
    tz_entry: String,
    custodian_entry: String,
    csv_map_entry: String,
    platform_entry: String,
}

/// Applies the Rakvor dark theme.
pub fn apply_theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = NIGHT;
    v.window_fill = NIGHT2;
    v.extreme_bg_color = NIGHT2; // text fields
    v.widgets.inactive.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(0x2B, 0x32, 0x40));
    v.widgets.noninteractive.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(0x2B, 0x32, 0x40));
    v.faint_bg_color = NIGHT2;
    v.override_text_color = Some(MIST);
    v.selection.bg_fill = BLUE;
    v.hyperlink_color = CYAN;
    v.widgets.inactive.bg_fill = NIGHT2;
    v.widgets.inactive.weak_bg_fill = NIGHT2;
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, CYAN);
    // A focused checkbox is drawn with the "active" fill: keep it dark, so that only a tick reads as "on".
    v.widgets.active.bg_fill = NIGHT2;
    v.widgets.active.bg_stroke = egui::Stroke::new(2.0, CYAN);
    ctx.set_visuals(v);
}

impl HashInvApp {
    pub fn new() -> Self {
        HashInvApp {
            state: GuiState::default(),
            help: Help::new(
                |lang| rv_rsmf_core::i18n::catalog(lang).root(),
                crate::help_fields::SCREENS,
            ),
            rx: None,
            final_event: None,
            worker: None,
            cancel: Arc::new(AtomicBool::new(false)),
            closing: false,
            run_error: false,
            started: None,
            notice: None,
            reveal: false,
            themed: false,
            case_entry: String::new(),
            tz_entry: String::new(),
            custodian_entry: String::new(),
            csv_map_entry: String::new(),
            platform_entry: String::new(),
        }
    }

    /// Starts with evidence already selected (paths given to the executable).
    pub fn with_inputs(paths: impl IntoIterator<Item = PathBuf>) -> Self {
        let mut app = Self::new();
        for p in paths {
            app.state.add_input(p);
        }
        // Files dropped on the .exe (or given on the command line) are previewed at once, so the examiner
        // sees how the dates are read before choosing anything.
        if !app.state.inputs.is_empty() {
            app.state.preview();
        }
        app
    }

    /// Starts from the executable's arguments: input paths plus `--case-dir DIR` (RV Hub).
    pub fn from_launch(args: crate::launch::LaunchArgs) -> Self {
        let mut app = Self::with_inputs(args.inputs);
        if let Some(dir) = args.case_dir {
            app.state.set_case_dir_from_launcher(&dir);
            app.case_entry = dir.display().to_string();
        }
        for n in &args.notes {
            app.state.note_launch_problem(n);
        }
        if !args.notes.is_empty() {
            app.notice = Some(args.notes.join("\n"));
        }
        app
    }

    /// Applies the case folder field. A notice about the previous case goes with it.
    fn change_case(&mut self) {
        let before = self.state.case_dir.clone();
        self.state.set_case_dir(&self.case_entry.clone());
        if self.state.case_dir != before {
            self.notice = None;
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        self.change_case();
        // Rule (state.rs): exports are previewed with the current settings; a usage problem stops here.
        if let Err(e) = self.state.check_exports() {
            self.notice = Some(e);
            self.reveal = true;
            self.state.start_refused();
            return;
        }
        let cfg: RunConfig = match self
            .state
            .missing_inputs()
            .and_then(|()| self.state.to_config())
        {
            Ok(c) => c,
            Err(e) => {
                self.notice = Some(e);
                self.reveal = true;
                self.state.start_refused();
                return;
            }
        };
        self.notice = None;
        self.state.start();
        self.cancel.store(false, Ordering::SeqCst);
        self.closing = false;
        self.run_error = false;
        self.reveal = false;
        self.final_event = None;
        self.started = Some(Instant::now());
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let cancel = self.cancel.clone();
        let repaint = ctx.clone();
        self.worker = Some(std::thread::spawn(move || {
            let tx2 = tx.clone();
            let r2 = repaint.clone();
            let mut sink = move |e: &Event| {
                let _ = tx2.send(Msg::Event(e.clone()));
                r2.request_repaint();
            };
            let result = rv_rsmf_core::run(&cfg, &mut sink, &cancel);
            let _ = tx.send(Msg::Done(result));
            repaint.request_repaint();
        }));
    }

    fn handle_close(&mut self, ctx: &egui::Context) {
        if self.rx.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.cancel.store(true, Ordering::SeqCst);
            self.closing = true;
            self.notice = Some(self.state.tr("closing"));
        }
        if !self.closing {
            return;
        }
        self.drain();
        if self.rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        self.closing = false;
        self.notice = None;
        if self.run_error || matches!(self.state.phase, Phase::Failed(_)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn drain(&mut self) {
        let Some(rx) = &self.rx else { return };
        let mut finished = false;
        loop {
            let m = match rx.try_recv() {
                Ok(m) => m,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    if let Some(e) = self.final_event.take() {
                        self.state.apply(&e);
                    }
                    if !finished {
                        self.state.fail(self.state.tr("worker_interrupted"));
                        finished = true;
                    }
                    break;
                }
            };
            if matches!(m, Msg::Done(_))
                && let Some(e) = self.final_event.take()
            {
                self.state.apply(&e);
            }
            match m {
                Msg::Event(e @ Event::RunFinished { .. }) => self.final_event = Some(e),
                Msg::Event(e) => {
                    self.run_error |= matches!(&e, Event::Error { path: None, .. });
                    if let Event::Timestamp { status, reason, .. } = &e
                        && status != "ok"
                    {
                        self.state
                            .warnings
                            .push(format!("timestamp: {}", reason.as_deref().unwrap_or("-")));
                    }
                    self.state.apply(&e)
                }
                Msg::Done(Ok(summary)) => {
                    self.state.finish(&summary);
                    finished = true;
                }
                Msg::Done(Err(e)) => {
                    self.state.fail(e);
                    finished = true;
                }
            }
        }
        if finished {
            self.reveal = true;
            self.rx = None;
            self.started = None;
            // Files can be dropped again: the refusal no longer applies.
            if self.notice.as_ref().is_some_and(|n| {
                ["en", "es", "fr"]
                    .iter()
                    .any(|l| *n == rv_rsmf_core::i18n::catalog(l).ui("drop_ignored_running"))
            }) {
                self.notice = None;
            }
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        self.brand_header(ui);
        self.update_banner(ui, rv_rsmf_core::update::gui_check());
    }

    /// The start-up release check (rv_rsmf_core::update): a line with the release page when a newer release is
    /// published; nothing while it runs, when it is turned off or when it could not be made.
    fn update_banner(&self, ui: &mut egui::Ui, check: Option<Option<rv_rsmf_core::update::Check>>) {
        use rv_rsmf_core::update;
        match check {
            Some(None) => ui
                .ctx()
                .request_repaint_after(std::time::Duration::from_millis(500)),
            Some(Some(c)) => {
                if let (Some(text), update::Check::Available { url, .. }) =
                    (update::banner(&c, "RV RSMF", &self.state.ui_lang), &c)
                {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(egui::Color32::from_rgb(0xF5, 0xB0, 0x41), text);
                        ui.label(self.help.field_label("main", "update_link"));
                        let r = ui.hyperlink_to(url.as_str(), url.as_str());
                        self.help.field_tip(r, "main", "update_link");
                    });
                }
            }
            None => {}
        }
    }

    fn brand_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(38.0, 38.0), egui::Sense::hover());
            ui.painter().rect(
                rect,
                8.0,
                NIGHT2,
                egui::Stroke::new(2.0, BLUE),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                rect.center() - egui::vec2(0.0, 3.0),
                egui::Align2::CENTER_CENTER,
                "RV",
                egui::FontId::proportional(16.0),
                MIST,
            );
            ui.painter().line_segment(
                [
                    rect.center() + egui::vec2(-8.0, 10.0),
                    rect.center() + egui::vec2(8.0, 10.0),
                ],
                egui::Stroke::new(2.0, CYAN),
            );
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("R A K V O R").strong().size(16.0));
                let desc = rv_rsmf_core::i18n::catalog(&self.state.ui_lang).brand()["descriptor"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                ui.label(egui::RichText::new(desc).color(CYAN).size(10.0));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.help.how_to_use(ui, "main");
                let current = UI_LANGS
                    .iter()
                    .find(|(k, _)| *k == self.state.ui_lang)
                    .map(|(_, v)| *v)
                    .unwrap_or("English");
                let mut chosen = None;
                let r = egui::ComboBox::from_id_salt("ui-lang")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for (k, v) in UI_LANGS {
                            if ui.selectable_label(self.state.ui_lang == k, v).clicked() {
                                chosen = Some(k);
                            }
                        }
                    });
                self.help.field_tip(r.response, "main", "ui_lang");
                if let Some(k) = chosen {
                    self.set_ui_lang(k);
                }
                ui.label(self.help.field_label("main", "ui_lang"));
                ui.weak(format!("v{}", TOOL_VERSION));
            });
        });
        ui.weak(self.state.tr("audit_note"));
        let (r, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 3.0), egui::Sense::hover());
        let third = r.width() / 3.0;
        for (i, c) in [BLUE, VIOLET, CYAN].iter().enumerate() {
            ui.painter().rect_filled(
                egui::Rect::from_min_size(
                    r.min + egui::vec2(third * i as f32, 0.0),
                    egui::vec2(third, 3.0),
                ),
                0.0,
                *c,
            );
        }
    }

    fn section_title(ui: &mut egui::Ui, text: String) -> egui::Response {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(text).color(CYAN).strong().size(15.0))
    }

    fn evidence_section(&mut self, ui: &mut egui::Ui, enabled: bool) {
        let heading = Self::section_title(ui, self.help.field_label("main", "evidence"));
        self.help.field_tip(heading, "main", "evidence");
        ui.label(self.state.tr("evidence_help"));
        ui.add_enabled_ui(enabled, |ui| {
            // Wrapped: a row wider than a small window would push every text below it out of view.
            ui.horizontal_wrapped(|ui| {
                #[cfg(windows)]
                {
                    let r = ui.button(self.state.tr("add_files"));
                    if self.help.field_tip(r, "main", "add_files").clicked()
                        && let Some(files) = rfd::FileDialog::new().pick_files()
                    {
                        for f in files {
                            self.state.add_input(f);
                        }
                    }
                    let r = ui.button(self.state.tr("add_folder"));
                    if self.help.field_tip(r, "main", "add_folder").clicked()
                        && let Some(d) = rfd::FileDialog::new().pick_folder()
                    {
                        self.state.add_input(d);
                    }
                }
                let hint = self.help.field_label("main", "input_path");
                let entry = ui.add(
                    egui::TextEdit::singleline(&mut self.state.path_entry)
                        .hint_text(hint)
                        .desired_width(320.0),
                );
                let entry = self.help.field_tip(entry, "main", "input_path");
                let enter = entry.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let r = ui.button(self.state.tr("add_path"));
                if self.help.field_tip(r, "main", "add_path").clicked() || enter {
                    self.state.add_typed_path();
                }
            });
            let dropped: Vec<PathBuf> = ui.ctx().input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .map(|f| f.path().to_path_buf())
                    .filter(|p| !p.as_os_str().is_empty())
                    .collect()
            });
            for p in dropped {
                if !self.state.add_input(p) && !self.closing {
                    self.notice = Some(self.state.tr("drop_ignored_running"));
                    break;
                }
            }
            let mut remove = None;
            egui::ScrollArea::vertical()
                .max_height(100.0)
                .id_salt("inputs")
                .show(ui, |ui| {
                    if self.state.inputs.is_empty() {
                        ui.weak(self.state.tr("no_evidence"));
                    }
                    for (i, p) in self.state.inputs.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let r = ui.small_button("x");
                            if self.help.field_tip(r, "main", "remove_input").clicked() {
                                remove = Some(i);
                            }
                            ui.monospace(p.display().to_string());
                        });
                    }
                });
            if let Some(i) = remove {
                self.state.remove_input(i);
            }
            let mut rec = self.state.recursive;
            let r = ui.checkbox(&mut rec, self.state.tr("subfolders"));
            if self.help.field_tip(r, "main", "subfolders").changed() {
                self.state.set_recursive(rec);
            }
            ui.horizontal(|ui| {
                ui.label(self.help.field_label("main", "case_dir"));
                let hint = self.state.tr("case_dir_hint");
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.case_entry)
                        .hint_text(hint)
                        .desired_width(320.0),
                );
                let r = self.help.field_tip(r, "main", "case_dir");
                if r.lost_focus() {
                    self.change_case();
                }
                #[cfg(windows)]
                {
                    let r = ui.button(self.state.tr("browse"));
                    if self.help.field_tip(r, "main", "browse_case").clicked()
                        && let Some(d) = rfd::FileDialog::new().pick_folder()
                    {
                        self.case_entry = d.display().to_string();
                        self.change_case();
                    }
                }
            });
            if self.state.out_locked() {
                ui.horizontal_wrapped(|ui| {
                    let mut on = self.state.intake_hashinv;
                    let r = ui.checkbox(&mut on, self.state.tr("intake_hashinv"));
                    if self.help.field_tip(r, "main", "intake_hashinv").changed() {
                        self.state.set_intake_hashinv(on);
                    }
                    match &self.state.hashinv {
                        Some(Ok(t)) if self.state.intake_hashinv => {
                            ui.colored_label(GREEN, format!("rv-hashinv {}", t.version))
                                .on_hover_text(format!(
                                    "{}\nSHA-256 {}",
                                    t.path.display(),
                                    t.sha256
                                ));
                        }
                        Some(Err(e)) if self.state.intake_hashinv => {
                            ui.colored_label(RED, self.state.tr("intake_not_found"))
                                .on_hover_text(e.as_str());
                        }
                        _ => {
                            ui.weak(self.state.tr("intake_hint"));
                        }
                    }
                });
            }
            self.chat_export_block(ui);
        });
        self.preview_panel(ui);
    }

    /// Draws `add` with an amber frame when `on` (a setting the preview says must be given).
    fn highlighted<R>(ui: &mut egui::Ui, on: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        if !on {
            return add(ui);
        }
        ui.scope(|ui| {
            let w = &mut ui.visuals_mut().widgets;
            for s in [&mut w.inactive, &mut w.hovered, &mut w.active] {
                s.bg_stroke = egui::Stroke::new(2.0, AMBER);
            }
            add(ui)
        })
        .inner
    }

    fn chat_export_block(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(self.state.tr("chat_export")).strong());
        let csv = self.state.show_csv_options();
        egui::Grid::new("chat-grid")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                // Source
                ui.label(self.help.field_label("main", "source"));
                let mut chosen = None;
                let r = egui::ComboBox::from_id_salt("source")
                    .selected_text(self.state.source_label(self.state.source))
                    .width(240.0)
                    .show_ui(ui, |ui| {
                        let opts =
                            std::iter::once(None).chain(SourceKind::ALL.into_iter().map(Some));
                        for k in opts {
                            if ui
                                .selectable_label(
                                    self.state.source == k,
                                    self.state.source_label(k),
                                )
                                .clicked()
                            {
                                chosen = Some(k);
                            }
                        }
                    });
                self.help.field_tip(r.response, "main", "source");
                if let Some(k) = chosen {
                    self.state.set_source(k);
                }
                ui.end_row();

                // Time zone: free text + common zones
                ui.label(self.help.field_label("main", "timezone"));
                ui.horizontal(|ui| {
                    let missing = self.state.timezone_missing();
                    let hint = self.state.tr("timezone_hint");
                    let r = Self::highlighted(ui, missing, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.tz_entry)
                                .hint_text(hint)
                                .desired_width(200.0),
                        )
                    });
                    let r = self.help.field_tip(r, "main", "timezone");
                    if r.lost_focus() {
                        match self.state.timezone_entered(&self.tz_entry) {
                            Ok(true) => self.notice = None,
                            Ok(false) => {}
                            Err(e) => self.notice = Some(e),
                        }
                    }
                    let mut pick = None;
                    let r = egui::ComboBox::from_id_salt("tz-common")
                        .selected_text(self.help.field_label("main", "timezone_common"))
                        .show_ui(ui, |ui| {
                            for z in COMMON_ZONES {
                                if ui.selectable_label(self.state.timezone == z, z).clicked() {
                                    pick = Some(z);
                                }
                            }
                        });
                    self.help.field_tip(r.response, "main", "timezone_common");
                    if let Some(z) = pick {
                        self.tz_entry = z.to_string();
                        self.notice = self.state.set_timezone(z).err();
                    }
                    if let Some(e) = &self.state.timezone_error {
                        ui.colored_label(RED, self.state.tr("timezone_invalid"))
                            .on_hover_text(e.as_str());
                    } else if missing {
                        ui.colored_label(AMBER, self.state.tr("required"));
                    }
                });
                ui.end_row();

                // Date order
                ui.label(self.help.field_label("main", "date_order"));
                ui.horizontal(|ui| {
                    let missing = self.state.date_order_missing();
                    let mut chosen = None;
                    Self::highlighted(ui, missing, |ui| {
                        let r = egui::ComboBox::from_id_salt("date-order")
                            .selected_text(self.state.date_order_label(self.state.date_order))
                            .width(240.0)
                            .show_ui(ui, |ui| {
                                let opts = [
                                    None,
                                    Some(DateOrder::Dmy),
                                    Some(DateOrder::Mdy),
                                    Some(DateOrder::Ymd),
                                ];
                                for d in opts {
                                    if ui
                                        .selectable_label(
                                            self.state.date_order == d,
                                            self.state.date_order_label(d),
                                        )
                                        .clicked()
                                    {
                                        chosen = Some(d);
                                    }
                                }
                            });
                        self.help.field_tip(r.response, "main", "date_order");
                    });
                    if let Some(d) = chosen {
                        self.state.set_date_order(d);
                    }
                    if missing {
                        ui.colored_label(AMBER, self.state.tr("required"));
                    }
                });
                ui.end_row();

                // Custodian: free text + participants found by the preview
                ui.label(self.help.field_label("main", "custodian"));
                ui.horizontal(|ui| {
                    let hint = self.state.tr("custodian_hint");
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.custodian_entry)
                            .hint_text(hint)
                            .desired_width(200.0),
                    );
                    let r = self.help.field_tip(r, "main", "custodian");
                    if r.lost_focus() {
                        let v = self.custodian_entry.clone();
                        self.state.set_custodian(&v);
                    }
                    if !self.state.known_participants.is_empty() {
                        let mut pick = None;
                        let r = egui::ComboBox::from_id_salt("custodian-found")
                            .selected_text(self.help.field_label("main", "custodian_found"))
                            .show_ui(ui, |ui| {
                                for p in &self.state.known_participants {
                                    if ui.selectable_label(self.state.custodian == *p, p).clicked()
                                    {
                                        pick = Some(p.clone());
                                    }
                                }
                            });
                        self.help.field_tip(r.response, "main", "custodian_found");
                        if let Some(p) = pick {
                            self.custodian_entry = p.clone();
                            self.state.set_custodian(&p);
                        }
                    }
                });
                ui.end_row();

                if csv {
                    ui.label(self.help.field_label("main", "csv_profile"));
                    let mut chosen = None;
                    let r = egui::ComboBox::from_id_salt("csv-profile")
                        .selected_text(self.state.csv_profile_label(self.state.csv_profile))
                        .width(240.0)
                        .show_ui(ui, |ui| {
                            for p in [
                                CsvProfile::Generic,
                                CsvProfile::XryDraft,
                                CsvProfile::CellebriteDraft,
                            ] {
                                if ui
                                    .selectable_label(
                                        self.state.csv_profile == p,
                                        self.state.csv_profile_label(p),
                                    )
                                    .clicked()
                                {
                                    chosen = Some(p);
                                }
                            }
                        });
                    self.help.field_tip(r.response, "main", "csv_profile");
                    if let Some(p) = chosen {
                        self.state.set_csv_profile(p);
                    }
                    ui.end_row();
                    ui.label(self.help.field_label("main", "csv_map"));
                    ui.horizontal(|ui| {
                        let hint = self.state.tr("csv_map_hint");
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut self.csv_map_entry)
                                .hint_text(hint)
                                .desired_width(280.0),
                        );
                        let r = self.help.field_tip(r, "main", "csv_map");
                        if r.lost_focus() {
                            let v = self.csv_map_entry.clone();
                            self.state.set_csv_map(&v);
                        }
                        #[cfg(windows)]
                        {
                            let r = ui.button(self.state.tr("browse"));
                            if self.help.field_tip(r, "main", "browse_csv_map").clicked()
                                && let Some(f) = rfd::FileDialog::new()
                                    .add_filter("TOML", &["toml"])
                                    .pick_file()
                            {
                                self.csv_map_entry = f.display().to_string();
                                let v = self.csv_map_entry.clone();
                                self.state.set_csv_map(&v);
                            }
                        }
                    });
                    ui.end_row();
                }

                ui.label(self.help.field_label("main", "platform"));
                let hint = self.state.tr("platform_hint");
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.platform_entry)
                        .hint_text(hint)
                        .desired_width(280.0),
                );
                let r = self.help.field_tip(r, "main", "platform");
                if r.lost_focus() {
                    let v = self.platform_entry.clone();
                    self.state.set_platform_name(&v);
                }
                ui.end_row();
            });
        let r = ui.add_enabled(
            !self.state.inputs.is_empty(),
            egui::Button::new(self.state.tr("preview")),
        );
        if self
            .help
            .field_tip(r, "main", "preview")
            .on_hover_text(self.state.tr("preview_tip"))
            .clicked()
        {
            self.state.preview();
        }
    }

    fn preview_panel(&mut self, ui: &mut egui::Ui) {
        let Some(p) = self.state.preview.clone() else {
            return;
        };
        let r = egui::CollapsingHeader::new(format!(
            "{} ({} {})",
            self.help.field_label("main", "preview_panel"),
            p.exports.len(),
            self.state.tr("exports")
        ))
        .id_salt("preview-panel")
        .default_open(true)
        .show(ui, |ui| {
            if let Some(e) = &p.input_error {
                ui.colored_label(
                    AMBER,
                    format!("{}: {e}", self.state.tr("preview_input_error")),
                );
            }
            if p.skipped > 0 {
                ui.colored_label(
                    AMBER,
                    self.state
                        .tr("preview_entries_skipped")
                        .replace("{count}", &p.skipped.to_string()),
                );
            }
            if let Some(u) = &p.usage {
                ui.colored_label(AMBER, self.state.usage_help().unwrap_or_default());
                ui.weak(u.path.display().to_string());
                if !self.state.date_order_evidence.is_empty()
                    && matches!(
                        u.error,
                        rv_rsmf_core::sources::ParseError::NeedsDateOrder { .. }
                    )
                {
                    ui.label(self.state.tr("needs_date_order_evidence"));
                    for l in &self.state.date_order_evidence {
                        ui.monospace(l);
                    }
                }
            } else if p.exports.is_empty() && p.input_error.is_none() {
                ui.colored_label(AMBER, self.state.tr("preview_none"));
            }
            for (i, e) in p.exports.iter().enumerate() {
                ui.separator();
                ui.label(
                    egui::RichText::new(format!("{}  [{}]", e.path, e.source.name())).strong(),
                );
                if let Some(err) = &e.error {
                    ui.colored_label(AMBER, self.state.tr("preview_failed"));
                    ui.weak(err.as_str());
                    continue;
                }
                ui.label(format!(
                    "{} {} \u{00B7} {} {} \u{00B7} {} {}",
                    e.conversations,
                    self.state.tr("conversations"),
                    e.participants.len(),
                    self.state.tr("participants"),
                    e.events,
                    self.state.tr("events"),
                ));
                for (k, v) in &e.facts {
                    ui.weak(format!("{k}: {v}"));
                }
                egui::ScrollArea::both()
                    .max_height(180.0)
                    .id_salt(("preview-rows", i))
                    .show(ui, |ui| {
                        egui::Grid::new(("preview-grid", i))
                            .striped(true)
                            .num_columns(4)
                            .spacing([12.0, 2.0])
                            .show(ui, |ui| {
                                for h in ["col_written", "col_utc", "col_from", "col_text"] {
                                    ui.label(egui::RichText::new(self.state.tr(h)).color(CYAN));
                                }
                                ui.end_row();
                                for r in &e.first {
                                    ui.monospace(&r.source_time);
                                    ui.monospace(&r.utc);
                                    ui.label(&r.sender);
                                    ui.label(&r.body);
                                    ui.end_row();
                                }
                            });
                    });
            }
        });
        self.help
            .field_tip(r.header_response, "main", "preview_panel");
    }

    fn hashing_section(&mut self, ui: &mut egui::Ui, enabled: bool) {
        let heading = Self::section_title(ui, self.help.field_label("main", "hashes"));
        self.help.field_tip(heading, "main", "hashes");
        ui.add_enabled_ui(enabled, |ui| {
            ui.horizontal_wrapped(|ui| {
                for a in HashAlgo::ALL {
                    let mut on = self.state.selected.contains(&a);
                    let tip = if self.state.can_toggle(a) {
                        String::new()
                    } else if on {
                        self.state.tr("hash_tip_one")
                    } else {
                        self.state.tr("hash_tip_two")
                    };
                    let r = ui.add_enabled(
                        self.state.can_toggle(a),
                        egui::Checkbox::new(&mut on, a.name()),
                    );
                    let r = match a {
                        HashAlgo::Md5 => self.help.field_tip(r, "main", "md5"),
                        HashAlgo::Sha1 => self.help.field_tip(r, "main", "sha1"),
                        HashAlgo::Sha256 => self.help.field_tip(r, "main", "sha256"),
                        HashAlgo::Sha512 => self.help.field_tip(r, "main", "sha512"),
                        HashAlgo::Sha3_256 => self.help.field_tip(r, "main", "sha3_256"),
                        HashAlgo::Blake3 => self.help.field_tip(r, "main", "blake3"),
                    };
                    let r = if tip.is_empty() {
                        r
                    } else {
                        r.on_disabled_hover_text(tip)
                    };
                    if r.changed()
                        && let Err(e) = self.state.toggle_algo(a)
                    {
                        self.notice = Some(e);
                    }
                }
            });
        });
    }

    fn report_section(&mut self, ui: &mut egui::Ui, enabled: bool) {
        Self::section_title(ui, self.state.tr("reports"));
        let tr = |k: &str| self.state.tr(k);
        let (l_lang, l_out, l_exam, l_case, l_hint, l_all) = (
            self.help.field_label("main", "report_lang"),
            self.help.field_label("main", "out_dir"),
            self.help.field_label("main", "examiner"),
            self.help.field_label("main", "case_id"),
            tr("case_hint"),
            tr("lang_all"),
        );
        let l_locked = tr("out_from_case");
        ui.add_enabled_ui(enabled, |ui| {
            egui::Grid::new("report-grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label(l_lang);
                    let choices = [
                        ("en", "English".to_string()),
                        ("es", "Español".to_string()),
                        ("fr", "Français".to_string()),
                        ("all", l_all),
                    ];
                    let current = choices
                        .iter()
                        .find(|(k, _)| *k == self.state.lang)
                        .map(|(_, v)| v.clone())
                        .unwrap_or_default();
                    let mut chosen = None;
                    let r = egui::ComboBox::from_id_salt("lang")
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            for (k, v) in &choices {
                                if ui.selectable_label(self.state.lang == *k, v).clicked() {
                                    chosen = Some(*k);
                                }
                            }
                        });
                    self.help.field_tip(r.response, "main", "report_lang");
                    if let Some(k) = chosen {
                        self.state.set_lang(k);
                    }
                    ui.end_row();
                    ui.label(l_out);
                    ui.horizontal(|ui| {
                        if self.state.out_locked() {
                            // Rule (state.rs): the case folder decides where the run is written.
                            let mut shown = self.state.out_dir_display();
                            let r = ui.add_enabled(
                                false,
                                egui::TextEdit::singleline(&mut shown).desired_width(300.0),
                            );
                            self.help
                                .field_tip(r, "main", "out_dir")
                                .on_disabled_hover_text(&l_locked);
                        } else {
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut self.state.out_dir)
                                    .desired_width(300.0),
                            );
                            self.help.field_tip(r, "main", "out_dir");
                            #[cfg(windows)]
                            {
                                let r = ui.button(self.state.tr("browse"));
                                if self.help.field_tip(r, "main", "browse_out").clicked()
                                    && let Some(d) = rfd::FileDialog::new().pick_folder()
                                {
                                    self.state.out_dir = d.display().to_string();
                                }
                            }
                        }
                    });
                    ui.end_row();
                    ui.label(l_exam);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.state.actor).desired_width(300.0),
                    );
                    self.help.field_tip(r, "main", "examiner");
                    ui.end_row();
                    ui.label(l_case);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.state.case_id)
                            .hint_text(l_hint)
                            .desired_width(300.0),
                    );
                    self.help.field_tip(r, "main", "case_id");
                    ui.end_row();
                });
        });
    }

    fn trust_section(&mut self, ui: &mut egui::Ui, enabled: bool) {
        Self::section_title(ui, self.state.tr("trust"));
        let tr = |k: &str| self.state.tr(k);
        let (l_tsa, l_tsa_request) = (tr("tsa"), tr("tsa_request"));
        let (l_jur, l_co, l_fr, l_cert, l_pass) = (
            self.help.field_label("main", "jurisdiction"),
            tr("jur_co"),
            tr("jur_fr"),
            self.help.field_label("main", "sign_cert"),
            self.help.field_label("main", "sign_pass"),
        );
        ui.add_enabled_ui(enabled, |ui| {
            egui::Grid::new("trust-grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label(l_jur);
                    let current = if self.state.jurisdiction == "fr" {
                        l_fr.clone()
                    } else {
                        l_co.clone()
                    };
                    let mut chosen = None;
                    let r = egui::ComboBox::from_id_salt("jur")
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(self.state.jurisdiction == "co", &l_co)
                                .clicked()
                            {
                                chosen = Some("co");
                            }
                            if ui
                                .selectable_label(self.state.jurisdiction == "fr", &l_fr)
                                .clicked()
                            {
                                chosen = Some("fr");
                            }
                        });
                    self.help.field_tip(r.response, "main", "jurisdiction");
                    if let Some(j) = chosen {
                        self.state.set_jurisdiction(j);
                    }
                    ui.end_row();
                    let mut on = self.state.timestamp;
                    let mut url = self.state.tsa_url.clone();
                    ui.label(l_tsa);
                    let c = ui.checkbox(&mut on, l_tsa_request);
                    let c = self.help.field_tip(c, "main", "tsa");
                    ui.end_row();
                    ui.label(self.help.field_label("main", "tsa_url"));
                    ui.horizontal(|ui| {
                        let t = ui.add_enabled(
                            on,
                            egui::TextEdit::singleline(&mut url)
                                .hint_text(self.help.field_label("main", "tsa_url"))
                                .desired_width(280.0),
                        );
                        let t = self.help.field_tip(t, "main", "tsa_url");
                        if c.changed() || t.lost_focus() {
                            self.state.set_timestamp(on, &url);
                        } else {
                            self.state.tsa_url = url;
                        }
                    });
                    ui.end_row();
                    ui.label(l_cert);
                    ui.horizontal(|ui| {
                        let mut path = self.state.sign_cert.clone();
                        let r = ui.add(egui::TextEdit::singleline(&mut path).desired_width(280.0));
                        let r = self.help.field_tip(r, "main", "sign_cert");
                        if r.lost_focus() || r.changed() {
                            self.state.set_sign_cert(&path);
                        }
                        #[cfg(windows)]
                        {
                            let r = ui.button(self.state.tr("browse"));
                            if self.help.field_tip(r, "main", "browse_sign_cert").clicked()
                                && let Some(f) = rfd::FileDialog::new()
                                    .add_filter("PKCS#12", &["p12", "pfx"])
                                    .pick_file()
                            {
                                self.state.set_sign_cert(&f.display().to_string());
                            }
                        }
                    });
                    ui.end_row();
                    ui.label(l_pass);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.state.sign_password)
                            .password(true)
                            .desired_width(280.0),
                    );
                    self.help.field_tip(r, "main", "sign_pass");
                    ui.end_row();
                });
        });
    }

    /// Opens the report of the intake, when it wrote one.
    fn intake_report(&mut self, ui: &mut egui::Ui) {
        let Some(dir) = self.state.intake_report_dir.clone() else {
            return;
        };
        let r = ui.button(self.state.tr("open_hash_report"));
        if self.help.field_tip(r, "main", "open_hash_report").clicked() {
            let lang = self.state.shown_report_lang();
            let stats = Path::new(&dir).join(format!("statistics.{lang}.html"));
            open_path(&if stats.is_file() {
                stats
            } else {
                PathBuf::from(dir)
            });
        }
    }

    fn run_section(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if self.state.is_running() {
                let r = ui.button(self.state.tr("cancel"));
                if self.help.field_tip(r, "main", "cancel").clicked() && !self.closing {
                    self.cancel.store(true, Ordering::SeqCst);
                    self.notice = Some(self.state.tr("cancelling"));
                }
            } else {
                let start = egui::Button::new(
                    egui::RichText::new(self.state.tr("start"))
                        .strong()
                        .color(egui::Color32::WHITE),
                )
                .fill(BLUE);
                let r = ui.add_enabled(self.state.can_start(), start);
                if self.help.field_tip(r, "main", "start").clicked() {
                    let ctx = ui.ctx().clone();
                    self.start(&ctx);
                }
            }
            if self.notice.is_none()
                && let Some(hint) = self.state.start_hint()
            {
                ui.weak(hint);
            }
        });
        // A refusal comes first: it must not scroll out of view above an older result.
        let result_top = ui.cursor().min;
        if let Some(n) = &self.notice {
            ui.colored_label(AMBER, n);
        }
        if self.state.result_is_outdated() {
            ui.colored_label(AMBER, self.state.tr("result_outdated"));
        }
        ui.add_space(6.0);
        ui.add(
            egui::ProgressBar::new(self.state.fraction())
                .text(self.state.progress_text())
                .fill(BLUE)
                .animate(self.state.is_running()),
        );
        let live = self.started.map(|s| s.elapsed().as_millis() as u64);
        ui.label(self.state.timing_text(live));
        if let Some((done, total)) = self.state.intake_progress {
            ui.weak(format!(
                "{}: {done}/{total} {}",
                self.state.tr("intake_progress"),
                self.state.tr("files")
            ));
        }
        if let Some(t) = self.state.conversion_text() {
            ui.weak(t);
        }
        if !self.state.current_item.is_empty() {
            ui.weak(format!(
                "{}: {}",
                self.state.tr("now"),
                self.state.current_item
            ));
        }
        // Whatever becomes of the run after it: the next intake would not report the same findings again.
        if let Some(intake) = self.state.intake_text() {
            ui.colored_label(AMBER, intake);
        }
        match &self.state.phase {
            Phase::Failed(e) => {
                ui.colored_label(RED, format!("{}: {}", self.state.tr("failed"), e));
            }
            Phase::Finished | Phase::Cancelled => {
                if let Some(o) = self.state.outcome.clone() {
                    ui.separator();
                    let title = if self.state.phase == Phase::Cancelled {
                        self.state.tr("cancelled")
                    } else {
                        self.state.tr("done")
                    };
                    ui.label(egui::RichText::new(title).color(CYAN).strong());
                    ui.label(format!(
                        "{} {} \u{00B7} {} {} \u{00B7} {}: {}",
                        o.items,
                        self.state.tr("files"),
                        o.errors,
                        self.state.tr("errors"),
                        self.state.tr("findings"),
                        self.state.severity_text(&o)
                    ));
                    for (severity, line, path) in self.state.notable_lines() {
                        let color = if severity == Severity::High {
                            RED
                        } else {
                            AMBER
                        };
                        ui.colored_label(color, line).on_hover_text(path);
                    }
                    if let Some(hidden) = self.state.hidden_text() {
                        ui.colored_label(AMBER, hidden);
                    }
                    ui.label(format!(
                        "{}: {}",
                        self.state.tr("tsa"),
                        self.state.tr(match self.state.run_timestamp.as_str() {
                            "ok" => "ts_ok",
                            "off" => "ts_off",
                            _ => "ts_pending",
                        })
                    ));
                    ui.label(format!(
                        "{}: {}",
                        self.state.tr("log_folder"),
                        absolute(&o.log_dir)
                    ));
                    let c = &o.conversion;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!(
                            "{} {} \u{00B7} {} {} \u{00B7} {} {} \u{00B7} {} {}",
                            c.exports,
                            self.state.tr("exports"),
                            c.conversations,
                            self.state.tr("conversations"),
                            c.events,
                            self.state.tr("events"),
                            c.files,
                            self.state.tr("rsmf_files"),
                        ));
                        if c.files_invalid > 0 {
                            ui.colored_label(
                                RED,
                                format!("({} {})", c.files_invalid, self.state.tr("invalid")),
                            );
                        }
                        if c.exports_failed > 0 {
                            ui.colored_label(
                                RED,
                                format!(
                                    "({} {})",
                                    c.exports_failed,
                                    self.state.tr("exports_failed")
                                ),
                            );
                        }
                    });
                    let lines = self.state.evidence_lines();
                    if !lines.is_empty() {
                        let r = egui::CollapsingHeader::new(format!(
                            "{} ({})",
                            self.help.field_label("main", "evidence_ids"),
                            lines.len()
                        ))
                        .default_open(true)
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .max_height(120.0)
                                .id_salt("evidence-ids")
                                .show(ui, |ui| {
                                    for l in &lines {
                                        ui.monospace(l);
                                    }
                                });
                        });
                        self.help
                            .field_tip(r.header_response, "main", "evidence_ids");
                    }
                    ui.horizontal(|ui| {
                        let r = ui.button(self.state.tr("open_report"));
                        if self.help.field_tip(r, "main", "open_report").clicked() {
                            open_path(&o.report);
                        }
                        let r = ui.button(self.state.tr("open_logs"));
                        if self.help.field_tip(r, "main", "open_logs").clicked() {
                            open_path(&o.log_dir);
                        }
                        if let Some(dir) = &o.rsmf_dir
                            && {
                                let r = ui.button(self.state.tr("open_rsmf"));
                                self.help.field_tip(r, "main", "open_rsmf").clicked()
                            }
                        {
                            open_path(dir);
                        }
                        self.intake_report(ui);
                    });
                }
            }
            _ => {}
        }
        if matches!(self.state.phase, Phase::Failed(_)) {
            self.intake_report(ui);
        }
        if !self.state.warnings.is_empty() {
            let r = egui::CollapsingHeader::new(format!(
                "{} ({})",
                self.help.field_label("main", "warnings"),
                self.state.warnings.len()
            ))
            .default_open(true)
            .show(ui, |ui| {
                for w in &self.state.warnings {
                    ui.label(w);
                }
            });
            self.help.field_tip(r.header_response, "main", "warnings");
        }
        if self.reveal && !self.state.is_running() {
            // The start of the result, not its end: a long list of findings must not push the title out.
            let r = egui::Rect::from_min_max(result_top, ui.cursor().min);
            ui.scroll_to_rect(r, Some(egui::Align::Min));
            self.reveal = false;
            ui.ctx().request_repaint();
        }
    }
}

fn absolute(p: &Path) -> String {
    std::path::absolute(p)
        .unwrap_or_else(|_| p.to_path_buf())
        .display()
        .to_string()
}

impl Default for HashInvApp {
    fn default() -> Self {
        Self::new()
    }
}

fn open_path(p: &Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(p).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(p).spawn();
}

impl HashInvApp {
    /// Use the same language selection for interactive and headless frames.
    pub fn set_ui_lang(&mut self, lang: &str) {
        self.state.set_ui_lang(lang);
        self.help.set_lang(&self.state.ui_lang);
    }

    pub fn state(&self) -> &GuiState {
        &self.state
    }

    pub fn help(&self) -> &Help {
        &self.help
    }

    pub fn help_mut(&mut self) -> &mut Help {
        &mut self.help
    }

    /// Draws one frame, including when driven by a headless egui context.
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        if !self.themed {
            apply_theme(ui.ctx());
            self.themed = true;
        }
        self.help.set_lang(&self.state.ui_lang);
        // While closing, only logic consumes the result and decides whether to close.
        if !self.closing {
            self.drain();
        }
        if self.state.clear_stale_run() {
            self.notice = None;
        }
        if self.rx.is_some() {
            // Keep polling through RunFinished until Done or disconnect.
            // Keep the elapsed timer moving even when no event arrives (large files).
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.header(ui);
                let enabled = !self.state.is_running();
                self.evidence_section(ui, enabled);
                self.hashing_section(ui, enabled);
                self.report_section(ui, enabled);
                self.trust_section(ui, enabled);
                self.run_section(ui);
            });
        });
        self.help.show(ui.ctx());
        for (action, details) in self.help.take_events() {
            self.state.note_help(&action, details);
        }
    }
}

impl eframe::App for HashInvApp {
    // Unlike ui, logic also runs while the window is minimized.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_close(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    fn on_exit(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launch::parse_launch_args;

    #[test]
    fn the_window_stays_locked_until_the_result_arrives() {
        for delivered in [true, false] {
            let mut app = HashInvApp::new();
            app.state.phase = crate::state::Phase::Running;
            let (tx, rx) = channel();
            app.rx = Some(rx);
            tx.send(Msg::Event(Event::RunFinished {
                items: 4,
                bytes: 400,
                errors: 0,
                elapsed_ms: 8000,
                high: 0,
                medium: 0,
                low: 0,
                info: 0,
                report_dir: "out/reports/R".into(),
                log_dir: "out/logs/R".into(),
                cancelled: false,
            }))
            .unwrap();
            app.drain();
            assert!(app.state.is_running() && !app.state.can_start() && app.rx.is_some());
            if delivered {
                tx.send(Msg::Done(Ok(RunSummary::default()))).unwrap();
            }
            drop(tx);
            app.drain();
            assert!(!app.state.is_running() && app.rx.is_none());
            assert_eq!(
                matches!(app.state.phase, crate::state::Phase::Failed(_)),
                !delivered
            );
        }
    }

    #[test]
    fn silent_disconnect_drains_then_fails() {
        let mut app = HashInvApp::new();
        app.state.start();
        app.started = Some(Instant::now());
        let (tx, rx) = channel();
        app.rx = Some(rx);
        app.drain();
        assert!(app.state.is_running());
        tx.send(Msg::Event(Event::ItemStarted {
            index: 1,
            path: "queued".into(),
            size: 1,
        }))
        .unwrap();
        drop(tx);
        app.drain();
        assert_eq!(app.state.current_item, "queued");
        let message = app.state.tr("worker_interrupted");
        assert_ne!(message, "worker_interrupted");
        assert!(matches!(&app.state.phase, Phase::Failed(m) if *m == message));
        assert!(app.rx.is_none() && app.started.is_none());
    }

    #[test]
    fn done_before_disconnect_keeps_results() {
        let mut app = HashInvApp::new();
        app.state.start();
        let (tx, rx) = channel();
        app.rx = Some(rx);
        tx.send(Msg::Event(Event::InputEntriesSkipped {
            count: 5,
            examples: vec!["one".into(), "two".into(), "three".into()],
        }))
        .unwrap();
        tx.send(Msg::Done(Ok(RunSummary {
            run_id: "completed".into(),
            ..Default::default()
        })))
        .unwrap();
        drop(tx);
        app.drain();
        assert!(app.rx.is_none());
        assert!(!matches!(app.state.phase, Phase::Failed(_)));
        assert_eq!(app.state.warnings.len(), 1);
    }

    #[test]
    fn regression_window_drop_idle_and_running() {
        #[derive(Debug)]
        struct DropFile(PathBuf);
        impl egui::DroppedFile for DropFile {
            fn path(&self) -> &std::path::Path {
                &self.0
            }

            fn bytes(&self) -> Result<Vec<u8>, String> {
                unreachable!("evidence drops use only the path")
            }
        }

        for lang in ["en", "es", "fr"] {
            let mut app = HashInvApp::new();
            app.state.ui_lang = lang.into();
            let ctx = egui::Context::default();
            let drop_file = |app: &mut HashInvApp, path: &str| {
                let raw = egui::RawInput {
                    dropped_files: vec![std::sync::Arc::new(DropFile(path.into()))],
                    ..Default::default()
                };
                let mut out = ctx.run_ui(raw, |ui| app.draw(ui));
                out.textures_delta.clear();
            };
            drop_file(&mut app, "idle.jpg");
            assert_eq!(app.state.inputs, [PathBuf::from("idle.jpg")]);
            app.state.phase = crate::state::Phase::Running;
            drop_file(&mut app, "running.jpg");
            assert_eq!(app.state.inputs, [PathBuf::from("idle.jpg")]);
            let message = app.state.tr("drop_ignored_running");
            assert_ne!(message, "drop_ignored_running");
            assert_eq!(app.notice.as_ref(), Some(&message));
            // The refusal disappears with the run, also when the language changed meanwhile.
            app.state.ui_lang = if lang == "en" { "fr" } else { "en" }.into();
            let (tx, rx) = channel();
            app.rx = Some(rx);
            tx.send(Msg::Done(Err("stopped".into()))).unwrap();
            app.drain();
            assert_eq!(app.notice, None);
        }
    }

    #[test]
    fn registry_matches_widgets_across_conversion_states() {
        use crate::state::{EvidenceLink, Outcome};
        use std::collections::BTreeSet;

        let mut app = HashInvApp::new();
        app.state.inputs.push("chat.csv".into());
        app.state.preview = Some(Default::default());
        app.state.known_participants.push("Sam".into());
        let ctx = egui::Context::default();
        let draw = |app: &mut HashInvApp| {
            let mut out = ctx.run_ui(Default::default(), |ui| app.draw(ui));
            out.textures_delta.clear();
        };
        draw(&mut app);
        app.state.set_case_dir("case");
        app.state.phase = Phase::Running;
        draw(&mut app);
        app.state.phase = Phase::Finished;
        app.state.warnings.push("warning".into());
        app.state.intake_report_dir = Some("intake".into());
        app.state.evidence.push(EvidenceLink {
            index: 1,
            path: "chat.csv".into(),
            evidence_id: Some("E1".into()),
            status: "registered".into(),
        });
        app.state.outcome = Some(Outcome {
            rsmf_dir: Some("rsmf".into()),
            ..Default::default()
        });
        draw(&mut app);
        // Simulate a completed release check without starting a network request.
        let mut out = ctx.run_ui(Default::default(), |ui| {
            app.update_banner(
                ui,
                Some(Some(rv_rsmf_core::update::Check::Available {
                    current: "1".into(),
                    latest: "2".into(),
                    url: "https://example.invalid/".into(),
                })),
            );
        });
        out.textures_delta.clear();
        let registered: BTreeSet<_> = crate::help_fields::SCREENS
            .iter()
            .flat_map(|s| {
                s.fields
                    .iter()
                    .map(move |f| (s.id.to_owned(), f.id.to_owned()))
            })
            .filter(|(_, id)| {
                cfg!(windows)
                    || !(id.starts_with("browse_")
                        || matches!(id.as_str(), "add_files" | "add_folder"))
            })
            .collect();
        assert_eq!(
            app.help.drawn().into_iter().collect::<BTreeSet<_>>(),
            registered
        );
    }

    /// Set in the child process of the two tests below: the folder it works in.
    const CLOSE_CHILD: &str = "RV_TEST_CLOSE_CHILD";

    fn child_dir() -> Option<PathBuf> {
        let dir = std::env::var_os(CLOSE_CHILD)?;
        // Fail a hung child even if it is waiting for a request that never comes.
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(120));
            std::process::exit(2);
        });
        Some(dir.into())
    }

    /// What eframe does when the window goes away: `on_exit`, then the process ends with whatever is still running.
    fn close_the_process(mut app: HashInvApp) -> ! {
        eframe::App::on_exit(&mut app);
        std::process::exit(0)
    }

    fn chat_app(dir: &Path) -> HashInvApp {
        let chat = dir.join("chat.txt");
        std::fs::write(
            &chat,
            "13/02/2024, 10:15 - Ana: Hola\n14/02/2024, 11:20 - Luis: Buenas\n",
        )
        .unwrap();
        let mut app = HashInvApp::new();
        app.state.add_input(chat);
        app.state.set_source(Some(SourceKind::Whatsapp));
        app.state.set_timezone("Europe/Paris").unwrap();
        app.state.set_date_order(Some(DateOrder::Dmy));
        app.state.out_dir = dir.join("out").display().to_string();
        app.state.timestamp = false;
        app
    }

    fn wait_for_cancel(cancel: &AtomicBool) {
        let limit = Instant::now() + Duration::from_secs(120);
        while !cancel.load(Ordering::SeqCst) {
            assert!(Instant::now() < limit, "cancel was never requested");
            std::thread::park_timeout(Duration::from_millis(1));
        }
    }

    // Stop at a known point in hashing, even if the whole export fits in one chunk.
    fn hashing_app(dir: &Path) -> HashInvApp {
        let mut app = chat_app(dir);
        app.state.check_exports().unwrap();
        let cfg = app.state.to_config().unwrap();
        let (ready, started) = channel();
        let app = app_running(app, move |cancel, tx| {
            let mut sink = |e: &Event| {
                tx.send(Msg::Event(e.clone())).unwrap();
                if matches!(e, Event::ItemStarted { .. }) {
                    ready.send(()).unwrap();
                    wait_for_cancel(cancel);
                }
            };
            let result = rv_rsmf_core::run(&cfg, &mut sink, cancel);
            tx.send(Msg::Done(result)).unwrap();
        });
        started.recv().unwrap();
        app
    }

    /// Runs `test` again in a process of its own, which must close itself, and returns the actions in its audit log.
    fn audit_after_close(test: &str) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &format!("app::tests::{test}"), "--nocapture"])
            .env(CLOSE_CHILD, dir.path())
            .env("NO_PROXY", "127.0.0.1")
            .env_remove("HTTP_PROXY")
            .env_remove("http_proxy")
            .env_remove("ALL_PROXY")
            .env_remove("all_proxy")
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        let run = std::fs::read_dir(dir.path().join("out/logs"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        let audit = run.path().join("audit.jsonl");
        rv_rsmf_core::audit::verify(&audit).unwrap();
        std::fs::read_to_string(audit)
            .unwrap()
            .lines()
            .map(|l| {
                let entry: serde_json::Value = serde_json::from_str(l).unwrap();
                entry["action"].as_str().unwrap().to_string()
            })
            .collect()
    }

    #[test]
    fn closing_during_a_run_still_ends_the_audit_log() {
        if let Some(dir) = child_dir() {
            close_the_process(hashing_app(&dir));
        }
        let log = audit_after_close("closing_during_a_run_still_ends_the_audit_log");
        assert!(log.iter().any(|a| a == "run_cancelled"), "{log:?}");
        assert_eq!(log.last().unwrap(), "run_finished", "{log:?}");
    }

    #[test]
    fn closing_during_the_timestamp_request_still_ends_the_audit_log() {
        if let Some(dir) = child_dir() {
            let tsa = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}", tsa.local_addr().unwrap());
            let mut app = chat_app(&dir);
            app.state.timestamp = true;
            app.state.tsa_url = url;
            app.start(&egui::Context::default());
            assert!(app.state.is_running(), "{:?}", app.notice);
            let (request, _) = tsa.accept().unwrap();
            let cancel = app.cancel.clone();
            std::thread::spawn(move || {
                wait_for_cancel(&cancel);
                drop(request);
            });
            close_the_process(app);
        }
        let log =
            audit_after_close("closing_during_the_timestamp_request_still_ends_the_audit_log");
        assert!(log.iter().any(|a| a == "timestamp_pending"), "{log:?}");
        assert_eq!(log.last().unwrap(), "run_finished", "{log:?}");
    }

    /// An app whose run is `work`, which gets the cancel flag and the channel to the window.
    fn app_running(
        mut app: HashInvApp,
        work: impl FnOnce(&AtomicBool, &std::sync::mpsc::Sender<Msg>) + Send + 'static,
    ) -> HashInvApp {
        app.state.start();
        let (tx, rx) = channel();
        app.rx = Some(rx);
        let cancel = app.cancel.clone();
        app.worker = Some(std::thread::spawn(move || work(&cancel, &tx)));
        app
    }

    /// One pass of the window as eframe runs it (only the logic while minimized) and what it asked eframe to do.
    fn commands(
        app: &mut HashInvApp,
        ctx: &egui::Context,
        close: bool,
        minimized: bool,
    ) -> Vec<egui::ViewportCommand> {
        let mut frame = eframe::Frame::_new_kittest();
        let mut raw = egui::RawInput::default();
        if close {
            let root = raw.viewports.entry(egui::ViewportId::ROOT).or_default();
            root.events.push(egui::ViewportEvent::Close);
        }
        if minimized {
            let mut out = ctx.run_logic(&raw, |ctx| eframe::App::logic(app, ctx, &mut frame));
            out.viewport_commands.remove(&egui::ViewportId::ROOT)
        } else {
            let mut out = ctx.run_ui(raw, |ui| {
                eframe::App::logic(app, ui.ctx(), &mut frame);
                eframe::App::ui(app, ui, &mut frame);
            });
            out.textures_delta.clear();
            out.viewport_output
                .remove(&egui::ViewportId::ROOT)
                .map(|v| v.commands)
        }
        .unwrap_or_default()
    }

    /// The same, as (stay open, close).
    fn pass(
        app: &mut HashInvApp,
        ctx: &egui::Context,
        close: bool,
        minimized: bool,
    ) -> (bool, bool) {
        let commands = commands(app, ctx, close, minimized);
        (
            commands.contains(&egui::ViewportCommand::CancelClose),
            commands.contains(&egui::ViewportCommand::Close),
        )
    }

    #[test]
    fn starting_a_run_clears_previous_errors_and_cancellation() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = chat_app(dir.path());
        app.run_error = true;
        app.cancel.store(true, Ordering::SeqCst);
        app.start(&egui::Context::default());
        assert!(!app.run_error);
        assert!(!app.cancel.load(Ordering::SeqCst));
        eframe::App::on_exit(&mut app);
    }

    #[test]
    fn the_window_stays_until_the_cancelled_run_has_ended() {
        for minimized in [false, true] {
            let ctx = egui::Context::default();
            let (finish, wait) = channel::<()>();
            let mut app = app_running(HashInvApp::new(), move |cancel, tx| {
                wait.recv().unwrap();
                assert!(cancel.load(Ordering::SeqCst));
                tx.send(Msg::Event(Event::Error {
                    path: Some("chat.txt".into()),
                    message: "read failed".into(),
                }))
                .unwrap();
                tx.send(Msg::Done(Ok(RunSummary::default()))).unwrap();
            });
            assert_eq!(pass(&mut app, &ctx, false, minimized), (false, false));
            assert!(!app.cancel.load(Ordering::SeqCst));
            // Every close request is held while the worker is busy, and the window keeps running.
            assert_eq!(pass(&mut app, &ctx, true, minimized), (true, false));
            assert!(app.cancel.load(Ordering::SeqCst));
            assert_eq!(app.notice, Some(app.state.tr("closing")));
            assert_eq!(pass(&mut app, &ctx, true, minimized), (true, false));
            assert_eq!(pass(&mut app, &ctx, false, minimized), (false, false));
            assert_eq!(pass(&mut app, &ctx, false, minimized), (false, false));
            assert!(ctx.has_requested_repaint(), "nothing would wake the window");
            finish.send(()).unwrap();
            app.worker.take().unwrap().join().unwrap();
            assert_eq!(pass(&mut app, &ctx, false, minimized), (false, true));
            assert_eq!(pass(&mut app, &ctx, true, minimized), (false, false));
        }
    }

    #[test]
    fn a_problem_while_closing_is_shown_before_the_window_goes() {
        #[derive(Clone, Copy, PartialEq)]
        enum Problem {
            Failed,
            Panicked,
            CaseLog,
        }
        for problem in [Problem::Failed, Problem::Panicked, Problem::CaseLog] {
            let ctx = egui::Context::default();
            let (finish, wait) = channel::<()>();
            let mut app = app_running(HashInvApp::new(), move |_, tx| {
                wait.recv().unwrap();
                assert!(problem != Problem::Panicked, "expected by this test");
                let result = if problem == Problem::CaseLog {
                    tx.send(Msg::Event(Event::Error {
                        path: None,
                        message: "case log: run_finished not recorded".into(),
                    }))
                    .unwrap();
                    Ok(RunSummary::default())
                } else {
                    Err("disk full".into())
                };
                tx.send(Msg::Done(result)).unwrap();
            });
            assert_eq!(pass(&mut app, &ctx, true, false), (true, false));
            finish.send(()).unwrap();
            let joined = app.worker.take().unwrap().join();
            assert_eq!(joined.is_err(), problem == Problem::Panicked);
            // Closed from the taskbar while minimized: the window comes back to show the problem.
            let asked = commands(&mut app, &ctx, false, true);
            assert!(asked.contains(&egui::ViewportCommand::Minimized(false)));
            assert!(asked.contains(&egui::ViewportCommand::Focus));
            assert!(!asked.contains(&egui::ViewportCommand::Close));
            assert_eq!(app.notice, None);
            match problem {
                Problem::Failed => assert_eq!(app.state.phase, Phase::Failed("disk full".into())),
                Problem::Panicked => assert_eq!(
                    app.state.phase,
                    Phase::Failed(app.state.tr("worker_interrupted"))
                ),
                Problem::CaseLog => assert!(app.state.warnings[0].contains("case log")),
            }
            // Nothing is left to wait for: the next close goes through.
            assert_eq!(pass(&mut app, &ctx, true, false), (false, false));
        }
    }

    #[test]
    fn the_partial_results_of_a_real_run_do_not_hold_the_window() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = hashing_app(dir.path());
        let (held, closed) = pass(&mut app, &ctx, true, true);
        assert!(held);
        if !closed {
            app.worker.take().unwrap().join().unwrap();
            assert_eq!(pass(&mut app, &ctx, false, true), (false, true));
        }
        assert_eq!(app.state.phase, Phase::Cancelled);
        assert!(app.state.outcome.as_ref().unwrap().report.is_file());
    }

    #[test]
    fn a_run_that_ended_before_does_not_hold_the_window() {
        for failed in [false, true] {
            let ctx = egui::Context::default();
            let mut app = app_running(HashInvApp::new(), move |_, tx| {
                let result = if failed {
                    Err("disk full".into())
                } else {
                    Ok(RunSummary::default())
                };
                tx.send(Msg::Done(result)).unwrap();
            });
            app.worker.take().unwrap().join().unwrap();
            assert_eq!(pass(&mut app, &ctx, false, false), (false, false));
            assert_eq!(pass(&mut app, &ctx, true, false), (false, false));
        }
    }

    fn launch(args: &[&str]) -> HashInvApp {
        HashInvApp::from_launch(parse_launch_args(args.iter().map(std::ffi::OsString::from)))
    }

    /// The launch-related actions, in order (adding an input also records other actions, e.g. a preview).
    fn actions(app: &HashInvApp) -> Vec<&str> {
        app.state
            .ui_actions
            .iter()
            .map(|(a, _)| a.as_str())
            .filter(|a| {
                *a == "ui_input_added" || a.starts_with("ui_case_dir") || a.starts_with("ui_launch")
            })
            .collect()
    }

    #[test]
    fn launcher_case_dir_is_preset_and_audited() {
        let app = launch(&["--case-dir", "X", "a.pdf"]);
        assert_eq!(app.state.case_dir, "X");
        assert_eq!(app.case_entry, "X");
        assert!(app.state.out_locked());
        assert_eq!(app.state.inputs, vec![PathBuf::from("a.pdf")]);
        assert_eq!(
            actions(&app),
            [
                "ui_input_added",
                "ui_case_dir_from_launcher",
                "ui_case_dir_changed"
            ]
        );
        let d = &app
            .state
            .ui_actions
            .iter()
            .find(|(a, _)| a == "ui_case_dir_from_launcher")
            .unwrap()
            .1;
        assert_eq!(d["path"], "X");
        assert!(d["at_utc"].as_str().is_some_and(|t| t.ends_with('Z')));
        assert!(app.notice.is_none());
    }

    #[test]
    fn launch_without_case_dir_keeps_the_old_behaviour() {
        let app = launch(&["a.pdf"]);
        assert!(app.state.case_dir.is_empty() && app.case_entry.is_empty());
        assert_eq!(actions(&app), ["ui_input_added"]);
    }

    #[test]
    fn case_dir_without_a_value_is_noted_and_ignored() {
        let app = launch(&["a.pdf", "--case-dir"]);
        assert!(app.state.case_dir.is_empty());
        assert_eq!(app.state.inputs, vec![PathBuf::from("a.pdf")]);
        assert_eq!(
            actions(&app),
            ["ui_input_added", "ui_launch_argument_ignored"]
        );
        assert!(
            app.notice
                .as_deref()
                .is_some_and(|n| n.contains("--case-dir"))
        );
    }
}
