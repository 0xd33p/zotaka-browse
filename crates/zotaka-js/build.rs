use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let bootstrap_path = manifest.join("src/bootstrap.js");
    println!("cargo:rerun-if-changed={}", bootstrap_path.display());
    let source = fs::read_to_string(&bootstrap_path).expect("read bootstrap.js");
    let started = Instant::now();
    let blob = create_snapshot(&source);
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("out dir"));
    let snapshot_path = out_dir.join("startup_snapshot.bin");
    fs::write(&snapshot_path, &blob).expect("write startup snapshot");
    println!(
        "cargo:warning=zotaka-js V8 startup snapshot: {} bytes in {:.1} ms",
        blob.len(),
        elapsed_ms
    );
}

fn create_snapshot(source: &str) -> Vec<u8> {
    v8::V8::set_flags_from_string("--single-threaded");
    v8::V8::initialize_platform(v8::new_single_threaded_default_platform(false).make_shared());
    v8::V8::initialize();
    let mut creator = v8::Isolate::snapshot_creator(None, None);
    {
        v8::scope!(let scope, &mut creator);
        let context = v8::Context::new(scope, Default::default());
        {
            let scope = &mut v8::ContextScope::new(scope, context);
            let source = v8::String::new(scope, source).expect("bootstrap source string");
            let script = v8::Script::compile(scope, source, None)
                .expect("bootstrap script compiles for snapshot");
            script
                .run(scope)
                .expect("bootstrap script runs for snapshot");
        }
        scope.set_default_context(context);
    }
    creator
        .create_blob(v8::FunctionCodeHandling::Clear)
        .expect("create startup snapshot blob")
        .to_vec()
}
