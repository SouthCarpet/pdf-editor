//! Oracles: the controller calls 33 to 36 of plan 177 A5 (what the list says
//! and what it never does), RFC 5280 4.2.1.3 (`keyUsage`), RFC 5480 2.1.1
//! (the names of the curves) and X.690 11.5 (DER writes no default value).
//! The names and the dates are the ones that the test puts into a
//! certificate.
use super::super::tests::identity::{store_with_no_keys, Identity, Plan, ECDSA, RSA};
use super::super::tests::shelf::{KeyLog, Shelf};
use super::*;
use chrono::TimeZone;
use der::asn1::{Any, OctetString};
use der::oid::db::rfc5912::{ID_CE_KEY_USAGE, SECP_384_R_1};
use der::Encode;
use std::path::Path;
use x509_cert::ext::pkix::{KeyUsage, KeyUsages};
use x509_cert::ext::Extension;

fn today() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 27, 12, 0, 0).unwrap()
}

fn named(name: &'static str) -> Identity {
    Identity::self_signed(&Plan { name, ..RSA })
}

fn with_years(name: &'static str, years: (u16, u16)) -> Identity {
    Identity::self_signed(&Plan { name, years, ..RSA })
}

fn with_usage(identity: Identity, usage: KeyUsages, critical: bool) -> Identity {
    let value = KeyUsage(usage.into()).to_der().unwrap();
    identity.with(|content| {
        content.extensions = Some(vec![Extension {
            extn_id: ID_CE_KEY_USAGE,
            critical,
            extn_value: OctetString::new(value).unwrap(),
        }]);
    })
}

/// X.690, 11.5: DER does not write `critical` when it is false. This
/// certificate writes it.
fn not_in_der() -> Identity {
    let identity = with_usage(named("CN=Test Form"), KeyUsages::DigitalSignature, true);
    let mut der = identity.der();
    let key_usage_critical = [0x55, 0x1D, 0x0F, 0x01, 0x01, 0xFF];
    let at = der.windows(6).position(|part| part == key_usage_critical);
    der[at.unwrap() + 5] = 0;
    identity.with_der(&der)
}

fn with_a_p384_key() -> Identity {
    Identity::self_signed(&ECDSA).with(|content| {
        let curve = Any::encode_from(&SECP_384_R_1).unwrap();
        content.subject_public_key_info.algorithm.parameters = Some(curve);
    })
}

fn names(list: &[CertificateInfo]) -> Vec<&str> {
    list.iter().map(|entry| entry.name.as_str()).collect()
}

fn problem(identity: &Identity) -> Option<CertificateProblem> {
    let list = Shelf::of(&[identity]).certificates.list(today());
    assert_eq!(list.len(), 1);
    list[0].problem
}

/// Controller call 34. The second key names a container that does not exist,
/// as the certificate of a card that is not there does: a list that opens the
/// key loses this certificate or asks for the card.
#[test]
fn the_certificate_list_opens_no_key() {
    let away = Identity::self_signed(&ECDSA).store_that_names_a_container();
    let shelf = Shelf::full();
    let log = Rc::new(KeyLog::default());
    let with_card = Certificates::new(Some(away), None, Rc::clone(&log) as Rc<dyn KeyCalls>);

    let on_the_pc = shelf.certificates.list(today());
    let on_a_card = with_card.list(today());

    assert_eq!(on_the_pc.len(), 4);
    assert_eq!(names(&on_a_card), ["Test ECDSA"]);
    assert_eq!([shelf.keys.opened.get(), log.opened.get()], [0, 0]);
    assert_eq!([shelf.keys.signed.get(), log.signed.get()], [0, 0]);
}

/// Two certificates of one person have one name.
#[test]
fn the_certificate_is_found_by_its_hash() {
    let old = with_years("CN=Test Person", (2020, 2030));
    let new = with_years("CN=Test Person", (2020, 2040));
    let shelf = Shelf::of(&[&old, &new]);

    for wanted in [&old, &new] {
        let hash = format!("{:x}", Sha256::digest(wanted.der()));

        let found = shelf.certificates.signing_certificate(&hash, None).unwrap();

        assert!(found.chain()[0] == wanted.der(), "another certificate");
    }
}

/// Somebody took the certificate out of Windows after the user saw the list.
#[test]
fn a_certificate_that_is_gone_is_not_replaced_by_another_one() {
    let gone = with_years("CN=Test Person", (2020, 2030));
    let hash = Shelf::of(&[&gone]).hash("Test Person");
    let still_there = with_years("CN=Test Person", (2020, 2040));
    let shelf = Shelf::of(&[&still_there]);

    let error = shelf.certificates.signing_certificate(&hash, None);

    let error = error.err().expect("no certificate");
    assert!(matches!(error, PadesError::CertificateGone), "{error}");
}

