//! Keyboard navigation, photo display and autosave coordination for PicFavr.

use picfavr::language::current;
use picfavr::photos::{Preview, Request, loader};
use picfavr::ratings::{InputMode, Review};
use picfavr::{Loading, cache, metadata::Photo};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Instant;

use eframe::egui::{self, Color32, Context, Key, TextureHandle, ViewportCommand};

/// Exactly one of a status message, a pending reply or a loaded photo is active.
enum Display {
    Message(String),
    Loading(Receiver<Preview>),
    Photo { texture: TextureHandle, turns: u8 },
}

/// Store clockwise quarter turns with the visible texture. Replacing the
/// display automatically forgets the rotation when another photo loads.
fn rotate(display: &mut Display, input: &egui::InputState) {
    let Display::Photo { turns, .. } = display else {
        return;
    };
    for event in &input.events {
        if let egui::Event::Key {
            key: Key::R,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } = event
        {
            if modifiers.is_none() {
                *turns = (*turns + 1) % 4;
            } else if *modifiers == egui::Modifiers::SHIFT {
                *turns = (*turns + 3) % 4;
            }
        }
    }
}

/// Fit the rotated footprint, but return the rectangle before rotation since
/// egui turns the texture around its center after laying it out.
fn fitted_rect(bounds: egui::Rect, size: egui::Vec2, turns: u8) -> egui::Rect {
    let footprint = if turns % 2 == 1 {
        egui::vec2(size.y, size.x)
    } else {
        size
    };
    let scale = (bounds.width() / footprint.x).min(bounds.height() / footprint.y);
    egui::Rect::from_center_size(bounds.center(), size * scale)
}

/// Temporary input kept separate from the active review until Start review.
#[derive(Default)]
struct Prompt {
    name: String,
    mode: InputMode,
    mode_selected: bool,
    error: Option<String>,
}

/// State retained between UI frames. The review owns scores; the viewer owns
/// the current folder listing, selected index and visible progress count.
pub struct Viewer {
    files: Vec<Photo>,
    loading: Option<Loading<Vec<Photo>>>,
    index: usize,
    display: Display,
    requests: Sender<Request>,
    initial_folder: Option<PathBuf>,
    open_dialog: bool,
    prompt: Option<Prompt>,
    review: Option<Review>,
    rated: usize,
    saving: bool,
    save_error: Option<String>,
}

/// Ignore held keys and modified shortcuts so a single press rates one photo.
fn rating_key(input: &egui::InputState) -> Option<u8> {
    input.events.iter().find_map(|event| {
        if let egui::Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } = event
            && modifiers.is_none()
        {
            return [
                Key::Num0,
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
            ]
            .iter()
            .position(|k| k == key)
            .map(|n| n as u8);
        }
        None
    })
}

/// Calculates the next zero-based index, wrapping at either end.
/// `checked_sub` returns `None` at zero, so going backward can fall back to
/// the last index without subtracting below the range of an unsigned integer.
fn advance(index: usize, count: usize, forward: bool) -> usize {
    if count == 0 {
        0
    } else if forward {
        (index + 1) % count
    } else {
        index.checked_sub(1).unwrap_or(count - 1)
    }
}

/// Draw five stars without relying on the font's Unicode coverage. Alternating
/// outer and inner radii creates the five tips and the notches between them.
fn draw_stars(ui: &mut egui::Ui, score: u8) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(95.0, 18.0), egui::Sense::hover());
    response.on_hover_text(current().score(score));
    for star in 0..5 {
        let center = egui::pos2(rect.left() + 9.5 + 19.0 * star as f32, rect.center().y);
        let points: Vec<_> = (0..10)
            .map(|i| {
                let angle = std::f32::consts::TAU * i as f32 / 10.0;
                let radius = if i % 2 == 0 { 8.0 } else { 3.8 };
                center + egui::vec2(angle.sin(), -angle.cos()) * radius
            })
            .collect();

        if star < score {
            // A star is concave, so fill it with triangles sharing the center.
            let mut mesh = egui::Mesh::default();
            mesh.colored_vertex(center, Color32::GOLD);
            for &point in &points {
                mesh.colored_vertex(point, Color32::GOLD);
            }
            for i in 1..=10 {
                mesh.add_triangle(0, i, i % 10 + 1);
            }
            ui.painter().add(mesh);
        }
        ui.painter().add(egui::Shape::closed_line(
            points,
            egui::Stroke::new(1.2, Color32::GOLD),
        ));
    }
}

