//! 32-bit runtime probe: dump compiled FaceFX face-graph node records from a loaded actor.
//! Build: cargo build --release --bin graph_probe --target i686-pc-windows-msvc
//! Usage: graph_probe <FaceFXDLL.dll> <actor.fxe>
use std::ffi::CString;
use std::ffi::c_void;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryA(name: *const i8) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const i8) -> *mut c_void;
}

unsafe fn resolve<T: Copy>(lib: *mut c_void, name: &str) -> Result<T, String> {
    let c = CString::new(name).unwrap();
    // SAFETY: `lib` is a live module handle returned by LoadLibraryA.
    let p = unsafe { GetProcAddress(lib, c.as_ptr()) };
    if p.is_null() { return Err(format!("missing export {name}")); }
    // SAFETY: the caller chooses T to match the exported function signature.
    Ok(unsafe { std::mem::transmute_copy(&p) })
}

fn read_string(p: *const i8, max: usize) -> String {
    if p.is_null() { return String::new(); }
    let mut out = Vec::new();
    unsafe {
        for i in 0..max {
            let b = *p.add(i);
            if b == 0 { break; }
            out.push(b as u8);
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: graph_probe <FaceFXDLL.dll> <actor.fxe>");
        std::process::exit(2);
    }
    unsafe {
        let lib = LoadLibraryA(CString::new(args[1].as_str()).unwrap().as_ptr());
        if lib.is_null() { eprintln!("LoadLibrary failed"); std::process::exit(1); }
        type Init = unsafe extern "C" fn() -> i32;
        type Load = unsafe extern "system" fn(*const i8, *mut *mut c_void) -> i32;
        type GetName = unsafe extern "system" fn(*mut c_void, i32) -> *const i8;
        let init: Init = resolve(lib, "FFXInitialize").unwrap();
        let load: Load = resolve(lib, "FFXActorLoadFromFile").unwrap();
        let get_name: GetName = resolve(lib, "FFXActorGetBoneName").unwrap();
        init();
        let path = CString::new(args[2].as_str()).unwrap();
        let mut actor: *mut c_void = std::ptr::null_mut();
        if load(path.as_ptr(), &mut actor) != 0 || actor.is_null() {
            eprintln!("actor load failed"); std::process::exit(1);
        }
        let base = actor as *const u8;
        // FUN_10002F90 passes (this+0x3C) as the compiled-graph object address
        // (FUN_1000C6C0 -> FUN_1000D740 reads its [0]=records,[1]=count,[2]=capacity).
        let graph = base.add(0x3C);
        println!("actor={actor:p} graph={graph:p}");
        if !graph.is_null() {
            let records = *(graph as *const *const u8);
            // FUN_1000D740 reads param_1[2] (offset +8) as the record count.
            let count = *(graph.add(8) as *const u32) as usize;
            println!("records={records:p} count={count}");
            if !records.is_null() {
                for i in 0..count.min(512) {
                    let rec = records.add(i * 0x48);
                    // In-memory 0x48 record: [0]=id, [4]=pointer to FxName struct
                    // (ptr, count, cap), then f32s and nested arrays.
                    let id = *(rec as *const u32);
                    let fxname = *(rec.add(4) as *const *const u32);
                    let mut name = String::new();
                    let mut raw = Vec::new();
                    if !fxname.is_null() {
                        raw.push(*fxname);
                        raw.push(*fxname.add(1));
                        raw.push(*fxname.add(2));
                        let sp = *fxname as *const i8;
                        if !sp.is_null() && (*fxname as usize) > 0x10000 {
                            name = read_string(sp, 64);
                        }
                    }
                    println!("  node {i:3}: id={id:3} fxname={fxname:p} raw={:?} name={:?}", raw, name);
                }
            }
        }
        // Scan the actor object for FxName-shaped triples (ptr, count, capacity)
        // with a plausible count; the compiled-graph nodes use this layout.
        let scan_len = 0x6100usize;
        let scan = std::slice::from_raw_parts(base, scan_len);
        println!("--- FxName-shaped triples in actor object ---");
        for off in (0..scan_len - 12).step_by(4) {
            let ptr = u32::from_le_bytes(scan[off..off+4].try_into().unwrap()) as usize;
            let cnt = u32::from_le_bytes(scan[off+4..off+8].try_into().unwrap()) as usize;
            let cap = u32::from_le_bytes(scan[off+8..off+12].try_into().unwrap()) as usize;
            if cnt == 0 || cnt > 256 || cap < cnt || cap > 512 { continue; }
            if ptr < 0x10000 || !ptr.is_multiple_of(4) { continue; }
            // validate that the pointed array is readable and values look like hashes
            let vals = std::slice::from_raw_parts(ptr as *const u32, cnt);
            let all_hashlike = vals.iter().all(|v| *v > 0x100);
            if all_hashlike {
                let strings: Vec<String> = vals.iter().map(|v| {
                    let s = read_string(*v as *const i8, 64);
                    if s.is_empty() { format!("{v:#x}") } else { s }
                }).collect();
                let prev = u32::from_le_bytes(scan[off-4..off].try_into().unwrap());
                let prev2 = u32::from_le_bytes(scan[off-8..off-4].try_into().unwrap());
                println!("  actor+{off:#05x}: prev={prev} prev2={prev2} ptr={ptr:#x} cnt={cnt} vals={:?}", strings);
            }
        }
        // sanity: bone names via exported API
        for i in 0..5 {
            println!("  bone {i}: {}", read_string(get_name(actor, i), 64));
        }
    }
}
