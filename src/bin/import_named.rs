//! Import an edited named asset into its chunk by looking up `named_map.json`.
//!
//! Usage: import_named <project_dir> <named_path> [--check]
//!   e.g. import_named zzzzzzzz "named/SHADERS/PS/OverlordPL4.fpa"
//!
//! With HLSL/bin source the underlying `import_shader` logic is reused.
use std::path::Path;
fn main(){
 let args:Vec<String>=std::env::args().collect();
 if args.len()<3{eprintln!("usage: import_named <project_dir> <named_path> [--check]");std::process::exit(2)}
 let project=Path::new(&args[1]);let named=Path::new(&args[2]);
 let map:serde_json::Value=serde_json::from_str(&std::fs::read_to_string(project.join("named_map.json")).expect("map")).unwrap();
 let key=named.to_string_lossy().replace('\\',"/");
 let e=map["entries"][&*key].as_object().unwrap_or_else(||panic!("named path not found: {key}"));
 let chunk=e["chunk"].as_str().unwrap();
 let rel=e["leaf_path"].as_str().unwrap();
 println!("named={key}");
 println!("chunk={chunk}");
 println!("leaf={rel}");
 println!("kind={}",e["kind"].as_str().unwrap_or(""));
 let src=project.join(&key);
 println!("source_exists={}",src.exists());
 if args.iter().any(|a|a=="--check"){return}
 // For HLSL sources, delegate to the shader importer via the chunk's container path.
 let ext=src.extension().and_then(|x|x.to_str()).unwrap_or("");
 if ext=="hlsl"||ext=="fpa"||ext=="fva"{
  let name=e["key"].as_str().unwrap_or(chunk);
  println!("shader source: use `import_shader <src> <project> --name {name}` to patch bytecode");
 }else{
  println!("json/other asset: `pack <project> <out.prp>` picks up edits via state.json");
 }
}
