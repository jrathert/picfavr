//! PicFavr Collect has no active reviewer and never writes ratings.
use crate::aggregation::{Column, Summary};
use crate::copying::Batch;
use eframe::egui::{self, Align, Context, Key, Layout, TextureHandle};
use egui_extras::{Column as Width, TableBuilder};
use picfavr::Loading;
use picfavr::language::current;
use picfavr::photos::{self, Preview, Request};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

/// One pending hover preview and a bounded cache of textures and decode errors.
struct Thumbnails {
    requests: Sender<Request>,
    pending: Option<(PathBuf, Receiver<Preview>)>,
    cache: VecDeque<(PathBuf, Result<TextureHandle, String>)>,
}

impl Thumbnails {
    /// Dropping the receiver also discards a late reply from the previous folder.
    fn clear(&mut self) {
        self.pending = None;
        self.cache.clear();
    }

    /// Only start decoding once egui actually opens the tooltip. Reuse up to
    /// 24 textures, keeping the most recently viewed ones at the front.
    fn show(&mut self, ui: &mut egui::Ui, path: &Path) {
        if let Some(index) = self.cache.iter().position(|(p, _)| p == path) {
            let entry = self.cache.remove(index).unwrap();
            self.cache.push_front(entry);
        } else {
            if self.pending.as_ref().is_none_or(|(p, _)| p != path) {
                let (reply, rx) = mpsc::channel();
                let request = Request {
                    path: path.into(),
                    max_side: 400,
                    reply,
                };
                if self.requests.send(request).is_err() {
                    self.requests = photos::loader(ui.ctx().clone());
                    ui.label(current().preview_error());
                    return;
                }
                self.pending = Some((path.into(), rx));
            }
            let result = match self.pending.as_ref().unwrap().1.try_recv() {
                Ok(result) => result
                    .map(|image| {
                        ui.ctx()
                            .load_texture("thumbnail", image, egui::TextureOptions::LINEAR)
                    })
                    .map_err(|error| format!("{}: {error}", current().preview_error())),
                Err(TryRecvError::Empty) => {
                    ui.spinner();
                    return;
                }
                Err(TryRecvError::Disconnected) => {
                    self.requests = photos::loader(ui.ctx().clone());
                    Err(current().preview_error().into())
                }
            };
            self.pending = None;
            self.cache.push_front((path.into(), result));
            self.cache.truncate(24);
        }
        match &self.cache[0].1 {
            Ok(texture) => {
                let size = texture.resolution_vec2();
                ui.image((texture.id(), size * (300.0 / size.y).min(1.0)));
            }
            Err(message) => {
                ui.label(message);
            }
        }
    }
}

/// File-level progress for the active batch. `done` includes failed attempts.
struct Progress {
    total: usize,
    done: usize,
    errors: Vec<String>,
    replies: Receiver<Result<(), String>>,
}

/// The organizer's window state. Reopening a folder refreshes its snapshot
/// of saved ratings and starts a fresh selection.
pub struct Results {
    loading: Option<Loading<Summary>>,
    pending_folder: PathBuf,
    folder: Option<PathBuf>,
    pick_folder: bool,
    summary: Summary,
    sort: (Column, bool),
    thumbs: Thumbnails,
    progress: Option<Progress>,
    notice: Option<(String, Vec<String>)>,
}

impl Results {
    /// Scan a supplied folder immediately. Otherwise wait for Open folder or Ctrl+O.
    pub fn new(ctx: Context, folder: Option<PathBuf>) -> Self {
        ctx.set_theme(egui::Theme::Dark);
        ctx.global_style_mut(|s| s.interaction.tooltip_delay = 0.3);
        let mut app = Self {
            loading: None,
            pending_folder: PathBuf::new(),
            folder: None,
            pick_folder: false,
            summary: Summary::default(),
            sort: (Column::Average, false),
            thumbs: Thumbnails {
                requests: photos::loader(ctx),
                pending: None,
                cache: VecDeque::new(),
            },
            progress: None,
            notice: None,
        };
        if let Some(path) = folder {
            app.open(path);
        }
        app
    }

    /// Read photo dates and reviewer files together on a worker.
    fn open(&mut self, folder: PathBuf) {
        self.loading = Some(Loading::start(folder.clone(), Summary::load));
        self.pending_folder = folder;
    }

