//! Small documents for the tests, written object by object, so that a test
//! says exactly what the file holds. No real document is in this repository.
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};
use std::path::Path;

pub const WIDTH: i64 = 300;
pub const HEIGHT: i64 = 200;

pub struct Paper {
    pub doc: Document,
    pages: Vec<ObjectId>,
    fields: Vec<Object>,
    pub form: Dictionary,
    pub catalog: Dictionary,
}

/// lopdf's own `extend` keeps both values of a key that is there already.
pub fn set_all(dictionary: &mut Dictionary, keys: Dictionary) {
    for (key, value) in keys {
        dictionary.set(key, value);
    }
}

impl Paper {
    /// `pages` pages of 300 x 200 points, each with the text `page`.
    pub fn new(pages: usize) -> Self {
        let mut doc = Document::with_version("1.7");
        let font = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
            "Encoding" => "WinAnsiEncoding",
        });
        let tree = doc.new_object_id();
        let pages: Vec<ObjectId> = (0..pages)
            .map(|_| {
                let text = b"BT /Helv 10 Tf 10 10 Td (page) Tj ET".to_vec();
                let content = doc.add_object(Stream::new(dictionary! {}, text));
                doc.add_object(dictionary! {
                    "Type" => "Page", "Parent" => tree, "Contents" => content,
                    "MediaBox" => vec![0.into(), 0.into(), WIDTH.into(), HEIGHT.into()],
                    "Resources" => dictionary! { "Font" => dictionary! { "Helv" => font } },
                })
            })
            .collect();
        let kids: Vec<Object> = pages.iter().map(|page| (*page).into()).collect();
        doc.set_object(
            tree,
            dictionary! { "Type" => "Pages", "Count" => kids.len() as i64, "Kids" => kids },
        );
        Self {
            doc,
            pages,
            fields: Vec::new(),
            form: dictionary! {
                "DR" => dictionary! { "Font" => dictionary! { "Helv" => font } },
                "DA" => Object::string_literal("/Helv 12 Tf 0 g"),
            },
            catalog: dictionary! { "Type" => "Catalog", "Pages" => tree },
        }
    }

    /// `page` is from 0.
    pub fn page(&mut self, page: usize) -> &mut Dictionary {
        let page = self.pages[page];
        self.doc
            .get_object_mut(page)
            .unwrap()
            .as_dict_mut()
            .unwrap()
    }

    /// Puts `entry` into `/Annots` as it is.
    pub fn entry(&mut self, page: usize, entry: impl Into<Object>) {
        let page = self.page(page);
        if !page.has(b"Annots") {
            page.set("Annots", Object::Array(Vec::new()));
        }
        let entries = page.get_mut(b"Annots").unwrap().as_array_mut().unwrap();
        entries.push(entry.into());
    }

    /// An annotation that prints, with `keys` over the defaults.
    pub fn item(
        &mut self,
        page: usize,
        subtype: &str,
        rect: [i64; 4],
        keys: Dictionary,
    ) -> ObjectId {
        let mut item = dictionary! {
            "Type" => "Annot", "Subtype" => subtype, "F" => 4,
            "Rect" => rect.map(Object::from).to_vec(),
        };
        set_all(&mut item, keys);
        let item = self.doc.add_object(item);
        self.entry(page, item);
        item
    }

    /// A field with one widget, in one object.
    pub fn field(&mut self, page: usize, name: &str, rect: [i64; 4], keys: Dictionary) -> ObjectId {
        let mut all = dictionary! { "T" => lopdf::text_string(name) };
        set_all(&mut all, keys);
        let field = self.item(page, "Widget", rect, all);
        self.fields.push(field.into());
        field
    }

    /// A field with a widget of its own at each of `places`.
    pub fn field_at(
        &mut self,
        places: &[(usize, [i64; 4])],
        name: &str,
        keys: Dictionary,
    ) -> ObjectId {
        let field = self.doc.new_object_id();
        let widgets: Vec<Object> = places
            .iter()
            .map(|(page, rect)| {
                let parent = dictionary! { "Parent" => field };
                self.item(*page, "Widget", *rect, parent).into()
            })
            .collect();
        let mut all = dictionary! { "T" => lopdf::text_string(name), "Kids" => widgets };
        set_all(&mut all, keys);
        self.doc.set_object(field, all);
        self.fields.push(field.into());
        field
    }

    /// A text field with a value.
    pub fn text(&mut self, page: usize, name: &str, rect: [i64; 4], value: &str) -> ObjectId {
        let keys = dictionary! { "FT" => "Tx", "V" => lopdf::text_string(value) };
        self.field(page, name, rect, keys)
    }

    pub fn set(&mut self, id: ObjectId, key: &str, value: impl Into<Object>) {
        let object = self.doc.get_object_mut(id).unwrap();
        object.as_dict_mut().unwrap().set(key, value);
    }

    /// `/AP` with one drawing of `width` x `height`.
    pub fn look(&mut self, width: i64, height: i64, content: &str) -> Object {
        let look = self.drawing(width, height, content, dictionary! {});
        dictionary! { "N" => look }.into()
    }

    pub fn drawing(
        &mut self,
        width: i64,
        height: i64,
        content: &str,
        keys: Dictionary,
    ) -> ObjectId {
        let mut form = dictionary! {
            "Type" => "XObject", "Subtype" => "Form",
            "BBox" => [0, 0, width, height].map(Object::from).to_vec(),
        };
        set_all(&mut form, keys);
        self.doc
            .add_object(Stream::new(form, content.as_bytes().to_vec()))
    }

    /// Layers, each with "is hidden".
    pub fn layers(&mut self, hidden: &[bool]) -> Vec<ObjectId> {
        let layers: Vec<ObjectId> = hidden
            .iter()
            .map(|_| {
                let name = Object::string_literal("layer");
                self.doc
                    .add_object(dictionary! { "Type" => "OCG", "Name" => name })
            })
            .collect();
        let off = layers.iter().zip(hidden).filter(|(_, hidden)| **hidden);
        let off: Vec<Object> = off.map(|(layer, _)| (*layer).into()).collect();
        let all: Vec<Object> = layers.iter().map(|layer| (*layer).into()).collect();
        self.catalog.set(
            "OCProperties",
            dictionary! { "OCGs" => all, "D" => dictionary! { "OFF" => off } },
        );
        layers
    }

    pub fn save(mut self, path: &Path) {
        if !self.fields.is_empty() {
            self.form.set("Fields", self.fields);
            self.catalog.set("AcroForm", self.form);
        }
        let catalog = self.doc.add_object(self.catalog);
        self.doc.trailer.set("Root", catalog);
        self.doc.save(path).unwrap();
    }
}
