use eframe::egui::*;
#[derive(Default)]
pub struct Check {
    pub open: bool,
    pub values: [f64; 5],
}
// Uniform line load in N/mm (= kN/m), simply supported longitudinal member.
fn beam(span: f64, [pressure, spacing, section, inertia, limit]: [f64; 5]) -> [f64; 4] {
    let l = span * 1000.;
    let w = pressure * spacing;
    let m = w * l * l / 8.;
    let stress = m / (section * 1000.);
    let deflection = 5. * w * l.powi(4) / (384. * 206000. * inertia * 10000.);
    [m / 1e6, stress, deflection, stress / limit * 100.]
}
impl Check {
    pub fn show(&mut self, ctx: &Context, span: f64) {
        Window::new(format!("{}   /   갑판 종보 · 국부 굽힘 검토", super::APP_NAME))
            .open(&mut self.open)
            .show(ctx, |ui| {
                ui.strong(format!("프레임 간격 {span:.3} m  ·  단순지지 강재 보"));
                ui.label("등분포 정하중 가정 · 탄성계수 206 GPa");
                ui.label("입력 초깃값은 예시입니다. 실제 단면과 하중을 입력하세요.");
                Grid::new("beam").show(ui, |ui| {
                    for (v, name) in self.values.iter_mut().zip([
                        "총 면하중 (kN/m²)",
                        "하중 분담 폭 (m)",
                        "단면계수 (cm³)",
                        "단면 2차 모멘트 (cm⁴)",
                        "비교 응력 (MPa)",
                    ]) {
                        ui.label(name);
                        ui.add(DragValue::new(v).range(0.001..=1e9).speed(0.1));
                        ui.end_row();
                    }
                });
                let [m, s, d, r] = beam(span, self.values);
                ui.separator();
                ui.label(format!("최대 굽힘모멘트 {m:.2} kN·m   중앙 처짐 {d:.2} mm"));
                ui.strong(format!("굽힘응력 {s:.2} MPa   입력 기준 대비 {r:.1}%"));
                if r > 100. {
                    ui.colored_label(Color32::DARK_RED, "입력한 비교 응력 초과");
                }
                ui.label("좌굴·피로·전단·파랑 및 선체 전체 강도 미검토");
                ui.label("선급 적합성 또는 건조 안전 판정에 사용할 수 없습니다.");
            });
    }
}
#[test]
fn uniform_load() {
    let [m, s, d, r] = beam(4., [10., 1., 200., 4000., 160.]);
    assert_eq!([m, s, r], [20., 100., 62.5]);
    assert!((d - 4.04530744).abs() < 1e-6);
}
#[test]
fn example() {
    let values = [10., 1., 200., 4000., 160.];
    let l = 156. / 49.;
    let [m, s, d, r] = beam(l, values);
    println!("default span {l} moment {m} stress {s} deflection {d} ratio {r}");
    // Numerically integrate M(x) times a unit central-load moment over both halves.
    let mut sum = 0.;
    for i in 0..10000 {
        let dx = l * 500. / 10000.;
        let x = (i as f64 + 0.5) * dx;
        sum += 10. * x * (l * 1000. - x) / 2. * x * dx / (206000. * 4e7);
    }
    assert!((sum - d).abs() < 1e-6);
}

