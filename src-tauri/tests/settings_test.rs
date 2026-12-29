use pdf_editor_lib::persistence::settings::{
    load_settings, save_settings, start_language, AppSettings, Theme,
};
use tempfile::TempDir;

#[tokio::test]
async fn settings_roundtrip() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");

    let settings = AppSettings {
        theme: Theme::Dark,
        ..AppSettings::default()
    };
    save_settings(&path, &settings).await.expect("save");

    let loaded = load_settings(&path).await.expect("load");
    assert_eq!(loaded.theme, Theme::Dark);
}

/// Version 1.1.x wrote two keys that no code reads any more.
#[tokio::test]
async fn settings_with_the_old_keys_still_load() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{"language":"sk","max_recent_files":20,"theme":"dark"}"#,
    )
    .unwrap();

    let loaded = load_settings(&path).await.expect("load");

    assert_eq!(loaded.theme, Theme::Dark);
}

#[tokio::test]
async fn start_language_returns_a_known_code() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    std::fs::write(&path, r#"{"start_language":"sk"}"#).unwrap();

    assert_eq!(start_language(&path).await.as_deref(), Some("sk"));
}

/// The setup writes only known codes. Anything else counts as absent, and
/// the read never touches the file.
#[tokio::test]
async fn start_language_ignores_an_unknown_code_and_a_damaged_file() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    for text in [
        r#"{"start_language":"xx"}"#,
        r#"{"start_language":"SK"}"#,
        r#"{"start_language":5}"#,
        r#"{"start_language":"sk""#,
        "",
    ] {
        std::fs::write(&path, text).unwrap();

        assert_eq!(start_language(&path).await, None, "for {text:?}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    }
}

#[tokio::test]
async fn start_language_does_not_create_a_missing_file() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");

    assert_eq!(start_language(&path).await, None);
    assert!(!path.exists());
}

#[tokio::test]
async fn settings_load_returns_default_when_missing() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("missing.json");
    let loaded = load_settings(&path).await.expect("default");
    assert_eq!(loaded.theme, Theme::System);
}

mod update_consent {
    use pdf_editor_lib::persistence::settings::{
        downloaded_ocr_languages, load_settings, save_settings, set_ocr_language_downloaded,
        set_skipped_version, set_update_check_enabled, set_update_notice_hidden,
        update_check_enabled, update_prefs, AppSettings, Theme, UpdatePrefs,
    };
    use std::path::{Path, PathBuf};
    use tempfile::TempDir;

    fn settings_file(tmp: &TempDir, text: &str) -> PathBuf {
        let path = tmp.path().join("settings.json");
        std::fs::write(&path, text).unwrap();
        path
    }

    const UNANSWERED_AND_ON: UpdatePrefs = UpdatePrefs {
        enabled: true,
        answered: false,
        skipped_version: None,
        notice_hidden: false,
    };
    /// A file that the app cannot use: off, and nobody is asked.
    const ANSWERED_AND_OFF: UpdatePrefs = UpdatePrefs {
        enabled: false,
        answered: true,
        skipped_version: None,
        notice_hidden: false,
    };