#[test]
fn a_store_with_no_certificate_gives_an_empty_list() {
    let nothing = Certificates::new(None, None, Rc::new(KeyLog::default()));

    assert_eq!(nothing.list(today()), []);
    assert_eq!(Shelf::of(&[]).certificates.list(today()), []);
}

/// Windows links no key to the certificates of other people.
#[test]
fn a_certificate_with_no_key_is_not_in_the_list() {
    let my = store_with_no_keys(&[&named("CN=Test Other Person")]);
    let certificates = Certificates::new(Some(my), None, Rc::new(KeyLog::default()));

    assert_eq!(certificates.list(today()), []);
}

#[test]
fn the_list_says_name_issuer_and_dates_of_a_certificate() {
    let issuer = named("CN=Test Office");
    let person = with_years("CN=Test Person", (2025, 2028)).issued_by(&issuer);

    let list = Shelf::of(&[&person]).certificates.list(today());

    let entry = &list[0];
    assert_eq!(entry.name, "Test Person");
    assert_eq!(entry.issuer, "Test Office");
    // 2025-01-01 and 2028-01-01, 00:00 UTC.
    assert_eq!(entry.starts_at_ms, 1_735_689_600_000);
    assert_eq!(entry.ends_at_ms, 1_830_297_600_000);
    assert_eq!(entry.date, CertificateDate::Valid);
    assert_eq!(entry.problem, None);
}

/// The first and the last moment belong to the time of the certificate
/// (RFC 5280, 4.1.2.5: "inclusive").
#[test]
fn the_date_changes_right_after_the_last_moment() {
    let shelf = Shelf::of(&[&with_years("CN=Test Person", (2025, 2028))]);
    let start = Utc.with_ymd_and_hms(2025, 1, 1, 0, 0, 0).unwrap();
    let end = Utc.with_ymd_and_hms(2028, 1, 1, 0, 0, 0).unwrap();
    let second = chrono::TimeDelta::seconds(1);
    for (now, expected) in [
        (start - second, CertificateDate::NotYetValid),
        (start, CertificateDate::Valid),
        (end, CertificateDate::Valid),
        (end + second, CertificateDate::Over),
    ] {
        assert_eq!(shelf.certificates.list(now)[0].date, expected, "{now}");
    }
}

/// Controller call 36: what cannot sign stays in the list with its reason.
#[test]
fn each_certificate_that_cannot_sign_has_its_reason() {
    use CertificateProblem as Why;
    let encrypts = with_usage(named("CN=Test Mail"), KeyUsages::KeyEncipherment, true);
    let pss = Identity::self_signed(&RSA).with_a_pss_key();

    assert_eq!(problem(&with_a_p384_key()), Some(Why::KeyKind), "P-384");
    assert_eq!(problem(&pss), Some(Why::KeyKind), "RSA-PSS");
    assert_eq!(problem(&not_in_der()), Some(Why::Form), "no DER");
    assert_eq!(
        problem(&encrypts),
        Some(Why::KeyUsage),
        "for encryption only"
    );
}

/// RFC 5280, 4.2.1.3: with no `keyUsage` there is no limit. The qualified
/// certificates of the EU have `nonRepudiation` only.
#[test]
fn a_certificate_for_signatures_has_no_problem() {
    let signs = with_usage(named("CN=A"), KeyUsages::DigitalSignature, true);
    let commits = with_usage(named("CN=B"), KeyUsages::NonRepudiation, true);

    assert_eq!(problem(&named("CN=No Usage")), None);
    assert_eq!(problem(&signs), None);
    assert_eq!(problem(&commits), None);
    assert_eq!(problem(&Identity::self_signed(&ECDSA)), None);
}

/// The window refuses the choice too, but the rule holds here.
#[test]
fn a_certificate_that_cannot_sign_never_gets_to_its_key() {
    let shelf = Shelf::full();
    let hash = shelf.hash("Test PSS");

    let error = shelf.certificates.signing_certificate(&hash, None);

    let error = error.err().expect("no certificate");
    assert!(
        matches!(
            error,
            PadesError::CertificateUnusable(CertificateProblem::KeyKind)
        ),
        "{error}"
    );
    assert_eq!(shelf.keys.opened.get(), 0);
}

