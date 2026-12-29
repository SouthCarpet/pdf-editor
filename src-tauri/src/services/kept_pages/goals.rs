//! Where a bookmark, a link and the start of the document lead.
use super::Cut;
use lopdf::{Dictionary, Object};

impl Cut<'_> {
    /// `value` when it leads to a page that stays, and `None` when its page
    /// goes. A page given as a number (from 0) becomes the page itself: the
    /// number would name another page now.
    pub(super) fn goal(&self, value: &Object) -> Option<Object> {
        match self.resolve(value)? {
            Object::Array(place) => match place.first()? {
                Object::Integer(page) => {
                    let page = usize::try_from(*page).ok();
                    let page = page.and_then(|page| self.whole.pages.get(page))?;
                    let mut place = place.clone();
                    place[0] = Object::Reference(*page);
                    (!self.gone.contains(page)).then_some(place.into())
                }
                first => (!self.is_lost(first)).then(|| value.clone()),
            },
            Object::Dictionary(named) => {
                let place = self.goal(named.get(b"D").ok()?)?;
                let mut named = named.clone();
                named.set("D", place);
                Some(named.into())
            }
            Object::Name(name) | Object::String(name, _) => {
                (!self.lost_names.contains(name)).then(|| value.clone())
            }
            _ => Some(value.clone()),
        }
    }

    /// True for a reference to something that goes or that is not in the file.
    pub(super) fn is_lost(&self, value: &Object) -> bool {
        let Ok(id) = value.as_reference() else {
            return false;
        };
        self.gone.contains(&id) || self.object(id).is_none()
    }

    /// The place that `action` jumps to in this document.
    pub(super) fn jump<'b>(&self, action: &'b Dictionary) -> Option<&'b Object> {
        let kind = action.get(b"S").and_then(Object::as_name).ok()?;
        action.get(b"D").ok().filter(|_| kind == b"GoTo")
    }

    /// True for an action that only jumps to a page that goes.
    pub(super) fn is_lost_jump(&self, value: &Object) -> bool {
        let action = self.resolve(value).and_then(|action| action.as_dict().ok());
        action.is_some_and(|action| {
            let place = self.jump(action);
            place.is_some_and(|place| self.goal(place).is_none()) && !action.has(b"Next")
        })
    }

    /// The named places, then the place that the document opens at.
    pub(super) fn settle_goals(&mut self) {
        self.settle_places();
        let Ok(open) = self.catalog.get(b"OpenAction").cloned() else {
            return;
        };
        if matches!(self.resolve(&open), Some(Object::Array(_))) {
            match self.goal(&open) {
                Some(open) => self.catalog.set("OpenAction", open),
                None => drop(self.catalog.remove(b"OpenAction")),
            }
        }
    }
}