    /// Oracle: spec 6.3, the check is on when no value was saved, and the
    /// first-start line shows until the user answers.
    #[tokio::test]
    async fn unset_update_check_defaults_true_and_shows_line_once() {
        let tmp = TempDir::new().unwrap();
        let missing = tmp.path().join("missing.json");
        let path = settings_file(&tmp, r#"{"theme":"dark"}"#);

        assert_eq!(update_prefs(&missing).await, UNANSWERED_AND_ON);
        assert_eq!(update_prefs(&path).await, UNANSWERED_AND_ON);
        assert!(!missing.exists(), "a read creates no file");

        set_skipped_version(&path, Some("1.3.0".into()))
            .await
            .unwrap();
        assert_eq!(
            stored_json(&path),
            serde_json::json!({ "theme": "dark", "skipped_version": "1.3.0" }),
            "another key does not answer the question"
        );

        set_update_check_enabled(&path, true).await.unwrap();
        assert!(update_prefs(&path).await.answered);
        assert_eq!(
            stored_json(&path),
            serde_json::json!({
                "theme": "dark",
                "skipped_version": "1.3.0",
                "update_check_enabled": true,
            })
        );
    }

    /// Oracle: spec 6.3, "an install where the user saved a value keeps it".
    #[tokio::test]
    async fn saved_false_stays_false() {
        let tmp = TempDir::new().unwrap();
        let path = settings_file(&tmp, r#"{ "update_check_enabled": false }"#);

        assert_eq!(update_prefs(&path).await, ANSWERED_AND_OFF);
        assert!(!update_check_enabled(&path).await);
    }

    /// Damaged: no JSON, JSON that is no object, a wrong value type, a byte
    /// order mark. Each is off with no question, and no setter and no
    /// migration writes over the file.
    #[tokio::test]
    async fn damaged_settings_count_as_off() {
        for damaged in [
            "{ not json",
            "",
            "[]",
            "null",
            r#"{ "update_check_enabled": "yes" }"#,
            r#"{ "privacy_strict": true, "theme": 5 }"#,
            "\u{feff}{}",
        ] {
            let tmp = TempDir::new().unwrap();
            let path = settings_file(&tmp, damaged);

            assert_eq!(
                update_prefs(&path).await,
                ANSWERED_AND_OFF,
                "for {damaged:?}"
            );
            assert!(set_update_check_enabled(&path, true).await.is_err());
            assert!(set_skipped_version(&path, None).await.is_err());
            assert!(set_update_notice_hidden(&path, true).await.is_err());
            assert_eq!(std::fs::read_to_string(&path).unwrap(), damaged);
        }
    }

    /// A folder at the path: Windows refuses the read, and that is not the
    /// same as a missing file.
    #[tokio::test]
    async fn unreadable_settings_count_as_off() {
        let tmp = TempDir::new().unwrap();

        assert_eq!(update_prefs(tmp.path()).await, ANSWERED_AND_OFF);
        assert!(!update_check_enabled(tmp.path()).await);
    }

    /// Plan 119: the strict switch of 1.1.0 becomes a stored `false`.
    #[tokio::test]
    async fn privacy_strict_true_still_turns_check_off() {
        let tmp = TempDir::new().unwrap();
        let path = settings_file(&tmp, r#"{ "privacy_strict": true }"#);

        assert_eq!(update_prefs(&path).await, ANSWERED_AND_OFF);
        assert_eq!(
            stored_json(&path),
            serde_json::json!({ "update_check_enabled": false })
        );
    }

    /// `start_language` comes from the setup, `later_key` from a newer app.
    #[tokio::test]
    async fn start_language_round_trips_and_unknown_keys_survive_load() {
        let tmp = TempDir::new().unwrap();
        let path = settings_file(&tmp, r#"{"start_language":"de","later_key":[1,2]}"#);
        let loaded = load_settings(&path).await.unwrap();
        assert_eq!(loaded.start_language.as_deref(), Some("de"));

        set_update_notice_hidden(&path, true).await.unwrap();

        assert_eq!(
            stored_json(&path),
            serde_json::json!({
                "start_language": "de",
                "later_key": [1, 2],
                "update_notice_hidden": true,
            })
        );
    }

    #[tokio::test]
    async fn downloaded_ocr_languages_are_stored_once_and_removed() {
        let tmp = TempDir::new().unwrap();
        let path = settings_file(&tmp, r#"{"start_language":"de"}"#);

        for (code, downloaded) in [("fra", true), ("ita", true), ("fra", true)] {
            set_ocr_language_downloaded(&path, code, downloaded)
                .await
                .unwrap();
        }
        assert_eq!(downloaded_ocr_languages(&path).await, ["ita", "fra"]);

        set_ocr_language_downloaded(&path, "ita", false)
            .await
            .unwrap();
        set_ocr_language_downloaded(&path, "fra", false)
            .await
            .unwrap();

        assert_eq!(
            stored_json(&path),
            serde_json::json!({"start_language": "de"})
        );
    }

    #[tokio::test]
    async fn skipped_version_and_hidden_notice_can_be_cleared() {
        let tmp = TempDir::new().unwrap();
        let path = settings_file(
            &tmp,
            r#"{ "skipped_version": "1.3.0", "update_notice_hidden": true }"#,
        );
        assert_eq!(
            update_prefs(&path).await,
            UpdatePrefs {
                skipped_version: Some("1.3.0".into()),
                notice_hidden: true,
                ..UNANSWERED_AND_ON
            }
        );

        set_skipped_version(&path, None).await.unwrap();
        set_update_notice_hidden(&path, false).await.unwrap();

        assert_eq!(update_prefs(&path).await, UNANSWERED_AND_ON);
    }

    /// Mechanism M1, missed case: setters at the same time lose no value.
    /// Many rounds, because one round can be lucky without the lock.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_setters_keep_both_values() {
        let tmp = TempDir::new().unwrap();
        for round in 0..40 {
            let path = tmp.path().join(format!("settings-{round}.json"));
            let (skip, off, hide) = (path.clone(), path.clone(), path.clone());
            let skip =
                tokio::spawn(async move { set_skipped_version(&skip, Some("1.3.0".into())).await });
            let off = tokio::spawn(async move { set_update_check_enabled(&off, false).await });
            let hide = tokio::spawn(async move { set_update_notice_hidden(&hide, true).await });
            skip.await.unwrap().unwrap();
            off.await.unwrap().unwrap();
            hide.await.unwrap().unwrap();

            assert_eq!(
                stored_json(&path),
                serde_json::json!({
                    "skipped_version": "1.3.0",
                    "update_check_enabled": false,
                    "update_notice_hidden": true,
                }),
                "round {round}"
            );
        }
    }

    /// I1: the write goes through a rename, so a file that another program
    /// holds open stays whole and no temp file stays.
    #[cfg(windows)]
    #[tokio::test]
    async fn a_locked_settings_file_stays_whole_and_the_error_is_returned() {
        use std::os::windows::fs::OpenOptionsExt;
        const SHARE_READ: u32 = 1;
        let tmp = TempDir::new().unwrap();
        let path = settings_file(&tmp, r#"{"theme":"dark"}"#);
        let holder = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(SHARE_READ)
            .open(&path)
            .unwrap();

        let stored = set_update_check_enabled(&path, false).await;
        drop(holder);

        assert_eq!(stored.unwrap_err().root_cause().to_string(), "file_locked");
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            r#"{"theme":"dark"}"#
        );
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
    }

    #[tokio::test]
    async fn turning_consent_on_keeps_the_other_settings() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("settings.json");
        let dark = AppSettings {
            theme: Theme::Dark,
            ..AppSettings::default()
        };
        save_settings(&path, &dark).await.unwrap();

        set_update_check_enabled(&path, true)
            .await
            .expect("store consent");

        assert!(update_check_enabled(&path).await);
        assert_eq!(load_settings(&path).await.unwrap().theme, Theme::Dark);
    }

    #[tokio::test]
    async fn a_damaged_settings_file_reads_as_off_and_is_not_overwritten() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("settings.json");
        std::fs::write(&path, b"{ not json").unwrap();

        let stored = set_update_check_enabled(&path, true).await;

        assert!(stored.is_err());
        assert!(!update_check_enabled(&path).await);
        assert_eq!(std::fs::read(&path).unwrap(), b"{ not json");
    }

    fn stored_json(path: &Path) -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    #[tokio::test]
    async fn stored_privacy_strict_true_turns_consent_off_once_and_is_dropped() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("settings.json");
        std::fs::write(
            &path,
            br#"{ "theme": "dark", "update_check_enabled": true, "privacy_strict": true }"#,
        )
        .unwrap();

        assert!(!update_check_enabled(&path).await);
        let stored = stored_json(&path);
        assert_eq!(stored.get("privacy_strict"), None);
        assert_eq!(stored["theme"], "dark");

        set_update_check_enabled(&path, true).await.unwrap();

        assert!(update_check_enabled(&path).await, "the migration runs once");
    }

    #[tokio::test]
    async fn stored_privacy_strict_false_is_dropped_and_keeps_the_consent() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("settings.json");
        std::fs::write(
            &path,
            br#"{ "update_check_enabled": true, "privacy_strict": false }"#,
        )
        .unwrap();

        assert!(update_check_enabled(&path).await);
        assert_eq!(stored_json(&path).get("privacy_strict"), None);
    }

    #[tokio::test]
    async fn setting_the_consent_drops_privacy_strict_before_it_writes() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("settings.json");
        std::fs::write(&path, br#"{ "privacy_strict": true }"#).unwrap();

        set_update_check_enabled(&path, true).await.unwrap();

        assert!(update_check_enabled(&path).await);
        assert_eq!(stored_json(&path).get("privacy_strict"), None);
    }

    #[tokio::test]
    async fn new_settings_files_have_no_privacy_strict_key() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("settings.json");

        save_settings(&path, &AppSettings::default()).await.unwrap();

        assert_eq!(stored_json(&path).get("privacy_strict"), None);
    }

    #[tokio::test]
    async fn a_write_error_is_returned_not_swallowed() {
        let tmp = TempDir::new().unwrap();
        let blocker = tmp.path().join("not-a-dir");
        std::fs::write(&blocker, b"file").unwrap();

        let stored = set_update_check_enabled(&blocker.join("settings.json"), true).await;

        assert!(stored.is_err(), "writing under a file path must fail");
    }
}
