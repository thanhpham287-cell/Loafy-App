use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/loafy.rc");
    println!("cargo:rerun-if-changed=../../assets/icons/loafy.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let target = env::var("TARGET").expect("Cargo target");
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    let (mut compiler, resource) = if target.ends_with("-msvc") {
        let resource = output.join("loafy.res");
        println!("cargo:rerun-if-env-changed=RC");
        let mut compiler = Command::new(env::var_os("RC").unwrap_or_else(|| "rc.exe".into()));
        compiler.arg("/nologo").arg("/fo").arg(&resource);
        (compiler, resource)
    } else {
        println!("cargo:rerun-if-env-changed=WINDRES");
        let windres = env::var_os("WINDRES").unwrap_or_else(|| {
            if target == env::var("HOST").expect("Cargo host") {
                "windres".into()
            } else {
                let arch = target.split('-').next().expect("target architecture");
                format!("{arch}-w64-mingw32-windres").into()
            }
        });
        let resource = output.join("loafy-icon.o");
        let mut compiler = Command::new(windres);
        compiler.args(["--output-format=coff", "-o"]).arg(&resource);
        (compiler, resource)
    };

    let status = compiler
        .current_dir("../../assets/icons")
        .arg("loafy.rc")
        .status()
        .expect("run Windows resource compiler");
    assert!(
        status.success(),
        "Windows icon compilation failed: {status}"
    );
    println!("cargo:rustc-link-arg-bin=corgi-app={}", resource.display());
}
