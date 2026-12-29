//! Opt-in, per-user audio candidates only. Neither UserChoice nor any file
//! extension's default value is modified. The original Electron application
//! uses its own ProgID and ownership marker. Both use the name Mimi.exe,
//! so leave any existing Classic or Explorer Applications entry untouched.
use super::AUDIO_EXTENSIONS;
use crate::i18n::t as tr;
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, HWND, WIN32_ERROR},
        System::Registry::*,
        UI::{
            Shell::{SHChangeNotify, ShellExecuteW, SHCNE_ASSOCCHANGED, SHCNF_IDLIST},
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
};

const APP: &str = r"Applications\Mimi.exe";
const PROGID: &str = "Mimi.Native.Audio";
const OWNER: &str = "MimiNativeOwner";
const FOREIGN: &str =
    "別のアプリまたは別の場所の Mimi が登録されています。元の場所で登録を解除してください。";

pub fn defaults() -> Result<(), String> {
    // Fixed Windows Settings URI, opened only on an explicit user request.
    let result = unsafe {
        ShellExecuteW(
            HWND(0),
            w!("open"),
            w!("ms-settings:defaultapps"),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 <= 32 {
        Err(tr("Windows の「既定のアプリ」を開けませんでした。").into())
    } else {
        Ok(())
    }
}

fn executable() -> Result<String, String> {
    let path = std::env::current_exe().map_err(|e| e.to_string())?;
    if !path
        .file_name()
        .and_then(|p| p.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("Mimi.exe"))
    {
        return Err(tr("登録と解除には Mimi.exe を使用してください。").into());
    }
    path.into_os_string()
        .into_string()
        .map_err(|_| tr("実行ファイルの場所を確認してください。").into())
}

fn command(exe: &str) -> String {
    format!(r#""{exe}" -- "%1""#)
}

fn classes(subkey: &str) -> HSTRING {
    HSTRING::from(format!(r"Software\Classes\{subkey}"))
}

fn check(status: WIN32_ERROR) -> Result<(), String> {
    status
        .ok()
        .map_err(|e| trf!("Windows の候補登録を変更できませんでした。{e}", e = e))
}

// Every key handle comes from a checked open/create call. HKEY_CURRENT_USER
// itself is predefined and never passed to the RAII wrapper.
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}
impl Key {
    fn open(name: &str, access: REG_SAM_FLAGS) -> Result<Option<Self>, String> {
        let mut key = HKEY::default();
        let status =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &classes(name), 0, access, &mut key) };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        check(status)?;
        Ok(Some(Key(key)))
    }
    fn create(name: &str) -> Result<(Self, bool), String> {
        let mut key = HKEY::default();
        let mut state = REG_CREATE_KEY_DISPOSITION::default();
        check(unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                &classes(name),
                0,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_QUERY_VALUE | KEY_SET_VALUE,
                None,
                &mut key,
                Some(&mut state),
            )
        })?;
        Ok((Key(key), state == REG_CREATED_NEW_KEY))
    }
    fn set(&self, name: &str, value: &str) -> Result<(), String> {
        let data: Vec<u16> = value.encode_utf16().chain([0]).collect();
        check(unsafe {
            RegSetValueExW(
                self.0,
                &HSTRING::from(name),
                0,
                REG_SZ,
                Some(bytemuck::cast_slice(&data)),
            )
        })
    }
    fn get(&self, name: &str) -> Result<Option<String>, String> {
        let mut data = vec![0u16; 32768];
        let mut size = (data.len() * 2) as u32;
        let status = unsafe {
            RegGetValueW(
                self.0,
                PCWSTR::null(),
                &HSTRING::from(name),
                RRF_RT_REG_SZ,
                None,
                Some(data.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        check(status)?;
        let value = data
            .get(..size as usize / 2)
            .and_then(|buf| buf.strip_suffix(&[0]))
            .ok_or(tr(FOREIGN))?;
        Ok(Some(String::from_utf16(value).map_err(|_| tr(FOREIGN))?))
    }
    fn remove_value(&self, name: &str) -> Result<(), String> {
        let status = unsafe { RegDeleteValueW(self.0, &HSTRING::from(name)) };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        check(status)
    }
}

#[derive(PartialEq, Eq)]
enum Entry {
    Absent,
    Owned,
    Skip,
}
fn entry(name: &str, exe: &str) -> Result<Entry, String> {
    let Some(key) = Key::open(name, KEY_QUERY_VALUE)? else {
        return Ok(Entry::Absent);
    };
    match key.get(OWNER)? {
        Some(owner) if owner.eq_ignore_ascii_case(exe) => Ok(Entry::Owned),
        // Explorer may have created an Applications key after a manual Open
        // With selection. Keep that record, and still offer the unique ProgID.
        None if name == APP => Ok(Entry::Skip),
        _ => Err(tr(FOREIGN).into()),
    }
}

fn write_entry(name: &str, exe: &str) -> Result<(), String> {
    let (key, new) = Key::create(name)?;
    if !new && !key.get(OWNER)?.is_some_and(|v| v.eq_ignore_ascii_case(exe)) {
        return Err(tr(FOREIGN).into());
    }
    key.set(OWNER, exe)?;
    key.set("", "Mimi")?;
    key.set("FriendlyAppName", "Mimi")?;
    for (sub, value, contents) in [
        ("Application", "ApplicationName", "Mimi".to_string()),
        ("DefaultIcon", "", format!(r#""{exe}",0"#)),
        (r"shell\open\command", "", command(exe)),
    ] {
        Key::create(&format!(r"{name}\{sub}"))?
            .0
            .set(value, &contents)?;
    }
    Ok(())
}

fn candidates(ext: &str) -> String {
    format!(r".{ext}\OpenWithProgids")
}

pub fn register() -> Result<(), String> {
    let exe = executable()?;
    // Check both records before writing either. Multiple portable copies must
    // not take over one another's registrations.
    entry(PROGID, &exe)?;
    let application = entry(APP, &exe)?;
    write_entry(PROGID, &exe)?;
    if application != Entry::Skip {
        write_entry(APP, &exe)?;
        let types = Key::create(&format!(r"{APP}\SupportedTypes"))?.0;
        for ext in AUDIO_EXTENSIONS {
            types.set(&format!(".{ext}"), "")?;
        }
    }
    for ext in AUDIO_EXTENSIONS {
        Key::create(&candidates(ext))?.0.set(PROGID, "")?;
    }
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    Ok(())
}

pub fn unregister() -> Result<(), String> {
    let exe = executable()?;
    let own_program = entry(PROGID, &exe)? == Entry::Owned;
    let own_application = entry(APP, &exe)? == Entry::Owned;
    if own_program {
        for ext in AUDIO_EXTENSIONS {
            if let Some(key) = Key::open(&candidates(ext), KEY_SET_VALUE)? {
                key.remove_value(PROGID)?;
            }
        }
    }
    for (name, owned) in [(APP, own_application), (PROGID, own_program)] {
        if owned && entry(name, &exe)? == Entry::Owned {
            // These are the two application-specific subtrees only, never an
            // extension, OpenWithProgids list, or Windows association cache.
            check(unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &classes(name)) })?;
        }
    }
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn association_command_keeps_filename_one_argument() {
        assert_eq!(
            command(r"C:\音声 (1)\Mimi.exe"),
            r#""C:\音声 (1)\Mimi.exe" -- "%1""#
        );
    }
}