    /// Keep the previous selection if a different folder cannot be opened.
    fn finish_scan(&mut self, ctx: &Context) {
        let Some(result) = Loading::poll(&mut self.loading, ctx) else {
            return;
        };
        let folder = std::mem::take(&mut self.pending_folder);
        match result {
            Ok(summary) => {
                self.folder = Some(folder);
                self.summary = summary;
                self.thumbs.clear();
                self.sort = (Column::Average, false);
            }
            Err(e) => {
                self.notice = Some((
                    current().folder_error().into(),
                    vec![format!("{}: {e}", folder.display())],
                ))
            }
        }
    }

    /// Render only the rows visible in the scroll area. Collect click events
    /// first so a sort cannot change which photo belongs to an in-flight click.
    fn table(&mut self, ui: &mut egui::Ui, selected: usize) {
        // Let the row receive clicks even when the pointer is over label text.
        ui.style_mut().interaction.selectable_labels = false;
        let text = current();
        let total = self.summary.rows.len();
        let mut sort_by = None;
        let mut clicked = None;
        let mut all = selected == total;
        TableBuilder::new(ui)
            .striped(true)
            .sense(egui::Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Width::exact(26.0))
            .column(Width::remainder().clip(true))
            .column(Width::exact(160.0))
            .columns(Width::exact(116.0), 3)
            .header(32.0, |mut header| {
                header.col(|ui| {
                    let check = egui::Checkbox::without_text(&mut all)
                        .indeterminate(selected > 0 && selected < total);
                    if ui.add(check).clicked() {
                        self.summary.select_all(all);
                    }
                });
                for (column, title) in [
                    (Column::Filename, text.filename()),
                    (Column::Date, text.date()),
                    (Column::Count, text.ratings()),
                    (Column::Sum, text.sum()),
                    (Column::Average, text.average()),
                ] {
                    header.col(|ui| {
                        let layout = if column == Column::Filename {
                            Layout::left_to_right(Align::Center)
                        } else {
                            Layout::right_to_left(Align::Center)
                        };
                        ui.with_layout(layout, |ui| {
                            let response = ui.button(title);
                            if response.clicked() {
                                sort_by = Some(column);
                            }
                            if column == self.sort.0 {
                                // Draw the arrow: the bundled fonts lack some arrow glyphs.
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(10.0, 10.0),
                                    egui::Sense::hover(),
                                );
                                let center = rect.center();
                                let dy = if self.sort.1 { -3.0 } else { 3.0 };
                                ui.painter().add(egui::Shape::convex_polygon(
                                    vec![
                                        center + egui::vec2(-5.0, -dy),
                                        center + egui::vec2(5.0, -dy),
                                        center + egui::vec2(0.0, dy),
                                    ],
                                    ui.visuals().text_color(),
                                    egui::Stroke::NONE,
                                ));
                            }
                        });
                    });
                }
            })
            .body(|body| {
                body.rows(28.0, total, |mut row| {
                    let index = row.index();
                    let photo = &self.summary.rows[index];
                    row.set_selected(photo.selected);
                    let mut checked = photo.selected;
                    row.col(|ui| {
                        if ui.add(egui::Checkbox::without_text(&mut checked)).clicked() {
                            clicked = Some(index);
                        }
                    });
                    row.col(|ui| {
                        let filename = ui.add(
                            egui::Label::new(photo.path.file_name().unwrap().to_string_lossy())
                                .truncate(),
                        );
                        // Only the hovered label may request a preview.
                        egui::Tooltip::for_enabled(&filename)
                            .at_pointer()
                            .width(410.0)
                            .show(|ui| self.thumbs.show(ui, &photo.path));
                    });
                    for value in [
                        text.timestamp(photo.taken_at),
                        photo.count.to_string(),
                        photo.sum.to_string(),
                        photo
                            .average()
                            .map_or_else(|| "—".into(), |a| text.decimal(a)),
                    ] {
                        row.col(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(value);
                            });
                        });
                    }
                    if row.response().clicked() {
                        clicked = Some(index);
                    }
                });
            });
        if let Some(index) = clicked {
            self.summary
                .toggle(index, ui.ctx().input(|i| i.modifiers.shift));
            ui.ctx().request_repaint();
        }
        if let Some(column) = sort_by {
            let ascending = if column == self.sort.0 {
                !self.sort.1
            } else {
                matches!(column, Column::Filename | Column::Date)
            };
            self.sort = (column, ascending);
            self.summary.sort(column, ascending);
            ui.ctx().request_repaint();
        }
    }

    /// Ask once about all conflicting filenames, then move the batch to a worker.
    fn copy(&mut self, ctx: &Context, frame: &eframe::Frame) {
        let Some(folder) = &self.folder else { return };
        let sources: Vec<_> = self
            .summary
            .rows
            .iter()
            .filter(|r| r.selected)
            .map(|r| r.path.clone())
            .collect();
        let total = sources.len();
        if total == 0 {
            return;
        }
        let Some(target) = rfd::FileDialog::new()
            .set_parent(frame)
            .set_title(current().destination())
            .pick_folder()
        else {
            return;
        };
        let batch = match Batch::plan(folder, &target, sources) {
            Ok(batch) => batch,
            Err(e) => {
                self.notice = Some((current().copy_error().into(), vec![e.to_string()]));
                return;
            }
        };
        let conflicts = batch.conflicts();
        if conflicts > 0 {
            let answer = rfd::MessageDialog::new()
                .set_parent(frame)
                .set_title(current().replace())
                .set_level(rfd::MessageLevel::Warning)
                .set_description(current().confirm(&target, total, conflicts))
                .set_buttons(rfd::MessageButtons::OkCancel)
                .show();
            if answer != rfd::MessageDialogResult::Ok {
                return;
            }
        }
        let (tx, replies) = mpsc::channel();
        self.progress = Some(Progress {
            total,
            done: 0,
            errors: Vec::new(),
            replies,
        });
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            batch.run(|result| {
                let _ = tx.send(result);
                ctx.request_repaint();
            });
        });
    }

    /// Drain ready messages without waiting for disk I/O. Report every failure.
    fn update_progress(&mut self) {
        let Some(p) = &mut self.progress else { return };
        while p.done < p.total {
            match p.replies.try_recv() {
                Ok(Ok(())) => {}
                Ok(Err(message)) => p.errors.push(message),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    p.errors.push(current().worker_stopped().into());
                    p.done += 1;
                    break;
                }
            }
            p.done += 1;
        }
        let title = current().copied(p.done.saturating_sub(p.errors.len()), p.total);
        self.notice = Some((title, std::mem::take(&mut p.errors)));
        self.progress = None;
    }
}

