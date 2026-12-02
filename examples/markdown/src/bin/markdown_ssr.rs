fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = std::env::args_os()
        .nth(1)
        .ok_or("missing HTML output path")?;
    // Earlier requests in the same process advance the server runtime ID.
    glory::ssr::snapshot(sapid_markdown_example::adoption_fixture())?;
    let page = glory::ssr::snapshot(sapid_markdown_example::adoption_fixture())?;
    std::fs::write(
        output,
        format!(
            r#"<!doctype html><meta charset="utf-8"><link rel="icon" href="data:,"><link rel="stylesheet" href="sapid.css"><div id="app" data-adopt>{}</div>"#,
            page.html
        ),
    )?;
    Ok(())
}
