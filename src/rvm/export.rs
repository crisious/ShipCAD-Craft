//! Binary RVM export from parsed source primitives, independent of camera and display quality.
use super::*;
use std::{collections::HashMap, io::Write, path::Path, time::Duration};

const LIMIT: usize = 256 * 1024 * 1024;
const TOO_LARGE: &str = "한 파일의 한도를 넘습니다. 파일이나 그룹을 나눠 내보내세요.";
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Copy, Default, PartialEq)]
enum Scope {
    #[default]
    Visible,
    Role(Role),
    Branch(usize),
}
impl Scope {
    fn roots(self, scene: &Scene) -> Vec<usize> {
        if let Self::Branch(id) = self {
            return if id > 0
                && id < scene.root.end
                && scene.local(id).0.visible
                && scene.group(id).count > 0
            {
                vec![id]
            } else {
                vec![]
            };
        }
        scene
            .files
            .iter()
            .filter(|f| f.visible && (self == Self::Visible || self == Self::Role(f.role)))
            .map(|f| f.base)
            .collect()
    }
}

fn word(out: &mut Vec<u8>, v: u32) {
    out.extend(v.to_be_bytes());
}
fn string(out: &mut Vec<u8>, s: &str) {
    let n = s.len() / 4 + 1;
    word(out, n as u32);
    out.extend(s.as_bytes());
    out.resize(out.len() + n * 4 - s.len(), 0);
}
#[derive(Default)]
struct Writer {
    data: Vec<u8>,
    colors: HashMap<u32, Color32>,
    remap: HashMap<(u32, Color32), u32>,
    next_code: u32,
    groups: usize,
}
impl Writer {
    // Each chunk has four 32-bit characters, an absolute next offset and a reserved word.
    fn record(&mut self, tag: &[u8; 4], body: &[u8]) -> Result<()> {
        let end = self.data.len() + 24 + body.len();
        if end > LIMIT {
            return Err(TOO_LARGE);
        }
        for &c in tag {
            word(&mut self.data, c as u32);
        }
        word(&mut self.data, end as u32);
        word(&mut self.data, 0);
        self.data.extend(body);
        Ok(())
    }
    fn material(&mut self, original: u32, color: Color32) -> Result<u32> {
        if let Some(&existing) = self.remap.get(&(original, color)) {
            return Ok(existing);
        }
        let mut code = original;
        if self.colors.contains_key(&code) {
            while self.colors.contains_key(&self.next_code) {
                self.next_code += 1;
            }
            code = self.next_code;
        }
        self.colors.insert(code, color);
        self.remap.insert((original, color), code);
        let mut body = vec![];
        word(&mut body, 1);
        word(&mut body, code);
        body.extend([color.r(), color.g(), color.b(), 0]);
        self.record(b"COLR", &body)?;
        Ok(code)
    }
    fn branch(&mut self, m: &Model, i: usize, depth: usize, name: &str) -> Result<()> {
        self.groups += 1;
        if depth > 256 || self.groups > 500_000 || name.len() >= 65536 {
            return Err(TOO_LARGE);
        }
        let g = &m.groups[i];
        let code = self.material(g.material, m.color(i))?;
        let mut body = vec![];
        word(&mut body, 1);
        string(&mut body, name);
        for x in g.offset {
            word(&mut body, x.to_bits());
        }
        word(&mut body, code);
        self.record(b"CNTB", &body)?;
        for (tag, raw) in &g.primitives {
            self.record(tag, raw)?;
        }
        let mut j = i + 1;
        while j < g.end {
            self.branch(m, j, depth + 1, &m.groups[j].name)?;
            j = m.groups[j].end;
        }
        self.record(b"CNTE", &1u32.to_be_bytes())
    }
}

