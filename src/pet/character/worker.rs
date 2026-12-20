//! One newest input and one newest drawing per stage. Background work never owns an HWND.
use super::{
    engine::{self, Engine},
    render::Renderer,
    Frame,
};
use std::{
    sync::{mpsc, Arc, Condvar, Mutex},
    thread::{self, JoinHandle},
};

struct Latest<T> {
    data: Mutex<(Option<T>, bool)>,
    wake: Condvar,
}
impl<T> Latest<T> {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            data: Mutex::new((None, false)),
            wake: Condvar::new(),
        })
    }
    fn put(&self, t: T) {
        let mut state = self.data.lock().unwrap();
        if state.1 {
            return;
        }
        state.0 = Some(t);
        self.wake.notify_one();
    }
    fn take(&self) -> Option<T> {
        self.data.lock().unwrap().0.take()
    }
    fn wait(&self) -> Option<T> {
        let data = self.data.lock().unwrap();
        let mut data = self
            .wake
            .wait_while(data, |p| p.0.is_none() && !p.1)
            .unwrap();
        if data.1 {
            None
        } else {
            data.0.take()
        }
    }
    fn close(&self) {
        self.data.lock().unwrap().1 = true;
        self.wake.notify_all();
    }
}
struct Job {
    frame: Frame,
    size: u32,
}
struct Paint {
    job: Job,
    xml: engine::Drawing,
}
pub(crate) struct Ready {
    pub core: u32,
    pub frame: Frame,
    pub pixels: Vec<u8>,
}
pub(crate) struct Worker {
    input: Arc<Latest<Job>>,
    painting: Arc<Latest<Paint>>,
    output: Arc<Latest<Ready>>,
    status: mpsc::Receiver<Result<(), String>>,
    handles: Vec<JoinHandle<()>>,
}
impl Worker {
    pub fn start(size: u32, tucked: bool) -> Result<Self, String> {
        let bank = engine::sections()?;
        let (status, boot) = mpsc::channel();
        let mut worker = Self {
            input: Latest::new(),
            painting: Latest::new(),
            output: Latest::new(),
            handles: Vec::new(),
            status: boot,
        };
        let input = worker.input.clone();
        let next = worker.painting.clone();
        let config = bank[0];
        let fail = status.clone();
        worker.handles.push(
            thread::Builder::new()
                .name("xuzai-motion".into())
                .stack_size(4 * 1024 * 1024)
                .spawn(move || {
                    let mut engine = match Engine::new(config) {
                        Ok(v) => v,
                        Err(e) => {
                            let _ = fail.send(Err(e));
                            return;
                        }
                    };
                    while let Some(job) = input.wait() {
                        // A script allocation failure must not freeze the desktop window. Rebuild
                        // the bounded rig and retry the same phase once before reporting failure.
                        let picture = engine.frame(&job.frame).or_else(|error| {
                            eprintln!("{error}");
                            engine = Engine::new(config)?;
                            engine.frame(&job.frame)
                        });
                        match picture {
                            Ok(xml) => next.put(Paint { job, xml }),
                            Err(e) => {
                                let _ = fail.send(Err(e));
                            }
                        }
                    }
                })
                .map_err(|e| e.to_string())?,
        );
        let painting = worker.painting.clone();
        let output = worker.output.clone();
        worker.handles.push(
            thread::Builder::new()
                .name("xuzai-paint".into())
                .stack_size(4 * 1024 * 1024)
                .spawn(move || {
                    let xml = match engine::decode(bank[1]) {
                        Ok(v) => v,
                        Err(e) => {
                            let _ = status.send(Err(e));
                            return;
                        }
                    };
                    let doc = match roxmltree::Document::parse(&xml) {
                        Ok(v) => v,
                        Err(e) => {
                            let _ = status.send(Err(e.to_string()));
                            return;
                        }
                    };
                    let mut renderer = Renderer::new(&doc, &bank[2..]);
                    let mut first = true;
                    while let Some(Paint { job, xml }) = painting.wait() {
                        match renderer.paint(&job.frame, &xml, job.size) {
                            Ok(pixels) => {
                                output.put(Ready {
                                    core: job.size,
                                    frame: job.frame,
                                    pixels,
                                });
                                if first {
                                    let _ = status.send(Ok(()));
                                    first = false;
                                }
                            }
                            Err(e) => {
                                let _ = status.send(Err(e));
                            }
                        }
                    }
                })
                .map_err(|e| e.to_string())?,
        );
        let mut frame = Frame::new(0, 0, 0, "stand");
        frame.tucked = tucked;
        worker.input.put(Job { frame, size });
        worker
            .status
            .recv_timeout(std::time::Duration::from_secs(15))
            .map_err(|_| "序仔初始画面加载失败")??;
        Ok(worker)
    }

    /// Return position controls and pixels together. The animation clock can be several
    /// frames ahead of the last painted paw, especially when loading a new set of layers.
    pub fn submit(&self, frame: Frame, size: u32) -> Result<Option<Ready>, String> {
        self.input.put(Job { frame, size });
        self.receive(frame, size)
    }
    pub fn receive(&self, frame: Frame, size: u32) -> Result<Option<Ready>, String> {
        if let Ok(Err(e)) = self.status.try_recv() {
            return Err(e);
        }
        Ok(self
            .output
            .take()
            .filter(|b| b.core == size && b.frame.tucked == frame.tucked))
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.input.close();
        self.painting.close();
        for handle in self.handles.drain(..) {
            let _ = handle.join();
        }
    }
}
