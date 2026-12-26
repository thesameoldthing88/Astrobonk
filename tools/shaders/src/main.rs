//! shaders.exe DIR...: every pipeline in every DIR/list.txt (src/dump.rs writes them), translated the way
//! wgpu does it for DirectX 12 and handed to `D3DCompile`. It says what does not compile, what takes long,
//! and leaves the text of whatever failed beside it as `failed-N.hlsl`. The same text is asked about once.
use naga::back::hlsl;
use naga::ShaderStage;
use std::collections::{HashMap, HashSet};
use std::ffi::{c_void, CString};
use std::io::Write;
use std::time::Instant;

/// Bevy's, for reflection maps it makes itself. The game asks for none, so nobody ever runs them.
const NOT_OURS: [&str; 2] = ["downsampling_first_pipeline", "downsampling_second_pipeline"];

type Hr = i32;
type Compile = unsafe extern "system" fn(*const c_void, usize, *const u8, *const c_void, *mut c_void, *const u8, *const u8, u32, u32, *mut *mut Blob, *mut *mut Blob) -> Hr;
#[repr(C)]
struct Blob {
    vt: *const BlobVt,
}
#[repr(C)]
struct BlobVt {
    query_interface: *const c_void,
    add_ref: *const c_void,
    release: *const c_void,
    ptr: unsafe extern "system" fn(*mut Blob) -> *const u8,
    size: unsafe extern "system" fn(*mut Blob) -> usize,
}
extern "system" {
    fn LoadLibraryA(name: *const u8) -> *mut c_void;
    fn GetProcAddress(m: *mut c_void, name: *const u8) -> *mut c_void;
}

struct Parsed {
    module: naga::Module,
    info: naga::valid::ModuleInfo,
}

impl Parsed {
    fn read(path: &str) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let module = naga::front::wgsl::parse_str(&text).map_err(|e| e.emit_to_string(&text).chars().take(500).collect::<String>())?;
        let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&module).map_err(|e| format!("{e:?}"))?;
        Ok(Self { module, info })
    }

    /// What the entry point is called in this file (whoever wrote it down may have had to rename it).
    fn entry(&self, stage: ShaderStage, name: &str) -> Option<String> {
        let all = || self.module.entry_points.iter().filter(|e| e.stage == stage).map(|e| &e.name);
        all().find(|n| *n == name).or_else(|| all().find(|n| name == "*" || n.starts_with(name))).cloned()
    }
}

/// As `wgpu_hal::dx12` sets it, on a machine that has this compiler and no other.
fn options() -> hlsl::Options {
    let constants = |register| Some(hlsl::BindTarget { space: 0, register, binding_array_size: None, dynamic_storage_buffer_offsets_index: None, restrict_indexing: false });
    hlsl::Options {
        shader_model: hlsl::ShaderModel::V5_1,
        fake_missing_bindings: true,
        zero_initialize_workgroup_memory: true,
        restrict_indexing: true,
        force_loop_bounding: true,
        special_constants_binding: constants(90),
        push_constants_target: constants(91),
        ..Default::default()
    }
}

