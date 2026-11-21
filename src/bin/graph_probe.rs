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
            println!(
                "prologue {rva:#x} @ {p:p}: {}",
                b.iter()
                    .map(|v| format!("{v:02X}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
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
                // FxName at +4 is a pointer to an FxRefString object whose
                // layout is [vtable][refcount][inline string at +8].
                let np = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize;
                let mut name = String::new();
                if np > 0x10000 && np.is_multiple_of(4) {
                    let obj = std::slice::from_raw_parts(np as *const u32, 6);
                    if i < 3 {
                        print!("  rec {i} FxName obj={np:#x} words:");
                        for w in obj {
                            print!(" {w:#x}");
                        }
                        println!();
                        let bytes = std::slice::from_raw_parts(np as *const u8, 48);
                        print!("    bytes: ");
                        for c in bytes {
                            print!(
                                "{}",
                                if *c >= 0x20 && *c <= 0x7e {
                                    *c as char
                                } else {
                                    '.'
                                }
                            );
                        }
                        println!();
                    }
                    // FxName list node = [FxRefString*][prev][next].
                    // FxRefString = [vtable][refcount][data ptr][capacity][length].
                    let fxref = obj[0] as usize;
                    if fxref > 0x10000 && fxref.is_multiple_of(4) {
                        let rw = std::slice::from_raw_parts(fxref as *const u32, 5);
                        let dp = rw[2] as usize; // data pointer
                        let len = rw[4] as usize; // string length
                        if dp > 0x10000 && len <= 256 {
                            let b = std::slice::from_raw_parts(dp as *const u8, len);
                            name = String::from_utf8_lossy(b).into_owned();
                        }
                    }
                }
                if !name.is_empty() {
                    named += 1;
                }
                if !name.is_empty() || i < 3 {
                    // Dump all small-int words in the record (offset:value) for
                    // correlation with `type` and the name-table index.
                    let mut smalls = Vec::new();
                    for k in (0..0x48).step_by(4) {
                        let w = u32::from_le_bytes(b[k..k + 4].try_into().unwrap());
                        if w < 500 {
                            smalls.push(format!("+{k:X}={w}"));
                        }
                    }
                    // Evaluator node fields (in-memory 0x48 record):
                    let f08 = f32::from_le_bytes(b[0x08..0x0c].try_into().unwrap());
                    let f10 = f32::from_le_bytes(b[0x10..0x14].try_into().unwrap());
                    let f20 = f32::from_le_bytes(b[0x20..0x24].try_into().unwrap());
                    let op = u32::from_le_bytes(b[0x24..0x28].try_into().unwrap());
                    let ctype = u32::from_le_bytes(b[0x28..0x2c].try_into().unwrap());
                    println!(
                        "EVNODE\t{i}\tid={id}\tmax={f08:.4}\tmin={f10:.4}\tval={f20:.6}\top={op}\tctype={ctype}\tname={name}"
                    );
                    // Raw dump of the link array (+0x30 ptr, +0x34 count): each
                    // link object is 0x24 bytes. No pointer chasing here —
                    // analyse the raw words offline.
                    let words: Vec<u32> = (0..0x48)
                        .step_by(4)
                        .map(|k| u32::from_le_bytes(b[k..k + 4].try_into().unwrap()))
                        .collect();
                    let la = words[0x30 / 4] as usize;
                    let lc = words[0x34 / 4] as usize;
                    if la > 0x10000 && la.is_multiple_of(4) && lc > 0 && lc <= 16 {
                        for k in 0..lc {
                            // Evaluator link is 0x14 bytes: [src][linkfn type][params*][count][aux]
                            let lw = std::slice::from_raw_parts((la + k * 0x14) as *const u32, 5);
                            let mut params = Vec::new();
                            let pp = lw[2] as usize;
                            if pp > 0x10000 && pp.is_multiple_of(4) && lw[3] <= 8 {
                                for q in 0..lw[3] as usize {
                                    params.push(*(pp as *const f32).add(q));
                                }
                            }
                            println!(
                                "EVLINK\t{i}\t{k}\tsrc={} type={} pcount={} params={:?}",
                                lw[0], lw[1], lw[3], params
                            );
                        }
                    }
                    if !name.is_empty() {
                        println!("NAMEMAP\t{i}\t{name}");
                    }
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

        // Search for a table indexed by `type` that stores pointers to the
        // 0x48 node records (records + u0*0x48). Known: type 99->u0 100,
        // 95->99, 94->95, 79->28, 31->43, 15->111.
        if !records.is_null() {
            let known: &[(usize, usize)] =
                &[(99, 100), (95, 99), (94, 95), (79, 28), (31, 43), (15, 111)];
            println!("--- type->node pointer table scan ---");
            // Scan the actor object and the graph object region (0x6100 + records span).
            let scan_base = base;
            let scan_len = 0x6100usize;
            let scan = std::slice::from_raw_parts(scan_base, scan_len);
            for off in (0..scan_len - 4).step_by(4) {
                let mut ok = 0;
                for (t, u0) in known {
                    let cell = off + t * 4;
                    if cell + 4 > scan_len {
                        continue;
                    }
                    let v = u32::from_le_bytes(scan[cell..cell + 4].try_into().unwrap()) as usize;
                    let expect = records as usize + u0 * 0x48;
                    if v == expect {
                        ok += 1;
                    }
                }
                if ok >= 3 {
                    println!("  candidate table base actor+{off:#x} matches {ok}/6");
                }
            }
        }
        // FUN_1000D8D0 builds a 2048-entry type-indexed table in the compiled
        // graph object: words [type*3+4] = FxName ptr, [type*3+6] = count.
        // The 24-byte record's `type` indexes this table.
        println!("--- compiled-graph type table (FUN_1000D8D0 layout) ---");
        let tbase = graph.add(0x0C) as *const u32; // FUN_1000D8D0 gets piVar1+3
        // first find which type indices are non-empty
        {
            let mut populated = Vec::new();
            for t in 0..2048usize {
                let np = *tbase.add(t * 3 + 4) as usize;
                let cnt = *tbase.add(t * 3 + 6) as usize;
                if np > 0x10000 && cnt > 0 && cnt <= 16 {
                    populated.push((t, cnt));
                }
            }
            println!("  populated type-table slots: {populated:?}");
        }
        for &t in &[99u32, 95, 94, 79, 31, 15, 100, 43, 28, 123] {
            let base = tbase;
            let np = *base.add(t as usize * 3 + 4) as usize;
            let cnt = *base.add(t as usize * 3 + 6) as usize;
            if t == 99 {
                let gh: Vec<u32> = (0..16).map(|k| *base.add(k)).collect();
                println!(
                    "  graph header words: {:?}",
                    gh.iter().map(|w| format!("{w:#x}")).collect::<Vec<_>>()
                );
            }
            if np > 0x10000 && np.is_multiple_of(4) && cnt <= 16 && cnt > 0 {
                let cells = std::slice::from_raw_parts(np as *const u32, cnt);
                println!(
                    "  type {t:3}: namptr={np:#x} cnt={cnt} cells={:?}",
                    cells.iter().map(|c| format!("{c:#x}")).collect::<Vec<_>>()
                );
                // each cell may be an FxRefString* directly: [vtable][refcnt][data*][cap][len]
                for &cellu in cells {
                    let cell = cellu as usize;
                    if cell > 0x10000 && cell.is_multiple_of(4) {
                        // Inline ASCII string (FxRefString's buffer).
                        let sb = std::slice::from_raw_parts(cell as *const u8, 128);
                        let end = sb.iter().position(|c| *c == 0).unwrap_or(64);
                        let s = String::from_utf8_lossy(&sb[..end]).into_owned();
                        println!("    type {t:3} -> {s:?}");
                    }
                }
            } else {
                println!("  type {t:3}: namptr={np:#x} cnt={cnt}");
            }
        }
        // FFXActorInstanceRetrieveBoneTransform: bone record at
        // *(param_1+8)+0x10, stride 0x58. At +0x4c of each bone record is a
        // pointer to an array whose first u32 is the `type` used to index the
        // frame-state curves array (curves[0x20 + type*0x48]).
        let hdr: Vec<u32> = (0..16).map(|k| *(actor as *const u32).add(k)).collect();
        println!("actor words[0..16]: {:?}", hdr.iter().map(|w| format!("{w:#x}")).collect::<Vec<_>>());
        {
            let master = *(base.add(0x10) as *const *const u8);
            println!("master bone list = {master:p}");
            if !master.is_null() {
                for i in 0..40usize {
                    let br = master.add(i * 0x58);
                    let lp = *(br.add(0x4c) as *const *const u32);
                    // bone name via exported API
                    let bname = read_string(get_name(actor, i as i32), 64);
                    let mut types = Vec::new();
                    if !lp.is_null() && (lp as usize) > 0x10000 && (lp as usize).is_multiple_of(4) {
                        let cnt = *(br.add(0x50) as *const u32) as usize;
                        if cnt <= 16 {
                            for k in 0..cnt {
                                types.push(*lp.add(k));
                            }
                        }
                    }
                    if !types.is_empty() && i < 40 {
                        // The link array entries are FxFaceGraphNodeLink objects
                        // (0x24 bytes). Their sub-records hold FxName pointers that
                        // name the source node / curve. Dump each entry's words and
                        // try to decode an FxName at +8.
                        let t = types[0] as usize;
                        let arr = std::slice::from_raw_parts(lp, 8);
                        // arr[2] points to an FxName list-node -> FxRefString -> string
                        let mut cname = String::new();
                        let np = arr[2] as usize;
                        if np > 0x10000 && np.is_multiple_of(4) {
                            let nn = std::slice::from_raw_parts(np as *const u32, 3);
                            let fr = nn[0] as usize;
                            if fr > 0x10000 && fr.is_multiple_of(4) {
                                let frw = std::slice::from_raw_parts(fr as *const u32, 5);
                                let dp = frw[2] as usize; let len = frw[4] as usize;
                                if dp > 0x10000 && dp.is_multiple_of(4) && len <= 128 {
                                    let bytes = std::slice::from_raw_parts(dp as *const u8, len);
                                    if bytes.iter().all(|c| *c >= 0x20 && *c <= 0x7e) {
                                        cname = String::from_utf8_lossy(bytes).into_owned();
                                    }
                                }
                            }
                        }
                        println!("BONETYPE\t{i}\t{t}\t{bname}\t{cname}");
                    }
                }
            }
        }
        for i in 0..5 {
            println!("  bone {i}: {}", read_string(get_name(actor, i), 64));
        }
    }
}
