//! The mark of a check box or a radio button that has no look in the file.
//! It is a plain check mark or a plain dot, as the viewer draws it: the file
//! can ask for a cross or a star, and that is not drawn.
use super::frame::{circle, Frame};
use crate::services::own_fields::check_mark;
use anyhow::Result;
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};

const OFF: &[u8] = b"Off";
/// The name for "checked" when the file has none.
const YES: &[u8] = b"Yes";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    /// A dot in a circle, else a check mark in a box.
    pub is_round: bool,
    /// The state that the button has now: "Off", or its name for "checked".
    pub state: Vec<u8>,
}

impl Mark {
    /// Gives `widget` a look for each state whose name is known, and its
    /// state.
    pub fn write(&self, doc: &mut Document, widget: ObjectId) -> Result<()> {
        let frame = Frame::of(doc, doc.get_dictionary(widget)?);
        let mut looks = Dictionary::new();
        looks.set(OFF, self.look(doc, &frame, false));
        if self.state != OFF {
            looks.set(self.state.clone(), self.look(doc, &frame, true));
        } else if !self.is_round {
            // With "Off" alone nobody could check the box later.
            looks.set(YES, self.look(doc, &frame, true));
        }
        let widget = doc.get_object_mut(widget)?.as_dict_mut()?;
        widget.set("AP", dictionary! { "N" => looks });
        widget.set("AS", Object::Name(self.state.clone()));
        Ok(())
    }

    fn look(&self, doc: &mut Document, frame: &Frame, is_on: bool) -> ObjectId {
        let (width, height) = (frame.width, frame.height);
        let mut content = if self.is_round {
            frame.paint_round()
        } else {
            frame.paint()
        };
        if is_on && self.is_round {
            let radius = width.min(height) / 4.0;
            content += &format!("q 0 g\n{}f Q\n", circle(width, height, radius));
        } else if is_on {
            content += &check_mark(width, height);
        }
        let form = dictionary! {
            "Type" => "XObject",
            "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), width.into(), height.into()],
            "Matrix" => frame.matrix(),
        };
        doc.add_object(Stream::new(form, content.into_bytes()))
    }
}
