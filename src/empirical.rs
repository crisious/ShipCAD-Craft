use super::*;
use serde_json::{Value, json};
use std::path::PathBuf;

const BUILTIN_JSON: &str = include_str!("../assets/empirical_ships.json");

#[derive(Clone, Debug)]
pub struct EmpiricalShip {
    pub id: String,
    pub code: String,
    pub name: String,
    pub ship_type: String,
    pub organization: String,
    pub source_title: String,
    pub source_url: String,
    pub lpp_m: f32,
    pub lwl_m: Option<f32>,
    pub beam_m: f32,
    pub depth_m: f32,
    pub draft_m: f32,
    pub volume_m3: f32,
    pub displacement_t: f32,
    pub cb: f32,
    pub cm: Option<f32>,
    pub wetted_surface_m2: Option<f32>,
    pub design_speed_kn: Option<f32>,
    pub froude_number: Option<f32>,
    pub kg_m: Option<f32>,
    pub gm_m: Option<f32>,
    pub gz30_m: Option<f32>,
    pub decks: usize,
    pub holds: usize,
    pub cargo_density: f32,
    pub notes: String,
    pub custom: bool,
}

#[derive(Clone, Debug)]
pub struct MetricComparison {
    pub label: &'static str,
    pub unit: &'static str,
    pub computed: f32,
    pub published: f32,
    pub diff: f32,
    pub rel_pct: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestStatus {
    Pass,
    Warn,
    Fail,
}

impl TestStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pass => "통과",
            Self::Warn => "주의",
            Self::Fail => "실패",
        }
    }
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Pass => "●",
            Self::Warn => "▲",
            Self::Fail => "✕",
        }
    }
    pub fn color(self) -> Color32 {
        match self {
            Self::Pass => rgb(10, 128, 86),
            Self::Warn => rgb(186, 108, 12),
            Self::Fail => Color32::DARK_RED,
        }
    }
    pub fn fill(self) -> Color32 {
        match self {
            Self::Pass => rgb(233, 248, 242),
            Self::Warn => rgb(254, 246, 232),
            Self::Fail => rgb(253, 236, 235),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ModuleCheck {
    pub code: &'static str,
    pub name: &'static str,
    pub status: TestStatus,
    pub detail: String,
}

#[derive(Clone, Debug)]
pub struct BenchmarkReport {
    pub fitted_d: D,
    pub saturated: bool,
    pub computed_disp_t: f32,
    pub computed_cb: f32,
    pub computed_sw_m2: f32,
    pub computed_rt_kn: Option<f32>,
    pub computed_pb_kw: Option<f32>,
    pub computed_km_m: f32,
    pub rows: Vec<MetricComparison>,
    pub checks: Vec<ModuleCheck>,
}

pub struct EmpiricalState {
    pub storage: PathBuf,
    pub ships: Vec<EmpiricalShip>,
    pub selected: usize,
    pub active_id: Option<String>,
    pub import_buf: String,
    pub status: String,
    loaded_custom: bool,
    reports_cache: Vec<BenchmarkReport>,
}

impl Default for EmpiricalState {
    fn default() -> Self {
        let ships = parse_ships(BUILTIN_JSON, false).unwrap_or_default();
        Self {
            storage: custom_path(),
            ships,
            selected: 0,
            active_id: None,
            import_buf: String::new(),
            status: String::new(),
            loaded_custom: false,
            reports_cache: Vec::new(),
        }
    }
}

fn custom_path() -> PathBuf {
    std::env::current_exe()
        .map(|p| p.with_file_name("empirical_ships.custom.json"))
        .unwrap_or_else(|_| PathBuf::from("empirical_ships.custom.json"))
}

fn req_str(v: &Value, k: &str) -> Result<String, String> {
    v.get(k)
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("필수 문자열 필드 누락: {k}"))
}

fn req_f32(v: &Value, k: &str) -> Result<f32, String> {
    let val = v
        .get(k)
        .and_then(|x| x.as_f64())
        .map(|x| x as f32)
        .ok_or_else(|| format!("필수 숫자 필드 누락: {k}"))?;
    if !val.is_finite() || val <= 0. {
        return Err(format!("양수 값이 필요합니다: {k}"));
    }
    Ok(val)
}

fn opt_f32(v: &Value, k: &str) -> Option<f32> {
    v.get(k)
        .and_then(|x| x.as_f64())
        .map(|x| x as f32)
        .filter(|x| x.is_finite())
}

fn parse_one(v: &Value, custom: bool) -> Result<EmpiricalShip, String> {
    let lpp_m = req_f32(v, "lpp_m")?.clamp(MIN[0], MAX[0]);
    let beam_m = req_f32(v, "beam_m")?.clamp(MIN[1], MAX[1]);
    let depth_m = req_f32(v, "depth_m")?.clamp(MIN[2], MAX[2]);
    let draft_m = req_f32(v, "draft_m")?.clamp(MIN[3], depth_m);
    let volume_m3 = opt_f32(v, "volume_m3")
        .or_else(|| opt_f32(v, "displacement_t").map(|t| t / 1.025))
        .ok_or_else(|| "volume_m3 또는 displacement_t 중 하나는 필수입니다".to_string())?;
    let displacement_t = opt_f32(v, "displacement_t").unwrap_or(volume_m3 * 1.025);
    let cb = opt_f32(v, "cb").unwrap_or_else(|| {
        (volume_m3 / (lpp_m * beam_m * draft_m).max(1.)).clamp(0.30, 0.99)
    });
    let code = req_str(v, "code")?;
    let id = v
        .get("id")
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| code.to_lowercase().replace(' ', "_"));
    Ok(EmpiricalShip {
        id,
        code,
        name: req_str(v, "name")?,
        ship_type: v
            .get("ship_type")
            .and_then(|x| x.as_str())
            .unwrap_or("Custom Vessel")
            .to_string(),
        organization: v
            .get("organization")
            .and_then(|x| x.as_str())
            .unwrap_or("User Dataset")
            .to_string(),
        source_title: v
            .get("source_title")
            .and_then(|x| x.as_str())
            .unwrap_or("사용자 등록 실증 데이터")
            .to_string(),
        source_url: v
            .get("source_url")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        lpp_m,
        lwl_m: opt_f32(v, "lwl_m"),
        beam_m,
        depth_m,
        draft_m,
        volume_m3,
        displacement_t,
        cb,
        cm: opt_f32(v, "cm"),
        wetted_surface_m2: opt_f32(v, "wetted_surface_m2"),
        design_speed_kn: opt_f32(v, "design_speed_kn"),
        froude_number: opt_f32(v, "froude_number"),
        kg_m: opt_f32(v, "kg_m"),
        gm_m: opt_f32(v, "gm_m"),
        gz30_m: opt_f32(v, "gz30_m"),
        decks: v
            .get("decks")
            .and_then(|x| x.as_u64())
            .unwrap_or(3)
            .clamp(1, 6) as usize,
        holds: v
            .get("holds")
            .and_then(|x| x.as_u64())
            .unwrap_or(7)
            .clamp(MIN[5] as u64, MAX[5] as u64) as usize,
        cargo_density: opt_f32(v, "cargo_density").unwrap_or(1.025).clamp(0.2, 3.0),
        notes: v
            .get("notes")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        custom,
    })
}