fn encode(scene: &Scene, scope: Scope) -> Result<Vec<u8>> {
    let roots = scope.roots(scene);
    if roots.is_empty() {
        return Err("내보낼 모델이 없습니다.");
    }
    let mut writer = Writer::default();
    let mut body = vec![];
    word(&mut body, 2);
    for value in ["ShipCAD.ai", "", "", "", "UTF-8"] {
        string(&mut body, value);
    }
    writer.record(b"HEAD", &body)?;
    body.clear();
    word(&mut body, 1);
    string(&mut body, "ShipCAD");
    let title = if roots.len() == 1 {
        scene.group(roots[0]).name.as_str()
    } else {
        "Combined model"
    };
    if title.len() >= 65536 {
        return Err(TOO_LARGE);
    }
    string(&mut body, title);
    writer.record(b"MODL", &body)?;
    let mut faces = 0;
    let mut vertices = 0;
    for &id in &roots {
        let (file, i) = scene.local(id);
        let model = &file.model;
        let g = &model.groups[i];
        for batch in &model.batches[g.batches.clone()] {
            if (i..g.end).contains(&batch.group) {
                faces += batch.faces.len();
                for f in &model.faces[batch.faces.clone()] {
                    vertices += f.range.len();
                }
            }
        }
        if faces > 4_000_000 || vertices > 16_000_000 {
            return Err(TOO_LARGE);
        }
        if i == 0 && roots.len() == 1 && g.primitives.is_empty() {
            // The virtual MODL root isn't a real group. Avoid adding a new level on every save.
            let mut j = 1;
            while j < g.end {
                writer.branch(model, j, 1, &model.groups[j].name)?;
                j = model.groups[j].end;
            }
        } else if i == 0 {
            writer.branch(
                model,
                i,
                1,
                &format!("{} / {}", file.role.label(), file.name),
            )?;
        } else {
            writer.branch(model, i, 1, &g.name)?;
        }
    }
    writer.record(b"END:", &[])?;
    Ok(writer.data)
}

#[cfg(target_os = "macos")]
fn save_path() -> Option<PathBuf> {
    use objc2_foundation::{NSArray, NSString};
    let panel = objc2_app_kit::NSSavePanel::savePanel(objc2::MainThreadMarker::new()?);
    panel.setNameFieldStringValue(&NSString::from_str("ShipCAD.rvm"));
    #[allow(deprecated)]
    panel.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&[NSString::from_str(
        "rvm",
    )])));
    if panel.runModal() != 1 {
        return None;
    }
    panel.URL()?.to_file_path()
}

