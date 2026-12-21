use super::*;
use electric::Rows;
pub const ANSWER: &str = r#"[[[0,15,25],[1,35,25],[2,55,25],[0,80,25],[0,80,75],[2,55,75],[1,35,75],[3,35,50]],[["P-102",15],["P-107",15]]]"#;
type Plan = Vec<[f32; 3]>;
pub(super) fn routes(d: D, a: &Plan) -> Result<Vec<(String, f32)>, String> {
    if !outfit::valid(a) {
        return Err("장비 종류 또는 위치 범위 확인".into());
    }
    let db = a.iter().find(|v| v[0] == 3.).ok_or("분전반 누락")?;
    let mut routes = vec![];
    for (i, v) in a.iter().enumerate() {
        let delta =
            |q: &[f32; 3]| vec2((q[1] - v[1]) * d[0] * 0.0025, (q[2] - v[2]) * d[1] * 0.008);
        if let Some(j) = a[..i].iter().position(|q| delta(q).length() < 2.) {
            return Err(format!("장비 {}·{} 간격 2 m 미만", j + 101, i + 101));
        }
        if v[0] == 1. {
            let p = delta(db).abs();
            routes.push((format!("P-{}", 101 + i), p.x + p.y));
        }
    }
    if routes.is_empty() {
        return Err("펌프 누락".into());
    }
    Ok(routes)
}
pub fn check(d: D, a: &Plan, r: &Rows) -> Result<(), String> {
    if !electric::valid(r) {
        return Err("회로 태그 또는 입력값 확인".into());
    }
    let lengths = routes(d, a)?;
    for (n, m) in &lengths {
        let row = r
            .iter()
            .find(|v| v.0 == *n)
            .ok_or_else(|| format!("{n} 회로 누락"))?;
        if row.1 <= 0. {
            return Err(format!("{n} 부하 확인"));
        }
        if (row.2 - m).abs() > 0.01 {
            return Err(format!("{n} 길이 불일치 · 예상 {m:.2} m"));
        }
    }
    if let Some(v) = r
        .iter()
        .find(|v| v.0.starts_with("P-") && !lengths.iter().any(|p| p.0 == v.0))
    {
        return Err(format!("{} 의장 장비 누락", v.0));
    }
    Ok(())
}
fn parse(d: D, input: &str) -> Result<(Plan, Rows), String> {
    let (a, loads): (Plan, Vec<(String, f32)>) =
        serde_json::from_str(input.trim()).map_err(|_| "응답 형식을 확인하세요")?;
    let lengths = routes(d, &a)?;
    let mut rows = Rows::new();
    for (n, p) in loads {
        let m = lengths
            .iter()
            .find(|q| q.0 == n)
            .ok_or_else(|| format!("{n} 펌프 없음"))?
            .1;
        rows.push((n, p, m, 0, 1));
    }
    check(d, &a, &rows)?;
    electric::balance(&mut rows);
    Ok((a, rows))
}
impl Studio {
    pub fn review_window(&mut self, ctx: &Context) {
        if !self.review {
            return;
        }
        let mut open = true;
        Window::new(format!("{APP_NAME}   /   에이전트 통합 검토")).open(&mut open).default_width(490.).show(ctx,|ui|{
let eq=self.fit.equipment();
ui.strong("현재 설계 · 첫 분전반에서 펌프까지 수평 거리");
match check(self.d,&eq,&self.elec.rows){Ok(())=>{ui.label("장비 간격과 펌프 태그·길이 일치");},Err(e)=>{ui.colored_label(Color32::DARK_RED,e);}}
if let Ok(routes)=routes(self.d,&eq){
let mut corrected=self.elec.rows.clone();
for row in &mut corrected{if let Some(v)=routes.iter().find(|v|v.0==row.0){row.2=v.1;}}
if corrected!=self.elec.rows&&check(self.d,&eq,&corrected).is_ok()&&ui.button("현재 배치 기준 케이블 길이 갱신").clicked(){self.elec.rows=corrected;}
}
ui.separator();ui.strong("대화 에이전트 제안 · 펌프 2대와 중앙 분전반");
ui.label("기본안은 예시 부하 15 kW씩입니다. 새 요청은 복사해 대화에 보내고 받은 응답을 아래에 붙여 넣으세요.");
ui.horizontal(|ui|{
if ui.button("설계 요청 복사").clicked(){ctx.copy_text(format!("현재 선박 중앙 갑판 {} × {} m. 장비 {:?}, 회로 {:?}. 펌프 계통 통합안을 JSON만 반환. 형식 [장비목록,펌프부하목록]. 장비 [종류 0탱크 1펌프 2밸브 3분전반,X% 6~94,Y% 10~90], 간격 2m 이상, 분전반 포함. 모든 펌프 [태그,입력kW], 태그 P-와 장비 순번(101부터). 예시 {}",self.d[0]*0.25,self.d[1]*0.8,eq,self.elec.rows,ANSWER));}
if ui.button("기본안 복원").clicked(){self.reply=ANSWER.into();}
});
ui.add(TextEdit::multiline(&mut self.reply).desired_width(470.).desired_rows(3));
match parse(self.d,&self.reply){Err(e)=>{ui.colored_label(Color32::DARK_RED,e);},Ok((a,r))=>{
ui.strong(format!("검사 통과 · 장비 {}개 · 회로 {}개",a.len(),r.len()));
ScrollArea::vertical().max_height(150.).show(ui,|ui|{for(n,p,m,b,_)in &r{ui.label(format!("{n}    {p} kW    {m:.2} m    MSB-{}",b+1));}});
if ui.button("의장 장비와 전장 회로 전체 교체").clicked(){self.fit=Default::default();self.fit.items=a;self.elec=Default::default();self.elec.rows=r;self.view=9;self.review=false;self.msg="통합안 적용 완료".into();}
}}
});
        self.review &= open;
    }
}
#[test]
fn integrated() {
    let (a, mut r) = parse(INIT, ANSWER).unwrap();
    assert_eq!(r.len(), 2);
    assert!((r[0].2 - 5.2).abs() < 0.001);
    assert_ne!(r[0].3, r[1].3);
    r[0].2 += 1.;
    assert!(check(INIT, &a, &r).is_err());
    r.remove(0);
    assert!(check(INIT, &a, &r).is_err());
    assert!(parse(INIT, &ANSWER.replace("35,50", "35,25")).is_err());
}
