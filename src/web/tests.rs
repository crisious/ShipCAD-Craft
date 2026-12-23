use super::*;
use axum::body::{Body, to_bytes};
use flate2::read::GzDecoder;
use std::io::Read;
use tower::ServiceExt;

async fn call(r: &Router, route: &str, id: &str, body: impl Into<Body>) -> Vec<u8> {
    let res = r
        .clone()
        .oneshot(
            Request::post(route)
                .header("host", "127.0.0.1:8787")
                .header("origin", "http://127.0.0.1:8787")
                .header("x-shipcad", id)
                .header("content-type", "application/json")
                .header("x-filename", STANDARD.encode("배관.rev"))
                .header("x-resource", "Outfit")
                .body(body.into())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), 200, "{route}");
    to_bytes(res.into_body(), 32 << 20).await.unwrap().to_vec()
}
async fn frame(r: &Router, token: &str, events: Value) -> (Value, Vec<u8>) {
    let data = call(
        r,
        "/api/frame",
        token,
        json!({"w":1340,"h":840,"events":events}).to_string(),
    )
    .await;
    let mut raw = Vec::new();
    GzDecoder::new(&data[..]).read_to_end(&mut raw).unwrap();
    let len = u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize;
    let info: Value = serde_json::from_slice(&raw[4..4 + len]).unwrap();
    (info, data)
}
fn click(x: u32, y: u32) -> Value {
    json!([{"t":"move","x":x,"y":y},{"t":"button","x":x,"y":y,"down":true},{"t":"button","x":x,"y":y,"down":false}])
}

