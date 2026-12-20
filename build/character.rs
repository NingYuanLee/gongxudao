//! Collects just the drawing and animation scripts in the same order as the art viewer.
use std::{fs, path::Path};

pub fn write(output: &Path) {
    let root = Path::new("art/original/character");
    let read = |name: &str| {
        let file = root.join(name);
        println!("cargo:rerun-if-changed={}", file.display());
        fs::read_to_string(file).expect("read character source")
    };
    let html = read("index.html");
    let mut code = String::new();
    for name in html
        .lines()
        .filter_map(|s| {
            s.trim()
                .strip_prefix("<script src=\"")?
                .strip_suffix("\"></script>")
        })
        .filter(|s| s.starts_with("motion-"))
    {
        assert!(!name.contains(['/', '\\']));
        code.push_str(&read(name));
        code.push_str("\n;\n");
        if name == "motion-catalog.js" {
            fs::write(output.join("motion.js"), code).expect("embed motion scripts");
            return;
        }
    }
    panic!("missing character catalog");
}
