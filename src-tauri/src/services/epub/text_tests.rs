//! mutool was asked for each row with a whole text: it shows all of it.
use super::is_whole;

const PAGE: &str = "<html><head><title>x</title></head><body><p>text</p></body></html>";

fn utf16(text: &str, bytes: fn(u16) -> [u8; 2]) -> Vec<u8> {
    text.encode_utf16().flat_map(bytes).collect()
}

#[test]
fn a_text_with_a_closed_first_element_is_whole() {
    let in_page = |body: &str| PAGE.replace("<p>text</p>", body);
    let rows = [
        ("a page", PAGE.to_string()),
        ("an entity", in_page("a&nbsp;b")),
        ("open tags", in_page("<p>a<br>b<p>c<img src=\"a.png\">")),
        ("no quotes", in_page("<p class=a>b</p>")),
        ("a bare sign", in_page("A & B, 1 < 2")),
        ("wrong order", in_page("<p><b>a</p></b>")),
        ("a picture only", in_page("<img src=\"a.png\"/>")),
        ("a title only", in_page("")),
        (
            "a comment after it",
            format!("{PAGE}\n<!-- made by a program -->\n"),
        ),
        (
            "a comment before it",
            format!("<!-- <html> --><!-- > -->{PAGE}"),
        ),
        (
            "an XML line and a style",
            format!("<?xml version=\"1.0\"?><?xml-stylesheet href=\"a\"?>\n{PAGE}"),
        ),
        (
            "a DOCTYPE",
            format!("<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.1//EN\" \"a.dtd\">{PAGE}"),
        ),
        (
            "a DOCTYPE with a list",
            format!("<!DOCTYPE html [ <!ENTITY a \"<b>\"> <!ENTITY c \"d\"> ]>\n{PAGE}"),
        ),
        ("a byte order mark", format!("\u{feff}{PAGE}")),
        ("large letters", PAGE.to_uppercase()),
        ("both cases", PAGE.replace("</html>", "</HTML>")),
        ("a prefix", PAGE.replace("html>", "html:html>")),
        ("a space in the end", PAGE.replace("</html>", "</html\n>")),
        (
            "a name of a space",
            PAGE.replace("<html>", "<html xmlns=\"http://www.w3.org/1999/xhtml\">"),
        ),
        (
            "another list",
            "<display_options><platform name=\"*\"/></display_options>".into(),
        ),
        ("an empty element", "<page-map xmlns=\"a\"/>".into()),
    ];
    for (name, text) in rows {
        assert!(is_whole(text.as_bytes()), "{name}: {text}");
    }
}

#[test]
fn a_text_in_another_code_is_whole() {
    let czech = PAGE.replace("text", "Příliš žluťoučký kůň");
    let marked = format!("\u{feff}{czech}");
    let rows = [
        ("UTF-16, little", utf16(&marked, u16::to_le_bytes)),
        ("UTF-16, big", utf16(&marked, u16::to_be_bytes)),
        ("UTF-16, no mark", utf16(&czech, u16::to_le_bytes)),
        (
            "windows-1250",
            PAGE.replace("text", "k#")
                .into_bytes()
                .iter()
                .map(|byte| if *byte == b'#' { 0xF9 } else { *byte })
                .collect(),
        ),
    ];
    for (name, bytes) in rows {
        assert!(is_whole(&bytes), "{name}");
    }
}

#[test]
fn a_damaged_text_is_not_whole() {
    let with_null = PAGE.replace("text", "te\0xt");
    let rows = [
        ("empty", ""),
        ("spaces", "  \n "),
        ("no tag", "only a plain text"),
        ("a null byte", &with_null),
        ("a cut at 90 %", &PAGE[..PAGE.len() * 9 / 10]),
        ("a cut in the last tag", &PAGE[..PAGE.len() - 1]),
        ("a cut in the first tag", "<htm"),
        (
            "only what stands before it",
            "<?xml version=\"1.0\"?><!DOCTYPE html>",
        ),
        ("a cut comment", "<!-- <html></html>"),
        ("another closed tag", "<html><body><htmlx></htmlx></body>"),
        ("a sign and no name", "< ></ >"),
    ];
    for (name, text) in rows {
        assert!(!is_whole(text.as_bytes()), "{name}: {text}");
    }
    let half = utf16(&PAGE[..PAGE.len() / 2], u16::to_le_bytes);
    assert!(!is_whole(&half), "half of UTF-16");
}