#[derive(Default)]
pub struct Global {
    pub open: bool,
    z: [f64; 2],
    mid: f64,
    concentration: f64,
    override_mid: bool,
}
fn loads(d: super::D, bias: f64) -> Vec<[f64; 2]> {
    let n = 100;
    let dx = d[0] as f64 / n as f64;
    let mut b = vec![];
    let (mut total, mut first, mut second) = (0., 0., 0.);
    for i in 0..n {
        let t = (i as f64 + 0.5) / n as f64 - 0.5;
        let f = super::volume(d, d[3], i as f32 / n as f32, (i + 1) as f32 / n as f32) as f64
            * 1.025
            * 9.80665;
        total += f;
        first += f * t;
        second += t * t;
        b.push((t, f));
    }
    // Linearly balance the assumed weight about the buoyancy centroid.
    let mut out = vec![[0., 0.]];
    let (mut v, mut m) = (0., 0.);
    for (t, f) in b {
        let w = total / n as f64 * (1. + bias * (second / n as f64 - t * t)) + first * t / second;
        let dv = w - f;
        m += (v + dv / 2.) * dx;
        v += dv;
        out.push([v, m]);
    }
    out
}
fn waves(l: f64, b: f64, cb: f64) -> [f64; 2] {
    let c = 10.75 - ((300. - l) / 100.).powf(1.5);
    let a = c * l * l * b * 0.001;
    [190. * a * cb, -110. * a * (cb + 0.7)]
}
impl Global {
    pub fn show(&mut self, ctx: &Context, d: super::D) {
        Window::new(format!("{}   /   선체 종강도 · 선급 예비 검토", super::APP_NAME)).open(&mut self.open).default_width(560.).vscroll(true).show(ctx,|ui|{
 ui.strong("정수 중 하중 분포  /  선미 → 선수");
 ui.label("100구간 부력 적분 · 총중량과 무게중심을 부력에 맞춘 가상 적재");
 ui.add(Slider::new(&mut self.concentration,-2.0..=2.0).text("중앙 집중도  (음수는 양단 집중)"));
 let data=loads(d,self.concentration);
 for (j,name,col) in [(0,"전단력  kN",Color32::DARK_GREEN),(1,"굽힘모멘트  kN·m",Color32::DARK_BLUE)]{
 let (idx,peak)=data.iter().enumerate().max_by(|a,b|a.1[j].abs().total_cmp(&b.1[j].abs())).unwrap();
 ui.label(format!("{name}    절댓값 최대 {:+.0}   (선미에서 {}% L)",peak[j],idx));
 let (r,p)=ui.allocate_painter(vec2(ui.available_width(),68.),Sense::hover());
 let q=|i:usize,a:f64|pos2(r.rect.left()+i as f32*r.rect.width()/100.,r.rect.center().y-31.*(a/peak[j].abs().max(1.))as f32);
 p.line_segment([q(0,0.),q(100,0.)],(1.,Color32::GRAY));
 p.add(Shape::line(data.iter().enumerate().map(|(i,x)|q(i,x[j])).collect(),(2.,col)));
 }
 ui.separator();
 ui.strong("중앙부 종굽힘 · IACS UR S11 Rev.9 참고");
 ui.label("일반강 k=1 · 중앙 분포계수 1 · 설계 길이를 규칙 길이로 가정");
 let l=d[0] as f64;
 if !(90.0..=300.).contains(&l){ui.label("파랑식 적용 범위 밖 (90~300 m)");return}
 let cb=(super::volume(d,d[3],0.,1.) as f64/(d[0]*d[1]*d[3]) as f64).max(0.6);
 let wave=waves(l,d[1] as f64,cb);
 ui.checkbox(&mut self.override_mid,"중앙 정수 굽힘모멘트 직접 입력 (호깅 +, kN·m)");
 let m=if self.override_mid{ui.add(DragValue::new(&mut self.mid).speed(100.));self.mid}else{data[50][1]};
 ui.label(format!("정수 {m:+.0}   파랑 호깅 {:+.0}   새깅 {:+.0} kN·m",wave[0],wave[1]));
 let worst=(m+wave[0]).abs().max((m+wave[1]).abs());
 ui.strong(format!("175 MPa 기준 필요 단면계수 {:.3} m³",worst/175000.));
 for (name,z) in ["갑판","선저"].into_iter().zip(&mut self.z){
 ui.horizontal(|ui|{
 ui.label(format!("{name} 유효 단면계수 (m³)"));
 ui.add(DragValue::new(z).speed(0.01).range(0.0..=1e5));
 if *z>0.{let s=worst/(*z*1000.);ui.label(format!("{s:.2} MPa · {:.1}% {}",s/1.75,if s>175.{"초과"}else{"이하"}));}else{ui.label("미입력 · 판정 보류");}
 });
 }
 ui.separator();ui.colored_label(Color32::DARK_RED,"선급 적합성 미확인 · 운항 및 건조 판단 금지");
 ui.label("해당 선급·선종별 적용 규칙, 실제 적재별 하중, 유효 단면, 전단·좌굴·피로·최종강도 및 직접해석 확인 필요");
 });
    }
}
#[test]
fn balance() {
    let a = loads(super::INIT, 0.);
    println!("mid {} wave {:?}", a[50][1], waves(156., 26., 0.756));
    for bias in [-2., 0., 2.] {
        let b = loads(super::INIT, bias);
        assert!(b[100].iter().all(|v| v.abs() < 1e-5));
    }
    assert!(loads(super::INIT, 2.)[50][1] < a[50][1]);
}
#[test]
fn wave_units() {
    let w = waves(300., 40., 0.8);
    assert!((w[0] - 5882400.).abs() < 0.01);
    assert!((w[1] + 6385500.).abs() < 0.01);
}
