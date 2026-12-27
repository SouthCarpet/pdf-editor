//! Oracles: ISO 32000-1, 11.4.7 (isolated and knockout groups), 11.6.4.3
//! (soft mask) and 11.6.6 (a group starts with the mode Normal), and finding
//! F2 of the check of plan 177 A5: the mode goes around a look only when it
//! changes no colour in any reader. Measured with mutool, Ghostscript and
//! pdf.js on a coloured page.
use super::super::paper_tests::Paper;
use super::*;
use lopdf::dictionary;

const AREA: &str = "/G gs 1 1 0 rg 0 0 100 50 re f";
const TWO_AREAS: &str = "/G gs 1 1 0 rg 0 0 60 50 re f 0 1 1 rg 40 0 60 50 re f";

fn group() -> Dictionary {
    dictionary! { "S" => "Transparency" }
}

/// A look that has the graphics state `/G`.
fn look(state: Dictionary, content: &str) -> (Paper, ObjectId) {
    let mut paper = Paper::new(1);
    let look = form(&mut paper, Some(group()), state, None, content);
    (paper, look)
}

/// A form with the graphics state `/G` and the drawing `/D`.
fn form(
    paper: &mut Paper,
    group: Option<Dictionary>,
    state: Dictionary,
    drawing: Option<ObjectId>,
    content: &str,
) -> ObjectId {
    let mut resources = dictionary! { "ExtGState" => dictionary! { "G" => state } };
    if let Some(drawing) = drawing {
        resources.set("XObject", dictionary! { "D" => drawing });
    }
    let mut keys = dictionary! { "Resources" => resources };
    if let Some(group) = group {
        keys.set("Group", group);
    }
    paper.drawing(100, 50, content, keys)
}

fn mode_of_look(state: Dictionary, content: &str) -> Option<String> {
    let (paper, look) = look(state, content);
    found(&paper, look)
}

fn found(paper: &Paper, look: ObjectId) -> Option<String> {
    let mode = mode_around(&paper.doc, look)?;
    Some(String::from_utf8(mode).unwrap())
}

fn multiply() -> Dictionary {
    dictionary! { "BM" => "Multiply" }
}

fn some(mode: &str) -> Option<String> {
    Some(mode.to_owned())
}

#[test]
fn a_highlight_in_a_group_gets_its_mode_around_it() {
    assert_eq!(mode_of_look(multiply(), AREA), some("Multiply"));
    assert_eq!(mode_of_look(multiply(), TWO_AREAS), some("Multiply"));
    let pale = dictionary! { "BM" => "Multiply", "ca" => 0.5, "SMask" => "None" };
    assert_eq!(mode_of_look(pale, AREA), some("Multiply"), "with opacity");
    let list = dictionary! { "BM" => vec!["Darken".into(), "Multiply".into()] };
    assert_eq!(mode_of_look(list, AREA), some("Darken"), "a list of modes");
    let line = "/G gs 1 0 0 RG 9 w 0 25 m 100 25 l S";
    assert_eq!(mode_of_look(multiply(), line), some("Multiply"), "a line");
}

/// `B` paints the area and its border, one over the other.
#[test]
fn a_mode_that_depends_on_the_order_goes_around_one_part_only() {
    let overlay = || dictionary! { "BM" => "Overlay" };

    assert_eq!(mode_of_look(overlay(), AREA), some("Overlay"));
    assert_eq!(mode_of_look(overlay(), TWO_AREAS), None, "two areas");
    let bordered = "/G gs 1 1 0 rg 9 w 0 0 100 50 re B";
    assert_eq!(mode_of_look(overlay(), bordered), None, "a border");
    assert_eq!(mode_of_look(multiply(), bordered), some("Multiply"));
}

