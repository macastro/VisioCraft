//! `cargo xtask dist <linux|windows|macos|web>` builds the release packages into `target/dist/`;
//! `cargo xtask dist-test linux` installs the `.deb` in the current machine (meant for a clean
//! container) and checks it, then removes it.
//!
//! Signing (D-6: nothing is published yet) is optional: `VISIOCRAFT_SIGN_WINDOWS` (a
//! `signtool sign …` argument list) and `VISIOCRAFT_SIGN_MACOS` (a codesign identity) are used
//! when set and skipped otherwise.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{cargo, root};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const BINS: [&str; 3] = ["visiocraft", "visiocraft-cli", "visiocraft-server"];

fn dist_dir() -> PathBuf {
    root().join("target").join("dist")
}

fn sh(step: &str, cmd: &str, args: &[&str], dir: &Path) -> Result<(), String> {
    eprintln!("== {step}: {cmd} {}", args.join(" "));
    let st = Command::new(cmd).args(args).current_dir(dir).status().map_err(|e| format!("{step}: {cmd}: {e}"))?;
    if st.success() { Ok(()) } else { Err(format!("{step} failed")) }
}

fn have(cmd: &str) -> bool {
    Command::new(cmd).arg("--version").output().is_ok()
}

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(p) = to.parent() {
        fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    fs::copy(from, to).map(|_| ()).map_err(|e| format!("{} → {}: {e}", from.display(), to.display()))
}

fn write(to: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(p) = to.parent() {
        fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    fs::write(to, bytes).map_err(|e| format!("{}: {e}", to.display()))
}

fn build_release(target: Option<&str>) -> Result<PathBuf, String> {
    let mut args = vec!["build", "--release", "-p", "visiocraft", "-p", "visiocraft-cli", "-p", "visiocraft-server"];
    if let Some(t) = target {
        args.push("--target");
        args.push(t);
    }
    sh("build", &cargo(), &args, &root())?;
    Ok(match target {
        Some(t) => root().join("target").join(t).join("release"),
        None => root().join("target").join("release"),
    })
}

/// The app icon in a format, drawn by the CLI.
fn icon(bin: &Path, out: &Path, size: u32) -> Result<(), String> {
    if let Some(p) = out.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let cli = bin.join(format!("visiocraft-cli{}", std::env::consts::EXE_SUFFIX));
    let out_s = out.to_string_lossy().to_string();
    sh("icon", &cli.to_string_lossy(), &["icon", &out_s, "--size", &size.to_string()], &root())
}

fn arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        other => other,
    }
}

