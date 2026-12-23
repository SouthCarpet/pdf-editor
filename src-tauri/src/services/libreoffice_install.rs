//! The LibreOffice button of Settings > Components (plan 177 A3, P2). It
//! runs the same `winget` call as the setup, only after a click, with no
//! console window. `tests/install_contract_test.rs` compares the arguments
//! with `packaging/pdf-editor.iss`.
//!
//! LibreOffice counts as installed when the app finds it afterwards, not when
//! winget reports success: winget also gives an error code when the version
//! that is there is the newest one.
use crate::util::install_detect::LIBREOFFICE_WINGET_ID;
use serde::Serialize;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// `LibreOfficeWingetArgs` of the setup. No `--silent`: winget then hides the
/// administrator prompt too, and the install fails for a normal user.
pub const WINGET_ARGS: [&str; 7] = [
    "install",
    "--id",
    LIBREOFFICE_WINGET_ID,
    "-e",
    "--disable-interactivity",
    "--accept-package-agreements",
    "--accept-source-agreements",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum LibreOfficeInstallStatus {
    Installed,
    /// This Windows has no winget (App Installer).
    NoWinget,
    /// Windows did not start winget; `detail` is its message.
    StartFailed,
    /// winget ended and the app does not find LibreOffice; `detail` is the
    /// exit code.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct LibreOfficeInstall {
    pub status: LibreOfficeInstallStatus,
    pub detail: Option<String>,
}

/// `winget.exe` of the current user, where the setup looks for it too.
pub fn winget_path() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    find_winget(Path::new(&local))
}

/// The file is an app execution alias: a link that only a process start can
/// follow, so `Path::exists` says no for it.
fn find_winget(local_app_data: &Path) -> Option<PathBuf> {
    let winget = local_app_data.join(r"Microsoft\WindowsApps\winget.exe");
    std::fs::symlink_metadata(&winget).is_ok().then_some(winget)
}

/// Runs winget through `run` (which gives its exit code) and then asks
/// `is_installed`.
pub fn install_with(
    winget: Option<PathBuf>,
    run: impl FnOnce(&Path, &[&str]) -> io::Result<Option<i32>>,
    is_installed: impl FnOnce() -> bool,
) -> LibreOfficeInstall {
    let Some(winget) = winget else {
        return outcome(LibreOfficeInstallStatus::NoWinget, None);
    };
    let code = match run(&winget, &WINGET_ARGS) {
        Ok(code) => code,
        Err(error) => {
            return outcome(
                LibreOfficeInstallStatus::StartFailed,
                Some(error.to_string()),
            )
        }
    };
    tracing::info!(target: "libreoffice", "winget exit code {code:?}");
    if is_installed() {
        return outcome(LibreOfficeInstallStatus::Installed, None);
    }
    outcome(
        LibreOfficeInstallStatus::Failed,
        code.map(|code| code.to_string()),
    )
}

fn outcome(status: LibreOfficeInstallStatus, detail: Option<String>) -> LibreOfficeInstall {
    LibreOfficeInstall { status, detail }
}

/// Starts `program` with no console window and waits for its end.
pub fn run_hidden(program: &Path, args: &[&str]) -> io::Result<Option<i32>> {
    let mut command = Command::new(program);
    command.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    Ok(command.status()?.code())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const WINGET: &str = r"C:\fake\winget.exe";

    fn install(exit: io::Result<Option<i32>>, installed_after: bool) -> LibreOfficeInstall {
        install_with(Some(WINGET.into()), |_, _| exit, || installed_after)
    }

    #[test]
    fn install_starts_winget_once_with_the_arguments_of_the_setup() {
        let calls = RefCell::new(Vec::new());

        install_with(
            Some(WINGET.into()),
            |program, args| {
                calls
                    .borrow_mut()
                    .push((program.to_path_buf(), args.join(" ")));
                Ok(Some(0))
            },
            || true,
        );

        assert_eq!(
            calls.into_inner(),
            [(
                PathBuf::from(WINGET),
                "install --id TheDocumentFoundation.LibreOffice -e --disable-interactivity \
                 --accept-package-agreements --accept-source-agreements"
                    .to_owned()
            )]
        );
    }

    #[test]
    fn install_without_winget_starts_nothing_and_says_so() {
        let result = install_with(None, |_, _| panic!("nothing may start"), || false);

        assert_eq!(result, outcome(LibreOfficeInstallStatus::NoWinget, None));
    }

    #[test]
    fn install_reports_the_message_of_windows_when_winget_does_not_start() {
        let result = install(Err(io::Error::other("blocked by policy")), false);

        assert_eq!(
            result,
            outcome(
                LibreOfficeInstallStatus::StartFailed,
                Some("blocked by policy".into())
            )
        );
    }

    #[test]
    fn install_reports_the_exit_code_when_libreoffice_is_still_absent() {
        assert_eq!(
            install(Ok(Some(-1978335212)), false),
            outcome(LibreOfficeInstallStatus::Failed, Some("-1978335212".into()))
        );
    }

    /// Exit code 0 alone is no proof.
    #[test]
    fn install_with_exit_code_0_and_no_libreoffice_is_a_failure() {
        assert_eq!(
            install(Ok(Some(0)), false).status,
            LibreOfficeInstallStatus::Failed
        );
    }

    /// winget: "no newer version is available" is an error code.
    #[test]
    fn install_with_an_error_code_counts_when_libreoffice_is_there() {
        assert_eq!(
            install(Ok(Some(-1978335189)), true),
            outcome(LibreOfficeInstallStatus::Installed, None)
        );
    }

    #[test]
    fn find_winget_looks_in_the_windows_apps_folder_of_the_user() {
        let local = tempfile::tempdir().unwrap();
        assert_eq!(find_winget(local.path()), None);

        let winget = local.path().join(r"Microsoft\WindowsApps\winget.exe");
        std::fs::create_dir_all(winget.parent().unwrap()).unwrap();
        std::fs::write(&winget, "").unwrap();

        assert_eq!(find_winget(local.path()), Some(winget));
    }
}
