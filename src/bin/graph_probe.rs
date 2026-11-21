//! 32-bit runtime probe: dump compiled FaceFX face-graph structures from a loaded actor.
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
    if p.is_null() {
        return Err(format!("missing export {name}"));
    }
    // SAFETY: the caller chooses T to match the exported function signature.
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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: graph_probe <FaceFXDLL.dll> <actor.fxe>");
        std::process::exit(2);
    }
    unsafe {
        let lib = LoadLibraryA(CString::new(args[1].as_str()).unwrap().as_ptr());
        if lib.is_null() {
            eprintln!("LoadLibrary failed");
            std::process::exit(1);
        }
        type Init = unsafe extern "C" fn() -> i32;
        type Load = unsafe extern "system" fn(*const i8, *mut *mut c_void) -> i32;
        type GetName = unsafe extern "system" fn(*mut c_void, i32) -> *const i8;
        // dump prologue bytes of candidate hook targets
        for rva in [0x15c90u32, 0x16460, 0x15e30] {
            let p = (lib as *const u8).add(rva as usize);
            let b = std::slice::from_raw_parts(p, 16);
            println!("prologue {rva:#x} @ {p:p}: {}", b.iter().map(|v| format!("{v:02X}")).collect::<Vec<_>>().join(" "));
        }
        let init: Init = resolve(lib, "FFXInitialize").unwrap();
        let load: Load = resolve(lib, "FFXActorLoadFromFile").unwrap();
        let get_name: GetName = resolve(lib, "FFXActorGetBoneName").unwrap();
        init();
        let path = CString::new(args[2].as_str()).unwrap();
        let mut actor: *mut c_void = std::ptr::null_mut();
        if load(path.as_ptr(), &mut actor) != 0 || actor.is_null() {
            eprintln!("actor load failed");
            std::process::exit(1);
        }
        let base = actor as *const u8;
        let graph = base.add(0x3C);
        println!("actor={actor:p} graph={graph:p}");

        // Dump the graph object header as u32 words.
        let hdr = std::slice::from_raw_parts(graph as *const u32, 16);
        println!("graph header (16 u32): {hdr:?}");

        let records = hdr[0] as *const u8;
        let count = hdr[2] as usize;
        println!("records={records:p} count={count}");
        if !records.is_null() && count > 0 && count < 10000 {
            let mut named = 0usize;
            for i in 0..count.min(1000) {
                let r = records.add(i * 0x48);
                let b = std::slice::from_raw_parts(r, 0x48);
                let id = u32::from_le_bytes(b[0..4].try_into().unwrap());
                // FxName at +4 is [ptr][count][cap]; count and cap are at +8/+12.
                let np = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize;
                let nc = u32::from_le_bytes(b[8..12].try_into().unwrap()) as usize;
                let mut name = String::new();
                if np > 0x10000 && np.is_multiple_of(4) && nc > 0 && nc <= 8 {
                    let arr = std::slice::from_raw_parts(np as *const u32, nc);
                    let parts: Vec<String> = arr
                        .iter()
                        .map(|v| {
                            if *v > 0x10000 && v.is_multiple_of(4) {
                                read_string(*v as *const i8, 48)
                            } else {
                                format!("{v:#x}")
                            }
                        })
                        .collect();
                    name = parts.join("|");
                }
                if !name.is_empty() || i < 3 {
                    if !name.is_empty() {
                        named += 1;
                    }
                    println!("  rec {i:3}: id={id:3} np={np:#x} nc={nc} name={name:?}");
                }
            }
            println!("  named records: {named}/{count}");
        }

        // FUN_1000C6C0 calls FUN_1000D8D0(piVar1 + 3, ...): a second array at
        // offset +0x0C of the graph object. Dump its header too.
        let second = graph.add(0x0C);
        let shdr = std::slice::from_raw_parts(second as *const u32, 16);
        println!("second array (graph+0xC, 16 u32): {shdr:?}");
        let srec = shdr[0] as *const u8;
        let scnt = shdr[2] as usize;
        println!("second records={srec:p} count={scnt}");
        if !srec.is_null() && scnt > 0 && scnt < 10000 {
            for i in 0..scnt.min(3) {
                let r = srec.add(i * 0x14);
                let b = std::slice::from_raw_parts(r, 0x14);
                let words: Vec<u32> = b
                    .chunks(4)
                    .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
                    .collect();
                println!("  srec {i} (0x14): {words:?}");
            }
        }

        for i in 0..5 {
            println!("  bone {i}: {}", read_string(get_name(actor, i), 64));
        }
    }
}
