use super::*;
use crate::illustrator::{self, Choice, Import, Output, Source};

struct Job {
    path: PathBuf,
    refresh: bool,
    native: bool,
    rx: mpsc::Receiver<Result<Output, String>>,
}

#[derive(Default)]
pub(super) struct Panel {
    job: Option<Job>,
    choice: Option<(PathBuf, Choice)>,
    pub(super) layers: Option<Source>,
    error: Option<String>,
    retry: Option<PathBuf>,
}

impl CadApp {
    pub(super) fn ai_source(&self) -> Option<&Source> {
        self.artwork.as_ref()?.photo.as_ref()?.illustrator.as_ref()
    }

    pub(super) fn start_ai(
        &mut self,
        ctx: &egui::Context,
        path: PathBuf,
        config: Option<Source>,
        refresh: bool,
    ) {
        let limit = ctx.input(|i| i.max_texture_side);
        let (tx, rx) = mpsc::channel();
        let file = path.clone();
        let native = config.as_ref().is_some_and(|c| c.native);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(illustrator::load(&file, config.as_ref(), limit));
            ctx.request_repaint();
        });
        self.ai = Panel {
            job: Some(Job {
                path,
                refresh,
                native,
                rx,
            }),
            ..Default::default()
        };
    }

    pub(super) fn poll_ai(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.ai.job else { return };
        let result = match job.rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
            Err(_) => Err("El lector de Illustrator se interrumpió.".into()),
            Ok(result) => result,
        };
        let job = self.ai.job.take().unwrap();
        match result {
            Err(error) => {
                self.ai.error = Some(error);
                if !job.native && !job.refresh {
                    self.ai.retry = Some(job.path);
                }
            }
            Ok(Output::Choose(choice)) => self.ai.choice = Some((job.path, choice)),
            Ok(Output::Ready(data)) => {
                if job.refresh {
                    if self
                        .ai_source()
                        .is_none_or(|src| src.geometry != data.source.geometry)
                    {
                        self.ai.error =
                            Some("La imagen activa ha cambiado. Vuelve a abrir Capas AI.".into());
                        return;
                    }
                    self.attach_ai_photo(ctx, *data, true);
                    self.status = "Gráfica de Illustrator actualizada en 2D y 3D.".into();
                } else if self.confirm_replace() {
                    self.import_ai(ctx, *data);
                    self.record_recent_saved(&job.path);
                    self.last_project_path = Some(job.path);
                }
            }
        }
    }

    pub(super) fn import_ai(&mut self, ctx: &egui::Context, mut data: Import) {
        let inferred = data.inferred;
        let die = data.source.names[data.source.die].clone();
        self.replace_document(std::mem::take(&mut data.document));
        self.set_tool(Tool::Select);
        self.planar
            .ensure_updated_with_auto_base(&self.doc, None, true);
        self.preferred_base_pt = self.planar.base_face_id.and_then(|id| {
            let center = self.planar.faces[id].centroid;
            (self.planar.face_at_point(center) == Some(id)).then_some(center)
        });
        self.attach_ai_photo(ctx, data, false);
        let hinges = self.planar.hinges.len();
        self.view_mode = if self.planar.faces.is_empty() {
            ViewMode::Mode2D
        } else {
            ViewMode::Split
        };
        self.animation_cleared = hinges == 0;
        self.fold_progress = if hinges > 0 { 1.0 } else { 0.0 };
        self.ensure_mesh_3d();
        self.status = format!(
            "AI · {die} · {} trazos · {} caras · {hinges} bisagras · {}",
            self.doc.segments.len(),
            self.planar.faces.iter().filter(|f| !f.is_hole).count(),
            if inferred {
                "Hendidos estimados por geometría"
            } else {
                "Corte y hendido según el trazo"
            }
        );
        if self.planar.faces.is_empty() {
            self.ai.error = Some("Se importaron los vectores, pero no hay caras cerradas para el 3D. Revisa la capa y los extremos abiertos.".into());
        }
        self.clean_project = Some(self.project_signature());
    }

    fn attach_ai_photo(&mut self, ctx: &egui::Context, data: Import, refresh: bool) {
        let name = data
            .source
            .path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let (w, h) = data.image.dimensions();
        let pixels = data.image.into_raw();
        let color = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &pixels);
        let texture = ctx.load_texture(&name, color, egui::TextureOptions::LINEAR);
        if refresh {
            self.push_artwork_undo();
        } else {
            self.create_blank_artwork(ctx);
            self.artwork_undo.clear();
        }
        let art = self.artwork.as_mut().unwrap();
        if let Some(photo) = &mut art.photo {
            // Keep any manual alignment and all independent paint items.
            photo.texture = texture;
            photo.raw_rgba = pixels.into();
            photo.orig_w = w as usize;
            photo.orig_h = h as usize;
            photo.name = name.clone();
            photo.illustrator = Some(data.source);
        } else {
            art.opacity = 1.0;
            art.center = data.center;
            art.width_mm = data.size.x;
            art.height_mm = data.size.y;
            art.photo = Some(renderer_2d::PhotoLayer {
                illustrator: Some(data.source),
                texture,
                raw_rgba: pixels.into(),
                orig_w: w as usize,
                orig_h: h as usize,
                name: name.clone(),
                center: data.center,
                width_mm: data.size.x,
                height_mm: data.size.y,
                rotation_deg: 0.0,
                flip_x: false,
                flip_y: false,
            });
        }
        art.name = name;
        art.recomposite_pixels(&self.planar);
        self.mesh_3d_key = u64::MAX;
    }

    pub(super) fn show_ai_windows(&mut self, ctx: &egui::Context) {
        if self.ai.job.is_some() {
            egui::Window::new("Importando Illustrator")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Procesando vectores y textura…");
                        if ui.button("Descartar resultado").clicked() {
                            self.ai.job = None;
                        }
                    });
                });
        }
        if let Some(message) = &self.ai.error {
            let mut open = true;
            let mut retry = false;
            egui::Window::new("Adobe Illustrator").open(&mut open).default_width(420.).show(ctx, |ui| {
                ui.label(message);
                if self.ai.retry.is_some() {
                    ui.separator();
                    ui.label("Puedes abrir una copia temporal con Illustrator instalado. Revisa las imágenes vinculadas al terminar.");
                    retry = ui.button("Leer copia con Illustrator").clicked();
                }
            });
            if retry {
                if let Some(path) = self.ai.retry.take() {
                    self.start_ai(
                        ctx,
                        path,
                        Some(Source {
                            native: true,
                            ..Default::default()
                        }),
                        false,
                    );
                }
            } else if !open {
                self.ai.error = None;
                self.ai.retry = None;
            }
        }
        if let Some((_, choice)) = &mut self.ai.choice {
            let mut open = true;
            let mut accept = false;
            egui::Window::new("Importar desde Illustrator")
                .open(&mut open)
                .show(ctx, |ui| {
                    if choice.empty {
                        ui.label("La capa detectada está vacía o no tiene trazos en el PDF.");
                    }
                    if choice.pages > 1 {
                        ui.add(
                            egui::Slider::new(&mut choice.page, 0..=choice.pages - 1)
                                .custom_formatter(|n, _| format!("{}", n as usize + 1))
                                .text("Mesa de trabajo"),
                        );
                    }
                    ui.label("Elige la capa que contiene solo el troquel.");
                    egui::ComboBox::from_id_salt("ai_die")
                        .selected_text(&choice.names[choice.die])
                        .show_ui(ui, |ui| {
                            for (i, name) in choice.names.iter().enumerate() {
                                ui.selectable_value(&mut choice.die, i, name);
                            }
                        });
                    ui.label("Las demás capas visibles se usarán como textura.");
                    accept = ui.button("Importar").clicked();
                });
            if accept {
                let (path, choice) = self.ai.choice.take().unwrap();
                self.start_ai(
                    ctx,
                    path,
                    Some(Source {
                        names: choice.names,
                        die: choice.die,
                        page: choice.page,
                        native: choice.native,
                        ..Default::default()
                    }),
                    false,
                );
            } else if !open {
                self.ai.choice = None;
            }
        }
        if self.ai_source().is_none() {
            self.ai.layers = None;
        }
        if let Some(src) = &mut self.ai.layers {
            let mut open = true;
            let mut apply = false;
            egui::Window::new("Capas AI").open(&mut open).default_width(320.).show(ctx, |ui| {
                ui.strong(format!("Mesa {} · Gráfica exterior", src.page + 1));
                ui.label(format!("{} trazos · {} caras · {} bisagras", self.doc.segments.len(),
                    self.planar.faces.iter().filter(|f| !f.is_hole).count(), self.planar.hinges.len()));
                ui.label("Elige qué capas se imprimen sobre el troquel 2D y 3D.");
                ui.separator();
                egui::ScrollArea::vertical().max_height(310.).show(ui, |ui| {
                    for (i, (name, on)) in src.names.iter().zip(&mut src.visible).enumerate() {
                        if i == src.die {
                            ui.strong(format!("{name} · vectores CAD"));
                        } else {
                            ui.checkbox(on, name);
                        }
                    }
                });
                ui.separator();
                ui.label("Se vuelve a leer la gráfica guardada en el AI. Se conservan el troquel y los pliegues editados aquí.");
                let label = if src.native { "Actualizar con Illustrator (copia temporal)" } else { "Actualizar textura desde AI" };
                apply = ui.button(label).clicked();
            });
            if apply {
                let mut path = src.path.clone();
                if !path.is_file() {
                    let Some(file) = rfd::FileDialog::new()
                        .set_title("Localizar AI original")
                        .add_filter("Illustrator", &["ai"])
                        .pick_file()
                    else {
                        return;
                    };
                    path = file;
                }
                let config = self.ai.layers.take();
                self.start_ai(ctx, path, config, true);
            } else if !open {
                self.ai.layers = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layered_ai_roundtrip_keeps_cad_registered_with_texture_and_mesh() {
        // Use the AI reader runtime to create a layered fixture without customer artwork.
        let file = std::env::temp_dir().join(format!("prueba diseño {}.ai", std::process::id()));
        let fixture = r#"
import sys
import pymupdf as pdf
d = pdf.open()
p = d.new_page(width=320, height=240)
art = d.add_ocg("Arte")
hidden = d.add_ocg("Oculta", on=False)
die = d.add_ocg("TrOqUeL", on=False)
p.draw_rect((25, 30, 200, 125), color=None, fill=(0, 1, 0), oc=art)
p.draw_rect((25, 30, 200, 125), color=None, fill=(1, 0, 0), oc=hidden)
p.draw_rect((40, 45, 184, 117), color=(0, 0.7, 1), width=4, oc=die)
p.draw_line((112, 45), (112, 117), color=(1, 0, 1), width=4, oc=die)
d.save(sys.argv[1])
"#;
        let result = illustrator::python()
            .args(["-I", "-c", fixture])
            .arg(&file)
            .output()
            .expect("La prueba de importación AI requiere Python 3 con PyMuPDF");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let Output::Ready(data) = illustrator::load(&file, None, 640).unwrap() else {
            panic!()
        };
        let mut app = CadApp::default();
        let ctx = egui::Context::default();
        app.import_ai(&ctx, *data);
        assert_eq!(app.doc.segments.len(), 5);
        assert!(app
            .doc
            .segments
            .iter()
            .all(|s| s.effective_rgb() == s.kind.default_rgb()));
        assert_eq!(
            app.doc
                .segments
                .iter()
                .filter(|s| s.kind == StrokeKind::Fold)
                .count(),
            1
        );
        assert_eq!(app.fold_progress, 1.0);
        assert_eq!(app.planar.hinges.len(), 1);
        assert_eq!(app.cached_mesh_3d.folded_count, 2);
        let (min, max) = app.planar.bbox.unwrap();
        assert!((max.x - min.x - 50.8).abs() < 1e-6);
        assert!((max.y - min.y - 25.4).abs() < 1e-6);
        let art = app.artwork.as_ref().unwrap();
        assert!(art.uses_direct_photo_3d());
        let photo = art.photo.as_ref().unwrap();
        // Exactly at the magenta crease: only the green artwork should be visible.
        assert_eq!(photo.sample_world(Vec2::ZERO), Some([0, 255, 0, 255]));
        let mut config = app.ai_source().unwrap().clone();
        assert!(!config.visible[config.die]);
        config.visible.fill(false);
        let Output::Ready(update) = illustrator::load(&file, Some(&config), 640).unwrap() else {
            panic!()
        };
        let mut changed = config.clone();
        changed.geometry = "different".into();
        assert!(illustrator::load(&file, Some(&changed), 640).is_err());
        std::fs::remove_file(&file).unwrap();
        let doc = app.doc.snapshot();
        app.attach_ai_photo(&ctx, *update, true);
        assert_eq!(doc, app.doc.snapshot());
        assert!(app.has_unsaved_changes());
        assert!(app
            .artwork
            .as_ref()
            .unwrap()
            .effective_3d_rgba()
            .0
            .chunks_exact(4)
            .all(|p| p[3] == 0));
        app.undo_artwork(&ctx);
        let json = serde_json::to_vec(&app.project()).unwrap();
        let mut restored = CadApp::default();
        restored.restore_project(&ctx, serde_json::from_slice(&json).unwrap());
        assert_eq!(restored.doc.snapshot(), doc);
        assert_eq!(restored.ai_source().unwrap().names, config.names);
        assert!(restored.ai_source().unwrap().path.as_os_str().is_empty());
        restored.ensure_mesh_3d();
        assert_eq!(restored.cached_mesh_3d.folded_count, 2);
        assert_eq!(
            restored
                .artwork
                .as_ref()
                .unwrap()
                .photo
                .as_ref()
                .unwrap()
                .sample_world(Vec2::ZERO),
            Some([0, 255, 0, 255])
        );
    }
}
