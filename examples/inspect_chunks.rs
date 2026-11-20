//! Temporary diagnostic: walks chunks of a .prp and dumps bone-like blobs.
use TREOVL::engine::assets::{parse_chunk_elements, parse_typed_container};

fn walk(data: &[u8], depth: usize, path: &str) {
    if depth > 5 {
        return;
    }
    let parsed = if data.len() >= 5 && data[0..4] != [0x04, 0x00, 0x71, 0x00] {
        parse_typed_container(data).ok().map(|(t, e)| (Some(t), e))
    } else {
        None
    };
    let (type_id, elements) = if let Some((t, e)) = parsed {
        (Some(t), e)
    } else {
        match parse_chunk_elements(data) {
            Ok((_, e)) => (None, e),
            Err(_) => return,
        }
    };
    if depth <= 1 {
        println!("WALK depth={} path={} type={:?} elements={}", depth, path, type_id, elements.len());
        for (id, c) in elements.iter().take(30) {
            println!("  elem {} size={}", id, c.len());
        }
    }
    for (id, chunk) in &elements {
        let p = format!("{}/{}({:?},{}b)", path, id, type_id, chunk.len());
        let sniff = TREOVL::engine::assets::sniffer::sniff_asset(chunk, "");
        if format!("{:?}", sniff.kind).contains("Mesh") || chunk.len() == 7200 {
            println!("CANDIDATE {} sniff={:?} sniffname={}", p, sniff.kind, sniff.display_name);
            for idx in 0..3 {
                if chunk.len() < (idx + 1) * 144 { break; }
                let r = &chunk[idx * 144..(idx + 1) * 144];
                let name = String::from_utf8_lossy(&r[..32]);
                let f = |o: usize| f32::from_le_bytes(r[o..o + 4].try_into().unwrap());
                println!("  raw{} name={:?} m0={:.3} rot={:.3},{:.3},{:.3},{:.3} trans={:.3},{:.3},{:.3}",
                    idx, name, f(32), f(96), f(100), f(104), f(108), f(112), f(116), f(120));
            }
        }
        if chunk.len() >= 144 && chunk.len() % 144 == 0 {
            let n = chunk.len() / 144;
            println!("BONE-LIKE {} count={}", p, n);
            for idx in 0..n.min(3) {
                let r = &chunk[idx * 144..(idx + 1) * 144];
                let name = String::from_utf8_lossy(&r[..32]);
                let f = |o: usize| f32::from_le_bytes(r[o..o + 4].try_into().unwrap());
                let i32at = |o: usize| i32::from_le_bytes(r[o..o + 4].try_into().unwrap());
                println!("  rec{} name={:?} m0={:.3} rot={:.3},{:.3},{:.3},{:.3} trans={:.3},{:.3},{:.3} bone={} parent={} next={} child={} aux={}",
                    idx, name, f(32), f(96), f(100), f(104), f(108),
                    f(112), f(116), f(120), i32at(124), i32at(128), i32at(132), i32at(136), i32at(140));
            }
            continue;
        }
        if chunk.len() >= 8 {
            walk(chunk, depth + 1, &p);
        }
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("prp path");
    let data = std::fs::read(path).expect("read");
    let body = if data.len() > 192 {
        &data[176..data.len() - 16]
    } else {
        &data
    };
    walk(body, 0, "");
}
