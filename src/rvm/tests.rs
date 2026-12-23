use super::*;
use model::parse;

fn single(model: Model) -> Scene {
    let mut scene = Scene::default();
    scene.add("test.rvm".into(), Role::Hull, model).unwrap();
    scene
}

fn record(bytes: &mut Vec<u8>, tag: &str, fields: &[u32]) {
    let end = (bytes.len() + 24 + fields.len() * 4) as u32;
    for v in tag
        .bytes()
        .map(u32::from)
        .chain([end, 0])
        .chain(fields.iter().copied())
    {
        bytes.extend(v.to_be_bytes());
    }
}

pub(super) fn sample() -> Vec<u8> {
    let mut b = vec![];
    record(&mut b, "HEAD", &[2, 0, 0, 0, 0, 0]);
    record(&mut b, "MODL", &[1, 0, 0]);
    record(
        &mut b,
        "CNTB",
        &[3, 1, u32::from_be_bytes(*b"TOP\0"), 0, 0, 0, 3, 0],
    );
    record(
        &mut b,
        "CNTB",
        &[1, 1, u32::from_be_bytes(*b"BOX\0"), 0, 0, 0, 2],
    );
    let mut body = vec![1, 2];
    let coords: [f32; 21] = [
        0., 1., 0., -1., 0., 0., 0., 0., 1., 10., 20., 30., -1., -2., -3., 1., 2., 3., 2., 4., 6.,
    ];
    body.extend(coords.map(f32::to_bits));
    record(&mut b, "PRIM", &body);
    record(&mut b, "CNTE", &[1]);
    record(&mut b, "CNTE", &[1]);
    record(&mut b, "COLR", &[1, 2, 0x33669900]);
    record(&mut b, "END:", &[]);
    b
}

#[test]
fn binary_transform_and_groups() {
    let m = parse(&sample()).unwrap();
    assert!(m.binary);
    assert_eq!(m.groups[0].count, 1);
    assert_eq!(m.groups[1].bounds.size(), [4., 2., 6.]);
    assert_eq!(m.groups[2].bounds.center(), [10., 20., 30.]);
    assert_eq!(m.path(2), "Model  /  TOP  /  BOX");
    assert_eq!(m.color(2), rgb(51, 102, 153));
}
#[test]
fn invalid_files() {
    let mut b = sample();
    for n in 0..b.len() {
        assert!(parse(&b[..n]).is_err());
    }
    b[16..20].fill(0xff);
    assert!(parse(&b).is_err());
    assert!(parse(b"HEAD\nPRIM\n1\n2\nNaN\nEND:").is_err());
    assert!(parse(b"not a model").is_err());
}
#[test]
fn sample_scene() {
    let m = parse(include_bytes!("../../assets/module.rev")).unwrap();
    assert_eq!(m.groups.len(), 17);
    assert_eq!(m.groups[0].count, 166);
    let [x, y, z] = m.groups[0].bounds.size();
    assert_eq!([x, y], [15., 7.]);
    assert!((z - 5.88).abs() < 0.001);
}
#[test]
fn all_solids() {
    for (i, args) in [
        "2 2 1 1 0 0 2",
        "2 2 2",
        "1 2 1 1.57",
        "2 1 1.57",
        "2 1",
        "2 1",
        "2 1 3 0 0 0 0 0 0",
        "2 3",
        "2",
        "-1 1",
    ]
    .iter()
    .enumerate()
    {
        let s = format!(
            "HEAD\nPRIM\n1\n{}\n1 0 0 0 1 0 0 0 1 0 0 0\n-2 -2 -2 2 2 2\n{args}\nEND:",
            i + 1
        );
        let m = parse(s.as_bytes()).unwrap();
        assert!(m.groups[0].bounds.size()[0] > 0.);
    }
}
#[test]
fn pick_and_cutout() {
    let ctx = Context::default();
    let mut s = String::from("HEAD\nPRIM\n1 11\n1 0 0 0 1 0 0 0 1 0 0 0\n-2 -2 0 2 2 0\n1 2\n");
    for r in [2, 1] {
        s.push_str("4\n");
        for (x, y) in [(-r, -r), (r, -r), (r, r), (-r, r)] {
            s.push_str(&format!("{x} {y} 0 0 0 1\n"));
        }
    }
    s.push_str("END:");
    let m = single(parse(s.as_bytes()).unwrap());
    let c = Camera {
        pitch: PI / 2.,
        yaw: 0.,
        ..Default::default()
    };
    let r = render::render(&ctx, &m, c, vec2(200., 200.));
    assert_eq!(r.pick(vec2(100., 100.)), None);
    assert_eq!(r.pick(vec2(160., 100.)), Some(1));
    let r = render::render(
        &ctx,
        &single(parse(&sample()).unwrap()),
        c,
        vec2(200., 200.),
    );
    assert_eq!(r.pick(vec2(100., 100.)), Some(3));
}
#[test]
fn failed_import_keeps_last_model() {
    let ctx = Context::default();
    let mut viewer = Viewer::default();
    viewer.finish_import("good.rvm".into(), Role::Hull, parse(&sample()));
    viewer.queue.push_back(("broken.rvm".into(), Role::Hull));
    let (tx, rx) = mpsc::channel();
    viewer.pending = Some(rx);
    tx.send(Err("invalid")).unwrap();
    viewer.poll(&ctx);
    assert_eq!(viewer.scene.files[0].name, "good.rvm");
    assert!(viewer.error.contains("invalid"));
}