pub fn parse_ships(raw: &str, custom: bool) -> Result<Vec<EmpiricalShip>, String> {
    let val: Value = serde_json::from_str(raw).map_err(|e| format!("JSON 파싱 실패: {e}"))?;
    match val {
        Value::Array(arr) => {
            if arr.is_empty() {
                return Err("빈 JSON 배열입니다".into());
            }
            arr.iter().map(|v| parse_one(v, custom)).collect()
        }
        Value::Object(_) => Ok(vec![parse_one(&val, custom)?]),
        _ => Err("JSON 객체 또는 배열 형식이어야 합니다".into()),
    }
}

pub fn ship_to_json(s: &EmpiricalShip) -> Value {
    json!({
        "id": s.id,
        "code": s.code,
        "name": s.name,
        "ship_type": s.ship_type,
        "organization": s.organization,
        "source_title": s.source_title,
        "source_url": s.source_url,
        "lpp_m": s.lpp_m,
        "lwl_m": s.lwl_m,
        "beam_m": s.beam_m,
        "depth_m": s.depth_m,
        "draft_m": s.draft_m,
        "volume_m3": s.volume_m3,
        "displacement_t": s.displacement_t,
        "cb": s.cb,
        "cm": s.cm,
        "wetted_surface_m2": s.wetted_surface_m2,
        "design_speed_kn": s.design_speed_kn,
        "froude_number": s.froude_number,
        "kg_m": s.kg_m,
        "gm_m": s.gm_m,
        "gz30_m": s.gz30_m,
        "decks": s.decks,
        "holds": s.holds,
        "cargo_density": s.cargo_density,
        "notes": s.notes
    })
}

/// Fit the parametric hull fullness d[4] to match the empirical vessel's published displacement.
pub fn fit_hull(ship: &EmpiricalShip) -> (D, bool) {
    let mut d = [
        ship.lpp_m.clamp(MIN[0], MAX[0]),
        ship.beam_m.clamp(MIN[1], MAX[1]),
        ship.depth_m.clamp(MIN[2], MAX[2]),
        ship.draft_m.clamp(MIN[3], ship.depth_m.clamp(MIN[2], MAX[2])),
        0.8,
        (ship.holds as f32).clamp(MIN[5], MAX[5]),
    ];
    let target = ship.displacement_t.max(1.);
    let mut lo = MIN[4];
    let mut hi = MAX[4];
    for _ in 0..24 {
        d[4] = 0.5 * (lo + hi);
        if mass(d) < target {
            lo = d[4];
        } else {
            hi = d[4];
        }
    }
    let saturated = (d[4] - MIN[4]).abs() < 0.002 || (MAX[4] - d[4]).abs() < 0.002;
    (d, saturated)
}

fn cmp_row(label: &'static str, unit: &'static str, computed: f32, published: f32) -> MetricComparison {
    let diff = computed - published;
    let rel_pct = if published.abs() > 1e-4 {
        Some(diff / published.abs() * 100.)
    } else {
        None
    };
    MetricComparison {
        label,
        unit,
        computed,
        published,
        diff,
        rel_pct,
    }
}