impl Viewer {
    /// Only a command-line folder starts a scan. Otherwise wait for Open folder or Ctrl+O.
    pub fn new(ctx: Context, folder: Option<PathBuf>) -> Self {
        ctx.set_theme(egui::Theme::Dark);
        Self {
            files: Vec::new(),
            loading: None,
            index: 0,
            display: Display::Message(current().choose_photos().into()),
            requests: loader(ctx),
            open_dialog: false,
            initial_folder: folder,
            prompt: None,
            review: None,
            rated: 0,
            saving: false,
            save_error: None,
        }
    }

    /// Replaces the file list and asks for a reviewer, or shows a message
    /// for an empty or inaccessible folder. `&mut self` lets this method update
    /// the existing viewer while `&Context` borrows the shared UI context.
    fn open(&mut self, ctx: &Context, folder: PathBuf) {
        self.files.clear();
        self.index = 0;
        self.review = None;
        self.prompt = None;
        self.rated = 0;
        self.display = Display::Message(String::new());
        self.loading = Some(Loading::start(folder, cache::scan));
        ctx.request_repaint();
    }

    /// Start a review only after the chronological order is known.
    fn finish_scan(&mut self, ctx: &Context) {
        let Some(result) = Loading::poll(&mut self.loading, ctx) else {
            return;
        };
        match result {
            Ok(files) if !files.is_empty() => {
                self.files = files;
                self.prompt = Some(Prompt::default());
                self.display = Display::Message(String::new());
                ctx.request_repaint();
            }
            Ok(_) => self.display = Display::Message(current().no_photos().into()),
            Err(e) => self.display = Display::Message(format!("{}: {e}", current().folder_error())),
        }
    }

    /// Handle name input separately so digits typed here cannot rate a photo.
    fn reviewer_dialog(&mut self, ctx: &Context) {
        let text = current();
        let prompt = self.prompt.as_mut().unwrap();
        let folder = self.files[0].path.parent().unwrap();
        let mut start = false;
        let mut cancel = false;
        egui::Modal::new(egui::Id::unique("reviewer")).show(ctx, |ui| {
            ui.set_width(370.0);
            ui.heading(text.reviewer());
            ui.label(text.resume());
            let field = ui.text_edit_singleline(&mut prompt.name);
            field.request_focus();
            if field.changed() {
                // Preview the current name's setting. Validate again on Start
                // so a sync that completed during the dialog is picked up.
                prompt.error = None;
                prompt.mode_selected = false;
                prompt.mode = Review::open(folder, &prompt.name)
                    .map(|r| r.input_mode())
                    .unwrap_or_default();
            }
            ui.add_space(6.0);
            ui.strong(text.preference());
            ui.add_enabled_ui(!prompt.name.trim().is_empty(), |ui| {
                prompt.mode_selected |= ui
                    .radio_value(&mut prompt.mode, InputMode::OneIsBest, text.grades())
                    .clicked();
                prompt.mode_selected |= ui
                    .radio_value(&mut prompt.mode, InputMode::FiveIsBest, text.stars())
                    .clicked();
            });
            if let Some(error) = &prompt.error {
                ui.colored_label(Color32::LIGHT_RED, error);
            }
            ui.horizontal(|ui| {
                start =
                    ui.button(text.start()).clicked() || ctx.input(|i| i.key_pressed(Key::Enter));
                cancel = ui.button(text.cancel()).clicked();
            });
        });
        if cancel {
            self.prompt = None;
            self.files.clear();
            self.display = Display::Message(text.choose_photos().into());
        } else if start {
            match Review::open(folder, &prompt.name) {
                Ok(mut review) => {
                    if prompt.mode_selected {
                        review.set_input_mode(prompt.mode, Instant::now());
                    }
                    self.rated = self
                        .files
                        .iter()
                        .filter_map(|p| p.path.file_name()?.to_str())
                        .filter(|file| review.score(file).is_some())
                        .count();
                    self.review = Some(review);
                    self.prompt = None;
                    self.load(ctx);
                }
                Err(error) => prompt.error = Some(error),
            }
            ctx.request_repaint();
        }
    }

