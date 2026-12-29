use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};

#[allow(non_snake_case)]
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Params {
    pub cal_factor: f64,
    pub DC_removing: bool,
    pub savgol_dc_block: bool,
    pub savgol_window_seconds: f64,
    pub savgol_edge_seconds: f64,
    pub ini_cut: f64,
    pub ave_time: f64,
    pub window_size: u32,
    pub ZF: u32,
    pub p0: f64,
    pub rescale_data: bool,
}
impl Default for Params {
    fn default() -> Self {
        Self {
            cal_factor: 1.,
            DC_removing: true,
            savgol_dc_block: false,
            savgol_window_seconds: 0.5,
            savgol_edge_seconds: 0.2,
            ini_cut: 0.,
            ave_time: 2.,
            window_size: 4,
            ZF: 1,
            p0: 0.,
            rescale_data: true,
        }
    }
}
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Trace {
    pub label: String,
    pub dt: f64,
    pub df: f64,
    pub origin: f64,
    pub nt: usize,
    pub nf: usize,
    pub fid: Vec<f64>,
    pub re: Vec<f64>,
    pub im: Vec<f64>,
}
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Reply {
    pub error: String,
    pub keys: Vec<String>,
    pub common: Vec<String>,
    pub traces: Vec<Trace>,
    pub rows: Vec<Value>,
    pub trend: Value,
    pub inspect: Value,
}

pub fn resources() -> PathBuf {
    #[cfg(test)]
    if let Some(root) = std::env::var_os("ZULF_TEST_RESOURCES") {
        return PathBuf::from(root);
    }
    let dir = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    if cfg!(target_os = "macos") && dir.ends_with("MacOS") {
        dir.parent().unwrap().join("Resources")
    } else {
        dir
    }
}

pub struct Worker {
    child: Child,
    stream: BufReader<ChildStdout>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Worker {
    pub fn spawn() -> Result<Self, String> {
        let path = resources()
            .join("zulf-engine")
            .join(format!("zulf-engine{}", std::env::consts::EXE_SUFFIX));
        let mut cmd = Command::new(&path);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| {
                format!(
                    "Cannot start {}. Keep the engine folder beside the viewer. {e}",
                    path.display()
                )
            })?;
        let stream = BufReader::new(child.stdout.take().unwrap());
        Ok(Self { child, stream })
    }
    fn array(&mut self, n: usize) -> std::io::Result<Vec<f64>> {
        let mut values = vec![0.0_f64; n];
        self.stream
            .read_exact(bytemuck::cast_slice_mut(&mut values))?;
        #[cfg(target_endian = "big")]
        for value in &mut values {
            *value = f64::from_bits(value.to_bits().swap_bytes());
        }
        Ok(values)
    }
    pub fn call(&mut self, req: &Value) -> Result<Reply, String> {
        let io = |e: std::io::Error| format!("Processing engine: {e}");
        let stdin = self.child.stdin.as_mut().unwrap();
        // Batch the JSON into one pipe write, even for large stacks.
        let mut request = serde_json::to_vec(req).map_err(|e| e.to_string())?;
        request.push(b'\n');
        stdin.write_all(&request).map_err(io)?;
        stdin.flush().map_err(io)?;
        let mut line = String::new();
        if self.stream.read_line(&mut line).map_err(io)? == 0 {
            return Err("Processing engine stopped. Reopen the viewer.".into());
        }
        let mut reply: Reply = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        if !reply.error.is_empty() {
            return Err(reply.error);
        }
        for t in &mut reply.traces {
            t.fid = self.array(t.nt).map_err(io)?;
            t.re = self.array(t.nf).map_err(io)?;
            t.im = self.array(t.nf).map_err(io)?;
        }
        Ok(reply)
    }
}
pub struct Engine {
    pub tx: Sender<(u64, Value)>,
    pub rx: Receiver<(u64, Result<Reply, String>)>,
}
impl Engine {
    pub fn new(ctx: eframe::egui::Context) -> Self {
        let (tx, requests) = channel();
        let (results, rx) = channel();
        std::thread::spawn(move || {
            let mut worker = Worker::spawn();
            while let Ok((id, req)) = requests.recv() {
                let reply = match &mut worker {
                    Ok(w) => w.call(&req),
                    Err(e) => Err(e.clone()),
                };
                if results.send((id, reply)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self { tx, rx }
    }
}
pub fn self_test(files: Vec<PathBuf>) -> Result<(), String> {
    let mut w = Worker::spawn()?;
    let op = if files.is_empty() {
        "self-test"
    } else {
        "load"
    };
    let r = w.call(&json!({"op":op,"keys":[],"params":Params::default(),"files":files}))?;
    if r.traces.is_empty() || r.traces.len() != files.len().max(1) {
        return Err("No spectra".into());
    }
    if files.is_empty() {
        let t = &r.traces[0];
        let peak = (1..t.nf)
            .max_by(|&i, &j| t.re[i].hypot(t.im[i]).total_cmp(&t.re[j].hypot(t.im[j])))
            .unwrap();
        if (peak as f64 * t.df - 2.).abs() > 0.01 {
            return Err("Unexpected FFT peak".into());
        }
    }
    let report = w.call(
        &json!({"op":"measure","phase":0,"regions":{"integral":[1.,3.]},
        "method":"signed","baseline":"none","tab":"fft_real"}),
    )?;
    if report.rows.len() != r.traces.len() || report.rows.iter().any(|r| !r["integral"].is_number())
    {
        return Err("Integration failed".into());
    }
    Ok(())
}