/// Linux: a portable `.tar.gz` and a `.deb` (desktop entry, MIME types, icons).
fn linux() -> Result<(), String> {
    let bin = build_release(None)?;
    let name = format!("visiocraft-{VERSION}-linux-{}", std::env::consts::ARCH);
    let stage = dist_dir().join(&name);
    let _ = fs::remove_dir_all(&stage);
    // Portable layout: bin/, share/, licences.
    for b in BINS {
        copy(&bin.join(b), &stage.join("bin").join(b))?;
    }
    copy(&root().join("packaging/linux/visiocraft.desktop"), &stage.join("share/applications/visiocraft.desktop"))?;
    copy(&root().join("packaging/linux/visiocraft-mime.xml"), &stage.join("share/mime/packages/visiocraft.xml"))?;
    for s in [32, 64, 128, 256, 512] {
        icon(&bin, &stage.join(format!("share/icons/hicolor/{s}x{s}/apps/visiocraft.png")), s)?;
    }
    for f in ["LICENSE-MIT", "LICENSE-APACHE", "ATTRIBUTION.md"] {
        copy(&root().join(f), &stage.join("share/doc/visiocraft").join(f))?;
    }
    sh("tar", "tar", &["czf", &format!("{name}.tar.gz"), &name], &dist_dir())?;
    // .deb: the same tree under /usr.
    if !have("dpkg-deb") {
        eprintln!("dpkg-deb not found: skipping the .deb");
        return Ok(());
    }
    let deb = dist_dir().join(format!("visiocraft_{VERSION}_{}", arch()));
    let _ = fs::remove_dir_all(&deb);
    for b in BINS {
        copy(&stage.join("bin").join(b), &deb.join("usr/bin").join(b))?;
    }
    sh("copy share", "cp", &["-r", &stage.join("share").to_string_lossy(), &deb.join("usr").to_string_lossy()], &root())?;
    let size_kb: u64 = walk(&deb.join("usr")).iter().filter_map(|p| fs::metadata(p).ok()).map(|m| m.len()).sum::<u64>() / 1024;
    let control = format!(
        "Package: visiocraft\nVersion: {VERSION}\nSection: graphics\nPriority: optional\nArchitecture: {}\nInstalled-Size: {size_kb}\nMaintainer: VisioCraft <noreply@visiocraft.invalid>\nDepends: libc6, libgl1, libxkbcommon0\nRecommends: shared-mime-info, desktop-file-utils\nDescription: Technical diagrams, whiteboards and data-connected diagrams\n Opens and saves Visio VSDX, draw.io, Mermaid, PlantUML and DOT; exports SVG, PDF, PNG and DXF.\n",
        arch()
    );
    write(&deb.join("DEBIAN/control"), control.as_bytes())?;
    let post = "#!/bin/sh\nset -e\nif command -v update-mime-database >/dev/null; then update-mime-database /usr/share/mime || true; fi\nif command -v update-desktop-database >/dev/null; then update-desktop-database -q /usr/share/applications || true; fi\nif command -v gtk-update-icon-cache >/dev/null; then gtk-update-icon-cache -q /usr/share/icons/hicolor || true; fi\n";
    write(&deb.join("DEBIAN/postinst"), post.as_bytes())?;
    write(&deb.join("DEBIAN/postrm"), post.replace("set -e\n", "").as_bytes())?;
    for f in ["postinst", "postrm"] {
        sh("chmod", "chmod", &["755", &deb.join("DEBIAN").join(f).to_string_lossy()], &root())?;
    }
    sh("dpkg-deb", "dpkg-deb", &["--root-owner-group", "--build", &deb.to_string_lossy()], &dist_dir())?;
    eprintln!("== dist: {}", dist_dir().display());
    Ok(())
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() { stack.push(p) } else { out.push(p) }
        }
    }
    out
}

/// `signtool`: the one in the PATH or the newest of the Windows SDK.
fn signtool() -> PathBuf {
    let kits = std::env::var("ProgramFiles(x86)").map(|p| Path::new(&p).join("Windows Kits/10/bin")).unwrap_or_default();
    let number =
        |p: &Path| -> Vec<u32> { p.file_name().map(|n| n.to_string_lossy().split('.').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default() };
    let mut found: Vec<PathBuf> =
        fs::read_dir(kits).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join("x64/signtool.exe").is_file()).collect();
    found.sort_by_key(|p| number(p));
    let on_path = std::env::var_os("PATH").is_some_and(|v| std::env::split_paths(&v).any(|d| d.join("signtool.exe").is_file()));
    match found.pop() {
        Some(p) if !on_path => p.join("x64/signtool.exe"),
        _ => PathBuf::from("signtool"),
    }
}

/// Signs a program or an installer with the arguments of `VISIOCRAFT_SIGN_WINDOWS`, when set.
fn sign(file: &Path) -> Result<(), String> {
    let Ok(how) = std::env::var("VISIOCRAFT_SIGN_WINDOWS") else { return Ok(()) };
    let file = file.to_string_lossy();
    let args: Vec<&str> = how.split_whitespace().chain([file.as_ref()]).collect();
    sh("sign", &signtool().to_string_lossy(), &args, &root())
}