    /// Apply a rating only to a visible image. Keep the progress count scoped
    /// to this folder's current listing, even if the JSON contains older entries.
    fn navigate(&mut self, ctx: &Context) {
        let Some(review) = self.review.as_mut() else {
            return;
        };
        let (left, right, key) = ctx.input(|i| {
            rotate(&mut self.display, i);
            (
                i.key_pressed(Key::ArrowLeft),
                i.key_pressed(Key::ArrowRight),
                rating_key(i),
            )
        });
        if left != right {
            self.index = advance(self.index, self.files.len(), right);
            self.load(ctx);
        } else if let Some(key) = key
            && matches!(self.display, Display::Photo { .. })
            && let Some(file) = self.files[self.index]
                .path
                .file_name()
                .and_then(|n| n.to_str())
        {
            let score = review.input_mode().stars(key);
            let was_rated = review.score(file).is_some();
            review.rate(file, score, Instant::now());
            match (was_rated, score) {
                (true, 0) => self.rated -= 1,
                (false, 1..=5) => self.rated += 1,
                _ => {}
            }
            if score != 0 && self.files.len() > 1 {
                self.index = advance(self.index, self.files.len(), true);
                self.load(ctx);
            }
            ctx.request_repaint();
        }
    }

    /// A failed flush prevents a folder switch or exit from discarding edits.
    fn flush(&mut self) -> bool {
        self.saving = false;
        self.save_error = self
            .review
            .as_mut()
            .and_then(|r| r.save().err().map(|e| e.to_string()));
        self.save_error.is_none()
    }

    /// Pause editing on a failed write. Leaving without saving requires an
    /// explicit choice, even when the close button triggered the original save.
    fn failure_dialog(&mut self, ctx: &Context) {
        let text = current();
        egui::Modal::new(egui::Id::unique("save-error")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.heading(text.save_failed());
            ui.label(self.save_error.as_deref().unwrap());
            ui.label(text.pending());
            if ui.button(text.retry()).clicked() || ctx.input(|i| i.key_pressed(Key::Enter)) {
                self.flush();
                ctx.request_repaint();
            }
            if ui.button(text.discard()).clicked() {
                self.review = None;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        });
    }

    /// Queues the selected file for decoding. Callers must have a valid index.
    /// Cloning the path gives the worker its own copy, so the viewer can switch
    /// folders while the worker is still reading the previous file.
    fn load(&mut self, ctx: &Context) {
        // A new receiver drops any stale result, even if it is still decoding.
        let (reply, rx) = mpsc::channel();
        let request = Request {
            path: self.files[self.index].path.clone(),
            max_side: ctx.input(|i| i.max_texture_side as u32),
            reply,
        };
        if self.requests.send(request).is_err() {
            self.requests = loader(ctx.clone());
            self.display = Display::Message(current().loader_stopped().into());
        } else {
            self.display = Display::Loading(rx);
        }
    }