impl eframe::App for Results {
    /// Keep a running batch alive even if the user requests window closure.
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if self.progress.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        self.update_progress();
    }

    /// Fixed controls surround a scrolling table. Modal reports block shortcuts.
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let text = current();
        self.finish_scan(&ctx);
        let ready = self.progress.is_none() && self.notice.is_none() && self.loading.is_none();
        if ready {
            if (std::mem::take(&mut self.pick_folder)
                || ctx.input(|i| i.modifiers.command && i.key_pressed(Key::O)))
                && let Some(path) = rfd::FileDialog::new()
                    .set_parent(frame)
                    .set_title(text.open_folder())
                    .pick_folder()
            {
                self.open(path);
                ctx.request_repaint();
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::A)) {
                self.summary.select_all(true);
            }
        }
        let ready = ready && self.loading.is_none();
        let total = self.summary.rows.len();
        let selected = self.summary.rows.iter().filter(|r| r.selected).count();
        let rated = self.summary.rows.iter().filter(|r| r.count > 0).count();
        let mut copy = ready && ctx.input(|i| i.modifiers.is_none() && i.key_pressed(Key::C));
        egui::Panel::top("folders").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(ready, egui::Button::new(text.open_folder()))
                    .clicked()
                {
                    self.pick_folder = true;
                    ctx.request_repaint();
                }
                if self.loading.is_some() {
                    ui.label(text.loading());
                } else if let Some(folder) = &self.folder {
                    ui.add(egui::Label::new(folder.display().to_string()).truncate());
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(text.summary(total, self.summary.reviewers, rated));
                if !self.summary.warnings.is_empty()
                    && ui
                        .add_enabled(
                            ready,
                            egui::Button::new(
                                egui::RichText::new(text.warnings()).color(egui::Color32::GOLD),
                            ),
                        )
                        .clicked()
                {
                    self.notice = Some((text.skipped().into(), self.summary.warnings.clone()));
                }
            });
            ui.add_space(4.0);
        });
        egui::Panel::bottom("selection").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(text.selected(selected, total));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(p) = &self.progress {
                        ui.add(
                            egui::ProgressBar::new(p.done as f32 / p.total as f32)
                                .text(text.copying(p.done, p.total)),
                        );
                    } else {
                        copy |= ui
                            .add_enabled(
                                ready && selected > 0,
                                egui::Button::new(text.copy_selected()),
                            )
                            .clicked();
                    }
                });
            });
            ui.add_space(6.0);
        });
        egui::CentralPanel::default().show(ui, |ui| {
            if self.loading.is_some() {
                return;
            }
            if total == 0 {
                ui.centered_and_justified(|ui| {
                    ui.label(if self.folder.is_some() {
                        text.no_photos()
                    } else {
                        text.choose_results()
                    });
                });
            } else {
                ui.add_enabled_ui(ready, |ui| self.table(ui, selected));
            }
        });
        if copy && self.notice.is_none() {
            self.copy(&ctx, frame);
            ctx.request_repaint();
        }
        if let Some((title, messages)) = &self.notice {
            let dialog = egui::Modal::new(egui::Id::unique("report")).show(&ctx, |ui| {
                ui.set_width(440.0);
                ui.heading(title);
                egui::ScrollArea::vertical()
                    .max_height(190.0)
                    .show(ui, |ui| {
                        for message in messages {
                            ui.label(message);
                        }
                    });
                ui.button(text.ok()).clicked()
            });
            if dialog.inner || dialog.should_close() || ctx.input(|i| i.key_pressed(Key::Enter)) {
                self.notice = None;
            }
        }
    }
}

