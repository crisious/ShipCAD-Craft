use super::*;
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{Arc, mpsc},
};
mod analysis;
mod export;
mod model;
use analysis::Review;
pub use analysis::{Design, Role};
mod pipeline;
mod render;
mod scene;
use model::Model;
use render::{Camera, Render};
use scene::Scene;

#[cfg(target_os = "macos")]
fn choose() -> Option<Vec<PathBuf>> {
    use objc2_foundation::{NSArray, NSString};
    let panel = objc2_app_kit::NSOpenPanel::openPanel(objc2::MainThreadMarker::new()?);
    panel.setCanChooseDirectories(false);
    panel.setAllowsMultipleSelection(true);
    let types =
        NSArray::from_retained_slice(&[NSString::from_str("rvm"), NSString::from_str("rev")]);
    #[allow(deprecated)]
    panel.setAllowedFileTypes(Some(&types));
    if panel.runModal() != 1 {
        return None;
    }
    let urls = panel.URLs();
    Some(
        (0..urls.len())
            .filter_map(|i| urls.objectAtIndex(i).to_file_path())
            .collect(),
    )
}
#[cfg(not(target_os = "macos"))]
fn choose() -> Option<Vec<PathBuf>> {
    use std::process::Command;
    #[cfg(windows)]
    let output=Command::new("powershell").args(["-NoProfile","-Command",r#"Add-Type -AssemblyName System.Windows.Forms; $p=New-Object System.Windows.Forms.OpenFileDialog; $p.Multiselect=$true; $p.Filter='RVM|*.rvm;*.rev'; if ($p.ShowDialog() -eq 'OK'){[Console]::OutputEncoding=[Text.Encoding]::UTF8; Write-Output $p.FileNames}"#]).output().ok()?;
    #[cfg(not(windows))]
    let output = Command::new("zenity")
        .args([
            "--file-selection",
            "--multiple",
            "--separator=\n",
            "--file-filter=RVM | *.rvm *.RVM *.rev *.REV",
        ])
        .output()
        .ok()?;
    let paths = String::from_utf8(output.stdout).ok()?;
    Some(
        paths
            .lines()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .collect(),
    )
}
impl Studio {
    pub fn import_rvm(&mut self) {
        self.view = 12;
        self.rvm.request_import(vec![]);
    }
}

#[derive(Default)]
pub struct Viewer {
    pub browser: bool,
    pub pick_requested: bool,
    pub pick_role: Option<Role>,
    choose_role: Option<Vec<PathBuf>>,
    path_role: Role,
    review: Option<Review>,
    pub overlay: analysis::Overlay,
    scene: Arc<Scene>,
    export: export::Export,
    collapsed: std::collections::HashSet<usize>,
    path: String,
    error: String,
    queue: VecDeque<(PathBuf, Role)>,
    pending: Option<mpsc::Receiver<model::Result<Model>>>,
    camera: Camera,
    pipeline: pipeline::Pipeline,
    query: String,
    rows: Vec<usize>,
    path_open: bool,
}
fn read(path: &std::path::Path) -> model::Result<Model> {
    use std::io::Read;
    let file = std::fs::File::open(path)
        .map_err(|_| "파일을 열 수 없습니다. 경로와 읽기 권한을 확인하세요.")?;
    let mut bytes = vec![];
    const MAX: u64 = 256 * 1024 * 1024;
    file.take(MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "파일 읽기에 실패했습니다.")?;
    if bytes.len() > MAX as usize {
        return Err("256 MB 이하의 구역 파일로 나누어 주세요.");
    }
    model::parse(&bytes)
}
fn primary(label: &str) -> Button<'_> {
    Button::new(RichText::new(label).color(Color32::WHITE).strong()).fill(rgb(26, 103, 209))
}
impl Viewer {
    pub fn clear(&mut self) {
        *self = Self {
            browser: self.browser,
            ..Default::default()
        };
    }
    pub fn web_upload(&mut self, name: String, bytes: &[u8], role: Role) -> String {
        self.error.clear();
        self.finish_import(name.into(), role, model::parse(bytes))
    }
    pub fn drawing(&self) -> bool {
        self.pipeline.busy()
    }
    pub fn has_files(&self) -> bool {
        !self.scene.files.is_empty()
    }
    pub fn open_review(&mut self) {
        if self.scene.visible_count > 0 {
            self.review = Some(Review::new(&self.scene, 0));
        }
    }
    pub fn request_import(&mut self, paths: Vec<PathBuf>) {
        self.export.reset_scope();
        if self.browser {
            self.pick_role = None;
            self.pick_requested = true;
        } else {
            self.choose_role = Some(paths);
        }
    }
    fn pick_files(&mut self, ctx: &Context, role: Role) {
        self.path_role = role;
        if self.browser {
            self.pick_role = Some(role);
            self.pick_requested = true;
            return;
        }
        if let Some(paths) = choose() {
            for path in paths {
                self.load(path, role, ctx);
            }
        }
    }
    // Read sequentially so simultaneous drops cannot overwrite a pending
    // import, and only one file's parser buffers are resident at a time.
    pub fn load(&mut self, path: PathBuf, role: Role, ctx: &Context) {
        if self.browser {
            return;
        }
        if self.queue.is_empty() {
            self.error.clear();
        }
        self.review = None;
        self.path.clear();
        self.queue.push_back((path, role));
        self.start_next(ctx);
    }
    fn start_next(&mut self, ctx: &Context) {
        if self.pending.is_some() {
            return;
        }
        let Some((path, _)) = self.queue.front().cloned() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let ctx = ctx.clone();
        let duplicate = self.scene.files.iter().any(|f| f.path == path);
        std::thread::spawn(move || {
            let result = if duplicate {
                Err("이미 열린 파일입니다.")
            } else {
                read(&path)
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
    pub fn poll(&mut self, ctx: &Context) -> Option<String> {
        let result = match self.pending.as_ref()?.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return None;
            }
            Err(_) => Err("가져오기 중단"),
        };
        self.pending = None;
        let (path, role) = self.queue.pop_front()?;
        let status = self.finish_import(path, role, result);
        self.start_next(ctx);
        Some(status)
    }
    pub fn load_for_capture(&mut self, path: PathBuf, role: Role) -> String {
        let result = read(&path);
        self.finish_import(path, role, result)
    }
    fn finish_import(&mut self, path: PathBuf, role: Role, result: model::Result<Model>) -> String {
        let file = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        match result.and_then(|m| Arc::make_mut(&mut self.scene).add(path, role, m)) {
            Ok(()) => {
                self.scene_changed();
                format!("{} 리소스 분석 완료", role.label())
            }
            Err(e) => {
                if !self.error.is_empty() {
                    self.error.push('\n');
                }
                self.error.push_str(&format!("{file}  ·  {e}"));
                "RVM 가져오기 실패".into()
            }
        }
    }
    fn scene_changed(&mut self) {
        // Fit all visible files without changing the user's view direction.
        self.camera = Camera {
            yaw: self.camera.yaw,
            pitch: self.camera.pitch,
            wire: self.camera.wire,
            ..Default::default()
        };
        self.pipeline = Default::default();
        self.collapsed.clear();
        self.export.reset_scope();
        self.query.clear();
        self.review = None;
        self.refresh_rows();
    }
    fn refresh_rows(&mut self) {
        self.rows.clear();
        let q = self.query.to_lowercase();
        for file in self.scene.files.iter().filter(|f| f.visible) {
            let all = q.is_empty() || file.name.to_lowercase().contains(&q);
            let mut i = 0;
            while i < file.model.groups.len() {
                let g = &file.model.groups[i];
                let id = file.base + i;
                if g.count > 0 && (all || g.name.to_lowercase().contains(&q)) {
                    self.rows.push(id);
                }
                i = if q.is_empty() && self.collapsed.contains(&id) {
                    g.end
                } else {
                    i + 1
                };
            }
        }
    }
    fn change_file(&mut self, index: usize, remove: bool) {
        let scene = Arc::make_mut(&mut self.scene);
        if scene.files[index].role == Role::Hull {
            self.overlay = Default::default();
        }
        if remove {
            scene.files.remove(index);
        } else {
            let file = &mut scene.files[index];
            file.visible = !file.visible;
        }
        scene.reindex();
        self.scene_changed();
    }
    pub fn toolbar(&mut self, ui: &mut Ui, light: &mut bool) {
        let loaded = self.has_files();
        for role in Role::ALL {
            if ui
                .add(
                    Button::new(
                        RichText::new(format!("+ {}", role.label()))
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(role.color()),
                )
                .on_hover_text(role.hint())
                .clicked()
            {
                self.pick_files(ui.ctx(), role);
            }
        }
        if loaded {
            if !self.browser
                && ui
                    .button("경로")
                    .on_hover_text("경로로 파일 추가")
                    .clicked()
            {
                self.path_open = true;
            }
            ui.separator();
            for (title, yaw, pitch) in [
                ("등각", 0.68, 0.45),
                ("측면", 0., 0.),
                ("평면", 0., PI / 2.),
                ("정면", PI / 2., 0.),
            ] {
                if ui
                    .selectable_label(self.camera.yaw == yaw && self.camera.pitch == pitch, title)
                    .clicked()
                {
                    self.camera = Camera {
                        yaw,
                        pitch,
                        zoom: 1.,
                        pan: Vec2::ZERO,
                        ..self.camera
                    };
                }
            }
            ui.checkbox(&mut self.camera.wire, "와이어");
            if ui.button("전체 보기").clicked() {
                self.camera = Camera::default();
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.available_width() > 85.
                && ui
                    .button(if *light {
                        "어두운 배경"
                    } else {
                        "밝은 배경"
                    })
                    .clicked()
            {
                *light = !*light;
            }
        });
    }
    fn file_list(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.strong("리소스");
            ui.weak(format!(
                "{}개 표시 / {}개",
                self.scene.visible_count,
                self.scene.files.len()
            ));
        });
        ui.add_space(3.);
        let mut action = None;
        let mut switch = None;
        ScrollArea::vertical()
            .id_salt("rvm_files")
            .max_height(100.)
            .show(ui, |ui| {
                for (index, file) in self.scene.files.iter().enumerate() {
                    ui.push_id(index, |ui| {
                        ui.horizontal(|ui| {
                            let mut visible = file.visible;
                            if ui
                                .checkbox(&mut visible, "")
                                .on_hover_text("파일 표시 / 숨기기")
                                .changed()
                            {
                                action = Some((index, false));
                            }
                            let color = file.role.color();
                            let badge = Button::new(RichText::new(file.role.label()).size(11.5).strong().color(color)).fill(color.gamma_multiply(0.11));
                            if ui.add_sized([44.,21.],badge).on_hover_text("클릭하여 Hull ↔ Outfit 변경").clicked() {
                                switch=Some(index);
                            }
                            let w = (ui.available_width() - 34.).max(40.);
                            let active = self.camera.selected.unwrap_or(self.camera.focus);
                            let selected =
                                (file.base..file.base + file.model.groups.len()).contains(&active);
                            let label = ui
                                .add_enabled_ui(visible, |ui| {
                                    ui.add_sized(
                                        [w, 23.],
                                        Button::new(&file.name)
                                            .truncate()
                                            .frame(selected)
                                            .selected(selected),
                                    )
                                })
                                .inner
                                .on_hover_text(format!(
                                    "{}\n형상 {}개 · 재질 코드 {}개 · 두 번 클릭하면 이 파일만 표시",
                                    file.path.display(),
                                    file.model.groups[0].count,file.model.analysis.materials
                                ));
                            if label.clicked() {
                                self.camera.focus = 0;
                                self.camera.selected = Some(file.base);
                            }
                            if label.double_clicked() {
                                self.camera = Camera {
                                    focus: file.base,
                                    ..Default::default()
                                };
                            }
                            if ui
                                .add_sized([22., 21.], Button::new("×").frame(false))
                                .on_hover_text(format!("{} 닫기", file.name))
                                .clicked()
                            {
                                action = Some((index, true));
                            }
                        })
                    });
                }
            });
        if let Some(i) = switch {
            self.switch_role(i);
        }
        if let Some((i, remove)) = action {
            self.change_file(i, remove);
        }
        ui.add_space(5.);
        ui.separator();
        ui.add_space(5.);
    }
    pub fn sidebar(&mut self, ui: &mut Ui) {
        if !self.has_files() {
            ui.strong("참조 모델 가져오기");
            ui.add_space(6.);
            if self.browser {
                ui.label("RVM 또는 REV 파일을 브라우저에 끌어 놓으세요. 파일은 현재 서버에서 처리합니다.");
                return;
            }
            ui.label("파일을 창에 놓거나 경로를 입력하세요.");
            self.path_choice(ui);
            ui.add(
                TextEdit::singleline(&mut self.path)
                    .hint_text("파일 경로 (.rvm / .rev)")
                    .desired_width(ui.available_width()),
            );
            if ui
                .add_enabled(
                    !self.path.trim().is_empty() && self.pending.is_none(),
                    Button::new("경로에서 열기"),
                )
                .clicked()
            {
                self.load(PathBuf::from(self.path.trim()), self.path_role, ui.ctx());
            }
            return;
        };
        self.file_list(ui);
        if self.scene.visible_count == 0 {
            return;
        }
        ui.horizontal(|ui| {
            ui.strong("모델 탐색");
            ui.weak(format!(
                "{}개 그룹",
                self.scene
                    .files
                    .iter()
                    .filter(|f| f.visible)
                    .map(|f| f.model.groups.len() - 1)
                    .sum::<usize>()
            ));
        });
        ui.add_space(4.);
        if ui
            .add(
                TextEdit::singleline(&mut self.query)
                    .hint_text("그룹 이름 검색")
                    .desired_width(ui.available_width()),
            )
            .changed()
        {
            self.refresh_rows();
        }
        let m = &self.scene;
        ui.add_space(4.);
        let h = (ui.available_height() - 6.).max(128.);
        let mut fold = None;
        ScrollArea::vertical()
            .id_salt("rvm groups")
            .max_height(h)
            .show_rows(ui, 23., self.rows.len(), |ui, range| {
                for row in range {
                    let i = self.rows[row];
                    let (file, local) = m.local(i);
                    let g = &file.model.groups[local];
                    let (r, res) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 23.), Sense::click());
                    let p = ui.painter();
                    if self.camera.selected == Some(i) || res.hovered() {
                        p.rect_filled(r, 3., rgb(217, 235, 255));
                    }
                    let o = r.left_center() + vec2(22. + g.level.min(5) as f32 * 10., 0.);
                    let can_fold = self.query.is_empty() && g.end > local + 1;
                    if can_fold {
                        let a = o - vec2(13., 0.);
                        let chevron = if self.collapsed.contains(&i) {
                            [vec2(-2., -4.), vec2(2., 0.), vec2(-2., 4.)]
                        } else {
                            [vec2(-4., -2.), vec2(0., 2.), vec2(4., -2.)]
                        };
                        p.add(Shape::line(chevron.map(|v| a + v).to_vec(), (1.4, NAVY)));
                    }
                    p.rect_filled(
                        Rect::from_center_size(o, vec2(9., 9.)),
                        2.,
                        file.model.color(local),
                    );
                    p.with_clip_rect(
                        p.clip_rect()
                            .intersect(Rect::from_min_max(r.min, r.max - vec2(42., 0.))),
                    )
                    .text(
                        o + vec2(10., 0.),
                        Align2::LEFT_CENTER,
                        if local == 0 { &file.name } else { &g.name },
                        FontId::proportional(13.),
                        NAVY,
                    );
                    p.text(
                        r.right_center() - vec2(4., 0.),
                        Align2::RIGHT_CENTER,
                        g.count.to_string(),
                        FontId::proportional(12.),
                        rgb(86, 111, 138),
                    );
                    if can_fold
                        && res.clicked()
                        && res
                            .interact_pointer_pos()
                            .is_some_and(|pos| pos.x < o.x - 5.)
                    {
                        fold = Some(i);
                        continue;
                    }
                    if res.clicked() {
                        if !m.range(self.camera.focus).contains(&i) {
                            self.camera = Camera::default();
                        }
                        self.camera.selected = Some(i);
                    }
                    if res.double_clicked() {
                        self.camera = Camera {
                            focus: i,
                            ..Default::default()
                        };
                    }
                    res.on_hover_text(format!("{}\n두 번 클릭하면 이 그룹만 표시", m.path(i)));
                }
            });
        if let Some(i) = fold {
            if !self.collapsed.remove(&i) {
                self.collapsed.insert(i);
            }
            self.refresh_rows();
        }
        if self.rows.is_empty() {
            ui.label("검색 결과 없음");
        }
    }
    pub fn footer(&mut self, ctx: &Context) {
        let m = &self.scene;
        if m.visible_count == 0 {
            return;
        }
        let mut close = false;
        let id = self.camera.selected.unwrap_or(self.camera.focus);
        let g = m.group(id);
        let [l, b, h] = g.bounds.size();
        TopBottomPanel::bottom("rvm details")
            .exact_height(80.)
            .frame(
                Frame::new()
                    .fill(Color32::WHITE)
                    .inner_margin(Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(format!("형상 {}개", g.count));
                    ui.separator();
                    ui.label(format!("X   {l:.3} m      Y   {b:.3} m      Z   {h:.3} m"));
                    if ui.button("치수 복사").clicked() {
                        ctx.copy_text(format!("{}\t{l:.4}\t{b:.4}\t{h:.4}", m.path(id)));
                    }
                    if ui
                        .add_enabled(id != 0, Button::new("그룹만 보기"))
                        .clicked()
                    {
                        self.camera = Camera {
                            focus: id,
                            ..Default::default()
                        };
                    }
                    if ui
                        .add_enabled(self.pending.is_none(), primary("분석 결과 · 설계 적용"))
                        .clicked()
                    {
                        self.review = Some(Review::new(m, id));
                    }
                    if ui
                        .button(if m.files.len() > 1 {
                            "전체 닫기"
                        } else {
                            "모델 닫기"
                        })
                        .clicked()
                    {
                        close = true;
                    }
                });
                ui.add_space(4.);
                ui.horizontal(|ui| {
                    for (role, summary) in Role::ALL.into_iter().zip(&m.summaries) {
                        if summary.is_empty() {
                            continue;
                        }
                        if ui
                            .add(
                                Button::new(RichText::new(summary).strong().color(role.color()))
                                    .frame(false),
                            )
                            .on_hover_text(format!("표시 중인 {} 분석 결과 보기", role.label()))
                            .clicked()
                        {
                            self.review = Some(Review::by_role(m, role));
                        }
                        ui.separator();
                    }
                    ui.add(Label::new(RichText::new(m.path(id)).color(NAVY)).truncate());
                });
            });
        if close {
            self.clear();
        }
    }
    pub fn show(&mut self, ui: &mut Ui, ws: &workspace::Workspace, synchronous: bool) {
        if self.path_open {
            Window::new("경로로 파일 추가")
                .resizable(false)
                .collapsible(false)
                .show(ui.ctx(), |ui| {
                    self.path_choice(ui);
                    ui.add(
                        TextEdit::singleline(&mut self.path)
                            .desired_width(370.)
                            .hint_text("파일 경로 (.rvm / .rev)"),
                    );
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(!self.path.trim().is_empty(), primary("파일 추가"))
                            .clicked()
                        {
                            self.load(PathBuf::from(self.path.trim()), self.path_role, ui.ctx());
                            self.path_open = false;
                        }
                        if ui.button("취소").clicked() {
                            self.path_open = false;
                        }
                    });
                });
        }
        if !self.error.is_empty() {
            Frame::new()
                .fill(rgb(255, 238, 231))
                .inner_margin(8)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let summary = if self.error.lines().count() > 1 {
                            format!(
                                "{}개 파일을 열지 못했습니다.  {}",
                                self.error.lines().count(),
                                self.error.lines().next().unwrap()
                            )
                        } else {
                            self.error.clone()
                        };
                        ui.add_sized(
                            [ui.available_width() - 70., 23.],
                            Label::new(RichText::new(summary).color(rgb(172, 60, 36))).truncate(),
                        )
                        .on_hover_text(&self.error);
                        if ui.button("닫기").clicked() {
                            self.error.clear();
                        }
                    });
                });
        }
        if self.pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!(
                    "{} 리소스 분석 중…  {}개 남음",
                    self.queue[0].1.label(),
                    self.queue.len()
                ));
            });
        }
        if !self.has_files() {
            ws.background(ui.painter(), ui.available_rect_before_wrap());
            ui.add_space((ui.available_height() * 0.5 - 130.).max(0.));
            ui.vertical_centered(|ui| {
                Frame::new()
                    .fill(Color32::WHITE)
                    .stroke((1., workspace::RULE))
                    .corner_radius(10.)
                    .inner_margin(28)
                    .show(ui, |ui| {
                        ui.set_width(360.);
                        ui.vertical_centered(|ui| {
                            ui.heading("RVM 모델 가져오기");
                            ui.add_space(10.);
                            ui.label("창에 파일을 끌어 놓거나 컴퓨터에서 선택하세요.");
                            ui.label("바이너리 RVM  ·  텍스트 REV  ·  최대 256 MB");
                            ui.add_space(18.);
                            for role in Role::ALL {
                                if ui
                                    .add_sized(
                                        [220., 32.],
                                        Button::new(
                                            RichText::new(role.hint())
                                                .color(Color32::WHITE)
                                                .strong(),
                                        )
                                        .fill(role.color()),
                                    )
                                    .clicked()
                                {
                                    self.pick_files(ui.ctx(), role);
                                }
                            }
                            if ui
                                .add_enabled(
                                    self.pending.is_none(),
                                    Button::new("배관 모듈 예제 보기"),
                                )
                                .clicked()
                            {
                                match model::parse(include_bytes!("../../assets/module.rev")) {
                                    Ok(m) => {
                                        self.error.clear();
                                        self.finish_import(
                                            "배관 모듈 예제".into(),
                                            Role::Outfit,
                                            Ok(m),
                                        );
                                    }
                                    Err(e) => self.error = e.into(),
                                }
                            }
                            ui.add_space(10.);
                            ui.small("자동 분석 후 결과를 검토하고 설계에 적용하세요.");
                        });
                    });
            });
            return;
        };
        let (res, p) = ui.allocate_painter(
            ui.available_size().max(vec2(1., 1.)),
            Sense::click_and_drag(),
        );
        let r = res.rect;
        ws.background(&p, r);
        let m = &self.scene;
        if m.visible_count == 0 {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                "왼쪽 리소스 목록에서 표시할 파일을 선택하세요.",
                FontId::proportional(15.),
                if ws.light { NAVY } else { Color32::WHITE },
            );
            return;
        }
        let c = &mut self.camera;
        let before = *c;
        if res.double_clicked() {
            *c = Camera::default();
        }
        if res.dragged_by(PointerButton::Primary) {
            c.yaw += res.drag_delta().x * 0.008;
            c.pitch = (c.pitch + res.drag_delta().y * 0.008).clamp(-PI / 2., PI / 2.);
        }
        if res.dragged_by(PointerButton::Secondary) {
            c.pan += res.drag_delta();
        }
        if res.hovered() {
            let old = c.zoom;
            c.zoom =
                (old * ui.input(|i| (i.smooth_scroll_delta.y * 0.003).exp())).clamp(0.05, 100.);
            if let Some(pos) = res.hover_pos() {
                c.pan += (pos - r.center() - c.pan) * (1. - c.zoom / old);
            }
        }
        let moved = *c != before && !res.double_clicked();
        // Read the ID map belonging to the frame actually clicked, before
        // polling a newer camera frame. Scale it when resizing the viewport.
        if res.clicked() && !res.double_clicked() {
            if let Some(shown) = &self.pipeline.shown {
                if shown.camera.focus == c.focus && shown.camera.wire == c.wire {
                    c.selected = res
                        .interact_pointer_pos()
                        .and_then(|pos| shown.pick((pos - r.min) / r.size() * shown.size));
                    ui.ctx().request_repaint();
                }
            }
        }
        self.pipeline
            .update(ui.ctx(), m, *c, r.size(), moved, synchronous);
        let fg = if ws.light { NAVY } else { Color32::WHITE };
        let Some(scene) = self.pipeline.shown.as_ref() else {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                "3D 모델 그리는 중…",
                FontId::proportional(15.),
                fg,
            );
            return;
        };
        p.image(
            scene.texture.id(),
            r,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        if r.width() > 650. {
            let mode = if scene.preview {
                "빠른 보기"
            } else {
                "정밀 보기"
            };
            p.text(
                r.right_top() + vec2(-20., 18.),
                Align2::RIGHT_TOP,
                format!(
                    "{mode}    |    렌더링  {:.1} ms",
                    self.pipeline.elapsed.as_secs_f64() * 1000.
                ),
                FontId::proportional(13.),
                fg,
            );
        }
        let title_right = if r.width() > 650. {
            r.right() - 215.
        } else {
            r.right() - 20.
        };
        p.with_clip_rect(Rect::from_min_max(r.min, pos2(title_right, r.bottom())))
            .text(
                r.min + vec2(20., 18.),
                Align2::LEFT_TOP,
                format!(
                    "{}    ·    {:.0}%",
                    m.title(scene.camera.focus),
                    scene.camera.zoom * 100.
                ),
                FontId::proportional(14.),
                fg,
            );
        if m.skipped > 0 {
            p.text(
                r.min + vec2(20., 41.),
                Align2::LEFT_TOP,
                format!("미지원 레코드 {}개 제외", m.skipped),
                FontId::proportional(13.),
                rgb(209, 93, 26),
            );
        }
        p.text(
            r.center_bottom() - vec2(0., 22.),
            Align2::CENTER_BOTTOM,
            "클릭 선택    ·    드래그 회전    ·    오른쪽 드래그 이동    ·    휠 확대",
            FontId::proportional(13.),
            fg,
        );
        let origin = r.left_bottom() + vec2(65., -66.);
        for (axis, color, name) in [
            (0, rgb(231, 88, 62), "X"),
            (1, rgb(11, 163, 116), "Y"),
            (2, rgb(18, 135, 232), "Z"),
        ] {
            let v = scene.projection.axes[axis];
            let dir = vec2(v[0], v[1]);
            if dir.length() > 0.05 {
                p.arrow(origin, dir * 35., (2., color));
                p.text(
                    origin + dir * 46.,
                    Align2::CENTER_CENTER,
                    name,
                    FontId::proportional(12.),
                    fg,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests;