/// Windows: a portable `.zip` and, with the WiX Toolset (v4+) installed, an `.msi`.
fn windows() -> Result<(), String> {
    if !cfg!(windows) {
        return Err("build the Windows packages on Windows (or in the release workflow)".into());
    }
    let bin = build_release(None)?;
    let name = format!("visiocraft-{VERSION}-windows-{}", std::env::consts::ARCH);
    let stage = dist_dir().join(&name);
    let _ = fs::remove_dir_all(&stage);
    for b in BINS {
        copy(&bin.join(format!("{b}.exe")), &stage.join(format!("{b}.exe")))?;
    }
    for f in ["LICENSE-MIT", "LICENSE-APACHE", "ATTRIBUTION.md"] {
        copy(&root().join(f), &stage.join(f))?;
    }
    let ico = stage.join("visiocraft.ico");
    icon(&bin, &ico, 256)?;
    for b in BINS {
        sign(&stage.join(format!("{b}.exe")))?;
    }
    sh(
        "zip",
        "powershell",
        &["-NoProfile", "-Command", &format!("Compress-Archive -Force -Path '{}\\*' -DestinationPath '{}.zip'", stage.display(), stage.display())],
        &dist_dir(),
    )?;
    if have("wix") {
        let msi = dist_dir().join(format!("VisioCraft-{VERSION}-x64.msi"));
        sh(
            "wix",
            "wix",
            &[
                "build",
                &root().join("packaging/windows/visiocraft.wxs").to_string_lossy(),
                "-arch",
                "x64",
                "-d",
                &format!("Version={VERSION}"),
                "-d",
                &format!("BinDir={}", stage.display()),
                "-d",
                &format!("IconFile={}", ico.display()),
                "-o",
                &msi.to_string_lossy(),
            ],
            &root(),
        )?;
        sign(&msi)?;
    } else {
        eprintln!("WiX not found (dotnet tool install --global wix): only the portable .zip was built");
    }
    Ok(())
}

/// macOS: `VisioCraft.app` (Info.plist with document types, `.icns`) and a `.dmg`.
fn macos() -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return Err("build the macOS packages on macOS (or in the release workflow)".into());
    }
    let bin = build_release(None)?;
    let app = dist_dir().join("VisioCraft.app");
    let _ = fs::remove_dir_all(&app);
    let contents = app.join("Contents");
    for b in BINS {
        copy(&bin.join(b), &contents.join("MacOS").join(b))?;
    }
    let plist = fs::read_to_string(root().join("packaging/macos/Info.plist")).map_err(|e| e.to_string())?.replace("@VERSION@", VERSION);
    write(&contents.join("Info.plist"), plist.as_bytes())?;
    icon(&bin, &contents.join("Resources/VisioCraft.icns"), 1024)?;
    if let Ok(id) = std::env::var("VISIOCRAFT_SIGN_MACOS") {
        sh("codesign", "codesign", &["--deep", "--force", "--options", "runtime", "--sign", &id, &app.to_string_lossy()], &root())?;
    }
    let dmg = dist_dir().join(format!("VisioCraft-{VERSION}.dmg"));
    sh(
        "hdiutil",
        "hdiutil",
        &["create", "-volname", "VisioCraft", "-srcfolder", &app.to_string_lossy(), "-ov", "-format", "UDZO", &dmg.to_string_lossy()],
        &root(),
    )
}

/// Web: the WASM app with `wasm-bindgen`, ready to serve as static files.
fn web() -> Result<(), String> {
    sh("build", &cargo(), &["build", "--release", "--target", "wasm32-unknown-unknown", "-p", "visiocraft-web"], &root())?;
    let out = dist_dir().join("web");
    let _ = fs::remove_dir_all(&out);
    let wasm = root().join("target/wasm32-unknown-unknown/release/visiocraft_web.wasm");
    if !have("wasm-bindgen") {
        return Err("wasm-bindgen not found: cargo install wasm-bindgen-cli --version <the one in Cargo.lock>".into());
    }
    sh(
        "wasm-bindgen",
        "wasm-bindgen",
        &["--target", "web", "--no-typescript", "--out-dir", &out.to_string_lossy(), &wasm.to_string_lossy()],
        &root(),
    )?;
    copy(&root().join("apps/visiocraft-web/index.html"), &out.join("index.html"))?;
    let cli = root().join("target/release/visiocraft-cli");
    if cli.exists() {
        icon(&cli.parent().map(Path::to_path_buf).unwrap_or_default(), &out.join("favicon.png"), 64)?;
    }
    eprintln!("== web: serve {} as static files", out.display());
    Ok(())
}

