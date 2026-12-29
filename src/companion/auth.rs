//! The extension uses the UTF-8 bytes of the *printed* hexadecimal key.
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::{
    env,
    fmt::Write as _,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
pub(super) struct Pair {
    pub port: u16,
    pub key: String,
}

fn hex(bytes: &[u8]) -> String {
    let mut value = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        write!(value, "{b:02x}").unwrap()
    }
    value
}

pub(super) fn valid_hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub(super) fn nonce() -> io::Result<String> {
    let mut bytes = [0u8; 18];
    getrandom::fill(&mut bytes).map_err(|_| io::Error::other("randomness unavailable"))?;
    Ok(hex(&bytes))
}

fn mac(key: &str, role: &str, challenge: &str) -> Hmac<Sha256> {
    let mut h =
        Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("HMAC accepts arbitrary key lengths");
    h.update(role.as_bytes());
    h.update(b":");
    h.update(challenge.as_bytes());
    h
}

pub(super) fn sign(key: &str, role: &str, challenge: &str) -> String {
    hex(&mac(key, role, challenge).finalize().into_bytes())
}

pub(super) fn verify(key: &str, challenge: &str, proof: &str) -> bool {
    if !valid_hex(proof, 64) {
        return false;
    }
    let mut bytes = [0u8; 32];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(&proof[i * 2..i * 2 + 2], 16).unwrap();
    }
    mac(key, "client", challenge).verify_slice(&bytes).is_ok()
}

// Never derive the path from the executable, a portable folder or an import.
pub(super) fn path() -> Option<PathBuf> {
    #[cfg(windows)]
    let root = env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let root = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    Some(
        root.filter(|p| p.is_absolute())?
            .join("Mimi-Native")
            .join("Companion")
            .join("firefox-pair.v1"),
    )
}

pub(super) fn load(file: Option<&Path>) -> io::Result<Option<Pair>> {
    let Some(file) = file else { return Ok(None) };
    let meta = match file.symlink_metadata() {
        Ok(v) => v,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    if !meta.is_file() || meta.len() > 8192 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o077 != 0 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    let mut bytes = Vec::new();
    fs::File::open(file)?.take(8193).read_to_end(&mut bytes)?;
    if bytes.is_empty() || bytes.len() > 8192 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    #[cfg(windows)]
    let bytes = dpapi(&bytes, false)?;
    let pair: Pair = serde_json::from_slice(&bytes)?;
    if pair.port < 1024 || !valid_hex(&pair.key, 64) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(Some(pair))
}

pub(super) fn save(file: &Path, pair: &Pair) -> io::Result<()> {
    let dir = file.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        builder.mode(0o700);
        options.mode(0o600);
    }
    builder.create(dir)?;
    let bytes = serde_json::to_vec(pair)?;
    #[cfg(windows)]
    let bytes = dpapi(&bytes, true)?;
    let tmp = dir.join(format!(".pair-{}.tmp", nonce()?));
    let mut out = options.open(&tmp)?;
    let result = (|| {
        out.write_all(&bytes)?;
        out.sync_all()?;
        drop(out);
        // Publish only finished data and never overwrite another instance's key.
        fs::hard_link(&tmp, file)
    })();
    let _ = fs::remove_file(tmp);
    result
}

pub(super) fn remove(file: Option<&Path>) -> io::Result<()> {
    let Some(file) = file else { return Ok(()) };
    match fs::remove_file(file) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

#[cfg(windows)]
fn dpapi(input: &[u8], protect: bool) -> io::Result<Vec<u8>> {
    use windows::{
        core::PCWSTR,
        Win32::{
            Foundation::{LocalFree, HLOCAL},
            Security::Cryptography::{
                CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
            },
        },
    };
    let blob = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: DPAPI only reads the borrowed input. On success the output is
    // caller-owned and LocalFree releases it after we copy the returned bytes.
    unsafe {
        let result = if protect {
            CryptProtectData(
                &blob,
                PCWSTR::null(),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &blob,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        result.map_err(|_| io::Error::other("DPAPI unavailable"))?;
        if out.pbData.is_null() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let value = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(HLOCAL(out.pbData.cast()));
        Ok(value)
    }
}
