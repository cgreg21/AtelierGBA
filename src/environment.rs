use std::{path::Path, process::Command};

pub fn core() -> String {
    std::env::var("MGBA_CORE").unwrap_or_else(|_| {
        [
            "/usr/lib64/libretro/mgba_libretro.so",
            "/usr/lib/x86_64-linux-gnu/libretro/mgba_libretro.so",
            "/usr/lib/libretro/mgba_libretro.so",
        ]
        .into_iter()
        .find(|p| Path::new(p).is_file())
        .unwrap_or("mgba_libretro.so")
        .to_string()
    })
}
pub fn check() -> (bool, String) {
    let mut ok = true;
    let mut lines = vec![];
    let mut add = |pass: bool, name: &str| {
        ok &= pass;
        lines.push(format!("{}  {name}", if pass { "✓" } else { "⚠" }));
    };
    let tool = |cmd: &str, args: &[&str]| {
        Command::new(cmd)
            .args(args)
            .output()
            .is_ok_and(|o| o.status.success())
    };
    let root = crate::library::root();
    add(
        [
            "template/Makefile",
            "butano/include/bn_core.h",
            "common/graphics/common_variable_8x8_font.bmp",
        ]
        .iter()
        .all(|p| root.join("vendor/butano").join(p).is_file()),
        "Butano et ressources communes",
    );
    if let Some(path) =
        std::env::var_os("DEVKITARM").or_else(|| std::env::var_os("WONDERFUL_TOOLCHAIN"))
    {
        add(
            Path::new(&path).is_dir()
                && tool("make", &["--version"])
                && tool("python3", &["--version"]),
            "Chaîne native · dossier, make et Python 3",
        );
    } else {
        add(
            tool(
                "podman",
                &["image", "exists", include_str!("../devkitarm.lock").trim()],
            ),
            "Podman et image locale devkitARM · devkitarm.lock",
        );
    }
    let lib = core();
    add(
        unsafe { libloading::Library::new(&lib) }.is_ok(),
        &format!("mGBA · {lib}"),
    );
    add(tool("aplay", &["--version"]), "Audio · aplay");
    (ok, lines.join("\n"))
}
