//! The calculator window: a Calculator tab and a Sci language tab.

mod runner;
mod state;

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{
    self, text::CCursor, text::CCursorRange, text_edit::TextEditState, Align, Button, Color32, FontData,
    FontDefinitions, FontFamily, FontId, Id, Key, Modifiers, Rect, RichText, Stroke, TextEdit, Vec2,
};

use runner::Runner;
use state::{Action, Calculator};

pub const EXAMPLES: [(&str, &str); 3] = [
    ("examples.sci", include_str!("../../../../examples.sci")),
    ("complex.sci", include_str!("../../../../complex.sci")),
    ("special.sci", include_str!("../../../../special.sci")),
];

const STARTER: &str = "# Type Sci code here, then press Run or Ctrl+Enter.
f(z) = z^2 + 2z + 5
print(\"roots:\", roots([1, 2, 5]))
print(\"check:\", roots([1, 2, 5]) |> map(f))
sqrt(-16)
";

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const BACKGROUND: Color32 = rgb(0x1e1f26);
const DARK: Color32 = rgb(0x14151a);
const DIM: Color32 = rgb(0x9aa0b4);
const NUMBER: Color32 = rgb(0x2e303b);
const FUNCTION: Color32 = rgb(0x262833);
const OPERATOR: Color32 = rgb(0x3a4a73);
const CLEAR: Color32 = rgb(0x8a3b46);
const ORANGE: Color32 = rgb(0xe08a2e);
const BLUE_TEXT: Color32 = rgb(0x9ecbff);

type Key5 = (&'static str, Action, Color32);

const fn insert(label: &'static str, text: &'static str, color: Color32) -> Key5 {
    (label, Action::Insert(text), color)
}

const KEYS: [&[Key5]; 9] = [
    &[
        ("MC", Action::MemoryClear, FUNCTION),
        ("MR", Action::MemoryRecall, FUNCTION),
        ("M+", Action::MemoryAdd, FUNCTION),
        ("M−", Action::MemorySubtract, FUNCTION),
        ("DEG", Action::Angle, FUNCTION),
    ],
    &[
        insert("sin", "sin(", FUNCTION),
        insert("cos", "cos(", FUNCTION),
        insert("tan", "tan(", FUNCTION),
        insert("log", "log(", FUNCTION),
        insert("ln", "ln(", FUNCTION),
    ],
    &[
        insert("sin⁻¹", "asin(", FUNCTION),
        insert("cos⁻¹", "acos(", FUNCTION),
        insert("tan⁻¹", "atan(", FUNCTION),
        insert("π", "π", FUNCTION),
        insert("e", "e", FUNCTION),
    ],
    &[
        insert("√", "√(", FUNCTION),
        insert("x²", "^2", FUNCTION),
        insert("xʸ", "^", FUNCTION),
        insert("n!", "!", FUNCTION),
        ("1/x", Action::Inverse, FUNCTION),
    ],
    &[
        ("C", Action::Clear, CLEAR),
        ("⌫", Action::Back, CLEAR),
        insert("(", "(", OPERATOR),
        insert(")", ")", OPERATOR),
        insert("÷", "÷", OPERATOR),
    ],
    &[
        insert("7", "7", NUMBER),
        insert("8", "8", NUMBER),
        insert("9", "9", NUMBER),
        insert("mod", " mod ", OPERATOR),
        insert("×", "×", OPERATOR),
    ],
    &[
        insert("4", "4", NUMBER),
        insert("5", "5", NUMBER),
        insert("6", "6", NUMBER),
        insert("%", "%", OPERATOR),
        insert("−", "−", OPERATOR),
    ],
    &[
        insert("1", "1", NUMBER),
        insert("2", "2", NUMBER),
        insert("3", "3", NUMBER),
        ("±", Action::Negate, OPERATOR),
        insert("+", "+", OPERATOR),
    ],
    &[
        insert("0", "0", NUMBER),
        insert(".", ".", NUMBER),
        insert("Ans", "Ans", NUMBER),
        ("=", Action::Equals, ORANGE), // twice as wide
    ],
];

#[derive(PartialEq)]
enum Tab {
    Calculator,
    Sci,
}

/// A question or file box shown over the window.
enum Popup {
    Replace(Box<Popup>),
    Load(String),
    Open { path: String },
    Save { path: String, overwrite: Option<String> },
}

struct App {
    tab: Tab,
    calc: Calculator,
    sci: Runner,
    code: String,
    modified: bool,
    popup: Option<Popup>,
}

/// The folder holding the Sci scripts (the parent of the Rust project).
fn project_folder() -> PathBuf {
    let rust = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    rust.parent().map(PathBuf::from).unwrap_or(rust)
}

/// Use the Ubuntu fonts in bold when installed; egui's own fonts fill any gaps.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let wanted = [
        ("ubuntu", "/usr/share/fonts/truetype/ubuntu/Ubuntu[wdth,wght].ttf", FontFamily::Proportional),
        ("ubuntu-mono", "/usr/share/fonts/truetype/ubuntu/UbuntuMono[wght].ttf", FontFamily::Monospace),
    ];
    for (name, path, family) in wanted {
        if let Ok(bytes) = std::fs::read(path) {
            let mut data = FontData::from_owned(bytes);
            data.tweak.coords = egui::epaint::text::VariationCoords::new([(b"wght", 700.0)]);
            fonts.font_data.insert(name.into(), Arc::new(data));
            fonts.families.entry(family).or_default().insert(0, name.into());
        }
    }
    // DejaVu has the few symbols the others lack, such as ⌫ and the small ⁻ and ʸ
    if let Ok(bytes) = std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf") {
        fonts.font_data.insert("dejavu".into(), Arc::new(FontData::from_owned(bytes)));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.entry(family).or_default().push("dejavu".into());
        }
    }
    fonts
}

