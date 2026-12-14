use super::*;
use std::fs;

fn tray_with_hinges() -> CadApp {
    let mut app = CadApp::default();
    app.view_mode = ViewMode::Split;
    app.replace_document(
        io_cad::import_svg(include_str!("../../ejemplos/Bandeja-ASTRA.svg")).unwrap(),
    );
    app.ensure_mesh_3d();
    app.fold_pick_mode = FoldPickMode::ManualFold;
    app.animation_cleared = true;
    app.manual_fold_enabled = true;
    app
}

#[test]
fn manual_creation_overlap_and_one_undo_per_gesture() {
    let mut app = tray_with_hinges();
    let axes = app.cached_mesh_3d.hinges_3d.clone();
    app.handle_3d_hinge_pick(axes[0]);
    assert_eq!(app.fold_tracks[0].keyframes.len(), 1);
    assert_eq!(app.fold_tracks[0].eval_deg(1.0), 0.0);
    assert!(app.undo_fold());
    assert!(app.manual_fold_pts.is_empty() && app.fold_order_pts.is_empty());
    assert!(app.redo_fold());
    app.fold_progress = 0.8;
    let before = app.fold_undo_stack.len();
    for angle in [15., 37., 90.] {
        app.apply_viewport_3d_result(viewport_3d::Viewport3DResult {
            fold_edit_started: angle == 15.,
            set_active_step_signed_angle: Some(angle),
            ..Default::default()
        });
    }
    assert_eq!(app.fold_undo_stack.len(), before + 1);
    assert_eq!(app.fold_tracks[0].keyframes.len(), 2);
    let ctx = egui::Context::default();
    app.apply_history(&ctx, false);
    assert_eq!(app.fold_tracks[0].keyframes.len(), 1);
    app.apply_history(&ctx, true);
    let first = app.fold_tracks[0].keyframes.clone();
    app.fold_progress = 0.30;
    app.handle_3d_hinge_pick(axes[1]);
    assert_eq!(app.fold_progress, 0.30);
    assert_eq!(app.fold_tracks[1].keyframes[0].t, 0.15);
    app.fold_progress = 1.20;
    app.apply_active_step_signed_angle(-90.);
    assert_eq!(app.fold_tracks[0].keyframes, first);
    assert_eq!(app.fold_tracks[1].keyframes.len(), 2);
    assert!((app.fold_tracks[0].eval_deg(0.30) - 67.5).abs() < 1e-6);
    assert!((app.fold_tracks[1].eval_deg(0.30) + 30.).abs() < 1e-6);
    app.handle_3d_hinge_pick(axes[0]);
    assert_eq!(app.fold_tracks.len(), 2);
    assert_eq!(app.selected_fold_track, Some(0));
    assert_eq!(app.fold_progress, 1.20);
}

#[test]
fn six_hundred_frames_keep_adjacent_keys_and_restore_selection_on_undo() {
    let mut app = tray_with_hinges();
    app.fold_total_frames = 600;
    let first = app.cached_mesh_3d.hinges_3d[0];
    app.handle_3d_hinge_pick(first);
    for frame in 1..=4 {
        app.fold_progress = frame as f64 / 300.;
        app.apply_active_step_signed_angle(frame as f64);
    }
    assert_eq!(app.fold_tracks[0].keyframes.len(), 5);
    app.selected_keyframes = vec![(0, 1), (0, 3), (0, 3)];
    app.delete_selected_keyframes();
    let angles = app.fold_tracks[0]
        .keyframes
        .iter()
        .map(|k| k.angle_deg)
        .collect::<Vec<_>>();
    assert_eq!(angles, [0., 2., 4.]);
    assert!(app.undo_fold());
    assert_eq!(app.fold_tracks[0].keyframes.len(), 5);
    assert_eq!(app.selected_keyframes.len(), 3);
    app.apply_viewport_3d_result(viewport_3d::Viewport3DResult {
        set_frames: Some(20),
        fold_edit_started: true,
        ..Default::default()
    });
    assert!(app.undo_fold());
    assert_eq!(app.fold_total_frames, 600);
}