    /// Checks for a preview without waiting. In `Ok(Ok(image))`, the outer
    /// `Ok` means a reply arrived and the inner `Ok` means decoding succeeded.
    /// An empty channel leaves the viewer in its loading state for another frame.
    fn receive(&mut self, ctx: &Context) {
        if let Display::Loading(rx) = &self.display {
            self.display = match rx.try_recv() {
                Ok(Ok(image)) => Display::Photo {
                    texture: ctx.load_texture("photo", image, egui::TextureOptions::LINEAR),
                    turns: 0,
                },
                Ok(Err(e)) => Display::Message(format!("{}: {e}", current().display_error())),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.requests = loader(ctx.clone());
                    Display::Message(current().decode_error().into())
                }
            }
        }
    }
}

impl eframe::App for Viewer {
    /// Run timers even when the window is minimized. A repaint wakes the app
    /// at the deadline without polling continuously while a reviewer pauses.
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) {
            if !self.flush() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                ctx.request_repaint();
            }
            return;
        }
        if self.save_error.is_some() {
            return;
        }
        if self.saving {
            self.flush();
        } else if let Some(deadline) = self.review.as_ref().and_then(Review::deadline) {
            let wait = deadline.saturating_duration_since(Instant::now());
            if wait.is_zero()
                || ctx.input(|i| (i.modifiers.command || i.modifiers.ctrl) && i.key_pressed(Key::S))
            {
                self.saving = true;
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(wait);
            }
        }
    }

    /// Handles input and draws one frame. `eframe` calls this method through
    /// the `App` trait. Matching on `Display` selects the photo, message, or
    /// spinner; the smaller of the two scale factors keeps the whole photo visible.
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let text = current();
        if ctx.input(|i| i.viewport().close_requested()) && self.save_error.is_none() {
            return;
        }
        self.finish_scan(&ctx);
        let blocked = self.save_error.is_some() || self.prompt.is_some() || self.loading.is_some();
        if self.save_error.is_some() {
            self.failure_dialog(&ctx);
        } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.flush() {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else {
                ctx.request_repaint();
            }
            return;
        } else if self.prompt.is_some() {
            self.reviewer_dialog(&ctx);
        }
        if ctx.input(|i| i.key_pressed(Key::F11)) {
            let fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!fullscreen));
        }
        if !blocked {
            if let Some(folder) = self.initial_folder.take() {
                self.open(&ctx, folder);
            } else if std::mem::take(&mut self.open_dialog)
                || ctx.input(|i| (i.modifiers.command || i.modifiers.ctrl) && i.key_pressed(Key::O))
            {
                if !self.flush() {
                    ctx.request_repaint();
                } else if let Some(folder) = rfd::FileDialog::new()
                    .set_parent(frame)
                    .set_title(text.open_folder())
                    .pick_folder()
                {
                    self.open(&ctx, folder);
                }
            } else {
                self.navigate(&ctx);
            }
        }
        self.receive(&ctx);

        egui::Panel::bottom("status")
            .exact_size(32.0)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_gray(22))
                    .inner_margin(6),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    if ui
                        .add_enabled(
                            !blocked && self.loading.is_none(),
                            egui::Button::new(text.open_folder()),
                        )
                        .clicked()
                    {
                        self.open_dialog = true;
                        ctx.request_repaint();
                    }
                    if self.loading.is_some() {
                        ui.label(text.loading());
                    } else if let Some(review) = &self.review {
                        let photo = &self.files[self.index];
                        let path = &photo.path;
                        if let Some(file) = path.file_name().and_then(|s| s.to_str()) {
                            if let Some(score) = review.score(file) {
                                draw_stars(ui, score);
                            } else {
                                ui.colored_label(Color32::GOLD, text.not_rated());
                            }
                        } else {
                            ui.colored_label(Color32::GOLD, text.unsupported_name());
                        }
                        ui.label(text.rated(self.rated, self.files.len()));
                        ui.label(if self.save_error.is_some() {
                            text.save_failed()
                        } else if self.saving {
                            text.saving()
                        } else if review.deadline().is_some() {
                            text.unsaved()
                        } else {
                            text.saved()
                        });
                        ui.separator();
                        ui.label(match review.input_mode() {
                            InputMode::OneIsBest => text.one_best(),
                            InputMode::FiveIsBest => text.five_best(),
                        });
                        ui.label(review.name());
                        ui.label(format!("{}/{}", self.index + 1, self.files.len()));
                        ui.label(text.timestamp(photo.taken_at));
                        ui.add(
                            egui::Label::new(path.file_name().unwrap().to_string_lossy())
                                .truncate(),
                        );
                    }
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::BLACK))
            .show(ui, |ui| {
                ui.centered_and_justified(|ui| match &self.display {
                    Display::Photo { texture, turns } => {
                        let rect = fitted_rect(ui.max_rect(), texture.resolution_vec2(), *turns);
                        // Screen coordinates grow downwards, so positive angles turn clockwise.
                        let angle = f32::from(*turns) * std::f32::consts::FRAC_PI_2;
                        egui::Image::new(texture)
                            .rotate(angle, egui::Vec2::splat(0.5))
                            .paint_at(ui, rect);
                    }
                    Display::Message(message) => {
                        ui.colored_label(Color32::WHITE, message);
                    }
                    Display::Loading(_) => {
                        ui.spinner();
                    }
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Neither launch path should request a native dialog on the first frame.
    #[test]
    fn startup_waits_for_explicit_folder_choice() {
        for folder in [None, Some(PathBuf::from("Photos"))] {
            let viewer = Viewer::new(Context::default(), folder.clone());
            assert!(!viewer.open_dialog);
            assert_eq!(viewer.initial_folder, folder);
            assert!(viewer.prompt.is_none());
            assert!(matches!(viewer.display, Display::Message(_)));
        }
    }

    /// Simulate key presses on a real texture, including held and modified keys.
    #[test]
    fn rotation_keys_wrap_and_ignore_repeat() {
        let ctx = Context::default();
        let texture = ctx.load_texture(
            "test",
            egui::ColorImage::filled([8, 4], Color32::WHITE),
            egui::TextureOptions::LINEAR,
        );
        let mut display = Display::Photo { texture, turns: 0 };
        let mut press = |modifiers, repeat| {
            let mut input = egui::InputState::default();
            input.events.push(egui::Event::Key {
                key: Key::R,
                physical_key: None,
                pressed: true,
                repeat,
                modifiers,
            });
            rotate(&mut display, &input);
            let Display::Photo { turns, .. } = &display else {
                unreachable!()
            };
            *turns
        };
        for expected in [1, 2, 3, 0] {
            assert_eq!(press(egui::Modifiers::NONE, false), expected);
        }
        assert_eq!(press(egui::Modifiers::SHIFT, false), 3);
        assert_eq!(press(egui::Modifiers::NONE, true), 3);
        assert_eq!(press(egui::Modifiers::CTRL, false), 3);
        assert_eq!(press(egui::Modifiers::NONE, false), 0);
    }

    /// A landscape image becomes height-limited on odd turns and stays centered.
    #[test]
    fn scaled_rotation_fits_viewport() {
        let bounds = egui::Rect::from_min_size(egui::pos2(10., 20.), egui::vec2(800., 600.));
        for turns in 0..4 {
            let rect = fitted_rect(bounds, egui::vec2(400., 200.), turns);
            assert_eq!(rect.center(), bounds.center());
            assert_eq!(
                rect.size(),
                if turns % 2 == 0 {
                    egui::vec2(800., 400.)
                } else {
                    egui::vec2(600., 300.)
                }
            );
        }
    }

    /// Checks ordinary steps, wraparound, and the empty and single-photo cases.
    #[test]
    fn navigation_wraps_in_both_directions() {
        assert_eq!(advance(0, 3, false), 2);
        assert_eq!(advance(2, 3, true), 0);
        assert_eq!(advance(1, 3, true), 2);
        assert_eq!(advance(1, 3, false), 0);
        assert_eq!(advance(0, 1, false), 0);
        assert_eq!(advance(0, 0, true), 0);
    }
}
