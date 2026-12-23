use super::*;
const INK: Color32 = Color32::from_rgb(29, 49, 72);
const BLUE: Color32 = Color32::from_rgb(26, 103, 209);
const MUTED: Color32 = Color32::from_rgb(87, 109, 134);
pub const RULE: Color32 = Color32::from_rgb(216, 226, 236);
pub struct Workspace {
    paper: TextureHandle,
    ocean: TextureHandle,
    pub light: bool,
    pub pan: Vec2,
    expanded: bool,
    pub design_view: usize,
    offsets: [Vec2; 11],
}
impl Workspace {
    pub fn new(ctx: &Context) -> Self {
        let texture = |name: &str, bytes: &[u8]| {
            let im = image::load_from_memory(bytes).unwrap().to_rgba8();
            let size = [im.width() as _, im.height() as _];
            ctx.load_texture(
                name,
                ColorImage::from_rgba_unmultiplied(size, im.as_raw()),
                TextureOptions::LINEAR,
            )
        };
        ctx.style_mut(|s| {
            s.spacing.button_padding = vec2(8., 4.);
            s.spacing.item_spacing = vec2(7., 5.);
            s.visuals.panel_fill = Color32::WHITE;
            s.visuals.window_fill = rgb(249, 251, 254);
            s.visuals.widgets.noninteractive.fg_stroke.color = INK;
            s.visuals.widgets.noninteractive.bg_stroke.color = RULE;
            s.visuals.widgets.inactive.weak_bg_fill = rgb(234, 240, 247);
            s.visuals.widgets.inactive.fg_stroke.color = INK;
            s.visuals.widgets.hovered.weak_bg_fill = rgb(216, 232, 251);
            s.visuals.widgets.hovered.bg_stroke = Stroke::new(1_f32, rgb(145, 186, 235));
            s.visuals.selection.bg_fill = rgb(198, 226, 255);
            s.visuals.selection.stroke = Stroke::new(1_f32, BLUE);
            s.visuals.striped = true;
            for t in [TextStyle::Body, TextStyle::Button] {
                s.text_styles.insert(t, FontId::proportional(14.));
            }
        });
        Self {
            paper: texture("paper", include_bytes!("../assets/paper.png")),
            ocean: texture("ocean", include_bytes!("../assets/ocean.png")),
            light: true,
            pan: Vec2::ZERO,
            expanded: false,
            design_view: 0,
            offsets: [Vec2::ZERO; 11],
        }
    }
    pub fn background(&self, p: &Painter, r: Rect) {
        let texture = if self.light { &self.paper } else { &self.ocean };
        p.image(
            texture.id(),
            r,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
    }
}
fn icon(p: &Painter, o: Pos2, id: usize, c: Color32) {
    let st = Stroke::new(1.6_f32, c);
    let path = |coords: &[(f32, f32)]| {
        p.add(Shape::line(
            coords.iter().map(|&(x, y)| o + vec2(x, y)).collect(),
            st,
        ));
    };
    let dot = |x, y| {
        p.circle_filled(o + vec2(x, y), 2.4, c);
    };
    let box_at = |x, y, w, h| {
        p.rect_stroke(
            Rect::from_center_size(o + vec2(x, y), vec2(w, h)),
            2.,
            st,
            StrokeKind::Middle,
        );
    };
    match id {
        0 => {
            path(&[
                (-9., -2.),
                (0., -6.),
                (9., -2.),
                (6., 5.),
                (0., 8.),
                (-6., 5.),
                (-9., -2.),
            ]);
            path(&[(0., -6.), (0., 8.)]);
            path(&[(-5., -4.), (-5., -8.), (5., -8.), (5., -4.)]);
        }
        1 => {
            for t in [-5., 0., 5.] {
                path(&[(-8., t + 2.), (-3., t - 2.), (4., t - 2.), (8., t + 2.)]);
            }
        }
        2 | 7 => {
            box_at(0., 0., 17., 13.);
            for x in [-3., 3.] {
                path(&[(x, -6.), (x, 6.)]);
            }
            if id == 7 {
                path(&[(-8., 1.), (8., 1.)]);
            }
        }
        3 => {
            for t in [-4., 2., 8.] {
                path(&[(-9., t), (-5., t - 2.), (0., t), (5., t - 2.), (9., t)]);
            }
        }
        4 => {
            path(&[
                (-2., -8.),
                (0., -1.),
                (7., 1.),
                (0., 3.),
                (-2., 9.),
                (-4., 3.),
                (-9., 1.),
                (-4., -1.),
                (-2., -8.),
            ]);
            path(&[(6., -9.), (6., -3.)]);
            path(&[(3., -6.), (9., -6.)]);
        }
        5 => {
            path(&[(-9., 7.), (9., 7.)]);
            path(&[(-8., -1.), (-3., 4.), (5., 1.), (7., -6.), (-8., -1.)]);
            path(&[(0., -9.), (0., 5.)]);
        }
        6 => {
            path(&[
                (-8., -4.),
                (0., -9.),
                (8., -4.),
                (0., 1.),
                (-8., -4.),
                (-8., 4.),
                (0., 9.),
                (8., 4.),
                (8., -4.),
            ]);
            path(&[(0., 1.), (0., 9.)]);
        }
        8 => {
            path(&[(-9., -5.), (1., -5.), (1., 5.), (9., 5.)]);
            for x in [-6., 6.] {
                let y = if x < 0. { -5. } else { 5. };
                path(&[(x, y - 3.), (x, y + 3.)]);
            }
        }
        9 => path(&[
            (2., -9.),
            (-7., 1.),
            (0., 1.),
            (-2., 9.),
            (7., -2.),
            (0., -2.),
            (2., -9.),
        ]),
        10 => {
            for y in [-6., 0., 6.] {
                box_at(0., y, 16., 5.);
            }
        }
        11 => {
            path(&[(-7., -7.), (-7., -1.), (7., -1.), (7., 7.)]);
            dot(-7., -7.);
            dot(7., 7.);
            dot(7., -1.);
        }
        17 => {
            path(&[(-8., 2.),(-8., 7.),(8., 7.),(8., 2.)]);
            path(&[(0.,-9.),(0.,3.)]);
            path(&[(-4.,-1.),(0.,3.),(4.,-1.)]);
        }
        18 => {
            path(&[(-8., 2.),(-8., 7.),(8., 7.),(8., 2.)]);
            path(&[(0.,3.),(0.,-9.)]);
            path(&[(-4.,-5.),(0.,-9.),(4.,-5.)]);
        }
        19 => {
            path(&[(-8.,-7.),(-8.,6.),(-2.,6.)]);
            path(&[(-8.,-4.),(-2.,-4.)]);
            box_at(3.,-4.,9.,6.);
            box_at(3.,6.,9.,6.);
        }
        12 => {
            box_at(0., 0., 15., 17.);
            path(&[(-4., 0.), (4., 0.)]);
            path(&[(0., -4.), (0., 4.)]);
        }
        13 => {
            box_at(0., 0., 16., 16.);
            box_at(0., 4., 9., 7.);
            path(&[(-4., -8.), (-4., -4.), (3., -4.), (3., -8.)]);
        }
        14 => path(&[
            (-9., 7.),
            (-9., -7.),
            (-2., -7.),
            (0., -4.),
            (7., -4.),
            (7., 0.),
            (-6., 0.),
            (-9., 7.),
            (6., 7.),
            (9., 0.),
            (6., 0.),
        ]),
        15 => {
            path(&[
                (-8., -3.),
                (2., -3.),
                (6., -1.),
                (7., 3.),
                (4., 7.),
                (-2., 7.),
            ]);
            path(&[(-3., -8.), (-8., -3.), (-3., 2.)]);
        }
        16 => {
            p.circle_stroke(o, 8., st);
            path(&[(-4., 0.), (-1., 3.), (5., -3.)]);
        }
        _ => {}
    }
}
fn action(ui: &mut Ui, id: usize, name: &str, w: f32, active: bool) -> bool {
    let compact = (ui.ctx().screen_rect().width() < 1230. && matches!(id, 11|16))
        || (ui.ctx().screen_rect().width() < 1080. && matches!(id, 4|12..=15));
    let (r, res) = ui.allocate_exact_size(vec2(if compact {34.} else {w}, 32.), Sense::click());
    let p = ui.painter();
    if active || res.hovered() {
        p.rect_filled(r, 6., if active { BLUE } else { rgb(47, 69, 97) });
    }
    icon(
        p,
        r.left_center() + vec2(17., 0.),
        id,
        if active {
            Color32::WHITE
        } else {
            rgb(169, 204, 236)
        },
    );
    if compact {
        return res.on_hover_text(name).on_hover_cursor(CursorIcon::PointingHand).clicked();
    }
    p.text(
        r.left_center() + vec2(33., 0.),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(14.),
        Color32::WHITE,
    );
    res.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
impl Studio {
    pub fn rvm_menu(&mut self, ui: &mut Ui) {
        let (r, _) = ui.allocate_exact_size(vec2(6., 26.), Sense::hover());
        ui.painter().line_segment([r.center_top(), r.center_bottom()], (1., rgb(66, 85, 110)));
        if action(ui, 19, "RVM 모델", 103., self.view == 12) {
            self.view = if self.view == 12 { self.workspace.design_view } else { 12 };
        }
        if action(ui, 17, "가져오기", 95., false) {
            self.import_rvm();
        }
        if action(ui, 18, "내보내기", 95., self.rvm.export_open()) {
            self.view = 12;
            self.rvm.request_export();
        }
    }
}
pub fn file_action(ui: &mut Ui, id: usize, name: &str) -> bool {
    action(
        ui,
        id,
        name,
        if id == 15 {
            96.
        } else if id == 12 {
            84.
        } else {
            70.
        },
        false,
    )
}
pub fn brand(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(192., 36.), Sense::hover());
    let p = ui.painter();
    let o = r.left_center() + vec2(17., 0.);
    for (dy, c) in [
        (-6., rgb(86, 204, 241)),
        (1., rgb(67, 157, 246)),
        (8., rgb(49, 115, 222)),
    ] {
        p.add(Shape::convex_polygon(
            [
                (-16., -7.),
                (0., -2.),
                (16., -7.),
                (12., -1.),
                (0., 4.),
                (-12., -1.),
            ]
            .map(|(x, y)| o + vec2(x, y + dy))
            .to_vec(),
            c,
            Stroke::NONE,
        ));
    }
    let mut wordmark = text::LayoutJob::default();
    for part in APP_NAME.split_inclusive('.') {
        let color = if part == "AI" { rgb(98, 214, 255) } else { Color32::WHITE };
        wordmark.append(part, 0., TextFormat::simple(FontId::proportional(22.), color));
    }
    let mark = p.layout_job(wordmark);
    p.galley(o + vec2(28., -mark.size().y / 2.), mark, Color32::WHITE);
    p.line_segment(
        [
            r.right_center() - vec2(0., 12.),
            r.right_center() + vec2(0., 12.),
        ],
        (1., rgb(66, 85, 110)),
    );
}
impl Studio {
    pub fn actions(&mut self, ui: &mut Ui) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if action(ui, 4, "AI 전체 설계", 122., true) {
                self.view = 4;
                self.search();
            }
            if action(ui, 16, "통합 검토", 104., self.review) {
                self.review = true;
            }
            if action(ui, 11, "작업 흐름", 106., self.view == 11) {
                self.view = if self.view == 11 { 0 } else { 11 };
            }
        });
    }
    pub fn tools(&mut self, ui: &mut Ui) {
        let model = matches!(self.view, 0 | 2 | 4 | 6);
        ui.horizontal_centered(|ui| {
            icon(
                ui.painter(),
                ui.cursor().min + vec2(12., ui.available_height() / 2.),
                if self.view == 12 {17} else {self.view},
                BLUE,
            );
            ui.add_space(27.);
            ui.label(
                RichText::new(MODES[self.view])
                    .size(16.)
                    .strong()
                    .color(INK),
            );
            ui.separator();
            if self.view == 12 {
                self.rvm.toolbar(ui, &mut self.workspace.light);
                return;
            }
            if model {
                for (name, y, h) in [
                    ("등각", 0.84, 0.4),
                    ("측면", 0., 0.),
                    ("평면", 0., std::f32::consts::FRAC_PI_2),
                    ("정면", std::f32::consts::FRAC_PI_2, 0.),
                ] {
                    let on = (self.yaw - y).abs() < 0.001 && (self.pitch - h).abs() < 0.001;
                    if ui.selectable_label(on, name).clicked() {
                        self.yaw = y;
                        self.pitch = h;
                        self.zoom = 1.;
                        self.workspace.pan = Vec2::ZERO;
                    }
                }
                ui.separator();
                if self.view != 6 {
                    ui.checkbox(&mut self.grid, "프레임");
                    ui.checkbox(&mut self.water, "수선면");
                    if self.view==0 && self.rvm.overlay.available(self.d) {
                        ui.checkbox(&mut self.rvm.overlay.visible,"Hull 참조선");
                    }
                }
            } else if self.view == 11 {
                if ui.button("배치 초기화").clicked() {
                    self.workspace.offsets = [Vec2::ZERO; 11];
                }
            } else {
                if ui.button("3D 선체 보기").clicked() {
                    self.view = 0;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if (model && self.view != 6) || self.view == 11 {
                    if ui
                        .button(if self.workspace.light {
                            "어두운 배경"
                        } else {
                            "밝은 배경"
                        })
                        .clicked()
                    {
                        self.workspace.light = !self.workspace.light;
                    }
                }
                if ui.available_width() > 176. {
                    let eq = self.fit.equipment();
                    if !self.elec.rows.is_empty() {
                        let result = review::check(self.d, &eq, &self.elec.rows);
                        let (t, c) = if result.is_ok() {
                            ("펌프 회로 일치", rgb(0, 121, 97))
                        } else {
                            ("회로 검토 필요", rgb(195, 75, 31))
                        };
                        if ui
                            .add(Button::new(RichText::new(t).color(c)).frame(false))
                            .on_hover_text(result.err().unwrap_or("통합 검토 열기".into()))
                            .clicked()
                        {
                            self.review = true;
                        }
                    }
                }
            });
        });
    }
    pub fn navigation(&mut self, ctx: &Context) {
        SidePanel::left("tree")
            .exact_width(224.)
            .frame(Frame::new().fill(rgb(246, 249, 253)).inner_margin(12))
            .show(ctx, |ui| {
                if self.view == 12 {
                    ui.horizontal(|ui| {
                        ui.strong(RichText::new("RVM 모델 트리").color(INK).size(15.));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("설계로 복귀").clicked() {
                                self.view = self.workspace.design_view;
                            }
                        });
                    });
                    ui.add_space(5.);
                    ui.separator();
                    ui.add_space(5.);
                    self.rvm.sidebar(ui);
                    return;
                }
                ScrollArea::vertical().show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for (section, ids) in [
                        ("1. 초기설계  /  INITIAL", &[0, 1, 2, 3, 5, 7][..]),
                        ("2. 선체·조립  /  HULL", &[6][..]),
                        ("3. 의장·도면  /  OUTFIT", &[8][..]),
                        ("4. 계통·전장  /  E&I · P&ID", &[9][..]),
                        ("5. 통합·ERM  /  DATA", &[10, 11][..]),
                    ] {
                        ui.add_space(3.);
                        ui.label(
                            RichText::new(format!("  {section}"))
                                .size(10.5)
                                .color(MUTED)
                                .strong(),
                        );
                        ui.add_space(1.5);
                        for &i in ids {
                            let (r, res) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 25.5),
                                Sense::click(),
                            );
                            let sel = self.view == i;
                            let p = ui.painter();
                            if sel || res.hovered() {
                                p.rect_filled(
                                    r,
                                    5.,
                                    if sel {
                                        rgb(219, 235, 255)
                                    } else {
                                        rgb(232, 239, 247)
                                    },
                                );
                            }
                            if sel {
                                p.rect_filled(
                                    Rect::from_center_size(
                                        r.left_center() + vec2(1.5, 0.),
                                        vec2(3., 17.),
                                    ),
                                    2.,
                                    BLUE,
                                );
                            }
                            icon(
                                p,
                                r.left_center() + vec2(20., 0.),
                                i,
                                if sel { BLUE } else { MUTED },
                            );
                            p.text(
                                r.left_center() + vec2(40., 0.),
                                Align2::LEFT_CENTER,
                                MODES[i],
                                FontId::proportional(14.),
                                if sel { BLUE } else { INK },
                            );
                            if i == 2 {
                                p.text(
                                    r.right_center() - vec2(12., 0.),
                                    Align2::RIGHT_CENTER,
                                    format!(
                                        "{:.0}  {}",
                                        self.d[5],
                                        if self.workspace.expanded { "−" } else { "+" }
                                    ),
                                    FontId::proportional(13.),
                                    MUTED,
                                );
                            }
                            if res.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                if i == 2 {
                                    self.workspace.expanded = !self.workspace.expanded;
                                }
                                self.view = i;
                                self.selected = 0;
                            }
                            if i == 2 && self.workspace.expanded {
                                ui.indent("holds", |ui| {
                                    for k in 1..=self.d[5] as usize {
                                        if ui
                                            .selectable_label(
                                                self.selected == k,
                                                format!("   C-{k:02}    구획 {k}"),
                                            )
                                            .clicked()
                                        {
                                            self.selected = k;
                                            self.view = 2;
                                        }
                                    }
                                });
                            }
                        }
                    }
                    ui.add_space(8.);
                    ui.separator();
                    ui.add_space(6.);

                    ui.label(
                        RichText::new("  선종 프리셋  /  PRESET")
                            .size(11.5)
                            .strong()
                            .color(MUTED),
                    );
                    ui.add_space(5.);
                    let mut picked = None;
                    ComboBox::from_id_salt("ship_preset")
                        .width(ui.available_width())
                        .selected_text(self.vessel_label())
                        .show_ui(ui, |ui| {
                            for (i, p) in PRESETS.iter().enumerate() {
                                let selected = self.preset == Some(i) && self.d == p.d;
                                if ui
                                    .selectable_label(selected, format!("{}  ({})", p.name, p.tag))
                                    .on_hover_text(format!(
                                        "{}\nL {:.0} × B {:.1} × D {:.1} m · T {:.1} m",
                                        p.summary, p.d[0], p.d[1], p.d[2], p.d[3]
                                    ))
                                    .clicked()
                                {
                                    picked = Some(i);
                                }
                            }
                        });
                    if let Some(i) = picked {
                        self.apply_preset(i);
                    }
                    ui.add_space(5.);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("  실증 선박  /  EMPIRICAL")
                                .size(11.)
                                .strong()
                                .color(MUTED),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("DB·검증").clicked() {
                                self.view = 10;
                                self.manager.tab = 5;
                            }
                        });
                    });
                    ui.add_space(3.);
                    self.empirical.ensure_custom_loaded();
                    let mut emp_picked = None;
                    let emp_label = self
                        .empirical
                        .active_id
                        .as_ref()
                        .and_then(|id| self.empirical.ships.iter().find(|s| &s.id == id))
                        .map(|s| s.code.clone())
                        .unwrap_or_else(|| {
                            format!("실증 선박 선택 ({}척)", self.empirical.ships.len())
                        });
                    ComboBox::from_id_salt("empirical_ship_picker")
                        .width(ui.available_width())
                        .selected_text(emp_label)
                        .show_ui(ui, |ui| {
                            for (i, s) in self.empirical.ships.iter().enumerate() {
                                let selected =
                                    self.empirical.active_id.as_deref() == Some(s.id.as_str());
                                if ui
                                    .selectable_label(
                                        selected,
                                        format!("{}  ({})", s.code, s.ship_type),
                                    )
                                    .on_hover_text(format!(
                                        "{}\n{}\nL {:.1} × B {:.1} × D {:.1} m · T {:.1} m · Δ {:.0} t",
                                        s.name,
                                        s.organization,
                                        s.lpp_m,
                                        s.beam_m,
                                        s.depth_m,
                                        s.draft_m,
                                        s.displacement_t
                                    ))
                                    .clicked()
                                {
                                    emp_picked = Some(i);
                                }
                            }
                        });
                    if let Some(i) = emp_picked {
                        self.apply_empirical(i);
                    }
                    ui.add_space(7.);
                    ui.label(
                        RichText::new("  주요 치수  /  DIMENSIONS")
                            .size(11.5)
                            .strong()
                            .color(MUTED),
                    );
                    ui.add_space(6.);
                    Grid::new("dimension_fields")
                        .min_col_width(0.)
                        .striped(false)
                        .spacing([8., 5.])
                        .show(ui, |ui| {
                            for (i, title) in [
                                "길이   L",
                                "폭      B",
                                "깊이   D",
                                "흘수   T",
                                "선형 충실도",
                                "구획 수",
                            ]
                            .iter()
                            .enumerate()
                            {
                                ui.add_sized([77., 24.], Label::new(*title).halign(Align::Min));
                                let old = self.d;
                                let v = ui.add_sized(
                                    [72., 24.],
                                    DragValue::new(&mut self.d[i])
                                        .range(MIN[i]..=MAX[i])
                                        .speed(if i == 4 {
                                            0.01
                                        } else if i == 5 {
                                            1.
                                        } else {
                                            0.1
                                        })
                                        .fixed_decimals(if i == 5 { 0 } else { 2 }),
                                );
                                if v.drag_started() || v.gained_focus() {
                                    self.prev = old;
                                }
                                ui.colored_label(
                                    MUTED,
                                    if i < 4 {
                                        "m"
                                    } else if i == 5 {
                                        "개"
                                    } else {
                                        " "
                                    },
                                );
                                ui.end_row();
                            }
                        });
                    self.d[5] = self.d[5].round();
                    self.d[3] = self.d[3].min(self.d[2]);
                });
            });
    }
}
impl Studio {
    pub fn status(&self, ctx: &Context) {
        TopBottomPanel::bottom("status")
            .exact_height(27.)
            .frame(
                Frame::new()
                    .fill(rgb(22, 40, 61))
                    .inner_margin(Margin::symmetric(15, 0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let c = rgb(190, 209, 229);
                    ui.colored_label(rgb(87, 224, 181), "●");
                    ui.colored_label(Color32::WHITE, &self.msg);
                    ui.separator();
                    ui.label(
                        RichText::new("AI 기반 선박 전체 설계   ·   초기·선체·의장·전장·ERM 통합 (예비 설계용)")
                            .size(12.)
                            .color(c),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{APP_NAME}    |    SI    /    m    ·    t    ·    kW"))
                                .size(12.)
                                .color(c),
                        );
                    });
                });
            });
    }
    pub fn metrics(&mut self, ctx: &Context, m: f32) {
        let d = self.d;
        TopBottomPanel::bottom("results")
            .exact_height(80.)
            .frame(Frame::new().fill(Color32::WHITE).stroke((1., RULE)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    let w = ui.available_width() / 5.;
                    for (i, (t, v, unit, mode)) in [
                        ("배수량", format!("{m:.1}"), "t", 3),
                        ("침수 체적", format!("{:.1}", m / 1.025), "m³", 3),
                        (
                            "방형계수 Cb",
                            format!("{:.3}", m / 1.025 / d[0] / d[1] / d[3]),
                            "",
                            3,
                        ),
                        ("건현", format!("{:.2}", d[2] - d[3]), "m", 0),
                        ("구획 간격", format!("{:.2}", d[0] / d[5]), "m", 2),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let (r, res) = ui.allocate_exact_size(vec2(w, 78.), Sense::click());
                        let p = ui.painter();
                        if res.hovered() {
                            p.rect_filled(r, 0., rgb(238, 245, 252));
                        }
                        if i > 0 {
                            p.line_segment(
                                [
                                    r.left_center() - vec2(0., 21.),
                                    r.left_center() + vec2(0., 21.),
                                ],
                                (1., RULE),
                            );
                        }
                        let mut o = r.left_center() + vec2(14., 0.);
                        if w > 182. {
                            o.x += 16.;
                            p.circle_filled(o, 17., rgb(230, 241, 254));
                            icon(p, o, [3, 6, 1, 0, 2][i], BLUE);
                            o.x += 28.;
                        }
                        p.text(
                            o - vec2(0., 14.),
                            Align2::LEFT_CENTER,
                            t,
                            FontId::proportional(13.),
                            MUTED,
                        );
                        let b = p.text(
                            o + vec2(0., 10.),
                            Align2::LEFT_CENTER,
                            v,
                            FontId::proportional(if w > 170. { 21. } else { 17. }),
                            INK,
                        );
                        p.text(
                            b.right_bottom() + vec2(6., -3.),
                            Align2::LEFT_BOTTOM,
                            unit,
                            FontId::proportional(14.),
                            MUTED,
                        );
                        if res.on_hover_text(format!("{} 열기", MODES[mode])).clicked() {
                            self.view = mode;
                        }
                    }
                });
            });
    }
    pub fn flow(&mut self, ui: &mut Ui) {
        let (r, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let p = ui.painter_at(r);
        self.workspace.background(&p, r);
        let eq = self.fit.equipment();
        self.elec.initialize(self.d, &mut self.fit);
        let loads: f32 = self.elec.rows.iter().map(|v| v.1).sum();
        let w = (r.width() / 4. - 32.).min(198.);
        let h = (r.height() / 3. - 36.).clamp(84., 120.);
        let nodes = [
            (4, 0, 0, format!("목표 {:.0} t", self.goal)),
            (
                0,
                0,
                1,
                format!("L {:.1}  ×  B {:.1}", self.d[0], self.d[1]),
            ),
            (6, 2, 0, format!("갑판 {}층 · 조립·네스팅", self.layout[0])),
            (2, 1, 1, format!("구획 {:.0}개", self.d[5])),
            (3, 0, 2, format!("{:.0} t · 저항·추진", mass(self.d))),
            (8, 3, 0, format!("장비 {}대 · 도면·사양", eq.len())),
            (9, 3, 1, format!("{loads:.1} kW · P&ID·시트")),
            (10, 3, 2, "ERM 자재 · 이력 · 시험".into()),
            (1, 1, 0, "측면·반폭·정면 선도".into()),
            (5, 1, 2, format!("IMO · 손상복원성 (KG {:.1}m)", self.kg)),
            (7, 2, 1, format!("밀도 {:.2} t/m³", self.density)),
        ];
        let mut rects = vec![];
        for (i, (_, x, y, _)) in nodes.iter().enumerate() {
            let center = r.min
                + vec2(
                    (0.5 + *x as f32) * r.width() / 4.,
                    (0.5 + *y as f32) * r.height() / 3.,
                );
            let off = &mut self.workspace.offsets[i];
            let bounds = r.shrink2(vec2(w, h) * 0.5 + vec2(6., 6.));
            *off = bounds.clamp(center + *off) - center;
            let area = Rect::from_center_size(center + *off, vec2(w, h));
            let drag = ui
                .interact(
                    Rect::from_min_size(area.min, vec2(w, 34.)),
                    ui.id().with(("node", i)),
                    Sense::drag(),
                )
                .on_hover_cursor(CursorIcon::Grab);
            if drag.dragged() {
                *off += drag.drag_delta();
            }
            let c = r
                .shrink2(vec2(w, h) * 0.5 + vec2(6., 6.))
                .clamp(center + *off);
            rects.push(Rect::from_center_size(c, vec2(w, h)));
        }
        for (i, j) in [
            (0, 1),
            (0, 8),
            (8, 2),
            (1, 3),
            (1, 4),
            (8, 3),
            (2, 5),
            (5, 6),
            (3, 10),
            (4, 9),
            (6, 7),
        ] {
            let (a, b, d) = if nodes[i].1 == nodes[j].1 {
                (
                    rects[i].center_bottom(),
                    rects[j].center_top(),
                    vec2(0., 26.),
                )
            } else {
                (
                    rects[i].right_center(),
                    rects[j].left_center(),
                    vec2(36., 0.),
                )
            };
            let c = if self.workspace.light {
                BLUE
            } else {
                rgb(66, 204, 236)
            };
            p.add(epaint::CubicBezierShape::from_points_stroke(
                [a, a + d, b - d, b],
                false,
                Color32::TRANSPARENT,
                (2.2, c),
            ));
            for pt in [a, b] {
                p.circle_filled(pt, 5., c);
            }
        }
        for (i, (id, _, _, title)) in nodes.iter().enumerate() {
            let b = rects[i];
            let c = if i == 0 {
                rgb(94, 86, 187)
            } else if (5..=7).contains(&i) {
                rgb(0, 129, 131)
            } else {
                rgb(32, 103, 185)
            };
            p.rect_filled(b, 8., rgb(246, 250, 255));
            p.rect_filled(
                Rect::from_min_size(b.min, vec2(w, 34.)),
                CornerRadius {
                    nw: 8,
                    ne: 8,
                    sw: 0,
                    se: 0,
                },
                c,
            );
            icon(&p, b.min + vec2(18., 17.), *id, Color32::WHITE);
            p.text(
                b.min + vec2(35., 17.),
                Align2::LEFT_CENTER,
                MODES[*id],
                FontId::proportional(14.),
                Color32::WHITE,
            );
            p.text(
                b.center() + vec2(0., 6.),
                Align2::CENTER_CENTER,
                title,
                FontId::proportional(13.),
                INK,
            );
            let open = ui
                .interact(
                    Rect::from_min_max(b.min + vec2(0., 34.), b.max),
                    ui.id().with(("open_node", i)),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            p.text(
                b.center_bottom() - vec2(0., 15.),
                Align2::CENTER_CENTER,
                "열기  →",
                FontId::proportional(13.),
                if open.hovered() { INK } else { BLUE },
            );
            if open.clicked() {
                self.view = *id;
                if self.view == 4 {
                    self.search();
                }
            }
        }
    }
}