#[test]
fn remove_multiple_tracks_without_changing_the_other_hinge() {
    let mut app = tray_with_hinges();
    let axes = app.cached_mesh_3d.hinges_3d.clone();
    for &axis in &axes {
        app.handle_3d_hinge_pick(axis);
    }
    app.selected_fold_track = Some(2);
    app.selected_keyframes = vec![(1, 0), (0, 0)];
    assert!(app.delete_selected_keyframes());
    assert_eq!(app.selected_fold_track, Some(0));
    assert_eq!(app.fold_tracks[0].hinge_pt, Some(axes[2].mid_2d));
    assert_eq!(app.manual_fold_pts.len(), 2);
    assert_eq!(app.fold_order_pts.len(), 2);
    assert!(app.undo_fold());
    assert_eq!(app.fold_tracks.len(), 4);
    assert_eq!(app.selected_fold_track, Some(2));
}

#[test]
fn zero_key_on_rerooted_base_stays_flat_through_rotation_and_flip() {
    let mut app = tray_with_hinges();
    let support = app.cached_mesh_3d.hinges_3d[0].child_face_id;
    app.set_support_face_by_id(support, None);
    let base = app.planar.base_face_id.unwrap();
    app.fold_progress = 0.70;
    app.handle_3d_face_pick(base, None);
    assert_eq!(app.fold_tracks.len(), 1);
    assert_eq!(app.resolve_keyframe_tracks()[0].0, support);
    for (rotation, horizontal, vertical) in [
        (0, false, false),
        (1, false, false),
        (0, true, false),
        (0, false, true),
    ] {
        if rotation != 0 || horizontal || vertical {
            app.transform_dieline(rotation, horizontal, vertical);
        }
        app.ensure_mesh_3d();
        let mid = app.fold_tracks[0].hinge_pt.unwrap();
        let h = app
            .cached_mesh_3d
            .hinges_3d
            .iter()
            .find(|h| h.mid_2d.dist(mid) < 1e-6)
            .unwrap();
        assert!(h.current_angle_deg.abs() < 1e-6);
        assert_eq!(app.fold_progress, 0.70);
    }
}

#[test]
fn history_limit_and_negative_only_reset() {
    let mut app = tray_with_hinges();
    app.manual_fold_enabled = false;
    app.negative_fold_pts.push(Vec2::ZERO);
    app.action_reset_total_3d();
    assert!(app.undo_fold());
    assert_eq!(app.negative_fold_pts.len(), 1);
    for _ in 0..110 {
        app.push_fold_undo();
    }
    assert_eq!(app.fold_undo_stack.len(), 100);
    assert!(!app.redo_fold());
}

#[test]
fn fast_file_shortcuts_use_keydown_modifiers_and_respect_copy_mode() {
    let press = |key, modifiers, pressed, repeat| egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat,
        modifiers,
    };
    for key in [Key::O, Key::S] {
        let down = press(key, egui::Modifiers::CTRL, true, false);
        let up = press(key, egui::Modifiers::NONE, false, false);
        assert_eq!(CadApp::project_shortcut(&[down, up]), Some(key));
        for modifiers in [
            egui::Modifiers::NONE,
            egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
            egui::Modifiers::CTRL | egui::Modifiers::ALT,
        ] {
            assert_eq!(
                CadApp::project_shortcut(&[press(key, modifiers, true, false)]),
                None
            );
        }
        let held = press(key, egui::Modifiers::CTRL, true, true);
        assert_eq!(CadApp::project_shortcut(&[held]), None);
    }
}