fn main() {
    let compile: Compile = unsafe {
        let lib = LoadLibraryA(c"d3dcompiler_47.dll".as_ptr().cast());
        assert!(!lib.is_null(), "no d3dcompiler_47.dll beside me");
        std::mem::transmute(GetProcAddress(lib, c"D3DCompile".as_ptr().cast()))
    };
    let options = options();
    let mut asked: HashSet<String> = HashSet::new();
    let (mut ok, mut bad, mut excused) = (0, 0, 0);
    let mut times: Vec<(f64, String)> = Vec::new();
    for dir in std::env::args().skip(1) {
        let list = std::fs::read_to_string(format!("{dir}/list.txt")).unwrap_or_else(|e| panic!("{dir}/list.txt: {e}"));
        let mut files: HashMap<String, Result<Parsed, String>> = HashMap::new();
        for line in list.lines() {
            let c: Vec<&str> = line.split('\t').collect();
            let [kind, label, first, first_entry, second, second_entry] = c[..] else { panic!("what is this? {line}") };
            for f in [first, second].into_iter().filter(|f| *f != "-") {
                files.entry(f.into()).or_insert_with(|| Parsed::read(&format!("{dir}/{f}")));
            }
            let mut jobs = vec![if kind == "render" { (ShaderStage::Vertex, first, first_entry) } else { (ShaderStage::Compute, first, first_entry) }];
            if second != "-" {
                jobs.push((ShaderStage::Fragment, second, second_entry));
            }
            for (stage, file, entry) in jobs {
                let name = format!("{label} {stage:?} {file}");
                let mut failed = |why: String, text: Option<&str>| {
                    if NOT_OURS.contains(&label) {
                        excused += 1;
                        return;
                    }
                    bad += 1;
                    println!("FAILED {name}: {why}");
                    if let Some(t) = text {
                        let _ = std::fs::write(format!("{dir}/failed-{bad}.hlsl"), format!("// {name}\n// {}\n{t}", why.replace('\n', "\n// ")));
                    }
                };
                let p = match &files[file] {
                    Ok(p) => p,
                    Err(e) => {
                        if asked.insert(format!("{dir}/{file}")) {
                            failed(format!("cannot be read: {e}"), None);
                        }
                        continue;
                    }
                };
                let Some(entry) = p.entry(stage, entry) else {
                    failed(format!("has no entry point {entry}"), None);
                    continue;
                };
                // (a vertex stage is translated with an eye on the fragment stage it is for)
                let fragment = (stage == ShaderStage::Vertex && second != "-").then(|| files[second].as_ref().ok()).flatten();
                let its_entry = fragment.and_then(|f| f.entry(ShaderStage::Fragment, second_entry));
                let fragment = fragment.zip(its_entry.as_ref()).and_then(|(f, e)| hlsl::FragmentEntryPoint::new(&f.module, e));
                let mut text = String::new();
                let which = hlsl::PipelineOptions { entry_point: Some((stage, entry.clone())) };
                // (what it cannot say in the other language it does not refuse: it falls over)
                let names = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    hlsl::Writer::new(&mut text, &options, &which).write(&p.module, &p.info, fragment.as_ref()).map(|r| r.entry_point_names)
                }));
                let Ok(names) = names else {
                    failed("cannot be translated: the translator fell over".into(), None);
                    continue;
                };
                let called = match names.map(|mut n| n.pop()) {
                    Ok(Some(Ok(n))) => n,
                    other => {
                        failed(format!("cannot be translated: {other:?}"), None);
                        continue;
                    }
                };
                if !asked.insert(text.clone()) {
                    continue;
                }
                let target = match stage {
                    ShaderStage::Vertex => c"vs_5_1",
                    ShaderStage::Fragment => c"ps_5_1",
                    _ => c"cs_5_1",
                };
                let called = CString::new(called).unwrap();
                let (mut code, mut said) = (std::ptr::null_mut::<Blob>(), std::ptr::null_mut::<Blob>());
                let begun = Instant::now();
                // (1 << 11: D3DCOMPILE_ENABLE_STRICTNESS, as wgpu asks for it)
                let hr = unsafe { compile(text.as_ptr().cast(), text.len(), std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), called.as_ptr().cast(), target.as_ptr().cast(), 1 << 11, 0, &mut code, &mut said) };
                let secs = begun.elapsed().as_secs_f64();
                times.push((secs, name.clone()));
                if hr >= 0 {
                    ok += 1;
                    println!("ok {secs:6.2} s  {name}");
                } else {
                    let words = if said.is_null() { String::new() } else { unsafe { String::from_utf8_lossy(std::slice::from_raw_parts(((*(*said).vt).ptr)(said), ((*(*said).vt).size)(said))).into_owned() } };
                    let errors: Vec<&str> = words.lines().filter(|l| l.contains("error")).take(4).collect();
                    failed(errors.join("\n"), Some(&text));
                }
                let _ = std::io::stdout().flush();
            }
        }
    }
    let all: f64 = times.iter().map(|t| t.0).sum();
    times.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("The slowest:");
    for (s, n) in times.iter().take(8) {
        println!("{s:7.2} s  {n}");
    }
    println!("SHADERS {}: {ok} compiled in {all:.0} s, {bad} refused ({excused} of Bevy's own that nobody runs)", if bad == 0 { "OK" } else { "FAIL" });
    std::process::exit((bad > 0) as i32);
}
