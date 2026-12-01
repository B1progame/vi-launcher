use std::{
    fs::{self, File},
    hint::black_box,
    io::{Read, Write},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::Command,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use crate::cfg::data_dir;

#[derive(Clone, Default)]
pub struct Gpu {
    pub name: String,
    pub vram_mb: u64,
    pub driver: String,
}

#[derive(Clone, Default)]
pub struct SysReport {
    pub os: String,
    pub cpu: String,
    pub cores_physical: usize,
    pub cores_logical: usize,
    pub ram_gb: f64,
    pub gpus: Vec<Gpu>,
}

#[derive(Clone, Default)]
pub struct BenchResult {
    pub single: f64, // Mops/s
    pub multi: f64,
    pub mem: f64,    // GB/s
    pub disk_w: f64, // MB/s
    pub disk_r: f64,
    pub threads: usize,
}

pub fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd)
        .args(args)
        .creation_flags(0x0800_0000)
        .output()
        .ok()?;
    if !o.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&o.stdout).to_string())
}

pub fn collect() -> SysReport {
    let mut sys = sysinfo::System::new().expect("sysinfo");
    sys.refresh_cpu_all();
    sys.refresh_memory();
    let cpu = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .unwrap_or_else(|| "Unknown CPU".into());

    let mut gpus = Vec::new();
    if let Some(out) = run(
        "nvidia-smi",
        &["--query-gpu=name,memory.total,driver_version", "--format=csv,noheader,nounits"],
    ) {
        for line in out.lines() {
            let p: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
            if p.len() >= 3 {
                gpus.push(Gpu {
                    name: p[0].to_string(),
                    vram_mb: p[1].parse().unwrap_or(0),
                    driver: p[2].to_string(),
                });
            }
        }
    }
    if gpus.is_empty() {
        if let Some(out) = run(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "Get-CimInstance Win32_VideoController | ForEach-Object { $_.Name + '|' + $_.DriverVersion + '|' + $_.AdapterRAM }",
            ],
        ) {
            for line in out.lines() {
                let p: Vec<&str> = line.trim().split('|').collect();
                if p.len() >= 3 && !p[0].is_empty() {
                    gpus.push(Gpu {
                        name: p[0].to_string(),
                        driver: p[1].to_string(),
                        vram_mb: p[2].parse::<u64>().unwrap_or(0) / (1024 * 1024),
                    });
                }
            }
        }
    }

    SysReport {
        os: format!(
            "{} (build {})",
            sysinfo::System::long_os_version().unwrap_or_else(|_| "Windows".into()),
            sysinfo::System::kernel_version().unwrap_or_default()
        ),
        cpu,
        cores_physical: sysinfo::System::physical_core_count().unwrap_or(0),
        cores_logical: sys.cpus().len(),
        ram_gb: sys.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0),
        gpus,
    }
}

/// "RTX 5070" -> Some(50). RTX A-series / PRO cards return None.
pub fn rtx_series(name: &str) -> Option<u32> {
    let i = name.find("RTX")?;
    let digits: String = name[i + 3..]
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.len() == 4 {
        digits.parse::<u32>().ok().map(|n| n / 100)
    } else {
        None
    }
}

pub fn frame_gen_note(gpu: Option<&Gpu>) -> String {
    match gpu.and_then(|g| rtx_series(&g.name)) {
        Some(s) if s >= 50 => "DLSS + DLSS Frame Generation (up to 6x on RTX 50)".into(),
        Some(s) if s >= 40 => "DLSS + DLSS Frame Generation (2x on RTX 40)".into(),
        Some(s) if s >= 20 => "DLSS upscaling; Frame Generation via AMD FSR 3 (2x max)".into(),
        _ => "No DLSS. Frame Generation unavailable on this GPU".into(),
    }
}

fn cpu_work(iters: u64) -> u64 {
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut f = 1.0f64;
    for _ in 0..iters {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        f = (f + (x as f64) * 1e-19).sin().abs() + 1.0;
    }
    black_box(x ^ f.to_bits())
}

pub fn run_benchmark(mut progress: impl FnMut(f32, &str)) -> BenchResult {
    let iters: u64 = 25_000_000;
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);

    progress(0.05, "CPU single-thread");
    let t = Instant::now();
    black_box(cpu_work(iters));
    let single = iters as f64 / t.elapsed().as_secs_f64() / 1e6;

    progress(0.25, "CPU multi-thread");
    let t = Instant::now();
    let hs: Vec<_> = (0..threads).map(|_| std::thread::spawn(move || cpu_work(iters))).collect();
    for h in hs {
        black_box(h.join().ok());
    }
    let multi = (iters * threads as u64) as f64 / t.elapsed().as_secs_f64() / 1e6;

    progress(0.5, "Memory bandwidth");
    let n = 128 * 1024 * 1024;
    let src = vec![1u8; n];
    let mut dst = vec![0u8; n];
    let t = Instant::now();
    for i in 0..6 {
        dst.copy_from_slice(&src);
        dst[i] = black_box(dst[i]);
    }
    let mem = (6 * n) as f64 / t.elapsed().as_secs_f64() / 1e9;
    drop((src, dst));

    progress(0.7, "Disk write");
    let path = data_dir().join("bench.tmp");
    let _ = fs::create_dir_all(data_dir());
    let chunk = vec![0xA5u8; 4 * 1024 * 1024];
    let total_mb = 256usize;
    let t = Instant::now();
    if let Ok(mut f) = File::create(&path) {
        for _ in 0..(total_mb / 4) {
            let _ = f.write_all(&chunk);
        }
        let _ = f.sync_all();
    }
    let disk_w = total_mb as f64 / t.elapsed().as_secs_f64();

    progress(0.88, "Disk read");
    let t = Instant::now();
    if let Ok(mut f) = File::open(&path) {
        let mut buf = vec![0u8; 4 * 1024 * 1024];
        while f.read(&mut buf).map(|n| n > 0).unwrap_or(false) {}
    }
    let disk_r = total_mb as f64 / t.elapsed().as_secs_f64();
    let _ = fs::remove_file(&path);

    progress(1.0, "Done");
    BenchResult { single, multi, mem, disk_w, disk_r, threads }
}

fn newest_files(dir: PathBuf, count: usize) -> Vec<PathBuf> {
    let mut v: Vec<(SystemTime, PathBuf)> = fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().is_file())
                .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().take(count).map(|(_, p)| p).collect()
}

/// Zips the report plus the logs the VIctory forks ask for in bug reports.
pub fn export_diagnostics(report: &str) -> Result<PathBuf, String> {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let dir = data_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let out = dir.join(format!("diagnostics-{secs}.zip"));
    let f = File::create(&out).map_err(|e| e.to_string())?;
    let mut z = zip::ZipWriter::new(f);
    let opt = zip::write::SimpleFileOptions::default();

    z.start_file("report.txt", opt).map_err(|e| e.to_string())?;
    z.write_all(report.as_bytes()).map_err(|e| e.to_string())?;

    let local = dirs::data_local_dir().unwrap_or_default();
    let mut files = newest_files(local.join("victory").join("logs"), 2);
    let crash = local.join("VIctory").join("data").join("7952987A").join("crashes.log");
    if crash.is_file() {
        files.push(crash);
    }
    for p in files {
        if let (Some(name), Ok(bytes)) = (p.file_name().and_then(|n| n.to_str()), fs::read(&p)) {
            z.start_file(format!("logs/{name}"), opt).map_err(|e| e.to_string())?;
            z.write_all(&bytes).map_err(|e| e.to_string())?;
        }
    }
    z.finish().map_err(|e| e.to_string())?;
    Ok(out)
}