#[test]
fn imported_tray_folds_from_cached_2d_and_preserves_manual_reset() {
    let svg = r##"<svg width="300mm" viewBox="0 0 300 200">
        <path stroke="#005cc5" d="M50 0H250V50H300V150H250V200H50V150H0V50H50Z"/>
        <path stroke="#e52222" d="M50 50H250V150H50Z"/>
    </svg>"##;
    let mut app = CadApp::default();
    app.replace_document(io_cad::import_svg(svg).unwrap());
    app.spatial.ensure_fresh(&app.doc);
    assert_eq!((app.spatial.cut_mm, app.spatial.fold_mm), (1000.0, 600.0));
    app.planar
        .ensure_updated_with_auto_base(&app.doc, None, false);
    assert_eq!(app.planar.faces.len(), 5);
    assert_eq!(app.planar.hinges.len(), 4);
    assert!(app.planar.base_face_id.is_none());
    app.view_mode = ViewMode::Split;
    app.fold_progress = 1.0;
    app.ensure_mesh_3d();
    let height = |app: &CadApp| {
        app.cached_mesh_3d
            .tris
            .iter()
            .flat_map(|t| [t.a.z, t.b.z, t.c.z])
            .fold(0.0, f64::max)
    };
    assert!(app.planar.base_face_id.is_some());
    // By default, 3D has NO automatic animation: even at fold_progress = 1.0 the tray stays flat!
    assert!(
        height(&app) < 3.0,
        "By default 3D must stay flat without automatic animation, got Z = {}",
        height(&app)
    );
    // Explicitly triggering 'Animación automática' activates coherent folding to 90°!
    app.action_auto_animate_3d();
    app.fold_progress = 1.0;
    app.ensure_mesh_3d();
    assert!((49.0..53.0).contains(&height(&app)), "Z = {}", height(&app));
    app.action_reset_total_3d();
    app.fold_progress = 1.0;
    app.ensure_mesh_3d();
    assert!(height(&app) < 3.0);
}

#[test]
fn changes_are_detected_beyond_the_geometry_revision() {
    let mut app = CadApp::default();
    assert!(!app.has_unsaved_changes());
    app.load_template_doc(templates::generate_b1_box(&B1Params::default()), "B1");
    assert!(!app.has_unsaved_changes());
    app.fold_progress = 0.6;
    assert!(!app.has_unsaved_changes());
    app.board_thickness_mm = 5.0;
    assert!(app.has_unsaved_changes());
    app.clean_project = Some(app.project_signature());
    app.negative_fold_pts.push(Vec2::ZERO);
    assert!(app.has_unsaved_changes());
    app.clean_project = Some(app.project_signature());
    app.doc.add_text(Vec2::ZERO, "A".into(), 5.0, [0; 3]);
    assert!(app.has_unsaved_changes());
}

#[test]
fn project_roundtrip_preserves_editable_artwork_and_folds() {
    let ctx = egui::Context::default();
    let mut app = CadApp::default();
    app.load_template_doc(templates::generate_b1_box(&B1Params::default()), "B1");
    app.fold_progress = 0.75;
    app.fold_total_frames = 180;
    app.board_material = BoardMaterial::WhiteKraft;
    app.board_thickness_mm = 3.0;
    app.support_face_pt = Some(app.planar.faces[0].centroid);
    app.fold_tracks.push(FoldTrack {
        pt: app.planar.faces[1].centroid,
        hinge_pt: None,
        keyframes: vec![fold_3d::FoldKeyframe {
            t: 0.5,
            angle_deg: 66.0,
        }],
        awaiting_initial_angle: false,
    });
    app.create_blank_artwork(&ctx);
    let art = app.artwork.as_mut().unwrap();
    art.items.push(renderer_2d::PaintItem {
        kind: renderer_2d::PaintItemKind::Text {
            pos: Vec2::ZERO,
            text: "Caja nº 1".into(),
            height_mm: 12.0,
        },
        rgba: [255, 0, 0, 255],
        rotation_deg: 30.0,
    });
    art.pixels[10] = 123;
    let path = std::env::temp_dir().join(format!("tv2-{}-prueba-ñ.tv2.json", std::process::id()));
    project::save(&path, &app.project()).unwrap();
    // Older builds must still recognize the document fields at the top level.
    let old: Document = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(old.snapshot(), app.doc.snapshot());
    let saved = project::load(&path, 8192).unwrap();
    fs::remove_file(path).unwrap();
    let mut restored = CadApp::default();
    restored.restore_project(&ctx, saved);
    assert_eq!(restored.doc.snapshot(), app.doc.snapshot());
    assert_eq!(restored.planar.base_face_id, app.planar.base_face_id);
    assert_eq!(restored.fold_progress, app.fold_progress);
    assert_eq!(restored.fold_total_frames, app.fold_total_frames);
    assert_eq!(restored.board_material, app.board_material);
    assert_eq!(restored.board_thickness_mm, app.board_thickness_mm);
    assert_eq!(restored.support_face_pt, app.support_face_pt);
    assert_eq!(
        restored.fold_tracks[0].keyframes,
        app.fold_tracks[0].keyframes
    );
    let art = restored.artwork.as_ref().unwrap();
    assert_eq!(art.pixels[10], 123);
    assert_eq!(art.items.len(), 1);
    assert!(restored
        .build_animated_glb_bytes()
        .unwrap()
        .starts_with(b"glTF"));
}

