//! Browser input and WebGL draw packets. No client-provided filesystem paths.
use super::super::*;
use eframe::egui::epaint::Primitive;
use flate2::{Compression, write::GzEncoder};
use serde_json::{Value, json};
use std::{io::Write, time::Instant};

pub struct Session {
    pub app: Studio,
    pub last: Instant,
    ctx: Context,
    start: Instant,
}
impl Session {
    pub fn new(dir: std::path::PathBuf) -> Self {
        let ctx = Context::default();
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let app = Studio::create(&ctx, None, dir, true);
        Self {
            app,
            ctx,
            start: Instant::now(),
            last: Instant::now(),
        }
    }

    pub fn frame(&mut self, v: Value) -> Vec<u8> {
        self.last = Instant::now();
        let size = vec2(
            number(&v["w"]).clamp(940., 2560.),
            number(&v["h"]).clamp(640., 1600.),
        );
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            time: Some(self.start.elapsed().as_secs_f64()),
            focused: v["focused"].as_bool().unwrap_or(true),
            modifiers: mods(&v["m"]),
            ..Default::default()
        };
        if let Some(events) = v["events"].as_array() {
            input
                .events
                .extend(events.iter().take(1024).filter_map(event));
        }
        let ctx = &self.ctx;
        let output = ctx.run(input, |ctx| self.app.draw(ctx));
        let viewport = &output.viewport_output[&ViewportId::ROOT];
        let delay = if self.app.rvm.drawing() && self.app.view == 12 {
            8
        } else {
            viewport.repaint_delay.as_millis().min(30000) as u64
        };
        let copy = output
            .platform_output
            .commands
            .iter()
            .find_map(|cmd| match cmd {
                OutputCommand::CopyText(s) => Some(s),
                _ => None,
            });
        let meta = json!({
            "cursor":format!("{:?}",output.platform_output.cursor_icon),
            "ime":output.platform_output.ime.is_some(),
            "paste":viewport.commands.iter().any(|x|matches!(x,ViewportCommand::RequestPaste)),
            "copy":copy,
            "delay":delay,
            "download":self.app.rvm.download_ready(),
            "pick":std::mem::take(&mut self.app.rvm.pick_requested),
            "role":self.app.rvm.pick_role.take().map(|r|r.label()),
            "view":MODES[self.app.view],
            "status":self.app.msg,
            "width":size.x,"height":size.y,
            "free":output.textures_delta.free.iter().map(|id|tex(*id)).collect::<Vec<_>>()
        });
        let meshes = ctx.tessellate(output.shapes, output.pixels_per_point);
        encode(meta, output.textures_delta, meshes)
    }
}

fn number(v: &Value) -> f32 {
    v.as_f64().unwrap_or_default().clamp(-100000., 100000.) as f32
}
fn mods(v: &Value) -> Modifiers {
    let m = v.as_u64().unwrap_or(0);
    Modifiers {
        alt: m & 1 != 0,
        ctrl: m & 2 != 0,
        shift: m & 4 != 0,
        mac_cmd: m & 8 != 0,
        command: m & 10 != 0,
    }
}
fn event(v: &Value) -> Option<Event> {
    let pos = pos2(number(&v["x"]), number(&v["y"]));
    let modifiers = mods(&v["m"]);
    let down = v["down"] == true;
    Some(match v["t"].as_str()? {
        "move" => Event::PointerMoved(pos),
        "leave" => Event::PointerGone,
        "button" => Event::PointerButton {
            pos,
            button: match v["button"].as_i64() {
                Some(1) => PointerButton::Middle,
                Some(2) => PointerButton::Secondary,
                _ => PointerButton::Primary,
            },
            pressed: down,
            modifiers,
        },
        "wheel" => Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(pos.x, pos.y),
            modifiers,
        },
        "key" => Event::Key {
            key: Key::from_name(v["key"].as_str()?)?,
            physical_key: None,
            pressed: down,
            repeat: v["repeat"] == true,
            modifiers,
        },
        "text" => Event::Text(v["text"].as_str()?.to_owned()),
        "paste" => Event::Paste(v["text"].as_str()?.to_owned()),
        "copy" => Event::Copy,
        "cut" => Event::Cut,
        "focus" => Event::WindowFocused(down),
        _ => return None,
    })
}
fn tex(id: TextureId) -> u32 {
    match id {
        TextureId::Managed(n) => n as u32,
        TextureId::User(n) => n as u32 | 0x80000000,
    }
}

// All scalars are little-endian. Textures are incremental; vertices and
// indices describe the whole frame. Frames are requested in order.
fn encode(meta: Value, delta: TexturesDelta, meshes: Vec<ClippedPrimitive>) -> Vec<u8> {
    let header = meta.to_string();
    let mut out = Vec::with_capacity(512 * 1024);
    let word = |out: &mut Vec<u8>, n: u32| out.extend_from_slice(&n.to_le_bytes());
    word(&mut out, header.len() as u32);
    out.extend_from_slice(header.as_bytes());
    word(&mut out, delta.set.len() as u32);
    for (id, d) in delta.set {
        let [x, y] = d.pos.unwrap_or_default();
        let [w, h] = d.image.size();
        for n in [
            tex(id),
            u32::from(d.pos.is_some()),
            x as u32,
            y as u32,
            w as u32,
            h as u32,
        ] {
            word(&mut out, n);
        }
        match d.image {
            ImageData::Color(im) => out.extend_from_slice(im.as_raw()),
            ImageData::Font(im) => {
                for px in im.srgba_pixels(None) {
                    out.extend_from_slice(&px.to_array())
                }
            }
        }
    }
    for item in meshes {
        let Primitive::Mesh(mesh) = item.primitive else {
            continue;
        };
        word(&mut out, tex(mesh.texture_id));
        let r = item.clip_rect;
        for a in [r.min.x, r.min.y, r.max.x, r.max.y] {
            word(&mut out, a.to_bits());
        }
        word(&mut out, mesh.vertices.len() as u32);
        word(&mut out, mesh.indices.len() as u32);
        for v in &mesh.vertices {
            for a in [v.pos.x, v.pos.y, v.uv.x, v.uv.y] {
                word(&mut out, a.to_bits());
            }
            out.extend_from_slice(&v.color.to_array());
        }
        for &i in &mesh.indices {
            word(&mut out, i);
        }
    }
    let mut z = GzEncoder::new(Vec::new(), Compression::fast());
    z.write_all(&out).unwrap();
    z.finish().unwrap()
}
