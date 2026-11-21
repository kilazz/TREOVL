//! Runtime FxName-interception probe (32-bit, in-process detour).
//!
//! Loads FaceFXDLL, installs a detour on FUN_10015C90 (FxName-from-string),
//! then loads an actor FXE. Every FxName string interned during the load is
//! printed in order, together with the djb2 bucket computed by the DLL's own
//! FUN_10016460. This is ground truth for whether `type` is tied to the
//! interning order or hash table.
//!
//! Build: cargo build --release --bin fx_hook --target i686-pc-windows-msvc
//! Usage: fx_hook <FaceFXDLL.dll> <actor.fxe>
use std::ffi::{CString, c_void};
use std::sync::atomic::{AtomicUsize, Ordering};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryA(name: *const i8) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const i8) -> *mut c_void;
    fn VirtualAlloc(addr: *mut c_void, size: usize, ty: u32, protect: u32) -> *mut c_void;
    fn VirtualProtect(addr: *mut c_void, size: usize, protect: u32, old: *mut u32) -> i32;
}

const MEM_COMMIT: u32 = 0x1000;
const MEM_RESERVE: u32 = 0x2000;
const PAGE_EXECUTE_READWRITE: u32 = 0x40;
const PAGE_READWRITE: u32 = 0x04;

static LOG_COUNT: AtomicUsize = AtomicUsize::new(0);

unsafe fn resolve<T: Copy>(lib: *mut c_void, name: &str) -> Result<T, String> {
    let c = CString::new(name).unwrap();
    // SAFETY: lib is a live module handle.
    let p = unsafe { GetProcAddress(lib, c.as_ptr()) };
    if p.is_null() {
        return Err(format!("missing export {name}"));
    }
    // SAFETY: caller picks T to match the export's signature.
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

/// Called by the detour with the FxName string pointer (cdecl second argument).
extern "C" fn fx_hook_log(s: *const i8) {
    let n = LOG_COUNT.fetch_add(1, Ordering::SeqCst);
    if n < 1000 {
        let text = read_string(s, 128);
        let mut h = 0x1505u32; // djb2 seed used by FUN_10016460
        for &b in text.as_bytes() {
            h = h.wrapping_mul(0x21).wrapping_add(b as u32);
        }
        println!("  intern #{n:<4} bucket={:<4} str={text:?}", h & 0xfff);
    }
}

/// Writes a 32-bit little-endian value into a byte buffer.
fn put_u32(buf: &mut [u8], at: usize, v: u32) {
    buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// Installs a 5-byte relative-JMP detour on `target`, keeping `orig_len` bytes
/// (an integral number of instructions) in a trampoline. Returns the trampoline
/// address so the caller can keep it alive.
unsafe fn install_detour(target: *mut u8, orig_len: usize, detour: *const u8) -> *mut u8 {
    // Allocate one executable page for the trampoline and one for the detour stub.
    // SAFETY: kernel32 VirtualAlloc with valid args.
    let tramp = unsafe {
        VirtualAlloc(
            std::ptr::null_mut(),
            0x1000,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_EXECUTE_READWRITE,
        )
    } as *mut u8;
    assert!(!tramp.is_null(), "VirtualAlloc failed for trampoline");

    // trampoline = original bytes + E9 rel32 back to target+orig_len
    unsafe {
        std::ptr::copy_nonoverlapping(target, tramp, orig_len);
    }
    let mut jmp_back = [0u8; 5];
    jmp_back[0] = 0xE9;
    let back_to = (target as usize + orig_len) as i64 - (tramp as usize + orig_len + 5) as i64;
    put_u32(&mut jmp_back, 1, back_to as i32 as u32);
    unsafe {
        std::ptr::copy_nonoverlapping(jmp_back.as_ptr(), tramp.add(orig_len), 5);
    }

    // Patch target: E9 rel32 to detour, then NOPs up to orig_len.
    let mut old_prot = 0u32;
    // SAFETY: target is a writable code address in our process.
    unsafe {
        VirtualProtect(
            target as *mut c_void,
            orig_len,
            PAGE_READWRITE,
            &mut old_prot,
        );
    }
    let mut patch = vec![0x90u8; orig_len];
    patch[0] = 0xE9;
    let to_detour = detour as i64 - (target as usize + 5) as i64;
    put_u32(&mut patch, 1, to_detour as i32 as u32);
    unsafe {
        std::ptr::copy_nonoverlapping(patch.as_ptr(), target, orig_len);
        // Restore executable protection; otherwise returning to target+orig_len
        // lands on a non-executable page.
        VirtualProtect(
            target as *mut c_void,
            orig_len,
            PAGE_EXECUTE_READWRITE,
            &mut old_prot,
        );
    }
    tramp
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: fx_hook <FaceFXDLL.dll> <actor.fxe>");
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
        let init: Init = resolve(lib, "FFXInitialize").unwrap();
        let load: Load = resolve(lib, "FFXActorLoadFromFile").unwrap();

        // Build the detour stub in executable memory. It saves all registers,
        // passes the second stack argument (the FxName string) to fx_hook_log,
        // then jumps to the trampoline that runs the original instructions.
        let stub = VirtualAlloc(
            std::ptr::null_mut(),
            0x1000,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_EXECUTE_READWRITE,
        ) as *mut u8;
        assert!(!stub.is_null(), "VirtualAlloc failed for stub");
        let log_addr = fx_hook_log as *const () as u32;
        #[rustfmt::skip]
        let code: [u8; 24] = [
            0x60,                               // pushad
            0x9C,                               // pushfd
            0x8B, 0x44, 0x24, 0x2C,             // mov eax, [esp+0x2C] (arg2 = string)
            0x50,                               // push eax
            0xB8,                               // mov eax, imm32
            log_addr as u8, (log_addr >> 8) as u8, (log_addr >> 16) as u8, (log_addr >> 24) as u8,
            0xFF, 0xD0,                         // call eax
            0x83, 0xC4, 0x04,                   // add esp, 4
            0x9D,                               // popfd
            0x61,                               // popad
            0xE9, 0, 0, 0, 0,                   // jmp rel32 -> trampoline (patched below)
        ];
        std::ptr::copy_nonoverlapping(code.as_ptr(), stub, code.len());

        // FUN_10015C90 prologue: 6A FF / 68 imm32 = 7 complete bytes.
        let target = (lib as *mut u8).add(0x15C90);
        let tramp = install_detour(target, 7, stub);
        // Patch the stub's final jmp to land on the trampoline.
        let stub_jmp_at = 19usize; // offset of E9 in `code`
        let rel = tramp as i64 - (stub as usize + stub_jmp_at + 5) as i64;
        let rel_bytes = (rel as i32).to_le_bytes();
        std::ptr::copy_nonoverlapping(rel_bytes.as_ptr(), stub.add(stub_jmp_at + 1), 4);
        println!("hook installed: target={target:p} tramp={tramp:p} stub={stub:p}");

        init();
        let path = CString::new(args[2].as_str()).unwrap();
        let mut actor: *mut c_void = std::ptr::null_mut();
        if load(path.as_ptr(), &mut actor) != 0 || actor.is_null() {
            eprintln!("actor load failed");
            std::process::exit(1);
        }
        println!(
            "actor={actor:p} interns={}",
            LOG_COUNT.load(Ordering::SeqCst)
        );
    }
}