// Run with cargo test --locked render_timings -- --ignored --nocapture
#[test]
#[ignore = "manual frame-time benchmark"]
fn render_timings() {
    let ctx = Context::default();
    for copies in [1, 8, 20] {
        let mut m = parse(include_bytes!("../../assets/module.rev")).unwrap();
        let base = m.faces.len();
        for n in 1..copies * copies {
            let dx = (n % copies) as f32 * 16.;
            let dy = (n / copies) as f32 * 8.;
            for i in 0..base {
                let f = &m.faces[i];
                let start = m.points.len();
                for j in f.range.clone() {
                    let [x, y, z] = m.points[j];
                    m.points.push([x + dx, y + dy, z]);
                }
                m.faces.push(model::Face {
                    group: f.group,
                    range: start..m.points.len(),
                });
            }
        }
        m.groups[0].bounds.hi[0] += 16. * (copies - 1) as f32;
        m.groups[0].bounds.hi[1] += 8. * (copies - 1) as f32;
        m.index();
        let m = single(m);
        let size = vec2(1116., 634.);
        for mode in ["full", "motion", "zoom"] {
            let mut times = vec![];
            let mut previous = None;
            let mut scratch = render::Scratch::default();
            for step in 0..11 {
                let cam = Camera {
                    yaw: 0.68 + step as f32 * 0.04,
                    zoom: if mode == "zoom" { 4. } else { 1. },
                    ..Default::default()
                };
                let t = std::time::Instant::now();
                let r = if mode == "full" {
                    render::render(&ctx, &m, cam, size)
                } else {
                    let data = render::raster(
                        &m,
                        render::Request {
                            camera: cam,
                            size,
                            preview: true,
                        },
                        std::mem::take(&mut scratch),
                    );
                    let (scene, buffers) = data.upload(&ctx, previous.take());
                    scratch = buffers;
                    scene
                };
                let ms = t.elapsed().as_secs_f64() * 1000.;
                if step != 0 {
                    times.push(ms);
                }
                assert!(r.ids.iter().any(|&id| id != u32::MAX));
                if mode != "full" {
                    previous = Some(r);
                }
                let _ = ctx.run(Default::default(), |_| {});
            }
            times.sort_by(f64::total_cmp);
            eprintln!(
                "{} faces {mode} median {:.2} ms max {:.2} ms",
                m.files[0].model.faces.len(),
                (times[4] + times[5]) * 0.5,
                times[9]
            );
        }
    }
}

