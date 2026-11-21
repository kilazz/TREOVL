//! Runtime probe: dump the computed frame-state curve array for a played clip.
//! Ground truth for validating a static FaceFX graph interpreter.
//!
//! Build: cargo build --release --bin curve_dump --target i686-pc-windows-msvc
//! Usage: curve_dump <FaceFXDLL.dll> <actor.fxe> <set.fxe> <clip_name>
use std::ffi::{CString, c_void};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryA(name: *const i8) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const i8) -> *mut c_void;
}

unsafe fn resolve<T: Copy>(lib: *mut c_void, name: &str) -> Result<T, String> {
    let c = CString::new(name).unwrap();
    // SAFETY: lib is a live module handle.
    let p = unsafe { GetProcAddress(lib, c.as_ptr()) };
    if p.is_null() {
        return Err(format!("missing export {name}"));
    }
    // SAFETY: caller picks T to match the export signature.
    Ok(unsafe { std::mem::transmute_copy(&p) })
}

fn read_string(p: *const i8, max: usize) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut out = Vec::new();
    unsafe {
        for i in 0..max {
            let b = *p.add(i);
            if b == 0 {
                break;
            }
            out.push(b as u8);
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

type FnInit = unsafe extern "C" fn() -> i32;
type FnLoad = unsafe extern "system" fn(*const i8, *mut *mut c_void) -> i32;
type FnMount = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
type FnCreate = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
type FnPlay = unsafe extern "system" fn(*mut c_void, *mut c_void, *const i8) -> i32;
type FnBegin = unsafe extern "system" fn(*mut c_void) -> i32;
type FnEnd = unsafe extern "system" fn(*mut c_void) -> i32;
type FnTick = unsafe extern "system" fn(*mut c_void, f32, f32) -> i32;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 5 {
        eprintln!("usage: curve_dump <dll> <actor.fxe> <set.fxe> <clip_name>");
        std::process::exit(2);
    }
    unsafe {
        let lib = LoadLibraryA(CString::new(a[1].as_str()).unwrap().as_ptr());
        if lib.is_null() {
            eprintln!("loadlib failed");
            std::process::exit(1);
        }
        let init: FnInit = resolve(lib, "FFXInitialize").unwrap();
        let load: FnLoad = resolve(lib, "FFXActorLoadFromFile").unwrap();
        let setload: FnLoad = resolve(lib, "FFXAnimationSetLoadFromFile").unwrap();
        let mount: FnMount = resolve(lib, "FFXActorMount").unwrap();
        let create: FnCreate = resolve(lib, "FFXActorCreateInstance").unwrap();
        let play: FnPlay = resolve(lib, "FFXActorInstancePlayAnimation").unwrap();
        let begin: FnBegin = resolve(lib, "FFXActorInstanceBeginFrame").unwrap();
        let end: FnEnd = resolve(lib, "FFXActorInstanceEndFrame").unwrap();
        let tick: FnTick = resolve(lib, "FFXActorInstanceTick").unwrap();

        init();
        let ap = CString::new(a[2].as_str()).unwrap();
        let sp = CString::new(a[3].as_str()).unwrap();
        let mut actor: *mut c_void = std::ptr::null_mut();
        let mut set: *mut c_void = std::ptr::null_mut();
        if load(ap.as_ptr(), &mut actor) != 0 || setload(sp.as_ptr(), &mut set) != 0 {
            eprintln!("load failed");
            std::process::exit(1);
        }
        mount(actor, set);
        let mut inst: *mut c_void = std::ptr::null_mut();
        create(actor, &mut inst);
        let clip = CString::new(a[4].as_str()).unwrap();
        println!("play clip {} -> {}", a[4], play(inst, set, clip.as_ptr()));
        begin(inst);
        tick(inst, 0.0, 1.0 / 30.0);
        end(inst);

        // frame_curves = *(instance+8)+0x3c; value for type T at +0x20 + T*0x48
        let inner = *((inst as *const u8).add(8) as *const *const u8);
        let curves = *(inner.add(0x3c) as *const *const u8);
        println!("instance={inst:p} inner={inner:p} curves={curves:p}");
        if !curves.is_null() {
            for t in 0..160u32 {
                let v = *(curves.add(0x20 + t as usize * 0x48) as *const f32);
                if v.abs() > 1e-5 {
                    println!("CURVE\t{t}\t{v:.7}");
                }
            }
            // Dump the in-memory 0x48 node array (graph is at actor+0x3c).
            let graph = (actor as *const u8).add(0x3c) as *const *const u8;
            let nodes = *graph;
            let hdr: Vec<u32> = (0..4).map(|k| *(graph as *const u32).add(k)).collect();
            println!(
                "GRAPH HDR {:?}",
                hdr.iter().map(|w| format!("{w:#x}")).collect::<Vec<_>>()
            );
            let count = *graph.add(2) as usize;
            println!("NODES ptr={nodes:p} count={count}");
            if !nodes.is_null() {
                for i in 0..count.min(200) {
                    let nb = nodes.add(i * 0x48);
                    let val = *(nb.add(0x20) as *const f32);
                    let la = *(nb.add(0x30) as *const *const u8);
                    let lc = *(nb.add(0x38) as *const u32) as usize;
                    if !la.is_null() && lc > 0 && lc <= 16 {
                        for k in 0..lc {
                            let lw = std::slice::from_raw_parts(la.add(k * 0x14) as *const u32, 5);
                            let pp = lw[2] as usize;
                            let mut params = Vec::new();
                            if pp > 0x10000 && lw[3] <= 8 {
                                for q in 0..lw[3] as usize {
                                    params.push(*(pp as *const f32).add(q));
                                }
                            }
                            println!(
                                "EVLINK\t{i}\t{k}\tsrc={} type={} pcount={} params={:?} val={val:.6}",
                                lw[0], lw[1], lw[3], params
                            );
                        }
                    }
                }
            }
        }
        let _ = read_string(std::ptr::null(), 1);
    }
}
