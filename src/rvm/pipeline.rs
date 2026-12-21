//! Only one render may be in flight. While it runs the UI keeps updating
//! the camera; the next submission always uses the latest camera state.
use super::*;
use render::{FrameData, Request, Scratch};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Pipeline {
    pub shown: Option<Render>,
    scratch: Scratch,
    job: Option<mpsc::Receiver<(FrameData, Duration)>>,
    settle_at: f64,
    pub elapsed: Duration,
}

impl Pipeline {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    pub fn update(
        &mut self,
        ctx: &Context,
        model: &Arc<Scene>,
        camera: Camera,
        size: Vec2,
        moved: bool,
        synchronous: bool,
    ) {
        let now = ctx.input(|i| i.time);
        if moved {
            self.settle_at = now + 0.115;
        }
        let preview = !synchronous && now < self.settle_at;
        if preview {
            ctx.request_repaint_after(Duration::from_secs_f64(self.settle_at - now));
        }
        if let Some(rx) = &self.job {
            match rx.try_recv() {
                Ok((data, t)) => {
                    self.job = None;
                    // Never flash the previous group, selection or drawing mode.
                    let source = data.request.camera;
                    if source.focus == camera.focus
                        && source.selected == camera.selected
                        && source.wire == camera.wire
                    {
                        self.present(ctx, data, t);
                    } else {
                        self.scratch = data.scratch;
                    }
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => self.job = None,
            }
        }
        if self
            .shown
            .as_ref()
            .is_some_and(|r| r.camera == camera && r.size == size && (!r.preview || preview))
        {
            return;
        }
        let request = Request {
            camera,
            size,
            preview,
        };
        let buffers = std::mem::take(&mut self.scratch);
        if synchronous {
            let start = Instant::now();
            let data = render::raster(model, request, buffers);
            self.present(ctx, data, start.elapsed());
        } else {
            let (tx, rx) = mpsc::channel();
            self.job = Some(rx);
            let model = model.clone();
            let ctx = ctx.clone();
            rayon::spawn(move || {
                let start = Instant::now();
                let data = render::raster(&model, request, buffers);
                if tx.send((data, start.elapsed())).is_ok() {
                    ctx.request_repaint();
                }
            });
        }
    }

    fn present(&mut self, ctx: &Context, data: FrameData, t: Duration) {
        let (shown, scratch) = data.upload(ctx, self.shown.take());
        self.shown = Some(shown);
        self.scratch = scratch;
        self.elapsed = t;
    }
}