/// Run 6-module full-ship verification checks against an empirical vessel.
pub fn run_module_tests(
    ship: &EmpiricalShip,
    d: D,
    saturated: bool,
    disp: f32,
    sw: f32,
    km: f32,
    kn: &[f32],
    fn_val: Option<f32>,
    rt_kn: Option<f32>,
    pb_kw: Option<f32>,
) -> Vec<ModuleCheck> {
    let mut checks = Vec::with_capacity(6);

    // M1: Parametric Hull & Displacement Fit
    let disp_err = (disp - ship.displacement_t) / ship.displacement_t.max(1.) * 100.;
    let m1_status = if disp_err.abs() <= 1.0 && !saturated {
        TestStatus::Pass
    } else if disp_err.abs() <= 5.0 {
        TestStatus::Warn
    } else {
        TestStatus::Fail
    };
    checks.push(ModuleCheck {
        code: "M1",
        name: "선형·배수량",
        status: m1_status,
        detail: format!(
            "Δ 오차 {:+.2}% (충실도 {:.3}{})",
            disp_err,
            d[4],
            if saturated { " · 경계도달" } else { "" }
        ),
    });

    // M2: Hydrostatics & Resistance/Powering
    let mut mono_ok = true;
    let mut prev_disp = 0.;
    for step in 1..=5 {
        let row = hydro_row(d, d[3] * step as f32 / 5.);
        mono_ok &= row[1] > prev_disp && row[3] > 0. && row.iter().all(|v| v.is_finite());
        prev_disp = row[1];
    }
    let sw_err = ship
        .wetted_surface_m2
        .map(|pub_sw| (sw - pub_sw) / pub_sw.max(1.) * 100.);
    let fn_err = match (fn_val, ship.froude_number) {
        (Some(c), Some(p)) if p > 1e-4 => Some((c - p) / p * 100.),
        _ => None,
    };
    let pow_ok = match (rt_kn, pb_kw) {
        (Some(rt), Some(pb)) => rt.is_finite() && rt > 0. && pb.is_finite() && pb > 0.,
        _ => true,
    };
    let m2_status = if !mono_ok || !pow_ok {
        TestStatus::Fail
    } else if sw_err.is_some_and(|e| e.abs() > 12.0) || fn_err.is_some_and(|e| e.abs() > 5.0) {
        TestStatus::Warn
    } else {
        TestStatus::Pass
    };
    let sw_txt = sw_err
        .map(|e| format!("S {:+.1}%", e))
        .unwrap_or_else(|| "5단계 단조증가".into());
    let pb_txt = pb_kw
        .map(|pb| format!(" · PB {:.0} kW", pb))
        .unwrap_or_default();
    checks.push(ModuleCheck {
        code: "M2",
        name: "정수력·저항",
        status: m2_status,
        detail: format!("{sw_txt}{pb_txt}"),
    });

    // M3: Stability (IMO criteria & published GM comparison)
    let kg_used = ship
        .kg_m
        .unwrap_or_else(|| (d[2] * 0.52).clamp(1.0, (d[2] * 0.9).max(1.5)));
    let gz: Vec<f32> = kn
        .iter()
        .enumerate()
        .map(|(i, a)| a - kg_used * (i as f32 * 5.).to_radians().sin())
        .collect();
    let finite_ok = km.is_finite() && gz.len() == 19 && gz.iter().all(|v| v.is_finite());
    let gm = km - kg_used;
    let imo_ok = imo_criteria(km, kg_used, &gz).iter().all(|c| c.4);
    let (m3_status, m3_detail) = if !finite_ok {
        (TestStatus::Fail, "복원성 수치 오류".into())
    } else if let (Some(_), Some(pub_gm)) = (ship.kg_m, ship.gm_m) {
        let diff = gm - pub_gm;
        let sign_mismatch = (gm < 0.) != (pub_gm < 0.);
        let st = if sign_mismatch {
            TestStatus::Fail
        } else if diff.abs() <= 1.2 {
            TestStatus::Pass
        } else {
            TestStatus::Warn
        };
        (
            st,
            format!(
                "GM {gm:+.2} / 공개 {pub_gm:+.2} m{}",
                if sign_mismatch { " (부호불일치)" } else { "" }
            ),
        )
    } else {
        (
            if imo_ok {
                TestStatus::Pass
            } else {
                TestStatus::Warn
            },
            format!(
                "KM {km:.2} m · GM {gm:+.2} m ({})",
                if imo_ok { "IMO 적합" } else { "KG 조정필요" }
            ),
        )
    };
    checks.push(ModuleCheck {
        code: "M3",
        name: "복원성",
        status: m3_status,
        detail: m3_detail,
    });

    // M4: Hull Structure & Block Assembly
    let holds = (d[5].round() as usize).clamp(MIN[5] as usize, MAX[5] as usize);
    let decks = ship.decks.clamp(1, 6);
    let frames = ((d[0] / 24.).round() as usize).clamp(4, 14);
    let steel: f32 = (0..holds).map(|k| block_steel_weight(d, decks, k)).sum();
    let m4_ok = (1..=6).contains(&decks) && (2..=24).contains(&frames) && steel.is_finite() && steel > 100.;
    checks.push(ModuleCheck {
        code: "M4",
        name: "선체·조립",
        status: if m4_ok { TestStatus::Pass } else { TestStatus::Fail },
        detail: format!("{holds}블록 · {decks}갑판 · 강재 {steel:.0} t"),
    });

    // M5: Outfitting & 440V Electrical Integration
    let mut fit = outfit::Fit::default();
    fit.auto_configure(d);
    let mut elec = electric::Panel::default();
    elec.sync_and_balance(d, &mut fit);
    let eq = fit.equipment();
    let rev_res = review::check(d, &eq, &elec.rows);
    let max_vd = elec
        .rows
        .iter()
        .map(|r| electric::circuit_calc(r.1, r.2).2)
        .fold(0f32, f32::max);
    let m5_status = if rev_res.is_err() {
        TestStatus::Fail
    } else if max_vd > 5.0 {
        TestStatus::Warn
    } else {
        TestStatus::Pass
    };
    checks.push(ModuleCheck {
        code: "M5",
        name: "의장·전장",
        status: m5_status,
        detail: match rev_res {
            Ok(()) => format!("무간섭 · DN{} · 최대 Vd {max_vd:.2}%", fit.dn),
            Err(e) => e,
        },
    });

    // M6: Data Snapshot Validity & Serialization Roundtrip
    let mut fill = [0f32; 16];
    fill[..holds].fill(65.);
    let snap: manager::Snapshot = (
        d,
        [decks, frames],
        fill,
        ship.cargo_density,
        eq,
        fit.dn,
        fit.route,
        elec.rows,
    );
    let snap_valid = manager::valid(&snap);
    let snap_rt = serde_json::to_vec(&snap)
        .ok()
        .and_then(|b| serde_json::from_slice::<manager::Snapshot>(&b).ok())
        .is_some_and(|decoded| decoded == snap);
    let json_rt = serde_json::to_string(&ship_to_json(ship))
        .ok()
        .and_then(|s| parse_ships(&s, ship.custom).ok())
        .is_some_and(|v| v.len() == 1 && v[0].code == ship.code);
    let m6_ok = snap_valid && snap_rt && json_rt;
    checks.push(ModuleCheck {
        code: "M6",
        name: "데이터·복원",
        status: if m6_ok { TestStatus::Pass } else { TestStatus::Fail },
        detail: if m6_ok {
            "스냅샷 검증 · JSON 왕복 통과".into()
        } else {
            format!("유효성:{snap_valid} 스냅샷:{snap_rt} JSON:{json_rt}")
        },
    });

    checks
}