#[test]
fn certificates_that_sign_today_come_first() {
    let shelf = Shelf::of(&[
        &named("CN=A Unusable").with_a_pss_key(),
        &with_years("CN=B Over", (2020, 2021)),
        &named("CN=d second"),
        &named("CN=C First"),
    ]);

    let list = shelf.certificates.list(today());

    assert_eq!(
        names(&list),
        ["C First", "d second", "B Over", "A Unusable"]
    );
}

/// The store of a user is a view of more stores, so it can hold one
/// certificate two times.
#[test]
fn a_certificate_that_is_there_twice_is_shown_once() {
    let person = named("CN=Test Person");
    let other = named("CN=Test Person");

    let list = Shelf::of(&[&person, &other, &person])
        .certificates
        .list(today());

    assert_eq!(list.len(), 2);
}

#[test]
fn twenty_certificates_are_all_in_the_list() {
    let twenty: Vec<Identity> = (0..20).map(|_| named("CN=Test Person")).collect();

    let shelf = Shelf::of(&twenty.iter().collect::<Vec<_>>());

    assert_eq!(shelf.certificates.list(today()).len(), 20);
}

/// The name is a text that anybody can write. U+202E turns the direction of
/// the text after it, so "gpj.exe" would read as "exe.jpg".
#[test]
fn a_name_cannot_break_or_turn_the_line_that_shows_it() {
    assert_eq!(one_line("Test\r\nPerson\u{2028}Two"), "Test Person Two");
    assert_eq!(
        one_line("\u{202E}Test\u{2066} Person\u{200B}"),
        "Test Person"
    );
    assert_eq!(one_line("  Test \t Person\u{0} "), "Test Person");
    assert_eq!(one_line("Ján Kľúčik"), "Ján Kľúčik");
    assert_eq!(one_line("יוסי لیلا"), "יוסי لیلا");
}

#[test]
fn a_long_name_has_an_end() {
    let exact = "é".repeat(160);
    let longer = "é".repeat(161);

    assert_eq!(one_line(&exact), exact);
    assert_eq!(one_line(&longer), format!("{}…", "é".repeat(159)));
}

/// The chain comes from both stores: a person can have the certificate of
/// the issuer in "MY" or in "CA".
#[test]
fn the_chain_comes_from_both_stores() {
    let root = named("CN=Test Root");
    let office = named("CN=Test Office").issued_by(&root);
    let person = named("CN=Test Person").issued_by(&office);
    let shelf = Shelf::with_authorities(&[&person, &root], &[&office]);

    let hash = shelf.hash("Test Person");
    let found = shelf.certificates.signing_certificate(&hash, None).unwrap();

    assert!(*found.chain() == [person.der(), office.der(), root.der()]);
}

/// An issuer with a wrong form must not stop the signature of the user.
#[test]
fn an_issuer_that_is_not_in_der_stays_out_of_the_chain() {
    let office = not_in_der();
    let person = named("CN=Test Person").issued_by(&office);
    let shelf = Shelf::with_authorities(&[&person], &[&office]);

    let hash = shelf.hash("Test Person");
    let found = shelf.certificates.signing_certificate(&hash, None).unwrap();

    assert!(*found.chain() == [person.der()]);
}

/// One call opens a key and one call signs, in the whole program. Another
/// place would be a second way to a PIN window that no test counts.
#[test]
fn one_place_opens_a_key_and_one_place_signs() {
    let sources = walkdir::WalkDir::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
    let files = sources.into_iter().map(|entry| entry.unwrap().into_path());
    let live: String = files
        .filter(|path| path.extension().is_some_and(|end| end == "rs"))
        .filter(|path| !path.to_string_lossy().ends_with("_tests.rs"))
        .map(|path| std::fs::read_to_string(path).unwrap())
        .collect();

    for call in ["CryptAcquireCertificatePrivateKey(", "NCryptSignHash("] {
        assert_eq!(live.matches(call).count(), 1, "{call}");
    }
    for other in [
        "CryptSignMessage(",
        "NCryptOpenKey(",
        "CryptAcquireContextW(",
    ] {
        assert_eq!(live.matches(other).count(), 0, "{other}");
    }
}

/// The only test that opens the stores of this PC. It reads them, and it says
/// a count and nothing else. A store that is not there is empty, and the app
/// must not make it.
#[test]
#[ignore = "reads the certificate stores of this PC"]
fn the_stores_of_this_pc_open_read_only() {
    let count = Certificates::of_user().unwrap().list(Utc::now()).len();
    println!("certificates with a key: {count}");

    let missing = w!("PDF Editor test, no such store");
    assert!(user_store(missing).unwrap().is_none());
    assert!(
        user_store(missing).unwrap().is_none(),
        "the first call made it"
    );
}
