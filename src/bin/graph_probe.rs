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
    let p = GetProcAddress(lib, c.as_ptr());
    if p.is_null() { return Err(format!("missing export {name}")); }
    Ok(std::mem::transmute_copy(&p))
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
            let count = *(graph.add(4) as *const u32) as usize;
            println!("records={records:p} count={count}");
            if !records.is_null() {
                for i in 0..count.min(512) {
                    let rec = records.add(i * 0x48);
                    // In-memory 0x48 record: [0]=id (u32), [4]=FxName data pointer,
                    // [8]=count, [12]=capacity (FUN_10006150 layout).
                    let id = *(rec as *const u32);
                    let name_ptr = *(rec.add(4) as *const *const u32);
                    let name_count = *(rec.add(8) as *const u32) as usize;
                    let mut names = Vec::new();
                    if !name_ptr.is_null() && name_count <= 8 {
                        for k in 0..name_count {
                            names.push(format!("{:#010x}", *name_ptr.add(k)));
                        }
                    }
                    println!("  node {i:3}: id={id:3} np={name_ptr:p} nc={name_count} names={:?}", names);
                }
            }
        }
        // sanity: bone names via exported API
        for i in 0..5 {
            println!("  bone {i}: {}", read_string(get_name(actor, i), 64));
        }
    }
}