#[test]
fn replacing_same_revision_refreshes_hits_faces_and_mesh() {
    let mut app = CadApp::default();
    app.view_mode = ViewMode::Split;
    let rectangle = |width| {
        let mut doc = Document::new();
        geometry::add_rectangle(
            &mut doc,
            Vec2::ZERO,
            Vec2::new(width, 50.0),
            StrokeKind::Cut,
            None,
        )
        .unwrap();
        doc
    };
    app.load_template_doc(rectangle(100.0), "primero");
    app.ensure_mesh_3d();
    let p = Vec2::new(100.0, 25.0);
    assert!(app.spatial.nearest_segment(&app.doc, p, 0.1).is_some());
    assert!(!app.cached_mesh_3d.tris.is_empty());
    app.artwork_undo.push(None);
    app.selected.insert(1);
    app.load_template_doc(rectangle(200.0), "segundo");
    assert!(app.artwork_undo.is_empty());
    assert!(app.selected.is_empty());
    assert!(app.spatial.nearest_segment(&app.doc, p, 0.1).is_none());
    assert_eq!(app.planar.faces[0].area_mm2, 10000.0);
    assert!(app.cached_mesh_3d.tris.is_empty());
    app.ensure_mesh_3d();
    assert!(!app.cached_mesh_3d.tris.is_empty());
}

#[test]
fn bad_texture_is_rejected_before_replacing_the_document() {
    let mut app = CadApp::default();
    app.create_blank_artwork(&egui::Context::default());
    let mut project = app.project();
    project
        .workspace
        .as_mut()
        .unwrap()
        .artwork
        .as_mut()
        .unwrap()
        .tex_w = usize::MAX;
    let path = std::env::temp_dir().join(format!("tv2-{}-damaged.json", std::process::id()));
    fs::write(&path, serde_json::to_vec(&project).unwrap()).unwrap();
    assert!(project::load(&path, 8192).is_err());
    fs::remove_file(path).unwrap();
}

#[test]
fn numbered_folds_assign_overwrite_reject_base_and_remove() {
    let mut app = CadApp::default();
    app.load_template_doc(
        templates::generate_tray(&templates::TrayParams::default()),
        "Bandeja",
    );
    app.planar
        .ensure_updated_with_auto_base(&app.doc, app.preferred_base_pt, true);
    let base_id = app.planar.base_face_id.expect("tray must have base");
    let flaps: Vec<usize> = (0..app.planar.faces.len())
        .filter(|&f| f != base_id)
        .collect();
    assert!(flaps.len() >= 3);

    // Base face cannot be assigned a fold number
    assert!(!app.assign_numbered_fold_face(base_id, 1));
    assert!(app.resolve_numbered_steps().is_empty());

    // Same number can be assigned to multiple areas (simultaneous folding)
    assert!(app.assign_numbered_fold_face(flaps[0], 1));
    assert!(app.assign_numbered_fold_face(flaps[1], 1));
    assert_eq!(
        app.resolve_numbered_steps(),
        vec![(flaps[0], 1), (flaps[1], 1)]
    );

    // Dragging a new number onto an already-numbered area overwrites it
    assert!(app.assign_numbered_fold_face(flaps[1], 2));
    assert_eq!(
        app.resolve_numbered_steps(),
        vec![(flaps[0], 1), (flaps[1], 2)]
    );

    // Removing one area leaves the other intact
    assert!(app.remove_numbered_fold_face(flaps[0]));
    assert_eq!(app.resolve_numbered_steps(), vec![(flaps[1], 2)]);

    // Clearing all resets everything
    assert!(app.clear_all_numbered_folds());
    assert!(app.resolve_numbered_steps().is_empty());
}