fn style(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        use egui::TextStyle::*;
        style.text_styles.insert(Body, FontId::proportional(17.0));
        style.text_styles.insert(Button, FontId::proportional(18.0));
        style.text_styles.insert(Monospace, FontId::monospace(17.0));
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.visuals.panel_fill = BACKGROUND;
        style.visuals.window_fill = BACKGROUND;
        style.visuals.extreme_bg_color = DARK;
        style.visuals.override_text_color = Some(Color32::WHITE);
    });
}

fn button(label: &str, color: Color32) -> Button<'_> {
    Button::new(label).fill(color).corner_radius(8)
}

impl App {
    fn new(context: &egui::Context) -> App {
        style(context);
        let ctx = context.clone();
        App {
            tab: Tab::Calculator,
            calc: Calculator::default(),
            sci: Runner::new(move || ctx.request_repaint()),
            code: STARTER.into(),
            modified: false,
            popup: None,
        }
    }

    // ------------------------------------------------------------- calculator

    /// Keys with a special meaning, handled before the text box sees them.
    fn calculator_keys(&mut self, ctx: &egui::Context) {
        let (equals, clear) = ctx.input_mut(|input| {
            let mut equals = input.consume_key(Modifiers::NONE, Key::Enter);
            let clear = input.consume_key(Modifiers::NONE, Key::Escape);
            input.events.retain(|event| match event {
                egui::Event::Text(text) if text == "=" => {
                    equals = true;
                    false
                }
                _ => true,
            });
            (equals, clear)
        });
        if self.calc.fresh {
            let typed = ctx.input(|input| {
                input.events.iter().find_map(|event| match event {
                    egui::Event::Text(text) | egui::Event::Paste(text) => Some(text.clone()),
                    _ => None,
                })
            });
            if let Some(text) = typed {
                if !state::continues(&text) {
                    self.calc.set_text(String::new());
                }
                self.calc.fresh = false;
            }
        }
        if equals {
            self.calc.press(Action::Equals);
        }
        if clear {
            self.calc.press(Action::Clear);
        }
    }

