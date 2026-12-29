//! Keep Windows' ordinary Open button and double-click navigation. One
//! additional button is scoped to the selection shown by its label.
use crate::i18n::t as tr;
use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    sync::{Arc, Mutex},
};
use windows::{
    core::{implement, w, Interface, Result, HSTRING, PCWSTR},
    Win32::{
        Foundation::{BOOL, ERROR_CANCELLED, HWND, S_OK},
        System::{
            Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER},
            Ole::{OleInitialize, OleUninitialize},
            SystemServices::SFGAO_FOLDER,
        },
        UI::Shell::{
            Common::COMDLG_FILTERSPEC, FileOpenDialog, IFileDialog, IFileDialogControlEvents,
            IFileDialogControlEvents_Impl, IFileDialogCustomize, IFileDialogEvents,
            IFileDialogEvents_Impl, IFileOpenDialog, IShellItem, IShellItemArray,
            CDCS_ENABLEDVISIBLE, CDCS_INACTIVE, FDEOR_DEFAULT, FDESVR_DEFAULT,
            FDE_OVERWRITE_RESPONSE, FDE_SHAREVIOLATION_RESPONSE, FOS_ALLOWMULTISELECT,
            FOS_DONTADDTORECENT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR,
            FOS_NODEREFERENCELINKS, FOS_PATHMUSTEXIST, SIATTRIBFLAGS_AND, SIATTRIBFLAGS_OR,
            SIGDN_FILESYSPATH,
        },
    },
};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

const ADD: u32 = 101;

pub(crate) fn pick(window: &Window) -> Vec<PathBuf> {
    let Some(RawWindowHandle::Win32(win)) = window.window_handle().ok().map(|h| h.as_raw()) else {
        return crate::pick(window);
    };
    // SAFETY: the calling UI thread owns the HWND. Balance each successful
    // initialization after all COM objects from the dialog have been dropped.
    let result = unsafe {
        if OleInitialize(None).is_err() {
            return crate::pick(window);
        }
        let result = show(HWND(win.hwnd.get()));
        OleUninitialize();
        result
    };
    match result {
        Ok(files) => files,
        Err(error) if error.code() == ERROR_CANCELLED.to_hresult() => Vec::new(),
        Err(_) => crate::pick(window),
    }
}

fn show(owner: HWND) -> Result<Vec<PathBuf>> {
    // SAFETY: modal on the initializing thread. The event sink and all filter
    // names remain valid through Show, including on user cancellation.
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetTitle(&HSTRING::from(tr("Mimi に追加")))?;
        dialog.SetOptions(
            dialog.GetOptions()?
                | FOS_FORCEFILESYSTEM
                | FOS_ALLOWMULTISELECT
                | FOS_FILEMUSTEXIST
                | FOS_PATHMUSTEXIST
                | FOS_NODEREFERENCELINKS
                | FOS_NOCHANGEDIR
                | FOS_DONTADDTORECENT,
        )?;
        let filter0 = HSTRING::from(tr("音源・動画"));
        let filter1 = HSTRING::from(tr("動画リスト"));
        let filter2 = HSTRING::from(tr("すべてのファイル"));
        dialog.SetFileTypes(&[
            COMDLG_FILTERSPEC {
                pszName: PCWSTR(filter0.as_ptr()),
                pszSpec: w!("*.wav;*.wave;*.flac;*.mp3;*.mp2;*.mp1;*.ogg;*.oga;*.m4a;*.aac;*.aiff;*.aif;*.mp4;*.m4v;*.mov;*.mkv;*.mka;*.caf;*.webm;*.alac;*.url"),
            },
            COMDLG_FILTERSPEC { pszName: PCWSTR(filter1.as_ptr()), pszSpec: w!("*.csv;*.htm;*.html") },
            COMDLG_FILTERSPEC { pszName: PCWSTR(filter2.as_ptr()), pszSpec: w!("*.*") },
        ])?;
        let customize: IFileDialogCustomize = dialog.cast()?;
        // Reserve room for the longest label, then wait for OnFolderChange.
        customize.AddPushButton(
            ADD,
            &HSTRING::from(tr("選択したファイルとフォルダーを追加")),
        )?;
        customize.SetControlState(ADD, CDCS_INACTIVE)?;
        let state = Arc::new(Mutex::new(State::default()));
        let events: IFileDialogEvents = Events {
            state: state.clone(),
        }
        .into();
        let cookie = dialog.Advise(&events)?;
        let shown = dialog.Show(owner);
        let _ = dialog.Unadvise(cookie);
        if let Some(paths) = state.lock().unwrap().accepted.take() {
            return Ok(paths);
        }
        shown?;
        paths(&dialog.GetResults()?)
    }
}