/// A launch without arguments should leave Collect idle until the user chooses a folder.
#[test]
fn startup_without_folder_waits_for_user() {
    let app = Results::new(Context::default(), None);
    assert!(!app.pick_folder);
    assert!(app.folder.is_none());
    assert!(app.loading.is_none());
    assert!(app.summary.rows.is_empty());
}

/// Exercise the actual egui table with pointer input and no native window.
#[test]
fn table_clicks_and_hover() {
    use egui::{Event, Modifiers, PointerButton, pos2};
    let dir = tempfile::tempdir().unwrap();
    for name in ["a.png", "b.png", "c.png"] {
        image::RgbImage::new(8, 8)
            .save(dir.path().join(name))
            .unwrap();
    }
    let ctx = Context::default();
    let mut app = Results::new(ctx.clone(), None);
    app.summary = Summary::load(dir.path()).unwrap();
    // Control the reply time so a fast decoder cannot hide duplicate requests.
    let (tx, requests) = mpsc::channel();
    app.thumbs.requests = tx;
    let mut time = 0.0;
    let mut frame = |app: &mut Results, mut events: Vec<Event>, modifiers| {
        time += 0.2;
        events.insert(0, Event::ModifiersChanged(modifiers));
        let input = egui::RawInput {
            time: Some(time),
            events,
            screen_rect: Some(egui::Rect::from_min_size(
                pos2(0., 0.),
                egui::vec2(800., 500.),
            )),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            let count = app.summary.rows.iter().filter(|r| r.selected).count();
            app.table(ui, count);
        })
    };
    frame(&mut app, vec![], Modifiers::NONE);
    frame(&mut app, vec![], Modifiers::NONE);
    for (x, y, modifiers) in [(12., 50., Modifiers::NONE), (58., 114., Modifiers::SHIFT)] {
        let pos = pos2(x, y);
        frame(&mut app, vec![Event::PointerMoved(pos)], modifiers);
        for pressed in [true, false] {
            frame(
                &mut app,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers,
                }],
                modifiers,
            );
        }
    }
    assert!(app.summary.rows.iter().all(|r| r.selected));
    // Rest in the blank part of the filename column.
    frame(
        &mut app,
        vec![Event::PointerMoved(pos2(300., 82.))],
        Modifiers::NONE,
    );
    for _ in 0..5 {
        frame(&mut app, vec![], Modifiers::NONE);
    }
    assert!(requests.try_recv().is_err());
    frame(
        &mut app,
        vec![Event::PointerMoved(pos2(58., 82.))],
        Modifiers::NONE,
    );
    for _ in 0..5 {
        frame(&mut app, vec![], Modifiers::NONE);
    }
    let request = requests.try_recv().unwrap();
    assert_eq!(request.path, dir.path().join("b.png"));
    let image = photos::preview(&request.path, request.max_side).unwrap();
    request.reply.send(Ok(image)).unwrap();
    frame(&mut app, vec![], Modifiers::NONE);
    let output = frame(&mut app, vec![], Modifiers::NONE);
    assert!(app.thumbs.pending.is_none());
    assert!(requests.try_recv().is_err());
    let texture = app.thumbs.cache[0].1.as_ref().unwrap().id();
    let painted = |output: egui::FullOutput| {
        ctx.tessellate(output.shapes, output.pixels_per_point).iter().any(|p| {
            matches!(&p.primitive, egui::epaint::Primitive::Mesh(mesh) if mesh.texture_id == texture)
        })
    };
    assert!(painted(output));
    frame(
        &mut app,
        vec![Event::PointerMoved(pos2(300., 82.))],
        Modifiers::NONE,
    );
    assert!(!painted(frame(&mut app, vec![], Modifiers::NONE)));
}