fn save(path: &Path, data: &[u8]) -> Result<()> {
    // Never truncate an existing model on a write failure.
    let mut out = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "같은 이름의 파일이 있습니다. 다른 이름으로 저장하세요."
            } else {
                "저장할 폴더와 쓰기 권한을 확인하세요."
            }
        })?;
    if out.write_all(data).and_then(|_| out.sync_all()).is_err() {
        drop(out);
        let _ = std::fs::remove_file(path);
        return Err("저장 공간을 확인하세요.");
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct Export {
    open: bool,
    scope: Scope,
    selected: usize,
    pending: Option<mpsc::Receiver<Result<Option<Vec<u8>>>>>,
    download: Option<Vec<u8>>,
    notify: bool,
    error: Option<&'static str>,
    #[cfg(not(target_os = "macos"))]
    path: String,
}
impl Export {
    pub fn reset_scope(&mut self) {
        self.open = false;
        self.selected = 0;
        self.scope = Scope::Visible;
        self.error = None;
    }
    fn begin(&mut self, scene: Arc<Scene>, path: Option<PathBuf>, ctx: &Context) {
        let scope = self.scope;
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        self.pending = Some(rx);
        self.error = None;
        std::thread::spawn(move || {
            let result = encode(&scene, scope).and_then(|data| {
                if let Some(path) = path {
                    save(&path, &data)?;
                    Ok(None)
                } else {
                    Ok(Some(data))
                }
            });
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
    fn poll(&mut self, ctx: &Context) -> Option<String> {
        let res = match self.pending.as_ref()?.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(60));
                return None;
            }
            Err(_) => Err("내보내기 작업이 중단되었습니다."),
        };
        self.pending = None;
        match res {
            Ok(bytes) => {
                self.download = bytes;
                self.notify = self.download.is_some();
                self.open = false;
                Some(
                    if self.notify {
                        "RVM 다운로드 준비 완료"
                    } else {
                        "RVM 내보내기 완료"
                    }
                    .into(),
                )
            }
            Err(e) => {
                self.error = Some(e);
                Some(e.into())
            }
        }
    }
}

impl Viewer {
    pub fn download_ready(&mut self) -> bool {
        std::mem::take(&mut self.export.notify)
    }
    pub fn take_download(&mut self) -> Option<Vec<u8>> {
        self.export.download.take()
    }
    pub fn export_open(&self) -> bool {
        self.export.open
    }
    pub fn request_export(&mut self) {
        self.choose_role = None;
        self.review = None;
        self.path_open = false;
        let state = &mut self.export;
        if state.pending.is_none() {
            state.error = None;
            state.selected = self.camera.selected.unwrap_or(self.camera.focus);
            state.scope = if state.selected > 0 {
                Scope::Branch(state.selected)
            } else {
                Scope::Visible
            };
        }
        state.open = true;
    }
    pub fn export_dialog(&mut self, ctx: &Context) -> Option<String> {
        let scene = &self.scene;
        let state = &mut self.export;
        let status = state.poll(ctx);
        if !state.open {
            return status;
        }
        let mut open = true;
        let mut start = false;
        Window::new("RVM 내보내기")
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_width(412.);
                ui.add_space(6.);
                if state.pending.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("RVM 파일을 만드는 중입니다…");
                    });
                    return;
                }
                if scene.visible_count == 0 {
                    ui.label(if scene.files.is_empty() {
                        "상단 가져오기에서 Hull 또는 Outfit 파일을 먼저 여세요."
                    } else {
                        "왼쪽 트리에서 내보낼 파일을 표시하세요."
                    });
                    return;
                }
                ui.strong("내보낼 범위");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut state.scope, Scope::Visible, "표시 파일 전체");
                    for role in Role::ALL {
                        let enabled = scene.files.iter().any(|f| f.visible && f.role == role);
                        ui.add_enabled_ui(enabled, |ui| {
                            ui.selectable_value(&mut state.scope, Scope::Role(role), role.label());
                        });
                    }
                    ui.add_enabled_ui(state.selected != 0, |ui| {
                        ui.selectable_value(
                            &mut state.scope,
                            Scope::Branch(state.selected),
                            "선택 항목",
                        );
                    });
                });
                let roots = state.scope.roots(scene);
                let count = roots.iter().map(|&id| scene.group(id).count).sum::<usize>();
                let skipped = roots
                    .iter()
                    .map(|&id| scene.local(id).0.model.skipped)
                    .sum::<usize>();
                ui.add_space(4.);
                ui.label(format!(
                    "파일 {}개   ·   형상 {count}개   ·   바이너리 RVM",
                    roots.len()
                ));
                ScrollArea::vertical().max_height(105.).show(ui, |ui| {
                    for &id in &roots {
                        let (file, i) = scene.local(id);
                        let title = if i == 0 {
                            file.name.clone()
                        } else {
                            scene.path(id)
                        };
                        ui.horizontal(|ui| {
                            ui.colored_label(file.role.color(), file.role.label());
                            ui.add(Label::new(&title).truncate()).on_hover_text(&title);
                        });
                    }
                });
                ui.separator();
                ui.label("선택한 범위의 하위 그룹과 원본 좌표를 한 파일에 저장합니다.");
                ui.label("숨긴 파일과 지원하지 않는 레코드는 제외됩니다.");
                if skipped > 0 {
                    ui.colored_label(
                        Color32::DARK_RED,
                        format!("원본의 미지원 레코드 {skipped}개가 제외됩니다."),
                    );
                }
                #[cfg(not(target_os = "macos"))]
                if !self.browser {
                    ui.add(
                        TextEdit::singleline(&mut state.path)
                            .desired_width(390.)
                            .hint_text("저장할 경로와 새 파일 이름 (.rvm)"),
                    );
                }
                if let Some(e) = state.error {
                    ui.colored_label(Color32::DARK_RED, e);
                }
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    start = ui
                        .add_enabled(
                            count > 0,
                            primary(if self.browser {
                                "RVM 다운로드"
                            } else {
                                if cfg!(target_os = "macos") {
                                    "새 이름으로 저장"
                                } else {
                                    "RVM 저장"
                                }
                            }),
                        )
                        .clicked();
                    if ui.button("취소").clicked() {
                        state.open = false;
                    }
                });
            });
        state.open &= open;
        if start && state.open {
            let path = if self.browser {
                None
            } else {
                #[cfg(target_os = "macos")]
                let path = save_path()?;
                #[cfg(not(target_os = "macos"))]
                let path = {
                    if state.path.trim().is_empty() {
                        state.error = Some("저장 경로를 입력하세요.");
                        return status;
                    }
                    PathBuf::from(state.path.trim()).with_extension("rvm")
                };
                Some(path)
            };
            state.begin(scene.clone(), path, ctx);
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        status
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rvm::{model::parse, tests::sample};

    fn mixed() -> Scene {
        let mut scene = Scene::default();
        scene
            .add("선체.rvm".into(), Role::Hull, parse(&sample()).unwrap())
            .unwrap();
        scene
            .add(
                "장비.rev".into(),
                Role::Outfit,
                parse(include_bytes!("../../assets/module.rev")).unwrap(),
            )
            .unwrap();
        scene
    }

    #[test]
    fn visible_and_role_export_preserve_geometry_and_palette() {
        let mut scene = mixed();
        let data = encode(&scene, Scope::Visible).unwrap();
        let merged = parse(&data).unwrap();
        assert!(merged.binary);
        assert_eq!(merged.groups[0].count, 167);
        assert_eq!(merged.groups[0].bounds.lo, scene.root.bounds.lo);
        assert_eq!(merged.groups[0].bounds.hi, scene.root.bounds.hi);
        assert_eq!(merged.groups[1].name, "Hull / 선체.rvm");
        assert_eq!(merged.groups[4].name, "Outfit / 장비.rev");
        for file in &scene.files {
            let role = parse(&encode(&scene, Scope::Role(file.role)).unwrap()).unwrap();
            assert_eq!(role.groups.len(), file.model.groups.len());
            assert_eq!(role.points, file.model.points);
            for (i, g) in file.model.groups.iter().enumerate().skip(1) {
                assert_eq!(role.groups[i].name, g.name);
                assert_eq!(role.groups[i].primitives, g.primitives);
                assert_eq!(merged.color(i + file.base), file.model.color(i));
            }
        }
        scene.files[0].visible = false;
        scene.reindex();
        assert!(encode(&scene, Scope::Branch(1)).is_err());
        assert!(encode(&scene, Scope::Role(Role::Hull)).is_err());
        assert_eq!(
            parse(&encode(&scene, Scope::Visible).unwrap())
                .unwrap()
                .groups[0]
                .count,
            166
        );
    }

    #[test]
    fn branch_with_nested_pump_survives_disk_roundtrip() {
        let scene = mixed();
        let file = &scene.files[1];
        let index = file
            .model
            .groups
            .iter()
            .position(|g| g.name == "V-101")
            .unwrap();
        let data = encode(&scene, Scope::Branch(file.base + index)).unwrap();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("selection-{}.rvm", std::process::id()));
        save(&path, &data).unwrap();
        assert!(save(&path, b"bad").is_err());
        let model = read(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(model.groups.len(), 4);
        assert_eq!(model.groups[1].name, "V-101");
        assert_eq!(model.groups[3].name, "P-201");
        assert_eq!(model.groups[0].count, 26);
        assert_eq!(
            model.groups[0].bounds.center(),
            file.model.groups[index].bounds.center()
        );
    }

    #[test]
    fn facet_contours_and_normals_survive_conversion() {
        let mut src =
            String::from("HEAD\nPRIM\n1 11\n1 0 0 0 1 0 0 0 1 0 0 0\n-2 -2 0 2 2 0\n1 2\n");
        for r in [2, 1] {
            src.push_str("4\n");
            for (x, y) in [(-r, -r), (r, -r), (r, r), (-r, r)] {
                src.push_str(&format!("{x} {y} 0 0 0 1\n"));
            }
        }
        src.push_str("END:");
        let mut scene = Scene::default();
        scene
            .add(
                "facet.rev".into(),
                Role::Hull,
                parse(src.as_bytes()).unwrap(),
            )
            .unwrap();
        let model = parse(&encode(&scene, Scope::Visible).unwrap()).unwrap();
        assert_eq!(
            model.groups[1].primitives,
            scene.files[0].model.groups[0].primitives
        );
        assert!(model.points[4][0].is_nan());
    }
}