fn path(item: &IShellItem) -> Result<PathBuf> {
    // SAFETY: GetDisplayName returns a task-allocated, NUL-terminated string.
    // Copy the native path before releasing it, without lossy conversion.
    unsafe {
        let raw = item.GetDisplayName(SIGDN_FILESYSPATH)?;
        let name = OsString::from_wide(raw.as_wide());
        CoTaskMemFree(Some(raw.0.cast()));
        Ok(name.into())
    }
}

fn paths(items: &IShellItemArray) -> Result<Vec<PathBuf>> {
    // SAFETY: the array owns its items for the duration of this enumeration.
    unsafe {
        (0..items.GetCount()?)
            .map(|i| path(&items.GetItemAt(i)?))
            .collect()
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
enum Action {
    #[default]
    Files,
    Here,
    Folders,
    Mixed,
}

fn action_for(items: &IShellItemArray) -> Result<Action> {
    // SAFETY: requested attributes refer only to the supplied selection.
    unsafe {
        if !items
            .GetAttributes(SIATTRIBFLAGS_OR, SFGAO_FOLDER)?
            .contains(SFGAO_FOLDER)
        {
            Ok(Action::Files)
        } else if items
            .GetAttributes(SIATTRIBFLAGS_AND, SFGAO_FOLDER)?
            .contains(SFGAO_FOLDER)
        {
            Ok(Action::Folders)
        } else {
            Ok(Action::Mixed)
        }
    }
}

fn selection(dialog: &IFileOpenDialog) -> Result<(Action, Option<IShellItemArray>)> {
    // SAFETY: used only inside a callback from this live dialog.
    unsafe {
        match dialog.GetSelectedItems() {
            Ok(items) if items.GetCount()? > 0 => {
                let action = action_for(&items)?;
                Ok((action, Some(items)))
            }
            Err(e) if dialog.GetCurrentSelection().is_ok() => Err(e),
            _ => {
                // Home and other virtual views have no local folder to add.
                path(&dialog.GetFolder()?)?;
                Ok((Action::Here, None))
            }
        }
    }
}

#[derive(Default)]
struct State {
    shown: Action,
    accepted: Option<Vec<PathBuf>>,
}

#[implement(IFileDialogEvents, IFileDialogControlEvents)]
struct Events {
    state: Arc<Mutex<State>>,
}

impl Events {
    fn update(&self, dialog: &IFileOpenDialog) -> Result<()> {
        let action = selection(dialog).map_or(Action::Files, |(kind, _)| kind);
        if self.state.lock().unwrap().shown == action {
            return Ok(());
        }
        let controls: IFileDialogCustomize = dialog.cast()?;
        // SAFETY: ADD was registered before Advise. Never hold a lock across
        // a COM call, as the shell can synchronously notify us again.
        unsafe {
            if action == Action::Files {
                controls.SetControlState(ADD, CDCS_INACTIVE)?;
            } else {
                let label = match action {
                    Action::Here => HSTRING::from(tr("このフォルダーを追加")),
                    Action::Folders => HSTRING::from(tr("選択フォルダーを追加")),
                    _ => HSTRING::from(tr("選択したファイルとフォルダーを追加")),
                };
                controls.SetControlLabel(ADD, &label)?;
                controls.SetControlState(ADD, CDCS_ENABLEDVISIBLE)?;
            }
        }
        self.state.lock().unwrap().shown = action;
        Ok(())
    }
}

#[allow(non_snake_case)]
impl IFileDialogControlEvents_Impl for Events {
    fn OnButtonClicked(&self, controls: Option<&IFileDialogCustomize>, id: u32) -> Result<()> {
        let Some(controls) = controls.filter(|_| id == ADD) else {
            return Ok(());
        };
        let dialog: IFileOpenDialog = controls.cast()?;
        let (action, items) = selection(&dialog)?;
        // Re-check at activation. A stale folder-selection click must never
        // silently add the entire directory after a selection change.
        if self.state.lock().unwrap().shown != action || action == Action::Files {
            return self.update(&dialog);
        }
        // SAFETY: the callback keeps the dialog live. Close supplies no
        // GetResults array, so copy the selected paths while it is open.
        unsafe {
            let selected = match items {
                Some(items) => paths(&items)?,
                None => vec![path(&dialog.GetFolder()?)?],
            };
            dialog.Close(S_OK)?;
            self.state.lock().unwrap().accepted = Some(selected);
        }
        Ok(())
    }
    fn OnItemSelected(&self, _: Option<&IFileDialogCustomize>, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn OnCheckButtonToggled(
        &self,
        _: Option<&IFileDialogCustomize>,
        _: u32,
        _: BOOL,
    ) -> Result<()> {
        Ok(())
    }
    fn OnControlActivating(&self, _: Option<&IFileDialogCustomize>, _: u32) -> Result<()> {
        Ok(())
    }
}

#[allow(non_snake_case)]
impl IFileDialogEvents_Impl for Events {
    fn OnFolderChange(&self, dialog: Option<&IFileDialog>) -> Result<()> {
        self.OnSelectionChange(dialog)
    }
    fn OnSelectionChange(&self, dialog: Option<&IFileDialog>) -> Result<()> {
        if let Some(dialog) = dialog {
            self.update(&dialog.cast()?)?;
        }
        Ok(())
    }
    fn OnFileOk(&self, _: Option<&IFileDialog>) -> Result<()> {
        Ok(())
    }
    fn OnFolderChanging(&self, _: Option<&IFileDialog>, _: Option<&IShellItem>) -> Result<()> {
        Ok(())
    }
    fn OnShareViolation(
        &self,
        _: Option<&IFileDialog>,
        _: Option<&IShellItem>,
    ) -> Result<FDE_SHAREVIOLATION_RESPONSE> {
        Ok(FDESVR_DEFAULT)
    }
    fn OnTypeChange(&self, _: Option<&IFileDialog>) -> Result<()> {
        Ok(())
    }
    fn OnOverwrite(
        &self,
        _: Option<&IFileDialog>,
        _: Option<&IShellItem>,
    ) -> Result<FDE_OVERWRITE_RESPONSE> {
        Ok(FDEOR_DEFAULT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::{
        core::HSTRING,
        Win32::UI::Shell::{SHCreateItemFromParsingName, SHCreateShellItemArrayFromShellItem},
    };

    #[test]
    fn event_sink_exposes_both_dialog_interfaces() {
        let events: IFileDialogEvents = Events {
            state: Default::default(),
        }
        .into();
        assert!(events.cast::<IFileDialogControlEvents>().is_ok());
    }

    #[test]
    fn shell_paths_and_folder_flags_without_showing_a_dialog() {
        let file = std::env::current_exe().unwrap();
        let folder = file.parent().unwrap();
        // SAFETY: all COM objects are dropped before releasing this apartment.
        unsafe {
            OleInitialize(None).unwrap();
            for (expected, action) in [(file.as_path(), Action::Files), (folder, Action::Folders)] {
                let name = HSTRING::from(expected.as_os_str());
                let item: IShellItem = SHCreateItemFromParsingName(&name, None).unwrap();
                let items: IShellItemArray = SHCreateShellItemArrayFromShellItem(&item).unwrap();
                assert_eq!(action_for(&items).unwrap(), action);
                assert_eq!(paths(&items).unwrap(), [expected]);
            }
            OleUninitialize();
        }
    }
}