#[tokio::test]
async fn browser_round_trip() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(random_id());
    let server = Server::new(root.clone(), None);
    let r = routes(server.clone());
    let res = r
        .clone()
        .oneshot(
            Request::get("/")
                .header("host", "localhost:8787")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
    let start: Value = serde_json::from_slice(&call(&r, "/api/start", "new", "").await).unwrap();
    let id = start["session"].as_str().unwrap();
    let owner = start["workspace"].as_str().unwrap();
    let (first, packet) = frame(&r, id, json!([])).await;
    assert_eq!(first["view"], "선체 모델");
    assert!(packet.len() > 10000);
    let (_, settled) = frame(&r, id, json!([])).await;
    let (plan, drawing) = frame(&r, id, click(73, 123)).await;
    assert_eq!(plan["view"], "선도");
    let (save, _) = frame(&r, id, click(326, 27)).await;
    assert_eq!(save["status"], "설계 저장 완료");
    for file in [
        "design.csv",
        "design.fit.json",
        "design.power.json",
        "versions.json",
    ] {
        assert!(root.join(owner).join(file).is_file(), "{file}");
    }
    let (tree, _) = frame(&r, id, click(600, 28)).await;
    assert_eq!(tree["view"], "RVM 모델");
    assert_eq!(tree["pick"], false);
    let (back, _) = frame(&r, id, click(600, 28)).await;
    assert_eq!(back["view"], "선도");
    let (picker, _) = frame(&r, id, click(700, 28)).await;
    assert_eq!(picker["pick"], true);
    let (hull, _) = frame(&r, id, click(374, 76)).await;
    assert_eq!(hull["role"], "Hull");
    let (outfit, _) = frame(&r, id, click(438, 76)).await;
    assert_eq!(outfit["role"], "Outfit");
    let upload = call(&r, "/api/rvm", id, include_str!("../../assets/module.rev")).await;
    assert!(String::from_utf8(upload).unwrap().contains("완료"));
    let (model, _) = frame(&r, id, json!([])).await;
    assert_eq!(model["view"], "RVM 모델");
    assert_eq!(model["status"], "Outfit 리소스 분석 완료");
    frame(&r, id, click(815, 26)).await;
    for _ in 0..3 {
        frame(&r, id, json!([])).await;
    }
    frame(&r, id, click(510, 519)).await;
    let mut ready = false;
    for _ in 0..10 {
        let (state, _) = frame(&r, id, json!([])).await;
        if state["download"] == true {
            ready = true;
            break;
        }
    }
    assert!(ready, "download did not become ready");
    let exported = call(&r, "/api/rvm/export", id, "").await;
    assert_eq!(&exported[..4], &[0, 0, 0, b'H']);
    assert!(
        server.sessions.lock().unwrap()[id]
            .lock()
            .unwrap()
            .app
            .rvm
            .take_download()
            .is_none()
    );
    frame(&r, id, click(809, 754)).await;
    for _ in 0..3 {
        frame(&r, id, json!([])).await;
    }
    let (applied, _) = frame(&r, id, click(444, 630)).await;
    assert_eq!(applied["view"], "의장 설계");
    assert_eq!(applied["status"], "Outfit 장비 8개 적용 · 연결 순서 확인");
    let other: Value = serde_json::from_slice(&call(&r, "/api/start", "new", "").await).unwrap();
    assert_ne!(other["workspace"], owner);
    let reopened = call(&r, "/api/rvm", other["session"].as_str().unwrap(), exported).await;
    assert!(
        String::from_utf8(reopened)
            .unwrap()
            .contains("Outfit 리소스 분석 완료")
    );
    let restore: Value = serde_json::from_slice(&call(&r, "/api/start", owner, "").await).unwrap();
    let token = restore["session"].as_str().unwrap();
    frame(&r, token, json!([])).await;
    let (load, _) = frame(&r, token, click(403, 27)).await;
    assert_eq!(load["status"], "설계 불러오기 완료");
    let res = r
        .clone()
        .oneshot(
            Request::post("/api/close")
                .header("host", "localhost:8787")
                .header("x-shipcad", id)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), 204);
    assert!(!server.sessions.lock().unwrap().contains_key(id));
    if std::env::var_os("SHIPCAD_QA").is_some() {
        std::fs::create_dir_all("shots").unwrap();
        let packets = [packet, settled, drawing].map(|p| STANDARD.encode(p));
        let js = include_str!("../../web/app.js");
        let page = format!(
            r#"<!doctype html><meta charset="utf-8"><title>ShipCAD Web · 렌더링 확인</title>
        <style>body{{margin:0}}</style><canvas id="view"></canvas><textarea id="keys" hidden></textarea><div id="notice"></div>
        <script>const canvas=document.getElementById("view");
        {}
        const paint=renderer();
        const frames={};
        async function draw(i){{
          let bytes=Uint8Array.from(atob(frames[i]),v=>v.charCodeAt(0));
          let meta=paint(await new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer());
          document.title=meta.view;
        }}
        draw(0).then(()=>draw(1)).then(()=>{{canvas.onclick=()=>draw(2)}}).catch(e=>document.body.textContent=e.message);
        </script>"#,
            &js[js.find("function renderer()").unwrap()..js.find("let session, paint").unwrap()],
            json!(packets)
        );
        std::fs::write("shots/web-render-test.html", page).unwrap();
    }
    std::fs::remove_dir_all(root).unwrap();
}
#[tokio::test]
async fn web_access_checks() {
    let local = routes(Server::new(PathBuf::new(), None));
    for (host, expected) in [
        ("server.invalid", 403),
        ("[::1]:8787", 200),
        ("localhost", 200),
    ] {
        let res = local
            .clone()
            .oneshot(
                Request::get("/app.js")
                    .header("host", host)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), expected);
    }
    let r = routes(Server::new(PathBuf::new(), Some("sample".into())));
    for (route, expected) in [("/", 401), ("/healthz", 200), ("/api/frame", 401)] {
        let res = r
            .clone()
            .oneshot(Request::get(route).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), expected);
    }
    let res = r
        .oneshot(
            Request::post("/api/start")
                .header(
                    "authorization",
                    format!("Basic {}", STANDARD.encode("shipcad:sample")),
                )
                .header("x-shipcad", "new")
                .header("host", "localhost")
                .header("origin", "https://elsewhere.invalid")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), 403);
}