#[test]
fn set_final_keyframe_stretches_numbered_and_track_animations_to_full_duration() {
    let mut app = CadApp::default();
    app.load_template_doc(
        templates::generate_tray(&templates::TrayParams::default()),
        "Bandeja",
    );
    app.planar
        .ensure_updated_with_auto_base(&app.doc, app.preferred_base_pt, true);
    let base_id = app.planar.base_face_id.expect("tray must have base");
    let flaps: Vec<usize> = (0..app.planar.faces.len())
        .filter(|&f| f != base_id && !app.planar.faces[f].is_hole)
        .collect();
    assert!(flaps.len() >= 3);

    let default_frames = app.fold_total_frames;
    assert!(app.assign_numbered_fold_face(flaps[0], 1));
    assert!(app.assign_numbered_fold_face(flaps[1], 2));

    // User scrubs to 90° (fold_progress = 1.0, halfway on the 0..180° bar) and locks it as final keyframe!
    app.fold_progress = 1.0;
    assert!(app.action_set_final_keyframe_3d());

    // Duration (total frames) must NOT shrink; playhead jumps to final frame (fold_progress = 2.0 -> 100%)
    assert_eq!(app.fold_total_frames, default_frames);
    assert!((app.fold_progress - 2.0).abs() < 1e-6);
    assert_eq!(app.fold_tracks.len(), 2, "Only the 2 numbered flaps should have tracks");

    let deg_at = |app: &CadApp, prog: f64, fid: usize| -> f64 {
        app.current_fold_angles_vec_at(prog)
            .iter()
            .find(|&&(f, _)| f == fid)
            .map(|&(_, r)| r.to_degrees())
            .unwrap_or(0.0)
    };

    // Stretched across full 0..2.0 (0%..100%):
    // - At 25% (prog = 0.5): flap 0 is halfway (45°), flap 1 is still 0°
    assert!((deg_at(&app, 0.5, flaps[0]) - 45.0).abs() < 0.5);
    assert!(deg_at(&app, 0.5, flaps[1]).abs() < 0.5);
    // - At 50% (prog = 1.0): flap 0 reached 90°, flap 1 is at 0° (about to start)
    assert!((deg_at(&app, 1.0, flaps[0]) - 90.0).abs() < 0.5);
    assert!(deg_at(&app, 1.0, flaps[1]).abs() < 0.5);
    // - At 75% (prog = 1.5): flap 0 holds 90°, flap 1 is halfway (45°)
    assert!((deg_at(&app, 1.5, flaps[0]) - 90.0).abs() < 0.5);
    assert!((deg_at(&app, 1.5, flaps[1]) - 45.0).abs() < 0.5);
    // - At 100% (prog = 2.0, final frame): BOTH locked at 90° (NO rotation past 90°!), unnumbered flap 2 stays 0°!
    assert!((deg_at(&app, 2.0, flaps[0]) - 90.0).abs() < 0.5);
    assert!((deg_at(&app, 2.0, flaps[1]) - 90.0).abs() < 0.5);
    assert!(deg_at(&app, 2.0, flaps[2]).abs() < 0.5);

    // Calling 'Fijar fotograma final' again on existing fold_tracks at 50% (prog = 1.0)
    // stretches 0..50% onto 0..100%, locking flap 0 at 90° and flap 1 at 0° at the final frame!
    app.fold_progress = 1.0;
    assert!(app.action_set_final_keyframe_3d());
    assert_eq!(app.fold_total_frames, default_frames);
    assert!((deg_at(&app, 1.0, flaps[0]) - 45.0).abs() < 0.5);
    assert!((deg_at(&app, 2.0, flaps[0]) - 90.0).abs() < 0.5);
    assert!(deg_at(&app, 2.0, flaps[1]).abs() < 0.5);
}
