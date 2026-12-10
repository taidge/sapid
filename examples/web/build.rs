use std::{env, fmt::Write, fs, io, path::PathBuf};

// Standalone documentation examples intentionally repeat imports and complete
// helpers so each listing can be copied. Group listings into ~32 KiB DEFLATE
// chunks so cross-file token repetition compresses ~10x without retaining a
// multi-megabyte uncompressed String permanently in WASM linear memory.
fn pack_example_sources() -> io::Result<()> {
    const CHUNK_TARGET_BYTES: usize = 32 * 1024;
    let destination = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let src_root = PathBuf::from("src");
    // Watch the parent so an added source directory invalidates the archive.
    println!("cargo:rerun-if-changed={}", src_root.display());
    let mut dirs = fs::read_dir(&src_root)?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter_map(|entry| {
            let path = entry.path();
            let name = entry.file_name().into_string().ok()?;
            (path.is_dir()
                && name.starts_with("showcase_")
                && !matches!(name.as_str(), "showcase_host" | "showcase_navigation"))
            .then_some(name)
        })
        .collect::<Vec<_>>();
    dirs.sort();

    let mut items: Vec<(String, Vec<u8>)> = Vec::new();
    for directory in &dirs {
        let folder = src_root.join(directory);
        println!("cargo:rerun-if-changed={}", folder.display());
        let mut files = fs::read_dir(&folder)?.collect::<Result<Vec<_>, _>>()?;
        files.sort_by_key(|entry| entry.file_name());
        for file in files {
            let path = file.path();
            if path.extension().is_none_or(|extension| extension != "rs")
                || file.file_name() == "mod.rs"
            {
                continue;
            }
            let stem = path
                .file_stem()
                .and_then(|n| n.to_str())
                .expect("valid Rust module name");
            items.push((format!("{directory}/{stem}"), fs::read(&path)?));
        }
    }
    items.sort_by(|a, b| a.0.cmp(&b.0));

    let mut archive = Vec::new();
    let mut chunks: Vec<(usize, usize)> = Vec::new();
    let mut entries: Vec<(String, usize, usize, usize)> = Vec::with_capacity(items.len());
    let mut current_chunk = Vec::with_capacity(CHUNK_TARGET_BYTES);

    let flush_chunk =
        |buf: &mut Vec<u8>, archive: &mut Vec<u8>, chunks: &mut Vec<(usize, usize)>| {
            if buf.is_empty() {
                return;
            }
            let compressed = miniz_oxide::deflate::compress_to_vec(buf, 9);
            let start = archive.len();
            archive.extend_from_slice(&compressed);
            chunks.push((start, compressed.len()));
            buf.clear();
        };

    for (key, bytes) in items {
        if !current_chunk.is_empty() && current_chunk.len() + bytes.len() > CHUNK_TARGET_BYTES {
            flush_chunk(&mut current_chunk, &mut archive, &mut chunks);
        }
        let chunk_idx = chunks.len();
        let offset = current_chunk.len();
        current_chunk.extend_from_slice(&bytes);
        entries.push((key, chunk_idx, offset, bytes.len()));
    }
    flush_chunk(&mut current_chunk, &mut archive, &mut chunks);

    let mut index = String::from("const CHUNKS: &[(u32, u32)] = &[\n");
    for (start, len) in &chunks {
        writeln!(index, "    ({start}, {len}),").unwrap();
    }
    index.push_str("];\nconst ENTRIES: &[(&str, u16, u32, u32)] = &[\n");
    for (key, chunk_idx, offset, len) in &entries {
        writeln!(index, "    ({key:?}, {chunk_idx}, {offset}, {len}),").unwrap();
    }
    index.push_str("];\n");

    fs::write(destination.join("example_source_index.rs"), index)?;
    fs::write(destination.join("example_sources.deflate"), archive)
}

fn main() {
    pack_example_sources().expect("pack showcase source listings");
    // Unoptimized builds retain the full layout and widget-builder frames while
    // mounting the nested calendar. The default Wasm stack overflows on DateTimePicker.
    if env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32")
        && env::var("PROFILE").as_deref() == Ok("debug")
        && env::var_os("CARGO_FEATURE_PUBLIC_SHOWCASE").is_some()
    {
        println!("cargo:rustc-link-arg-cdylib=-zstack-size=4194304");
    }
    // Tao runs on the entry thread. The complete debug catalogue needs more
    // stack than the Windows executable's 1 MiB default when mounting a page.
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_FEATURE_WRY_SHOWCASE").is_none()
        || std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
    {
        return;
    }
    let flag = if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        "/STACK:4194304"
    } else {
        "-Wl,--stack,4194304"
    };
    println!("cargo:rustc-link-arg-bin=showcase_wry={flag}");
}
