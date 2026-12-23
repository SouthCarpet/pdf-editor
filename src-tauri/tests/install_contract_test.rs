//! The Inno setup and the app find installs with the same constants
//! (docs/install-contract.md). These tests fail when they drift apart.
use pdf_editor_lib::util::install_detect::{packed_guid, INNO_APP_ID, MSI_UPGRADE_CODE};
use std::path::Path;

fn repo_file(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

#[test]
fn setup_app_id_matches_the_detection_constant() {
    let iss = repo_file("packaging/pdf-editor.iss");

    assert!(
        iss.contains(r#"#define AppIdGuid "77A403B7-BE43-4976-BB7B-4C0CE4E8D7CA""#),
        "pdf-editor.iss AppIdGuid differs from INNO_APP_ID"
    );
    assert_eq!(INNO_APP_ID, "{77A403B7-BE43-4976-BB7B-4C0CE4E8D7CA}");
}

#[test]
fn setup_looks_up_the_same_packed_msi_upgrade_code() {
    let iss = repo_file("packaging/pdf-editor.iss");
    let packed = packed_guid(MSI_UPGRADE_CODE).expect("MSI_UPGRADE_CODE is a GUID");

    assert!(
        iss.contains(&format!("MsiUpgradeCodePacked = '{packed}';")),
        "pdf-editor.iss MsiUpgradeCodePacked differs from packed MSI_UPGRADE_CODE {packed}"
    );
}

#[test]
fn msi_upgrade_code_matches_tauri_conf() {
    let conf: serde_json::Value =
        serde_json::from_str(&repo_file("src-tauri/tauri.conf.json")).expect("tauri.conf.json");
    let configured = conf["bundle"]["windows"]["wix"]["upgradeCode"]
        .as_str()
        .expect("bundle.windows.wix.upgradeCode");

    assert_eq!(
        format!("{{{}}}", configured.to_ascii_uppercase()),
        MSI_UPGRADE_CODE
    );
}

/// Reads `packaging/pdf-editor.iss` as text. No agent runs a setup, so these
/// tests check what the script says, not what Windows then does.
mod script {
    use super::repo_file;
    use std::collections::BTreeMap;

    pub type Entry = BTreeMap<String, String>;

    pub struct SetupScript {
        text: String,
    }

    impl SetupScript {
        /// The script without its comment lines.
        pub fn load() -> Self {
            let text = repo_file("packaging/pdf-editor.iss")
                .lines()
                .filter(|line| {
                    let line = line.trim_start();
                    !line.starts_with("//") && !line.starts_with(';')
                })
                .collect::<Vec<_>>()
                .join("\n");
            Self { text }
        }

        pub fn section(&self, name: &str) -> &str {
            let rest = self
                .text
                .split(&format!("\n[{name}]\n"))
                .nth(1)
                .unwrap_or_else(|| panic!("no section [{name}]"));
            rest.split("\n[").next().unwrap_or(rest)
        }

        pub fn code(&self) -> &str {
            self.section("Code")
        }

        /// The value of `key=` in `[Setup]`.
        pub fn directive(&self, key: &str) -> &str {
            self.section("Setup")
                .lines()
                .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
                .unwrap_or_else(|| panic!("no {key} in [Setup]"))
        }

        /// The entries of a section with parameters (`Name: "x"; Flags: y`).
        pub fn entries(&self, section: &str) -> Vec<Entry> {
            self.section(section)
                .lines()
                .filter(|line| line.contains(": "))
                .map(|line| {
                    line.split("; ")
                        .map(|part| {
                            let (key, value) = part.split_once(": ").expect("Key: value");
                            (key.to_owned(), value.trim().trim_matches('"').to_owned())
                        })
                        .collect()
                })
                .collect()
        }

        pub fn entry(&self, section: &str, name: &str) -> Entry {
            self.entries(section)
                .into_iter()
                .find(|entry| entry.get("Name").is_some_and(|n| n == name))
                .unwrap_or_else(|| panic!("no {name} in [{section}]"))
        }

        /// Every top-level function and procedure: name and text.
        pub fn blocks(&self) -> Vec<(String, String)> {
            let mut blocks: Vec<(String, String)> = Vec::new();
            for line in self.code().lines() {
                let head = line
                    .strip_prefix("function ")
                    .or_else(|| line.strip_prefix("procedure "));
                if let Some(head) = head {
                    let name = head.split(['(', ';', ':']).next().unwrap_or(head);
                    blocks.push((name.to_owned(), String::new()));
                } else if let Some((_, body)) = blocks.last_mut() {
                    body.push_str(line.trim());
                    body.push(' ');
                }
            }
            blocks
        }

        pub fn block(&self, name: &str) -> String {
            self.blocks()
                .into_iter()
                .find_map(|(block, body)| (block == name).then_some(body))
                .unwrap_or_else(|| panic!("no {name} in [Code]"))
        }

        /// The blocks whose text has `text`, in the order of the script.
        pub fn callers_of(&self, text: &str) -> Vec<String> {
            self.blocks()
                .into_iter()
                .filter_map(|(name, body)| body.contains(text).then_some(name))
                .collect()
        }

        /// The right side of the only `Result :=` of a function.
        pub fn result_of(&self, function: &str) -> String {
            let body = self.block(function);
            let results: Vec<&str> = body.split("Result := ").skip(1).collect();
            assert_eq!(results.len(), 1, "{function} sets Result once");
            results[0]
                .split(';')
                .next()
                .unwrap_or_default()
                .trim()
                .to_owned()
        }

        /// Evaluates `A and (not B) and C()`. A name that `facts` does not
        /// hold is the function of that name in the script. Anything else
        /// that is not a plain conjunction fails the test.
        pub fn holds(&self, expression: &str, facts: &[(&str, bool)]) -> bool {
            assert!(
                !expression.contains(" or "),
                "not a conjunction: {expression}"
            );
            expression.split(" and ").all(|term| {
                let term = term.trim().trim_start_matches('(');
                let (wanted, name) = match term.strip_prefix("not ") {
                    Some(name) => (false, name),
                    None => (true, term),
                };
                let name = name.trim_end_matches(['(', ')']);
                let value = facts
                    .iter()
                    .find_map(|(fact, value)| (*fact == name).then_some(*value))
                    .unwrap_or_else(|| self.holds(&self.result_of(name), facts));
                value == wanted
            })
        }
    }
}

/// The setup of plan 177 A2: one page of choices, a silent update, no
/// message box in the install flow.
mod setup_flow {
    use super::script::{Entry, SetupScript};
    use pdf_editor_lib::persistence::settings::{
        load_settings, update_check_effective, START_LANGUAGES,
    };
    use pdf_editor_lib::util::paths::settings_file;
    use std::path::PathBuf;

    fn flags(entry: &Entry) -> Vec<&str> {
        entry
            .get("Flags")
            .map(|flags| flags.split(' ').collect())
            .unwrap_or_default()
    }

    /// The text of a constant `Name = '...';` in `[Code]`.
    fn constant(script: &SetupScript, name: &str) -> String {
        let start = format!("  {name} = '");
        script
            .code()
            .lines()
            .find_map(|line| line.strip_prefix(&start)?.strip_suffix("';"))
            .unwrap_or_else(|| panic!("no constant {name}"))
            .to_owned()
    }

    #[test]
    fn setup_is_english_only() {
        let script = SetupScript::load();

        assert_eq!(
            script.section("Languages").trim(),
            r#"Name: "english"; MessagesFile: "compiler:Default.isl""#
        );
        assert_eq!(script.directive("ShowLanguageDialog"), "no");
        assert!(!script.section("CustomMessages").contains("slovak."));
    }

    #[test]
    fn no_exec_uses_sw_show() {
        let script = SetupScript::load();
        let code = script.code();

        assert!(!code.contains("SW_SHOW"));
        assert_eq!(
            code.matches("Exec(").count(),
            code.matches("SW_HIDE").count()
        );
    }

    /// Oracle: controller call 3 of the plan. The old-MSI refusal stands
    /// before the wizard; the uninstaller has no pages.
    #[test]
    fn install_flow_has_no_message_box() {
        let script = SetupScript::load();

        assert_eq!(
            script.callers_of("MsgBox("),
            ["RefuseOldMsi", "UninstallDataParts", "RemoveUserData"]
        );
    }

    #[test]
    fn tasks_page_has_all_choices() {
        let script = SetupScript::load();
        let tasks = script.entries("Tasks");
        let names: Vec<&str> = tasks.iter().map(|task| task["Name"].as_str()).collect();

        assert_eq!(
            names,
            [
                "desktopicon",
                "startmenu",
                "ocr",
                r"ocr\slk",
                r"ocr\ces",
                r"ocr\deu",
                r"ocr\pol",
                "libreoffice",
                "webview2",
            ]
        );
        for task in &tasks {
            assert_eq!(
                flags(task),
                Vec::<&str>::new(),
                "{} is ticked",
                task["Name"]
            );
        }
        let start_menu = script.entry("Icons", r"{autoprograms}\PDF Editor");
        assert_eq!(start_menu["Tasks"], "startmenu");
        assert_eq!(start_menu["AppUserModelID"], "com.pdfeditor.app");
        let desktop = script.entry("Icons", r"{autodesktop}\PDF Editor");
        assert_eq!(desktop["Tasks"], "desktopicon");
        assert_eq!(
            script.callers_of("SelectTasksPage"),
            ["AddStartLanguageBox"]
        );
    }

    /// An update keeps the earlier choice; the page stays away.
    #[test]
    fn update_shows_no_tasks_page_and_keeps_the_earlier_tasks() {
        let script = SetupScript::load();

        assert_eq!(script.directive("UsePreviousTasks"), "yes");
        assert_eq!(
            script.result_of("ShouldSkipPage"),
            "ExistingInstallFound and (PageID = wpSelectTasks)"
        );
    }

    /// Inno removes a file or a shortcut of a task at uninstall unless a flag
    /// says otherwise.
    #[test]
    fn every_shortcut_goes_away_at_uninstall() {
        let script = SetupScript::load();

        for icon in script.entries("Icons") {
            assert_eq!(flags(&icon), Vec::<&str>::new(), "{}", icon["Name"]);
        }
    }

    /// The `[Run]` entries that start the app: (count, one is on the Finished
    /// page). Flags as in the Inno help, "[Run] & [UninstallRun] sections".
    fn starts(silent: bool, existing: bool, webview2: bool) -> (usize, bool) {
        let script = SetupScript::load();
        let facts = [
            ("WizardSilent", silent),
            ("ExistingInstallFound", existing),
            ("DependenciesReady", webview2),
        ];
        let started: Vec<Entry> = script
            .entries("Run")
            .into_iter()
            .inspect(|entry| assert_eq!(entry["Filename"], r"{app}\pdf-editor.exe"))
            .filter(|entry| !(silent && flags(entry).contains(&"skipifsilent")))
            .filter(|entry| script.holds(&entry["Check"], &facts))
            .collect();
        let on_finished_page = started.iter().any(|e| flags(e).contains(&"postinstall"));
        (started.len(), on_finished_page)
    }

    #[test]
    fn update_run_entry_starts_app_when_silent() {
        let script = SetupScript::load();
        let run = script.entries("Run");

        assert_eq!(run.len(), 2);
        assert_eq!(flags(&run[0]), ["postinstall", "nowait", "skipifsilent"]);
        assert_eq!(run[0]["Check"], "CanLaunch");
        assert_eq!(flags(&run[1]), ["nowait"]);
        assert_eq!(run[1]["Check"], "SilentUpdateLaunch");
        assert_eq!(starts(true, true, true), (1, false));
    }

    /// M7, false alarms.
    #[test]
    fn silent_first_install_starts_nothing_and_an_interactive_run_starts_once() {
        assert_eq!(
            starts(true, false, true),
            (0, false),
            "silent first install"
        );
        assert_eq!(starts(false, false, true), (1, true), "first install");
        assert_eq!(starts(false, true, true), (1, true), "interactive update");
        assert_eq!(starts(false, true, false), (0, false), "no WebView2");
        assert_eq!(starts(true, true, false), (0, false), "silent, no WebView2");
    }

    #[test]
    fn libreoffice_and_settings_write_never_run_on_update() {
        let script = SetupScript::load();
        let update = [
            ("ExistingInstallFound", true),
            ("WizardSilent", false),
            ("LibreOfficeInstalled", false),
        ];
        let write = script.block("WriteStartLanguage");
        let guard = write
            .find("if ExistingInstallFound then Exit;")
            .expect("WriteStartLanguage leaves on an update");

        assert!(guard < write.find("ForceDirectories(").expect("folder"));
        assert!(guard < write.find("SaveStringToFile(").expect("write"));
        assert_eq!(
            script.callers_of("SaveStringToFile("),
            ["WriteStartLanguage"]
        );
        assert!(!script.holds(&script.result_of("OffersLibreOffice"), &update));
    }

    /// WebView2 comes only with its ticked task, in an interactive first
    /// install where it is missing.
    #[test]
    fn webview2_install_runs_only_as_the_ticked_task_of_a_first_install() {
        let script = SetupScript::load();
        let offered = |existing, silent, ready| {
            script.holds(
                &script.result_of("OffersWebView2"),
                &[
                    ("ExistingInstallFound", existing),
                    ("WizardSilent", silent),
                    ("DependenciesReady", ready),
                    ("'{#WebView2Check}' <> 'skip'", true),
                ],
            )
        };

        assert!(offered(false, false, false), "first install, missing");
        assert!(!offered(true, false, false), "update");
        assert!(!offered(false, true, false), "silent first install");
        assert!(!offered(false, false, true), "WebView2 is there");
        assert_eq!(script.entry("Tasks", "webview2")["Check"], "OffersWebView2");
        assert!(script.block("InstallWebView2").contains(
            "if OffersWebView2() and WizardIsTaskSelected('webview2') then \
             DependenciesReady := RunWebView2Bootstrapper();"
        ));
        assert_eq!(
            script.callers_of("RunWebView2Bootstrapper()"),
            ["InstallWebView2"]
        );
    }

    /// Both rules of 1.1.0 stay: `docs/install-contract.md`, "Behaviour when
    /// the setup starts".
    #[test]
    fn silent_setup_stops_before_files_without_webview2_and_on_a_downgrade() {
        let script = SetupScript::load();
        let start = script.block("InitializeSetup");

        assert!(start.contains("if not AcceptExistingInstall() then Exit;"));
        assert!(start.contains(
            "Result := DependenciesReady or (not WizardSilent) or ('{#WebView2Check}' = 'skip');"
        ));
        assert!(script
            .block("AcceptExistingInstall")
            .contains("Result := (Cmp <= 0) or (not WizardSilent);"));
    }

    /// Codes: `START_LANGUAGES`. Windows language numbers: MS-LCID, primary
    /// identifiers.
    #[test]
    fn start_language_list_matches_app_locales() {
        let script = SetupScript::load();
        let list = script.block("AddStartLanguageBox");
        let codes: Vec<&str> = list
            .split("AddStartLanguage('")
            .skip(1)
            .filter_map(|call| call.split('\'').next())
            .collect();
        let windows = script.block("WindowsLanguageCode");

        assert_eq!(codes, START_LANGUAGES);
        assert_eq!(windows.matches("Result := ").count(), 10);
        assert!(windows.contains("begin Result := 'en-GB'; case GetUILanguage and $3FF of"));
        assert!(windows.contains("$09: if GetUILanguage = $0409 then Result := 'en-US';"));
        for (primary, code) in [
            ("$05", "cs"),
            ("$07", "de"),
            ("$0A", "es"),
            ("$0C", "fr"),
            ("$10", "it"),
            ("$15", "pl"),
            ("$16", "pt"),
            ("$1B", "sk"),
        ] {
            assert!(
                windows.contains(&format!("{primary}: Result := '{code}';")),
                "{code}"
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn setup_settings_path_matches_app_path() {
        let script = SetupScript::load();
        let roaming = std::env::var("APPDATA").expect("APPDATA");
        let path = constant(&script, "SettingsFile").replace("{userappdata}", &roaming);

        assert_eq!(PathBuf::from(path), settings_file().expect("app path"));
        assert!(script
            .block("WriteStartLanguage")
            .contains("Target := ExpandConstant(SettingsFile);"));
    }

    /// M6, missed case: the exact bytes of the script, for every language,
    /// through the app's own reader. It cannot prove that Inno writes these
    /// bytes. Inno help, `SaveStringToFile`: the text is an `AnsiString`,
    /// written as it is; only the UTF-8 function adds a BOM.
    #[tokio::test]
    async fn setup_seed_file_loads_in_the_app() {
        let script = SetupScript::load();
        let template = constant(&script, "SettingsText");
        let write = script.block("WriteStartLanguage");
        let folder = tempfile::tempdir().expect("temp folder");
        let path = folder.path().join("settings.json");

        assert!(write.contains(
            "SaveStringToFile(Draft, FmtMessage(SettingsText, [StartLanguageCode()]), False)"
        ));
        for code in START_LANGUAGES {
            std::fs::write(&path, template.replace("%1", code)).expect("seed");
            let settings = load_settings(&path).await.expect("the app reads the seed");

            assert_eq!(settings.start_language.as_deref(), Some(code));
            assert_eq!(
                settings.update_check_enabled, None,
                "first-start line shows"
            );
            assert!(update_check_effective(&settings));
        }
    }

    /// M6, false alarm: an existing file stays byte for byte. The write goes
    /// to a second name; Inno help, `RenameFile`: "if a file called NewName
    /// already exists, it returns False".
    #[test]
    fn setup_seed_never_replaces_an_existing_settings_file() {
        let script = SetupScript::load();
        let write = script.block("WriteStartLanguage");
        let exists = write
            .find("if FileExists(Target) then")
            .expect("WriteStartLanguage looks for the file");

        assert!(write[exists..].contains("Exit;"));
        assert!(exists < write.find("SaveStringToFile(Draft, ").expect("draft"));
        assert!(write.contains("RenameFile(Draft, Target)"));
        assert!(!write.contains("DeleteFile(Target)"));
        assert!(!write.contains("SaveStringToFile(Target"));
    }
}

mod libreoffice {
    use super::repo_file;
    use super::script::SetupScript;
    use pdf_editor_lib::services::libreoffice_install::WINGET_ARGS;
    use pdf_editor_lib::util::install_detect::{
        Hive, LIBREOFFICE_DOWNLOAD_URL, LIBREOFFICE_KEYS, LIBREOFFICE_WINGET_ID, SOFFICE_EXE,
    };

    #[test]
    fn setup_reads_the_same_registry_keys_as_the_app() {
        let iss = repo_file("packaging/pdf-editor.iss");

        for (hive, key) in LIBREOFFICE_KEYS {
            let root = match hive {
                Hive::LocalMachine => "HKLM64",
                Hive::CurrentUser => "HKCU",
            };
            let call = format!("LibreOfficeUnder({root}, '{key}')");
            assert!(iss.contains(&call), "pdf-editor.iss lacks {call}");
        }
        assert_eq!(
            iss.matches("LibreOfficeUnder(HK").count(),
            LIBREOFFICE_KEYS.len()
        );
        assert!(iss.contains(&format!("SofficeExe = '{SOFFICE_EXE}';")));
    }

    /// winget runs with the exact arguments of `docs/install-contract.md`,
    /// "LibreOffice". `--silent` is not one of them: winget then starts
    /// `msiexec /quiet`, which also hides the administrator prompt, and the
    /// install fails for a normal user.
    #[test]
    fn setup_installs_the_same_winget_package_and_names_the_same_page() {
        let iss = repo_file("packaging/pdf-editor.iss");

        assert!(iss.contains(&format!(
            "LibreOfficeDownloadUrl = '{LIBREOFFICE_DOWNLOAD_URL}';"
        )));
        assert!(iss.contains(&format!(
            "LibreOfficeWingetArgs = 'install --id {LIBREOFFICE_WINGET_ID} -e \
             --disable-interactivity --accept-package-agreements --accept-source-agreements';"
        )));
    }

    /// The Install button of Settings starts winget as the setup does. No
    /// argument holds a space, so the words of the constant are the array.
    #[test]
    fn install_button_uses_the_winget_arguments_of_the_setup() {
        let script = SetupScript::load();
        let line = script
            .code()
            .lines()
            .find_map(|line| line.strip_prefix("  LibreOfficeWingetArgs = '"))
            .and_then(|rest| rest.strip_suffix("';"))
            .expect("the constant LibreOfficeWingetArgs")
            .to_owned();

        assert_eq!(WINGET_ARGS.to_vec(), line.split(' ').collect::<Vec<&str>>());
    }

    #[test]
    fn setup_opens_no_page_and_no_command_shell() {
        let iss = repo_file("packaging/pdf-editor.iss").to_ascii_lowercase();

        assert!(!iss.contains("{cmd}"));
        assert!(!iss.contains("cmd.exe"));
        assert!(!iss.contains("shellexec"));
    }

    /// M8, false alarm. Oracle: controller call 8 and spec 6.2 of plan 177.
    #[test]
    fn libreoffice_task_exists_only_in_an_interactive_first_install_without_it() {
        let script = SetupScript::load();
        let offered = |existing, silent, installed| {
            script.holds(
                &script.result_of("OffersLibreOffice"),
                &[
                    ("ExistingInstallFound", existing),
                    ("WizardSilent", silent),
                    ("LibreOfficeInstalled", installed),
                ],
            )
        };

        assert!(offered(false, false, false), "first install, missing");
        assert!(!offered(true, false, false), "interactive update");
        assert!(!offered(true, true, false), "silent update");
        assert!(!offered(false, true, false), "silent first install");
        assert!(!offered(false, false, true), "LibreOffice is there");
        assert_eq!(
            script.entry("Tasks", "libreoffice")["Check"],
            "OffersLibreOffice"
        );
    }

    /// M8, missed case and false alarm: one hidden winget call, only behind
    /// the ticked task. The test reads the script; it cannot prove that
    /// winget shows no window (`docs/release-checklist.md`).
    #[test]
    fn libreoffice_install_is_one_hidden_call_behind_the_ticked_task() {
        let script = SetupScript::load();
        let install = script.block("InstallLibreOffice");
        let guard = install
            .find("if not (OffersLibreOffice() and WizardIsTaskSelected('libreoffice')) then Exit;")
            .expect("InstallLibreOffice leaves when the task is not offered or not ticked");
        let winget = install
            .find("Exec(Winget, LibreOfficeWingetArgs, '', SW_HIDE, ewWaitUntilTerminated, ResultCode)")
            .expect("hidden winget call that waits");

        assert!(guard < winget);
        assert_eq!(script.code().matches("LibreOfficeWingetArgs,").count(), 1);
        assert_eq!(script.callers_of("InstallLibreOffice"), ["CurStepChanged"]);
    }

    /// M8, missed case: no winget, winget that does not start and a non-zero
    /// exit code all reach the Finished page and the log.
    #[test]
    fn libreoffice_failure_goes_to_the_finished_page_and_the_log() {
        let script = SetupScript::load();
        let install = script.block("InstallLibreOffice");

        for message in [
            "LibreOfficeNoWinget",
            "LibreOfficeStartFailed",
            "LibreOfficeExitCode",
        ] {
            assert!(
                install.contains(&format!("CustomMessage('{message}')")),
                "{message}"
            );
        }
        assert!(install.contains(
            "AddFinishedNote(Reason + ' ' + FmtMessage(CustomMessage('LibreOfficeLater'), [LibreOfficeDownloadUrl]))"
        ));
        let note = script.block("AddFinishedNote");
        assert!(note.contains("Log("));
        assert!(note.contains("FinishedNotes := FinishedNotes"));
        let page = script.block("CurPageChanged");
        assert!(page.contains("CurPageID = wpFinished"));
        assert!(page.contains("FinishedNotes"));
    }
}

mod uninstall {
    use super::repo_file;
    use pdf_editor_lib::util::uninstall_data::{
        EXIT_REFUSED, FLAG, PART_APP_DATA, PART_SIGNATURES, SIGNATURES_DIR, TAURI_IDENTIFIER,
    };

    #[test]
    fn uninstaller_passes_the_flag_and_parts_the_app_reads() {
        let iss = repo_file("packaging/pdf-editor.iss");

        assert!(iss.contains(&format!("RemoveDataFlag = '{FLAG}';")));
        assert!(iss.contains(&format!("RemoveDataRefusedCode = {EXIT_REFUSED};")));
        assert!(iss.contains(&format!("RemoveAppDataPart = ' {PART_APP_DATA}';")));
        assert!(iss.contains(&format!("RemoveSignaturesPart = ' {PART_SIGNATURES}';")));
        assert!(iss.contains(&format!(
            r"{{userappdata}}\{TAURI_IDENTIFIER}\{SIGNATURES_DIR}"
        )));
    }

    #[test]
    fn silent_uninstall_exits_before_any_question() {
        let iss = repo_file("packaging/pdf-editor.iss");
        let step = iss
            .split("procedure CurUninstallStepChanged")
            .nth(1)
            .expect("CurUninstallStepChanged in pdf-editor.iss");
        let silent = step.find("if UninstallSilent then").expect("silent guard");
        let ask = step.find("UninstallDataParts()").expect("questions");

        assert!(silent < ask);
    }

    #[test]
    fn both_questions_default_to_no() {
        let iss = repo_file("packaging/pdf-editor.iss");
        let parts = iss
            .split("function UninstallDataParts(): String;")
            .nth(1)
            .and_then(|rest| rest.split("\nend;").next())
            .expect("UninstallDataParts in pdf-editor.iss");

        assert_eq!(parts.matches("MB_YESNO or MB_DEFBUTTON2").count(), 2);
    }

    #[test]
    fn tauri_identifier_matches_tauri_conf() {
        let conf: serde_json::Value =
            serde_json::from_str(&repo_file("src-tauri/tauri.conf.json")).unwrap();

        assert_eq!(conf["identifier"], TAURI_IDENTIFIER);
    }
}