/// Evaluate ShipCAD.ai's models and 6-module test suite against a real/benchmark ship dataset.
pub fn compare_ship(ship: &EmpiricalShip) -> BenchmarkReport {
    let (d, saturated) = fit_hull(ship);
    let vol = volume(d, d[3], 0., 1.);
    let disp = vol * 1.025;
    let cb = vol / (d[0] * d[1] * d[3]).max(1.);
    // Mumford wetted surface formula matching resistance_point()
    let sw = 1.7 * d[0] * d[3] + vol / d[3].max(0.5);

    let (fn_val, rt_kn, pb_kw) = if let Some(sp) = ship.design_speed_kn {
        let v = (sp * 0.514444).max(0.2);
        let fn_num = v / (9.80665 * d[0]).sqrt();
        let (rt, _, pb) = resistance_point(d, sp);
        (Some(fn_num), Some(rt), Some(pb))
    } else {
        (None, None, None)
    };

    let (km, kn) = stability(d);
    let gm = ship.kg_m.map(|kg| km - kg);
    let gz30 = ship.kg_m.map(|kg| kn[6] - kg * 0.5);

    let mut rows = vec![
        cmp_row("배수량 Δ", "t", disp, ship.displacement_t),
        cmp_row("배수 체적 ∇", "m³", vol, ship.volume_m3),
        cmp_row("방형계수 Cb", "", cb, ship.cb),
    ];
    if let Some(pub_sw) = ship.wetted_surface_m2 {
        rows.push(cmp_row("침수표면적 S", "m²", sw, pub_sw));
    }
    if let (Some(c_fn), Some(p_fn)) = (fn_val, ship.froude_number) {
        rows.push(cmp_row("프루드 수 Fn", "", c_fn, p_fn));
    }
    if let (Some(c_gm), Some(p_gm)) = (gm, ship.gm_m) {
        rows.push(cmp_row("초기복원성 GM", "m", c_gm, p_gm));
    }
    if let (Some(c_gz), Some(p_gz)) = (gz30, ship.gz30_m) {
        rows.push(cmp_row("복원정 GZ 30°", "m", c_gz, p_gz));
    }

    let checks = run_module_tests(ship, d, saturated, disp, sw, km, &kn, fn_val, rt_kn, pb_kw);

    BenchmarkReport {
        fitted_d: d,
        saturated,
        computed_disp_t: disp,
        computed_cb: cb,
        computed_sw_m2: sw,
        computed_rt_kn: rt_kn,
        computed_pb_kw: pb_kw,
        computed_km_m: km,
        rows,
        checks,
    }
}

pub fn builtin_summary_lines() -> (usize, usize, usize, String) {
    let ships = parse_ships(BUILTIN_JSON, false).unwrap_or_default();
    let (mut pass, mut warn, mut fail) = (0usize, 0usize, 0usize);
    let mut out = String::new();
    for s in &ships {
        let r = compare_ship(s);
        let mut tags = Vec::new();
        for c in &r.checks {
            match c.status {
                TestStatus::Pass => pass += 1,
                TestStatus::Warn => warn += 1,
                TestStatus::Fail => fail += 1,
            }
            tags.push(format!("{}:{}", c.code, c.status.label()));
        }
        let err = (r.computed_disp_t - s.displacement_t) / s.displacement_t.max(1.) * 100.;
        out += &format!(
            "실증  {:<10} Δ {:+.2}%  [{}]\n",
            s.code,
            err,
            tags.join(" · ")
        );
    }
    (pass, warn, fail, out)
}

impl EmpiricalState {
    pub fn ensure_custom_loaded(&mut self) {
        if self.loaded_custom {
            return;
        }
        self.loaded_custom = true;
        if let Ok(raw) = std::fs::read_to_string(&self.storage) {
            if let Ok(extra) = parse_ships(&raw, true) {
                for s in extra {
                    if !self.ships.iter().any(|x| x.id == s.id) {
                        self.ships.push(s);
                    }
                }
                self.reports_cache.clear();
            }
        }
    }

    pub fn invalidate_cache(&mut self) {
        self.reports_cache.clear();
    }

    pub fn ensure_reports(&mut self) {
        if self.reports_cache.len() != self.ships.len() {
            self.reports_cache = self.ships.iter().map(compare_ship).collect();
        }
    }

    pub fn save_custom_ships(&mut self) -> Result<usize, String> {
        let custom: Vec<Value> = self
            .ships
            .iter()
            .filter(|s| s.custom)
            .map(ship_to_json)
            .collect();
        let text = serde_json::to_string_pretty(&custom)
            .map_err(|e| format!("직렬화 오류: {e}"))?;
        std::fs::write(&self.storage, text).map_err(|e| format!("저장 실패: {e}"))?;
        Ok(custom.len())
    }

    pub fn import_custom_json(&mut self, raw: &str) -> Result<usize, String> {
        let incoming = parse_ships(raw, true)?;
        let mut added = 0;
        for ship in incoming {
            if let Some(pos) = self.ships.iter().position(|x| x.id == ship.id) {
                self.ships[pos] = ship;
                self.selected = pos;
            } else {
                self.ships.push(ship);
                self.selected = self.ships.len() - 1;
            }
            added += 1;
        }
        self.invalidate_cache();
        let _ = self.save_custom_ships();
        Ok(added)
    }

    pub fn delete_custom(&mut self, idx: usize) -> Result<String, String> {
        let Some(ship) = self.ships.get(idx) else {
            return Err("삭제할 선박을 찾을 수 없습니다".into());
        };
        if !ship.custom {
            return Err("내장 공개 실증 선박은 삭제할 수 없습니다".into());
        }
        let code = ship.code.clone();
        let removed_id = ship.id.clone();
        self.ships.remove(idx);
        if self.active_id.as_deref() == Some(removed_id.as_str()) {
            self.active_id = None;
        }
        self.selected = self.selected.min(self.ships.len().saturating_sub(1));
        self.invalidate_cache();
        let _ = self.save_custom_ships();
        Ok(code)
    }
}

impl Studio {
    pub fn apply_empirical(&mut self, idx: usize) {
        self.empirical.ensure_custom_loaded();
        let Some(ship) = self.empirical.ships.get(idx).cloned() else {
            return;
        };
        let (fitted_d, saturated) = fit_hull(&ship);
        let holds = (fitted_d[5].round() as usize).clamp(MIN[5] as usize, MAX[5] as usize);
        self.prev = self.d;
        self.old_layout = self.layout;
        self.d = fitted_d;
        self.preset = None;
        self.empirical.selected = idx;
        self.empirical.active_id = Some(ship.id.clone());
        let frames = ((ship.lpp_m / 24.).round() as usize).clamp(4, 14);
        self.layout = [ship.decks.clamp(1, 6), frames];
        self.block = self.block.clamp(1, holds);
        self.density = ship.cargo_density;
        self.goal = ship.displacement_t;
        if let Some(kg) = ship.kg_m {
            self.kg = kg.clamp(1.0, (ship.depth_m * 0.95).max(1.5));
        } else {
            self.kg = (ship.depth_m * 0.52).clamp(1.0, (ship.depth_m * 0.9).max(1.5));
        }
        if let Some(sp) = ship.design_speed_kn {
            self.design_speed = sp.clamp(6.0, 30.0);
        }
        self.fill = [0.; 16];
        self.fill[..holds].fill(65.);
        self.fit.auto_configure(self.d);
        self.elec.sync_and_balance(self.d, &mut self.fit);
        self.plans.clear();
        self.proposal = None;
        self.ai_summary.clear();
        self.selected = 0;
        self.msg = if saturated {
            format!(
                "실증 선박 {} 적용 (충실도 경계 도달 · 근사 비교용)",
                ship.code
            )
        } else {
            format!(
                "실증 선박 {} 적용 · 배수량 {:.0} t · 전 공정 동기화",
                ship.code,
                mass(self.d)
            )
        };
    }