#[test]
fn a_look_that_mixes_nothing_stays() {
    let opacity = dictionary! { "ca" => 0.5 };
    assert_eq!(mode_of_look(opacity, AREA), None, "opacity only");
    let normal = dictionary! { "BM" => "Normal" };
    assert_eq!(mode_of_look(normal, AREA), None, "Normal");
    let old_normal = dictionary! { "BM" => "Compatible" };
    assert_eq!(mode_of_look(old_normal, AREA), None, "Compatible");
    assert_eq!(mode_of_look(multiply(), "/G gs"), None, "nothing painted");
    let after = "q /G gs Q 1 1 0 rg 0 0 100 50 re f";
    assert_eq!(mode_of_look(multiply(), after), None, "the mode is over");
}

#[test]
fn a_look_with_more_than_one_mode_or_a_soft_mask_stays() {
    let both = "0 1 0 rg 0 0 50 50 re f /G gs 1 1 0 rg 0 0 100 50 re f";
    assert_eq!(mode_of_look(multiply(), both), None, "two modes");
    let mask = dictionary! { "S" => "Luminosity" };
    let masked = dictionary! { "BM" => "Multiply", "SMask" => mask };
    assert_eq!(mode_of_look(masked, AREA), None, "a soft mask");
}

/// The group of a reader has no page in it here, or no other part.
#[test]
fn an_isolated_or_a_knockout_group_stays() {
    for key in ["I", "K"] {
        let mut paper = Paper::new(1);
        let mut group = group();
        group.set(key, true);
        let look = form(&mut paper, Some(group), multiply(), None, AREA);

        assert_eq!(found(&paper, look), None, "/{key} true");
    }
}

#[test]
fn a_look_with_no_group_stays() {
    let mut paper = Paper::new(1);
    let look = form(&mut paper, None, multiply(), None, AREA);

    assert_eq!(found(&paper, look), None);
}

#[test]
fn the_form_that_a_look_calls_counts() {
    let mut paper = Paper::new(1);
    let inner = form(&mut paper, Some(group()), multiply(), None, AREA);
    let plain = form(&mut paper, None, dictionary! {}, Some(inner), "/D Do");
    assert_eq!(
        found(&paper, plain),
        some("Multiply"),
        "the form has a group"
    );

    let area = form(
        &mut paper,
        Some(group()),
        dictionary! {},
        None,
        "0 0 9 9 re f",
    );
    let grouped = form(
        &mut paper,
        Some(group()),
        multiply(),
        Some(area),
        "/G gs /D Do",
    );
    assert_eq!(
        found(&paper, grouped),
        some("Multiply"),
        "the look has the mode"
    );
    let no_group = form(&mut paper, None, multiply(), Some(area), "/G gs /D Do");
    assert_eq!(found(&paper, no_group), None, "the mode is outside already");

    let twice = form(
        &mut paper,
        Some(group()),
        multiply(),
        Some(inner),
        "/G gs /D Do",
    );
    assert_eq!(found(&paper, twice), None, "the mode counts two times");
    let deeper = form(&mut paper, None, dictionary! {}, Some(plain), "/D Do");
    assert_eq!(found(&paper, deeper), None, "a form in a form in a form");
}

#[test]
fn a_damaged_look_stays() {
    let mut paper = Paper::new(1);
    let id = paper.doc.new_object_id();
    let look = form(&mut paper, Some(group()), multiply(), Some(id), "/D Do");
    let itself = paper.doc.get_object(look).unwrap().clone();
    paper.doc.set_object(id, itself);
    assert_eq!(found(&paper, id), None, "a form that draws itself");

    assert_eq!(
        mode_of_look(multiply(), "/X gs 0 0 9 9 re f"),
        None,
        "no state"
    );
    assert_eq!(
        mode_of_look(multiply(), "Q /G gs 0 0 9 9 re f"),
        None,
        "Q first"
    );
    assert_eq!(mode_of_look(multiply(), "/D Do"), None, "no drawing");
    let bad = dictionary! { "BM" => 7 };
    assert_eq!(mode_of_look(bad, AREA), None, "a mode that is no name");
    assert_eq!(found(&paper, (9000, 0)), None, "no look");
}