    fn calculator(&mut self, ui: &mut egui::Ui) {
        self.calculator_keys(&ui.ctx().clone());
        egui::Panel::right("history").exact_size(200.0).resizable(false).show_separator_line(false).show(ui, |ui| {
            ui.colored_label(DIM, "History (click to reuse)");
            let height = ui.available_height() - 44.0;
            let mut chosen = None;
            egui::Frame::new().fill(DARK).corner_radius(8).inner_margin(6).show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(height - 12.0).auto_shrink(false).show(ui, |ui| {
                    for (index, (text, result)) in self.calc.history.iter().enumerate() {
                        let line = RichText::new(format!("{text}\n= {result}")).monospace();
                        let row = Button::new(line).frame(false).wrap();
                        ui.with_layout(egui::Layout::top_down(Align::Max), |ui| {
                            if ui.add(row).clicked() {
                                chosen = Some(index);
                            }
                        });
                    }
                });
            });
            if let Some(index) = chosen {
                self.calc.reuse(index);
            }
            if ui.add_sized([ui.available_width(), 34.0], button("Clear history", NUMBER)).clicked() {
                self.calc.history.clear();
            }
        });

        egui::CentralPanel::default().show(ui, |ui| {
            self.display(ui);
            let preview = RichText::new(self.calc.preview()).color(DIM).size(20.0);
            ui.with_layout(egui::Layout::top_down(Align::Max), |ui| {
                ui.add(egui::Label::new(preview).truncate());
            });
            self.keypad(ui);
        });
    }

    fn display(&mut self, ui: &mut egui::Ui) {
        let id = Id::unique("display");
        let ctx = ui.ctx().clone();
        // show our cursor in the text box
        let mut state = TextEditState::load(&ctx, id).unwrap_or_default();
        let (from, to) = self.calc.selection;
        state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(from), CCursor::new(to))));
        state.store(&ctx, id);

        let edit = TextEdit::singleline(&mut self.calc.text)
            .id(id)
            .font(FontId::monospace(34.0))
            .align(egui::Align2::RIGHT_CENTER)
            .margin(12)
            .desired_width(f32::INFINITY);
        let output = edit.show(ui);
        if output.response.changed() {
            self.calc.message = None;
        }
        // and read back where typing or clicking moved it
        if let Some(range) = output.cursor_range {
            let [a, b] = range.sorted_cursors();
            self.calc.selection = (a.index.into(), b.index.into());
        }
        if self.popup.is_none() {
            output.response.request_focus();
        }
    }

    fn keypad(&mut self, ui: &mut egui::Ui) {
        let gap = 6.0;
        let area = ui.available_rect_before_wrap();
        let width = (area.width() - 4.0 * gap) / 5.0;
        let height = (area.height() - 8.0 * gap) / 9.0;
        for (row, keys) in KEYS.iter().enumerate() {
            let mut column = 0.0;
            for (label, action, color) in keys.iter() {
                let span = if *action == Action::Equals { 2.0 } else { 1.0 };
                let corner = area.min + Vec2::new(column * (width + gap), row as f32 * (height + gap));
                let rect = Rect::from_min_size(corner, Vec2::new(span * width + (span - 1.0) * gap, height));
                let label = if *action == Action::Angle && !self.calc.degrees { "RAD" } else { label };
                let text_color = if *color == FUNCTION { BLUE_TEXT } else { Color32::WHITE };
                let text = RichText::new(label).size(22.0).color(text_color);
                let key = Button::new(text).fill(*color).corner_radius(8).stroke(Stroke::NONE);
                if ui.put(rect, key).clicked() {
                    self.calc.press(*action);
                }
                column += span;
            }
        }
    }

    // -------------------------------------------------------------------- sci

    fn ask_first(&mut self, popup: Popup) {
        self.popup = Some(if self.modified { Popup::Replace(Box::new(popup)) } else { popup });
    }

    fn sci_tab(&mut self, ui: &mut egui::Ui) {
        self.sci.poll();
        let shortcut = ui.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Enter));
        if shortcut && self.popup.is_none() {
            self.sci.run(&self.code, self.calc.ans);
        }
        egui::Panel::top("toolbar").show_separator_line(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                let running = self.sci.running;
                if ui.add_enabled(!running, button("Run", ORANGE)).clicked() {
                    self.sci.run(&self.code, self.calc.ans);
                }
                if ui.add_enabled(running, button("Stop", CLEAR)).clicked() {
                    self.sci.stop();
                }
                if ui.add_enabled(!running, button("Reset", NUMBER)).clicked() {
                    self.sci.reset();
                }
                if ui.add(button("Open", NUMBER)).clicked() {
                    let path = String::new();
                    self.ask_first(Popup::Open { path });
                }
                if ui.add(button("Save", NUMBER)).clicked() {
                    let path = project_folder().join("script.sci").display().to_string();
                    self.popup = Some(Popup::Save { path, overwrite: None });
                }
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("examples").selected_text("Examples").show_ui(ui, |ui| {
                        for (name, source) in EXAMPLES {
                            if ui.selectable_label(false, name).clicked() {
                                self.ask_first(Popup::Load(source.to_string()));
                            }
                        }
                    });
                });
            });
            ui.add_space(4.0);
        });
        egui::Panel::bottom("hint").show_separator_line(false).show(ui, |ui| {
            let hint = "Angles are in radians. 'ans' is the calculator's last result.";
            ui.add(egui::Label::new(RichText::new(hint).color(DIM).size(14.0)).truncate());
        });
        let half = ui.available_height() * 0.6;
        egui::Panel::top("editor").resizable(true).default_size(half).size_range(80.0..=half * 1.5).show(ui, |ui| {
            egui::ScrollArea::both().id_salt("code").auto_shrink(false).show(ui, |ui| {
                let size = ui.available_size();
                let edit = TextEdit::multiline(&mut self.code).code_editor().desired_width(f32::INFINITY);
                if ui.add_sized(size, edit).changed() {
                    self.modified = true;
                }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("output").auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
                // a &str buffer makes the text selectable but read-only
                let mut text = self.sci.output.as_str();
                let size = ui.available_size();
                ui.add_sized(size, TextEdit::multiline(&mut text).code_editor().desired_width(f32::INFINITY));
            });
        });
    }

    fn load(&mut self, text: String) {
        self.code = text;
        self.modified = false;
    }

    fn popup(&mut self, ctx: &egui::Context) {
        let Some(popup) = self.popup.take() else { return };
        let response = egui::Modal::new(Id::unique("popup")).show(ctx, |ui| {
            ui.set_width(460.0);
            match popup {
                Popup::Load(text) => {
                    self.load(text);
                    None
                }
                Popup::Replace(then) => {
                    ui.label("Replace your unsaved code?");
                    let mut answer = None;
                    ui.horizontal(|ui| {
                        answer = if ui.add(button("OK", ORANGE)).clicked() {
                            Some(true)
                        } else if ui.add(button("Cancel", NUMBER)).clicked() {
                            Some(false)
                        } else {
                            None
                        };
                    });
                    match answer {
                        Some(true) => Some(*then),
                        Some(false) => None,
                        None => Some(Popup::Replace(then)),
                    }
                }
                Popup::Open { mut path } => {
                    ui.label("Open script: pick one or type a path");
                    let mut files: Vec<PathBuf> = std::fs::read_dir(project_folder())
                        .into_iter()
                        .flatten()
                        .flatten()
                        .map(|entry| entry.path())
                        .filter(|p| p.extension().is_some_and(|e| e == "sci"))
                        .collect();
                    files.sort();
                    egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                        for file in files {
                            let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
                            if ui.selectable_label(path == file.display().to_string(), name).clicked() {
                                path = file.display().to_string();
                            }
                        }
                    });
                    ui.add(TextEdit::singleline(&mut path).desired_width(f32::INFINITY));
                    let (mut open, mut cancel) = (false, false);
                    ui.horizontal(|ui| {
                        open = ui.add_enabled(!path.is_empty(), button("Open", ORANGE)).clicked();
                        cancel = ui.add(button("Cancel", NUMBER)).clicked();
                    });
                    if open {
                        match std::fs::read_to_string(&path) {
                            Ok(text) => self.load(text),
                            Err(problem) => self.sci.output = format!("error: {path}: {problem}\n"),
                        }
                    }
                    (!open && !cancel).then_some(Popup::Open { path })
                }
                Popup::Save { mut path, mut overwrite } => {
                    ui.label("Save script as");
                    ui.add(TextEdit::singleline(&mut path).desired_width(f32::INFINITY));
                    // a second click is needed to replace an existing file
                    let confirm = overwrite.as_deref() == Some(path.as_str());
                    if confirm {
                        ui.colored_label(BLUE_TEXT, "That file exists. Press Replace to overwrite it.");
                    }
                    let (mut save, mut cancel) = (false, false);
                    ui.horizontal(|ui| {
                        let label = if confirm { "Replace" } else { "Save" };
                        save = ui.add_enabled(!path.is_empty(), button(label, ORANGE)).clicked();
                        cancel = ui.add(button("Cancel", NUMBER)).clicked();
                    });
                    if save && !confirm && PathBuf::from(&path).exists() {
                        overwrite = Some(path.clone());
                        save = false;
                    }
                    if save {
                        match std::fs::write(&path, &self.code) {
                            Ok(()) => {
                                self.modified = false;
                                self.sci.output = format!("Saved {path}\n");
                            }
                            Err(problem) => self.sci.output = format!("error: {path}: {problem}\n"),
                        }
                    }
                    (!save && !cancel).then_some(Popup::Save { path, overwrite })
                }
            }
        });
        let escape = response.should_close();
        self.popup = response.inner.filter(|_| !escape);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl App {
    fn draw(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("tabs").show_separator_line(false).show(ui, |ui| {
            ui.add_space(6.0);
            ui.vertical_centered(|ui| {
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() - 290.0).max(0.0) / 2.0);
                    for (tab, label) in [(Tab::Calculator, "Calculator"), (Tab::Sci, "Sci language")] {
                        let color = if self.tab == tab { ORANGE } else { NUMBER };
                        if ui.add(button(label, color)).clicked() {
                            self.tab = tab;
                        }
                    }
                });
            });
            ui.add_space(2.0);
        });
        match self.tab {
            Tab::Calculator => self.calculator(ui),
            Tab::Sci => self.sci_tab(ui),
        }
        self.popup(&ui.ctx().clone());
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Calculator")
            .with_app_id("foo-calculator")
            .with_inner_size([680.0, 680.0])
            .with_min_inner_size([520.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native("Calculator", options, Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Pos2, RawInput};

    struct Window {
        ctx: egui::Context,
        app: App,
    }

    impl Window {
        fn new() -> Window {
            let ctx = egui::Context::default();
            let app = App::new(&ctx);
            let mut window = Window { ctx, app };
            window.frame(vec![]);
            window.frame(vec![]);
            window
        }

        fn frame(&mut self, events: Vec<Event>) {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(680.0, 680.0))),
                events,
                focused: true,
                ..Default::default()
            };
            let app = &mut self.app;
            let mut output = self.ctx.run_ui(input, |ui| app.draw(ui));
            output.textures_delta.clear();
        }

        fn text(&mut self, text: &str) {
            self.frame(vec![Event::Text(text.into())]);
        }

        fn key(&mut self, key: Key, modifiers: Modifiers) {
            self.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
            self.frame(vec![]);
        }

        fn click(&mut self, x: f32, y: f32) {
            let pos = Pos2::new(x, y);
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![Event::PointerMoved(pos)]);
            self.frame(vec![button(true)]);
            self.frame(vec![button(false)]);
            self.frame(vec![]);
        }
    }

    #[test]
    fn typing_and_clicking() {
        let mut w = Window::new();
        w.text("12*3");
        assert_eq!(w.app.calc.text, "12*3");
        w.key(Key::Enter, Modifiers::NONE);
        assert_eq!(w.app.calc.text, "36");
        w.text("+");
        w.text("4");
        w.text("=");
        assert_eq!(w.app.calc.text, "40");
        w.text("7"); // a digit after a result starts over
        assert_eq!(w.app.calc.text, "7");
        w.key(Key::Backspace, Modifiers::NONE);
        w.text("25");
        w.key(Key::ArrowLeft, Modifiers::NONE);
        w.text(".");
        assert_eq!(w.app.calc.text, "2.5");
        w.key(Key::Escape, Modifiers::NONE);
        assert_eq!(w.app.calc.text, "");
        // positions of the 7, × and = keys in a 680 x 680 window
        w.click(52.0, 453.0);
        w.click(428.0, 453.0);
        w.click(52.0, 453.0);
        w.click(380.0, 622.0);
        assert_eq!(w.app.calc.text, "49");
        // and the typed text goes where the button left the cursor
        w.text("+1");
        w.text("=");
        assert_eq!(w.app.calc.text, "50");
        assert_eq!(w.app.calc.history.len(), 4, "{:?}", w.app.calc.history);
    }

    #[test]
    fn sci_tab_shortcut() {
        let mut w = Window::new();
        w.app.tab = Tab::Sci;
        w.app.code = "6 * 7".into();
        w.frame(vec![]);
        w.key(Key::Enter, Modifiers::CTRL);
        for _ in 0..200 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            w.frame(vec![]);
            if !w.app.sci.running {
                break;
            }
        }
        assert_eq!(w.app.sci.output, "42\n");
    }
}
