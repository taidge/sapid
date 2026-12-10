include!(concat!(env!("OUT_DIR"), "/example_source_index.rs"));

const ARCHIVE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/example_sources.deflate"));

#[inline(never)]
pub fn get(name: &str) -> String {
    let idx = ENTRIES
        .binary_search_by_key(&name, |&(key, _, _, _)| key)
        .unwrap_or_else(|_| panic!("unknown documentation source: {name}"));
    let (_, chunk_idx, offset, len) = ENTRIES[idx];
    if len == 0 {
        return String::new();
    }
    let (comp_start, comp_len) = CHUNKS[usize::from(chunk_idx)];
    let chunk = miniz_oxide::inflate::decompress_to_vec(
        &ARCHIVE[comp_start as usize..(comp_start + comp_len) as usize],
    )
    .expect("valid compressed Rust source chunk");
    let start = offset as usize;
    let end = start + len as usize;
    std::str::from_utf8(&chunk[start..end])
        .expect("UTF-8 Rust source")
        .to_owned()
}

#[inline(never)]
pub fn pair(first: &str, second: &str) -> String {
    let a = get(first);
    let b = get(second);
    let mut out = String::with_capacity(a.len() + 1 + b.len());
    out.push_str(&a);
    out.push('\n');
    out.push_str(&b);
    out
}
