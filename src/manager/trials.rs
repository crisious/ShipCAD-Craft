use super::*;
impl Studio {
    pub(super) fn install_case(&mut self, v: Snapshot) {
        self.prev = self.d;
        self.old_layout = self.layout;
        self.d = v.0;
        self.layout = v.1;
        self.fill = v.2;
        self.density = v.3;
        self.fit = Default::default();
        self.fit.items = v.4;
        self.fit.dn = v.5;
        self.fit.route = v.6;
        self.elec = Default::default();
        self.elec.rows = v.7;
        self.selected = 0;
        self.preset = PRESETS.iter().position(|p| p.d == self.d);
        self.plans.clear();
        self.proposal = None;
        self.pending = None;
        self.manager.advice = None;
    }
}
fn cases() -> Vec<(&'static str, Snapshot)> {
    let mut all = vec![];
    for (name, d, layout, density, load, kw, dn) in [
        (
            "연안선",
            [80., 16., 7., 4., 0.65, 4.],
            [2, 6],
            1.,
            25.,
            10.,
            65,
        ),
        (
            "화물선",
            [160., 28., 16., 10., 0.85, 8.],
            [4, 8],
            1.025,
            60.,
            30.,
            100,
        ),
        (
            "대형선",
            [288., 46., 26., 17., 1.05, 16.],
            [6, 12],
            0.85,
            95.,
            60.,
            150,
        ),
    ] {
        let mut fill = [0.; 16];
        fill[..d[5] as usize].fill(load);
        let eq = vec![
            [0., 10., 20.],
            [1., 30., 20.],
            [2., 55., 20.],
            [0., 80., 20.],
            [0., 80., 80.],
            [2., 55., 80.],
            [1., 30., 80.],
            [3., 50., 50.],
        ];
        let m = 0.05 * d[0] + 0.24 * d[1];
        let rows = vec![
            ("P-102".into(), kw, m, 0, 1),
            ("P-107".into(), kw, m, 1, 1),
            ("M-201".into(), kw / 2., 12., 0, 0),
            ("M-202".into(), kw / 2., 18., 1, 0),
        ];
        all.push((name, (d, layout, fill, density, eq, dn, false, rows)));
    }
    all
}
fn run() -> (usize, String) {
    let mut failed = 0;
    let mut count = 0;
    let mut log = String::new();
    for (name, s) in cases() {
        let d = s.0;
        let n = d[5] as usize;
        let mut check = |label: &str, ok: bool| {
            count += 1;
            if !ok {
                failed += 1;
            }
            log += &format!("{}   {name}   {label}\n", if ok { "통과" } else { "실패" });
        };
        check(
            "설계 범위와 장비 연결",
            valid(&s) && review::check(d, &s.4, &s.7).is_ok(),
        );
        let cargo: f32 = (0..n)
            .map(|i| volume(d, d[2], i as f32 / d[5], (i + 1) as f32 / d[5]) * s.2[i] * s.3 / 100.)
            .sum();
        let expected = volume(d, d[2], 0., 1.) * s.2[0] * s.3 / 100.;
        check(
            &format!("적재량 {cargo:.1} t · 구획 합산 오차 0.1% 이내"),
            (cargo / expected - 1.).abs() < 0.001,
        );
        let mut prev = 0.;
        let mut ok = true;
        for i in 1..=5 {
            let row = hydro_row(d, d[3] * i as f32 / 5.);
            ok &= row[1] > prev && row[3] > 0.;
            prev = row[1];
        }
        check(&format!("흘수 5단계 배수량 증가 · {prev:.1} t"), ok);
        let (k, g) = stability(d);
        check(
            "복원성 수치 유효성",
            k.is_finite() && g.len() == 19 && g.iter().all(|v| v.is_finite()),
        );
        let mut x = s.clone();
        x.7[0].2 += 5.;
        check("길이 오류 검출", review::check(d, &x.4, &x.7).is_err());
        for r in &mut x.7 {
            r.3 = 0;
        }
        let fixed = corrected(&x, true, true);
        let t = totals(&fixed);
        check(
            "자동 보정과 부하 균등 배분",
            review::check(d, &x.4, &fixed).is_ok() && t[0] == t[1] && t[0] == s.7[0].1 * 1.5,
        );
        x.7.remove(0);
        check("펌프 회로 누락 검출", review::check(d, &x.4, &x.7).is_err());
        x.7[0].0 = x.7[1].0.clone();
        check("중복 태그 거부", !valid(&x));
        x = s.clone();
        x.4[1] = x.4[0];
        check("장비 겹침 검출", review::routes(d, &x.4).is_err());
        x = s.clone();
        x.2[0] = 101.;
        check("과충전 입력 거부", !valid(&x));
        let encoded = serde_json::to_vec(&s).unwrap();
        check(
            "버전 변환 및 복원",
            serde_json::from_slice::<Snapshot>(&encoded).ok().as_ref() == Some(&s),
        );
    }
    let (e_pass, e_warn, e_fail, emp_log) = empirical::builtin_summary_lines();
    let d = golden_ray();
    let (k, g) = stability(d);
    (
        failed,
        format!(
            "합성 시험 {count}건 · 실패 {failed}건\n실증 선박 7척 × 6모듈 테스트 · 통과 {e_pass}건 · 주의 {e_warn}건 · 실패(모델 한계) {e_fail}건\n{emp_log}실선 참고 · Golden Ray 배수량 보정 모델 (합격 집계 제외)\nGM {:.2} m / 기존 비교값 1.81 m · GZ 30° {:.2} m / 비교값 -0.03 m\n{k_note}\n{log}",
            k - 18.2,
            g[6] - 9.1,
            k_note = "실선 복원성 불일치 · 상세 근거는 복원성 화면의 실선 비교 참조"
        ),
    )
}
impl Studio {
    pub(super) fn trials(&mut self, ui: &mut Ui) {
        ui.label("합성 시험선 · 불러오기 전에 현재 버전을 기록합니다. 시험 실행은 현재 설계를 변경하지 않습니다.");
        for (name, s) in cases() {
            ui.horizontal_wrapped(|ui| {
                ui.strong(name);
                ui.label(format!(
                    "{} × {} m   흘수 {} m   구획 {}개   충전 {}%",
                    s.0[0], s.0[1], s.0[3], s.0[5], s.2[0]
                ));
                if ui.button("시험선 불러오기").clicked() && self.archive("시험선 적용 전")
                {
                    self.install_case(s);
                    self.manager.status = format!("{name} 시험선 적용 완료");
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("전체 통합 시험 실행 (합성 + 실증 7척)").clicked() {
                self.manager.report = run().1;
            }
            if ui.button("실증 선박 · 모듈 테스트 열기").clicked() {
                self.manager.tab = 5;
            }
            if !self.manager.report.is_empty() && ui.button("결과 복사").clicked() {
                ui.ctx().copy_text(self.manager.report.clone());
            }
        });
        ScrollArea::vertical().show(ui, |ui| {
            ui.label(&self.manager.report);
        });
    }
}
#[test]
fn integrated_trials() {
    let (n, log) = run();
    println!("{log}");
    assert_eq!(n, 0);
}