    pub fn empirical_ui(&mut self, ui: &mut Ui) {
        self.empirical.ensure_custom_loaded();
        self.empirical.ensure_reports();
        let green = rgb(0, 132, 119);
        let amber = rgb(186, 108, 12);

        let (mut total_pass, mut total_warn, mut total_fail) = (0usize, 0usize, 0usize);
        for r in &self.empirical.reports_cache {
            for c in &r.checks {
                match c.status {
                    TestStatus::Pass => total_pass += 1,
                    TestStatus::Warn => total_warn += 1,
                    TestStatus::Fail => total_fail += 1,
                }
            }
        }
        let total_checks = (total_pass + total_warn + total_fail).max(1);

        ScrollArea::vertical()
            .id_salt("empirical_page_scroll")
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!(
                        "실증 선박 모듈 테스트  ({}척 · {}개 모듈 항목)",
                        self.empirical.ships.len(),
                        total_pass + total_warn + total_fail
                    ));
                    ui.small("KRISO · SIMMAN · Tokyo 2015(NMRI) · ISMT · ITTC · NTSB 공개 실증 제원");
                });
                ui.add_space(4.);
                ui.columns(4, |cols| {
                    for (u, (title, val, bg, fg)) in cols.iter_mut().zip([
                        (
                            "검증 선박",
                            format!("{} 척", self.empirical.ships.len()),
                            rgb(236, 244, 253),
                            NAVY,
                        ),
                        (
                            "모듈 통과",
                            format!(
                                "{total_pass} / {total_checks} ({:.0}%)",
                                total_pass as f32 / total_checks as f32 * 100.
                            ),
                            TestStatus::Pass.fill(),
                            TestStatus::Pass.color(),
                        ),
                        (
                            "주의 (근사 한계)",
                            format!("{total_warn} 건"),
                            TestStatus::Warn.fill(),
                            TestStatus::Warn.color(),
                        ),
                        (
                            "실패 (모델 한계)",
                            format!("{total_fail} 건"),
                            TestStatus::Fail.fill(),
                            TestStatus::Fail.color(),
                        ),
                    ]) {
                        Frame::new()
                            .fill(bg)
                            .corner_radius(5.)
                            .inner_margin(Margin::symmetric(9, 6))
                            .show(u, |ui| {
                                ui.set_width((ui.available_width() - 2.).max(60.));
                                ui.label(RichText::new(title).size(11.5).color(rgb(70, 88, 108)));
                                ui.label(RichText::new(val).size(15.).strong().color(fg));
                            });
                    }
                });

                ui.add_space(5.);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(RichText::new("▶ 전체 실증 모듈 테스트 재실행").strong())
                        .clicked()
                    {
                        self.empirical.invalidate_cache();
                        self.empirical.ensure_reports();
                        self.empirical.status = format!(
                            "전체 {}척 × 6모듈 테스트 완료 (통과 {total_pass} · 주의 {total_warn} · 실패 {total_fail})",
                            self.empirical.ships.len()
                        );
                        self.msg = "실증 선박 전체 모듈 테스트를 완료했습니다".into();
                    }
                    if ui.button("모듈 테스트 리포트 복사").clicked() {
                        let mut rep = format!(
                            "{APP_NAME} 실증 선박 6-모듈 테스트 리포트 (통과 {total_pass} / 주의 {total_warn} / 실패 {total_fail})\n선박\tM1 선형·배수량\tM2 정수력·저항\tM3 복원성\tM4 선체·조립\tM5 의장·전장\tM6 데이터·복원\n"
                        );
                        for (s, r) in self
                            .empirical
                            .ships
                            .iter()
                            .zip(&self.empirical.reports_cache)
                        {
                            rep += &s.code;
                            for c in &r.checks {
                                rep += &format!("\t[{}] {}", c.status.label(), c.detail);
                            }
                            rep.push('\n');
                        }
                        ui.ctx().copy_text(rep);
                        self.msg = "실증 모듈 테스트 리포트를 복사했습니다".into();
                    }
                    if ui.button("일괄 벤치마크 표 복사").clicked() {
                        let mut tsv = "코드\t선명\tLpp(m)\tB(m)\tT(m)\t공개배수량(t)\t계산배수량(t)\t오차(%)\t공개Cb\t계산Cb\t공개S(m²)\t계산S(m²)\t추정PB(kW)\n".to_string();
                        for (s, r) in self
                            .empirical
                            .ships
                            .iter()
                            .zip(&self.empirical.reports_cache)
                        {
                            let err = (r.computed_disp_t - s.displacement_t)
                                / s.displacement_t.max(1.)
                                * 100.;
                            let pub_sw = s
                                .wetted_surface_m2
                                .map(|v| format!("{v:.1}"))
                                .unwrap_or_else(|| "-".into());
                            let pb = r
                                .computed_pb_kw
                                .map(|v| format!("{v:.0}"))
                                .unwrap_or_else(|| "-".into());
                            tsv += &format!(
                                "{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.1}\t{:.1}\t{:+.2}\t{:.4}\t{:.4}\t{}\t{:.1}\t{}\n",
                                s.code,
                                s.name,
                                s.lpp_m,
                                s.beam_m,
                                s.draft_m,
                                s.displacement_t,
                                r.computed_disp_t,
                                err,
                                s.cb,
                                r.computed_cb,
                                pub_sw,
                                r.computed_sw_m2,
                                pb
                            );
                        }
                        ui.ctx().copy_text(tsv);
                        self.msg = "실증 선박 일괄 벤치마크 표를 복사했습니다".into();
                    }
                    if ui.button("현재 설계를 실증 데이터로 등록").clicked() {
                        let n = self.empirical.ships.iter().filter(|s| s.custom).count() + 1;
                        let vol = volume(self.d, self.d[3], 0., 1.);
                        let disp = vol * 1.025;
                        let cb = vol / (self.d[0] * self.d[1] * self.d[3]).max(1.);
                        let sw = 1.7 * self.d[0] * self.d[3] + vol / self.d[3].max(0.5);
                        let (km, kn) = stability(self.d);
                        let ship = EmpiricalShip {
                            id: format!("custom_{n}"),
                            code: format!("CUSTOM-{n:02}"),
                            name: format!("{} (사용자 등록 #{n})", self.vessel_label()),
                            ship_type: "User Reference".into(),
                            organization: "Local Workspace".into(),
                            source_title: format!("현재 {APP_NAME} 설계 스냅샷"),
                            source_url: String::new(),
                            lpp_m: self.d[0],
                            lwl_m: None,
                            beam_m: self.d[1],
                            depth_m: self.d[2],
                            draft_m: self.d[3],
                            volume_m3: vol,
                            displacement_t: disp,
                            cb,
                            cm: None,
                            wetted_surface_m2: Some(sw),
                            design_speed_kn: Some(self.design_speed),
                            froude_number: Some(
                                (self.design_speed * 0.514444) / (9.80665 * self.d[0]).sqrt(),
                            ),
                            kg_m: Some(self.kg),
                            gm_m: Some(km - self.kg),
                            gz30_m: Some(kn[6] - self.kg * 0.5),
                            decks: self.layout[0].clamp(1, 6),
                            holds: self.d[5].round() as usize,
                            cargo_density: self.density,
                            notes: "사용자 작업 공간에서 저장한 기준선 데이터입니다.".into(),
                            custom: true,
                        };
                        self.empirical.ships.push(ship);
                        self.empirical.selected = self.empirical.ships.len() - 1;
                        self.empirical.invalidate_cache();
                        self.empirical.ensure_reports();
                        match self.empirical.save_custom_ships() {
                            Ok(c) => {
                                self.empirical.status = format!(
                                    "사용자 실증 데이터 저장 완료 (총 {c}척 · empirical_ships.custom.json)"
                                );
                                self.msg = "현재 설계를 실증 선박 DB에 등록했습니다".into();
                            }
                            Err(e) => self.empirical.status = e,
                        }
                    }
                });

                ui.add_space(4.);
                ui.horizontal_wrapped(|ui| {
                    for (i, s) in self.empirical.ships.iter().enumerate() {
                        let tag = if s.custom {
                            format!("★ {}", s.code)
                        } else {
                            s.code.clone()
                        };
                        if ui
                            .selectable_label(self.empirical.selected == i, tag)
                            .clicked()
                        {
                            self.empirical.selected = i;
                        }
                    }
                });

                ui.separator();

                let sel_idx = self.empirical.selected;
                let mut delete_sel = false;
                if let (Some(ship), Some(report)) = (
                    self.empirical.ships.get(sel_idx).cloned(),
                    self.empirical.reports_cache.get(sel_idx).cloned(),
                ) {
                    Frame::new()
                        .fill(rgb(244, 248, 253))
                        .stroke((1., workspace::RULE))
                        .corner_radius(6.)
                        .inner_margin(10)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(format!("{}  [{}]", ship.name, ship.ship_type))
                                        .size(15.5)
                                        .strong()
                                        .color(NAVY),
                                );
                                ui.separator();
                                ui.colored_label(rgb(75, 96, 118), &ship.organization);
                                if !ship.source_url.is_empty() {
                                    ui.hyperlink_to(&ship.source_title, &ship.source_url);
                                }
                            });
                            if !ship.notes.is_empty() {
                                ui.label(&ship.notes);
                            }
                            ui.add_space(4.);
                            ui.horizontal_wrapped(|ui| {
                                ui.strong(format!(
                                    "Lpp {:.2} m · B {:.2} m · D {:.2} m · T {:.2} m · Δ {:.0} t · Cb {:.4}",
                                    ship.lpp_m,
                                    ship.beam_m,
                                    ship.depth_m,
                                    ship.draft_m,
                                    ship.displacement_t,
                                    ship.cb
                                ));
                                if let Some(sp) = ship.design_speed_kn {
                                    ui.label(format!("· 설계선속 {sp:.1} kn"));
                                }
                                if let Some(kg) = ship.kg_m {
                                    ui.label(format!("· KG {kg:.2} m"));
                                }
                            });
                            ui.add_space(6.);
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .button(
                                        RichText::new("▶ 현재 설계로 불러오기 (전 공정 동기화)")
                                            .strong(),
                                    )
                                    .clicked()
                                {
                                    self.apply_empirical(sel_idx);
                                }
                                if ui.button("3D 선체로 이동").clicked() {
                                    self.apply_empirical(sel_idx);
                                    self.view = 0;
                                }
                                if ui.button("정수력·저항 확인").clicked() {
                                    self.apply_empirical(sel_idx);
                                    self.view = 3;
                                }
                                if ui.button("복원성 확인").clicked() {
                                    self.apply_empirical(sel_idx);
                                    self.view = 5;
                                }
                                if ui.button("JSON 복사").clicked() {
                                    let j = serde_json::to_string_pretty(&ship_to_json(&ship))
                                        .unwrap_or_default();
                                    ui.ctx().copy_text(j);
                                    self.msg = format!("{} 실증 JSON을 복사했습니다", ship.code);
                                }
                                if ship.custom && ui.button("사용자 선박 삭제").clicked() {
                                    delete_sel = true;
                                }
                            });
                        });

                    ui.add_space(6.);
                    ui.strong(format!("6-모듈 자동 검증 결과  —  {}", ship.code));
                    ui.add_space(3.);
                    ui.columns(3, |cols| {
                        for (idx, chk) in report.checks.iter().enumerate() {
                            let col = &mut cols[idx % 3];
                            Frame::new()
                                .fill(chk.status.fill())
                                .corner_radius(5.)
                                .inner_margin(Margin::symmetric(8, 6))
                                .show(col, |ui| {
                                    ui.set_width((ui.available_width() - 2.).max(80.));
                                    ui.horizontal(|ui| {
                                        ui.colored_label(
                                            chk.status.color(),
                                            format!(
                                                "{} {} {}",
                                                chk.status.symbol(),
                                                chk.code,
                                                chk.name
                                            ),
                                        );
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                ui.colored_label(
                                                    chk.status.color(),
                                                    RichText::new(chk.status.label()).strong(),
                                                );
                                            },
                                        );
                                    });
                                    ui.label(
                                        RichText::new(&chk.detail)
                                            .size(11.5)
                                            .color(rgb(42, 60, 78)),
                                    );
                                });
                            col.add_space(4.);
                        }
                    });

                    ui.add_space(4.);
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(format!(
                            "1:1 실증 수치 비교  —  {} (피팅 충실도 {:.4}{})",
                            ship.code,
                            report.fitted_d[4],
                            if report.saturated {
                                " · 상/하한 도달"
                            } else {
                                ""
                            }
                        ));
                        if let (Some(rt), Some(pb)) =
                            (report.computed_rt_kn, report.computed_pb_kw)
                        {
                            ui.separator();
                            ui.label(format!(
                                "추정 저항 RT {:.1} kN · 추정 축마력 PB {:.0} kW · KM {:.2} m",
                                rt, pb, report.computed_km_m
                            ));
                        }
                    });

                    Grid::new("empirical_detail_grid")
                        .striped(true)
                        .spacing([18., 6.])
                        .show(ui, |ui| {
                            for h in [
                                "검증 항목",
                                &format!("{APP_NAME} 근사값"),
                                "공개 실증값",
                                "차이 (계산 − 공개)",
                                "상대 오차",
                            ] {
                                ui.strong(h);
                            }
                            ui.end_row();
                            for row in &report.rows {
                                ui.label(row.label);
                                let fmt = |v: f32| {
                                    if row.unit.is_empty() {
                                        format!("{v:.4}")
                                    } else if row.unit == "m" {
                                        format!("{v:.2} {}", row.unit)
                                    } else {
                                        format!("{v:.1} {}", row.unit)
                                    }
                                };
                                ui.label(fmt(row.computed));
                                ui.label(fmt(row.published));
                                let abs_err = row.rel_pct.map(|p| p.abs()).unwrap_or(0.);
                                let c = if row.label.contains("GM") || row.label.contains("GZ") {
                                    if row.diff.abs() < 0.35 {
                                        green
                                    } else if row.diff.abs() < 1.5 {
                                        amber
                                    } else {
                                        Color32::DARK_RED
                                    }
                                } else if abs_err <= 2.0 {
                                    green
                                } else if abs_err <= 8.0 {
                                    amber
                                } else {
                                    Color32::DARK_RED
                                };
                                let diff_str = if row.unit.is_empty() {
                                    format!("{:+.4}", row.diff)
                                } else if row.unit == "m" {
                                    format!("{:+.2} {}", row.diff, row.unit)
                                } else {
                                    format!("{:+.1} {}", row.diff, row.unit)
                                };
                                ui.colored_label(c, diff_str);
                                ui.colored_label(
                                    c,
                                    row.rel_pct
                                        .map(|p| format!("{p:+.2}%"))
                                        .unwrap_or_else(|| "-".into()),
                                );
                                ui.end_row();
                            }
                        });

                    if ship.id == "golden_ray" {
                        ui.add_space(4.);
                        ui.colored_label(
                            Color32::DARK_RED,
                            "Golden Ray 주의: 단순 파라메트릭 선형은 실제 선체 단면·자유수면·트림을 재현하지 않아 GM 부호가 불일치합니다. 실선 복원성 판정에 사용하지 마세요.",
                        );
                    }
                }
                if delete_sel {
                    match self.empirical.delete_custom(sel_idx) {
                        Ok(code) => {
                            self.empirical.ensure_reports();
                            self.empirical.status = format!("{code} 삭제 완료");
                            self.msg = format!("사용자 실증 선박 {code}을(를) 삭제했습니다");
                        }
                        Err(e) => self.empirical.status = e,
                    }
                }

                ui.add_space(8.);
                ui.separator();
                ui.strong("전체 실증 선박 일괄 벤치마크 & 6-모듈 매트릭스");
                ScrollArea::horizontal()
                    .id_salt("emp_all_scroll")
                    .show(ui, |ui| {
                        Grid::new("empirical_summary_grid")
                            .striped(true)
                            .spacing([12., 5.])
                            .show(ui, |ui| {
                                for h in [
                                    "선박",
                                    "Lpp × B × T",
                                    "Δ 오차",
                                    "Cb 비교",
                                    "S 오차",
                                    "M1",
                                    "M2",
                                    "M3",
                                    "M4",
                                    "M5",
                                    "M6",
                                    "동작",
                                ] {
                                    ui.strong(h);
                                }
                                ui.end_row();
                                let mut load_idx = None;
                                for (i, (s, r)) in self
                                    .empirical
                                    .ships
                                    .iter()
                                    .zip(&self.empirical.reports_cache)
                                    .enumerate()
                                {
                                    let d_err = (r.computed_disp_t - s.displacement_t)
                                        / s.displacement_t.max(1.)
                                        * 100.;
                                    let d_col = if d_err.abs() <= 1.0 {
                                        green
                                    } else if d_err.abs() <= 5.0 {
                                        amber
                                    } else {
                                        Color32::DARK_RED
                                    };
                                    let sw_str = if let Some(pub_sw) = s.wetted_surface_m2 {
                                        let e = (r.computed_sw_m2 - pub_sw) / pub_sw.max(1.) * 100.;
                                        format!("{e:+.1}%")
                                    } else {
                                        "-".into()
                                    };
                                    if ui
                                        .selectable_label(self.empirical.selected == i, &s.code)
                                        .clicked()
                                    {
                                        self.empirical.selected = i;
                                    }
                                    ui.label(format!(
                                        "{:.0}×{:.1}×{:.1}",
                                        s.lpp_m, s.beam_m, s.draft_m
                                    ));
                                    ui.colored_label(d_col, format!("{d_err:+.2}%"));
                                    ui.label(format!("{:.3}→{:.3}", s.cb, r.computed_cb));
                                    ui.label(sw_str);
                                    for chk in &r.checks {
                                        ui.colored_label(chk.status.color(), chk.status.symbol())
                                            .on_hover_text(format!(
                                                "{} {}: [{}] {}",
                                                chk.code,
                                                chk.name,
                                                chk.status.label(),
                                                chk.detail
                                            ));
                                    }
                                    if ui.small_button("불러오기").clicked() {
                                        load_idx = Some(i);
                                    }
                                    ui.end_row();
                                }
                                if let Some(i) = load_idx {
                                    self.apply_empirical(i);
                                }
                            });
                    });

                ui.add_space(6.);
                ui.collapsing(
                    "사용자 실증 선박 JSON 가져오기 (empirical_ships.custom.json)",
                    |ui| {
                        ui.small(
                            "단일 JSON 객체 또는 배열을 붙여넣어 실증 선박을 추가할 수 있습니다. 필수 필드: code, name, lpp_m, beam_m, depth_m, draft_m, volume_m3(또는 displacement_t)",
                        );
                        ui.add(
                            TextEdit::multiline(&mut self.empirical.import_buf)
                                .desired_rows(4)
                                .desired_width(f32::INFINITY)
                                .hint_text(r#"{"code":"MY-SHIP","name":"실증 시험선","ship_type":"Cargo","lpp_m":180.0,"beam_m":28.0,"depth_m":16.0,"draft_m":10.5,"volume_m3":36000.0,"cb":0.68,"design_speed_kn":18.0,"kg_m":9.2,"gm_m":1.8}"#),
                        );
                        ui.horizontal(|ui| {
                            if ui.button("JSON 가져오기 및 저장").clicked() {
                                let buf = self.empirical.import_buf.clone();
                                match self.empirical.import_custom_json(&buf) {
                                    Ok(n) => {
                                        self.empirical.ensure_reports();
                                        self.empirical.status =
                                            format!("{n}척 실증 데이터 등록 및 저장 완료");
                                        self.empirical.import_buf.clear();
                                        self.msg =
                                            format!("실증 선박 {n}척을 DB에 추가했습니다");
                                    }
                                    Err(e) => self.empirical.status = e,
                                }
                            }
                            if !self.empirical.status.is_empty() {
                                ui.label(&self.empirical.status);
                            }
                        });
                    },
                );
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_empirical_catalog_loads_and_validates() {
        let ships = parse_ships(BUILTIN_JSON, false).expect("builtin empirical JSON must parse");
        assert_eq!(ships.len(), 7, "expected 7 benchmark/real ships");
        for ship in &ships {
            assert!(ship.lpp_m >= MIN[0] && ship.lpp_m <= MAX[0], "{}", ship.code);
            assert!(ship.beam_m >= MIN[1] && ship.beam_m <= MAX[1], "{}", ship.code);
            assert!(ship.depth_m >= MIN[2] && ship.depth_m <= MAX[2], "{}", ship.code);
            assert!(ship.draft_m >= MIN[3] && ship.draft_m <= ship.depth_m, "{}", ship.code);
            assert!(ship.displacement_t > 1000., "{}", ship.code);
            assert!(ship.source_url.starts_with("http"), "{}", ship.code);
            let report = compare_ship(ship);
            let pct = (report.computed_disp_t - ship.displacement_t) / ship.displacement_t * 100.;
            println!(
                "{:<10} fit_fullness={:.4} sat={:<5} disp={:.0}/{:.0} ({:+.2}%) cb={:.4}/{:.4} km={:.2}",
                ship.code,
                report.fitted_d[4],
                report.saturated,
                report.computed_disp_t,
                ship.displacement_t,
                pct,
                report.computed_cb,
                ship.cb,
                report.computed_km_m
            );
            assert!(report.rows.len() >= 3, "{}", ship.code);
            assert_eq!(report.checks.len(), 6, "expected 6 module checks for {}", ship.code);
            // M4 (structure), M5 (outfitting+electrical), M6 (data snapshot) must pass on every empirical ship
            for code in ["M4", "M5", "M6"] {
                let chk = report
                    .checks
                    .iter()
                    .find(|c| c.code == code)
                    .expect("missing check");
                assert_eq!(
                    chk.status,
                    TestStatus::Pass,
                    "{} {} failed: {}",
                    ship.code,
                    code,
                    chk.detail
                );
            }
            assert!(report.computed_disp_t.is_finite() && report.computed_disp_t > 0.);
            assert!(report.computed_km_m.is_finite() && report.computed_km_m > 0.);
            // KCS, DTC, KVLCC2, Golden Ray should fit displacement closely
            if !report.saturated {
                let pct =
                    (report.computed_disp_t - ship.displacement_t).abs() / ship.displacement_t * 100.;
                assert!(
                    pct < 0.5,
                    "{} displacement fit error too large: {:.2}%",
                    ship.code,
                    pct
                );
            }
        }
    }

    #[test]
    fn empirical_state_cache_and_custom_delete() {
        let mut st = EmpiricalState::default();
        st.ensure_reports();
        assert_eq!(st.reports_cache.len(), 7);
        assert!(st.delete_custom(0).is_err(), "built-in ships cannot be deleted");
        let sample = r#"{"code":"TMP-01","name":"임시선","lpp_m":150.0,"beam_m":24.0,"depth_m":14.0,"draft_m":9.0,"volume_m3":22000.0}"#;
        let parsed = parse_ships(sample, true).unwrap();
        st.ships.push(parsed[0].clone());
        st.invalidate_cache();
        st.ensure_reports();
        assert_eq!(st.reports_cache.len(), 8);
        let removed = st.delete_custom(7).expect("custom ship should delete");
        assert_eq!(removed, "TMP-01");
        st.ensure_reports();
        assert_eq!(st.reports_cache.len(), 7);
    }

    #[test]
    fn custom_empirical_json_roundtrip() {
        let sample = r#"{
            "code": "TEST-190",
            "name": "시험 컨테이너선",
            "ship_type": "Container",
            "lpp_m": 190.0,
            "beam_m": 28.4,
            "depth_m": 16.2,
            "draft_m": 10.2,
            "volume_m3": 36500.0,
            "cb": 0.663,
            "wetted_surface_m2": 6950.0,
            "design_speed_kn": 21.0,
            "froude_number": 0.250,
            "kg_m": 10.5,
            "gm_m": 1.65
        }"#;
        let ships = parse_ships(sample, true).expect("custom JSON should parse");
        assert_eq!(ships.len(), 1);
        let s = &ships[0];
        assert!(s.custom);
        assert_eq!(s.code, "TEST-190");
        let serialized = serde_json::to_string(&ship_to_json(s)).unwrap();
        let reparsed = parse_ships(&serialized, true).expect("serialized ship should re-parse");
        assert_eq!(reparsed[0].code, "TEST-190");
        assert!((reparsed[0].volume_m3 - 36500.0).abs() < 0.1);
        let report = compare_ship(&reparsed[0]);
        assert!(report.rows.len() >= 6);
    }
}