pub fn dist(what: &str) -> Result<(), String> {
    fs::create_dir_all(dist_dir()).map_err(|e| e.to_string())?;
    match what {
        "linux" => linux(),
        "windows" => windows(),
        "macos" => macos(),
        "web" => web(),
        other => Err(format!("dist <linux|windows|macos|web>, not `{other}`")),
    }
}

fn check(what: &str, ok: bool) -> Result<(), String> {
    eprintln!("   {} {what}", if ok { "ok  " } else { "FAIL" });
    if ok { Ok(()) } else { Err(format!("dist-test: {what}")) }
}

fn output(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd)
        .args(args)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr))
        .unwrap_or_default()
}

/// Installs the `.deb` on this machine, checks it and removes it; also unpacks the portable
/// archive and runs it.
pub fn dist_test(what: &str) -> Result<(), String> {
    if what != "linux" {
        return Err("dist-test runs here only for linux; Windows and macOS are checked in the release workflow".into());
    }
    let deb = dist_dir().join(format!("visiocraft_{VERSION}_{}.deb", arch()));
    check("the .deb exists (cargo xtask dist linux)", deb.exists())?;
    sh("install", "dpkg", &["-i", &deb.to_string_lossy()], &root())?;
    let result = (|| -> Result<(), String> {
        check("visiocraft --version", output("/usr/bin/visiocraft", &["--version"]).contains(VERSION))?;
        check("visiocraft-cli --version", output("/usr/bin/visiocraft-cli", &["--version"]).contains(VERSION))?;
        check("visiocraft-server --help", output("/usr/bin/visiocraft-server", &["--help"]).contains("--port"))?;
        let tmp = std::env::temp_dir().join(format!("vc-dist-{}", std::process::id()));
        let _ = fs::create_dir_all(&tmp);
        let mmd = tmp.join("a.mmd");
        let _ = fs::write(&mmd, "flowchart TD\n  A[Inicio] --> B{¿OK?}\n  B -->|Sí| C[Fin]\n");
        let vsdx = tmp.join("a.vsdx");
        let conv = output("/usr/bin/visiocraft-cli", &["convert", &mmd.to_string_lossy(), &vsdx.to_string_lossy()]);
        check(&format!("the installed CLI converts Mermaid → VSDX {conv}"), vsdx.exists())?;
        check("desktop entry installed", Path::new("/usr/share/applications/visiocraft.desktop").exists())?;
        check("MIME type installed", Path::new("/usr/share/mime/packages/visiocraft.xml").exists())?;
        check("icons installed", Path::new("/usr/share/icons/hicolor/256x256/apps/visiocraft.png").exists())?;
        let globs = fs::read_to_string("/usr/share/mime/globs2").unwrap_or_default();
        check("*.vcraft registered in the MIME database", globs.contains("application/x-visiocraft:*.vcraft") || !have("update-mime-database"))?;
        let _ = fs::remove_dir_all(&tmp);
        Ok(())
    })();
    sh("remove", "dpkg", &["-r", "visiocraft"], &root())?;
    check("binaries removed", !Path::new("/usr/bin/visiocraft").exists())?;
    result?;
    // The portable archive runs from anywhere.
    let name = format!("visiocraft-{VERSION}-linux-{}", std::env::consts::ARCH);
    let tmp = std::env::temp_dir().join(format!("vc-portable-{}", std::process::id()));
    let _ = fs::create_dir_all(&tmp);
    sh("untar", "tar", &["xzf", &dist_dir().join(format!("{name}.tar.gz")).to_string_lossy(), "-C", &tmp.to_string_lossy()], &root())?;
    let cli = tmp.join(&name).join("bin/visiocraft-cli");
    check("portable visiocraft-cli runs", output(&cli.to_string_lossy(), &["--version"]).contains(VERSION))?;
    let _ = fs::remove_dir_all(&tmp);
    eprintln!("== dist-test linux: all checks passed");
    Ok(())
}
