// Ingenico köprüleri (gmp/ klasörü, Windows'a derlenir) sunucunun içine gömülür.
// CI, derlenmiş köprülerin yolunu RENSTEK_GMP_X86 / RENSTEK_GMP_X64 ile verir; verilmezse boş kalır.
use std::{env, fs, path::Path};

fn main() {
    let out = env::var("OUT_DIR").unwrap();
    for (var, name) in [("RENSTEK_GMP_X86", "gmp-x86.exe"), ("RENSTEK_GMP_X64", "gmp-x64.exe")] {
        println!("cargo:rerun-if-env-changed={var}");
        let dest = Path::new(&out).join(name);
        match env::var(var) {
            Ok(p) if !p.is_empty() => {
                println!("cargo:rerun-if-changed={p}");
                fs::copy(&p, &dest).unwrap_or_else(|e| panic!("{var}={p} kopyalanamadı: {e}"));
            }
            _ => { fs::write(&dest, b"").unwrap(); }
        }
    }
}
