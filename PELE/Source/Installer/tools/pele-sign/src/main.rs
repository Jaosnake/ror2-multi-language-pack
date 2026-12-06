//! pele-sign gen <private-key-file>      makes a key pair; prints the public key (hex)
//! pele-sign sign <private-key-file> <file> [<file>...]   writes <file>.sig (hex of the signature)
//! pele-sign verify <public-key-hex> <file>               checks <file>.sig
//!
//! The private key stays on the maintainer's PC (outside any repository). The public key is
//! built into the installer, so a changed index or latest.json without a valid signature is refused.

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use std::fs;

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Result<Vec<u8>, String> {
    let s = s.trim();
    if s.len() % 2 != 0 {
        return Err("odd hex length".into());
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string())).collect()
}

fn load_key(path: &str) -> Result<SigningKey, String> {
    let b = unhex(&fs::read_to_string(path).map_err(|e| e.to_string())?)?;
    let arr: [u8; 32] = b.try_into().map_err(|_| "the key must be 32 bytes".to_string())?;
    Ok(SigningKey::from_bytes(&arr))
}

fn run() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("gen") if a.len() == 2 => {
            if fs::metadata(&a[1]).is_ok() {
                return Err("that file already exists; refusing to overwrite a key".into());
            }
            let key = SigningKey::generate(&mut rand_core::OsRng);
            fs::write(&a[1], hex(&key.to_bytes())).map_err(|e| e.to_string())?;
            println!("{}", hex(key.verifying_key().as_bytes()));
            Ok(())
        }
        Some("sign") if a.len() >= 3 => {
            let key = load_key(&a[1])?;
            for f in &a[2..] {
                let data = fs::read(f).map_err(|e| format!("{f}: {e}"))?;
                let sig = key.sign(&data);
                fs::write(format!("{f}.sig"), format!("{}\n", hex(&sig.to_bytes()))).map_err(|e| e.to_string())?;
                println!("signed {f}");
            }
            Ok(())
        }
        Some("verify") if a.len() == 3 => {
            let pk: [u8; 32] = unhex(&a[1])?.try_into().map_err(|_| "public key must be 32 bytes".to_string())?;
            let vk = VerifyingKey::from_bytes(&pk).map_err(|e| e.to_string())?;
            let data = fs::read(&a[2]).map_err(|e| e.to_string())?;
            let sig = unhex(&fs::read_to_string(format!("{}.sig", a[2])).map_err(|e| e.to_string())?)?;
            let sig: [u8; 64] = sig.try_into().map_err(|_| "bad signature length".to_string())?;
            vk.verify(&data, &Signature::from_bytes(&sig)).map_err(|e| e.to_string())?;
            println!("ok");
            Ok(())
        }
        _ => Err("usage: pele-sign gen <key> | sign <key> <file>... | verify <public-hex> <file>".into()),
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