#[test]
fn parallel_bands_reuse_buffers_without_leaving_pixels() {
    let ctx = Context::default();
    let m = single(parse(&sample()).unwrap());
    let size = vec2(640., 480.);
    let mut shown = None;
    let mut scratch = render::Scratch::default();
    let mut tex = None;
    for (offset, preview) in [
        (0., false),
        (2000., true),
        (0., true),
        (-2000., false),
        (0., false),
    ] {
        let camera = Camera {
            pan: vec2(offset, 0.),
            focus: 2,
            selected: Some(3),
            ..Default::default()
        };
        let request = render::Request {
            camera,
            size,
            preview,
        };
        let data = render::raster(&m, request, scratch);
        let (r, buffers) = data.upload(&ctx, shown);
        assert_eq!(r.texture.id(), *tex.get_or_insert(r.texture.id()));
        if offset != 0. {
            assert!(r.ids.iter().all(|&i| i == u32::MAX));
        } else {
            for y in 180..300 {
                assert_eq!(r.pick(vec2(320., y as f32)), Some(3));
            }
        }
        shown = Some(r);
        scratch = buffers;
        let _ = ctx.run(Default::default(), |_| {});
    }
}

#[test]
fn motion_settles_on_latest_camera() {
    let ctx = Context::default();
    let m = Arc::new(single(
        parse(include_bytes!("../../assets/module.rev")).unwrap(),
    ));
    let mut pipe = pipeline::Pipeline::default();
    let size = vec2(450., 310.);
    let mut cam = Camera::default();
    let frame = |pipe: &mut pipeline::Pipeline, cam: Camera, t, moved| {
        let _ = ctx.run(
            RawInput {
                time: Some(t),
                ..Default::default()
            },
            |ctx| pipe.update(ctx, &m, cam, size, moved, false),
        );
    };
    for i in 1..=20 {
        cam.yaw += 0.02;
        frame(&mut pipe, cam, i as f64 * 0.001, true);
    }
    for (t, preview) in [(0.05, true), (0.3, false)] {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
        loop {
            frame(&mut pipe, cam, t, false);
            if pipe
                .shown
                .as_ref()
                .is_some_and(|r| r.camera == cam && r.preview == preview)
            {
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    let shown = pipe.shown.unwrap();
    let expected = render::render(&ctx, &m, cam, size);
    assert_eq!(shown.ids, expected.ids);
    assert_eq!(shown.texture.size(), expected.texture.size());
}

#[test]
fn wire_and_group_isolation() {
    let ctx = Context::default();
    let m = single(parse(include_bytes!("../../assets/module.rev")).unwrap());
    let size = vec2(700., 450.);
    for wire in [true, false] {
        let r = render::render(
            &ctx,
            &m,
            Camera {
                focus: 3,
                wire,
                ..Default::default()
            },
            size,
        );
        assert!(
            r.ids
                .iter()
                .all(|&id| id == u32::MAX || m.range(3).contains(&(id as usize)))
        );
        assert!(r.ids.iter().filter(|&&id| id != u32::MAX).count() > 500);
    }
}

// Move the primitive's translation, not its file-local bounding box.
fn shifted(x: f32, z: f32) -> Vec<u8> {
    let mut bytes = sample();
    let start = bytes
        .windows(16)
        .position(|v| v == b"\0\0\0P\0\0\0R\0\0\0I\0\0\0M")
        .unwrap();
    bytes[start + 68..start + 72].copy_from_slice(&x.to_be_bytes());
    bytes[start + 76..start + 80].copy_from_slice(&z.to_be_bytes());
    bytes
}

#[test]
fn add_hide_remove_and_pick_different_files() {
    let mut viewer = Viewer::default();
    viewer.finish_import("aft/section.rvm".into(), Role::Hull, parse(&sample()));
    let first = viewer.scene.files[0].model.clone();
    viewer.camera.focus = 3;
    viewer.camera.selected = Some(3);
    viewer.finish_import(
        "bow/section.rvm".into(),
        Role::Hull,
        parse(&shifted(22., 30.)),
    );
    assert_eq!(viewer.camera.focus, 0);
    assert!(viewer.camera.selected.is_none());
    assert!(Arc::ptr_eq(&first, &viewer.scene.files[0].model));
    assert_eq!(viewer.scene.root.count, 2);
    assert_eq!(viewer.scene.root.bounds.size(), [16., 2., 6.]);
    assert_eq!(viewer.scene.files[1].name, "section.rvm (2)");
    assert!(viewer.scene.path(6).starts_with("section.rvm (2)"));
    assert_eq!(viewer.scene.range(4), 4..7);
    let ctx = Context::default();
    let cam = Camera {
        yaw: 0.,
        pitch: 0.,
        ..Default::default()
    };
    let size = vec2(500., 300.);
    let both = render::render(&ctx, &viewer.scene, cam, size);
    assert_eq!(both.pick(vec2(87., 150.)), Some(3));
    assert_eq!(both.pick(vec2(413., 150.)), Some(6));
    let second = render::render(&ctx, &viewer.scene, Camera { focus: 4, ..cam }, size);
    assert_eq!(second.pick(vec2(250., 150.)), Some(6));
    viewer.change_file(0, false);
    assert_eq!(viewer.scene.root.count, 1);
    assert_eq!(viewer.scene.root.bounds.center(), [22., 20., 30.]);
    assert!(viewer.rows.iter().all(|id| *id >= 4));
    viewer.change_file(1, false);
    assert_eq!(viewer.scene.visible_count, 0);
    viewer.change_file(1, false);
    viewer.change_file(0, true);
    assert_eq!(viewer.scene.files.len(), 1);
    assert_eq!(viewer.scene.files[0].base, 1);
    let last = render::render(&ctx, &viewer.scene, cam, size);
    assert_eq!(last.pick(vec2(250., 150.)), Some(3));
    viewer.change_file(0, true);
    assert!(!viewer.has_files());
}

#[test]
fn depth_across_files_is_independent_of_import_order() {
    let ctx = Context::default();
    let mut viewer = Viewer::default();
    viewer.finish_import("upper.rvm".into(), Role::Hull, parse(&shifted(10., 40.)));
    viewer.finish_import("lower.rvm".into(), Role::Hull, parse(&sample()));
    let cam = Camera {
        pitch: PI / 2.,
        yaw: 0.,
        ..Default::default()
    };
    let render =
        |v: &Viewer| render::render(&ctx, &v.scene, cam, vec2(320., 320.)).pick(vec2(160., 160.));
    assert_eq!(render(&viewer), Some(3));
    viewer.change_file(0, false);
    assert_eq!(render(&viewer), Some(6));
}

#[test]
fn queued_import_preserves_good_files_after_error_and_duplicate() {
    let ctx = Context::default();
    let mut viewer = Viewer::default();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("rvm-queue-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let a = folder.join("engine.rvm");
    let b = folder.join("deck.rvm");
    let broken = folder.join("bad.rvm");
    std::fs::write(&a, sample()).unwrap();
    std::fs::write(&b, shifted(22., 30.)).unwrap();
    std::fs::write(&broken, b"bad").unwrap();
    for path in [&a, &broken, &a, &b] {
        viewer.load(
            path.clone(),
            if path == &b { Role::Outfit } else { Role::Hull },
            &ctx,
        );
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
    while viewer.pending.is_some() {
        viewer.poll(&ctx);
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(viewer.scene.root.count, 2);
    assert_eq!(viewer.scene.files[0].path, a);
    assert_eq!(viewer.scene.files[1].path, b);
    assert_eq!(viewer.scene.files[1].role, Role::Outfit);
    assert_eq!(viewer.scene.files[0].role, Role::Hull);
    assert!(viewer.error.contains("bad.rvm") && viewer.error.contains("이미 열린"));
    assert!(viewer.queue.is_empty());
    for file in [a, b, broken] {
        std::fs::remove_file(file).unwrap();
    }
    std::fs::remove_dir(folder).unwrap();
}

#[test]
fn folded_branch_remains_searchable_and_restores_on_clear() {
    let mut viewer = Viewer::default();
    viewer.finish_import("assembly.rvm".into(), Role::Hull, parse(&sample()));
    assert_eq!(viewer.rows, vec![1, 2, 3]);
    viewer.collapsed.insert(2);
    viewer.refresh_rows();
    assert_eq!(viewer.rows, vec![1, 2]);
    viewer.query = "box".to_owned();
    viewer.refresh_rows();
    assert_eq!(viewer.rows, vec![3]);
    viewer.query.clear();
    viewer.refresh_rows();
    assert_eq!(viewer.rows, vec![1, 2]);
    viewer.change_file(0, true);
    assert!(viewer.rows.is_empty() && viewer.collapsed.is_empty());
}
