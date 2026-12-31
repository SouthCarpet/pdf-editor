//! The actions that only work with a form (ISO 32000-1, 12.6.4.10, 12.7.5.2
//! and 12.7.5.3): one sends the values, one sets them back and one hides a
//! field. Each one names its fields, and a name can say as much as a value. So
//! they go with the form. The actions after them (`/Next`) stay.
use super::Cut;
use lopdf::{Dictionary, Object, ObjectId};
use std::collections::HashSet;

const OF_FORM: [&[u8]; 3] = [b"ResetForm", b"SubmitForm", b"Hide"];

impl Cut<'_> {
    /// `value` without the actions of a form that goes. `None` when nothing of
    /// it stays.
    pub(super) fn without_form_actions(&self, key: &[u8], value: Object) -> Option<Object> {
        if !self.loses_form {
            return Some(value);
        }
        if key == b"Next" {
            return one_or_list(self.steps(&value));
        }
        let is_direct = value.as_dict().is_ok_and(is_of_form);
        let is_none = self.action_of_form(&value).is_some() && self.steps(&value).is_empty();
        match is_direct {
            true => self.rest_of(value),
            // An object of its own becomes its rest when `copy` comes to it.
            false => (!is_none).then_some(value),
        }
    }

    /// What `action` leaves when it belongs to the form: the first action after
    /// it, with the other ones as its `/Next`. Another object stays as it is.
    pub(super) fn rest_of(&self, action: Object) -> Option<Object> {
        if !self.loses_form || !action.as_dict().is_ok_and(is_of_form) {
            return Some(action);
        }
        let mut steps = self.steps(&action);
        if steps.is_empty() {
            return None;
        }
        let first = steps.remove(0);
        let mut first = self.resolve(&first)?.as_dict().ok()?.clone();
        let own = first.remove(b"Next").map(|next| self.steps(&next));
        let next: Vec<Object> = own.unwrap_or_default().into_iter().chain(steps).collect();
        if let Some(next) = one_or_list(next) {
            first.set("Next", next);
        }
        Some(first.into())
    }

    fn action_of_form<'b>(&'b self, value: &'b Object) -> Option<&'b Dictionary> {
        let action = self.resolve(value)?.as_dict().ok()?;
        is_of_form(action).then_some(action)
    }

    /// The actions in `value`, an action or a list of them, in the order in
    /// which a reader runs them. The actions after one of the form take its
    /// place. A circle of them ends.
    fn steps(&self, value: &Object) -> Vec<Object> {
        let mut found = Vec::new();
        let mut seen: HashSet<ObjectId> = HashSet::new();
        let mut open = vec![value];
        while let Some(value) = open.pop() {
            let after = match self.resolve(value) {
                None => continue,
                Some(Object::Array(list)) => list.iter().rev().collect(),
                Some(Object::Dictionary(action)) if is_of_form(action) => {
                    action.get(b"Next").into_iter().collect()
                }
                Some(_) => {
                    found.push(value.clone());
                    continue;
                }
            };
            let is_known = value.as_reference().is_ok_and(|id| !seen.insert(id));
            if !is_known {
                open.extend::<Vec<&Object>>(after);
            }
        }
        found
    }
}

/// `/S` has another meaning in an element of the tag tree, which names its
/// parent under `/P`.
fn is_of_form(action: &Dictionary) -> bool {
    let kind = action.get(b"S").and_then(Object::as_name);
    kind.is_ok_and(|kind| OF_FORM.contains(&kind)) && !action.has(b"P")
}

fn one_or_list(mut steps: Vec<Object>) -> Option<Object> {
    match steps.len() {
        0 => None,
        1 => steps.pop(),
        _ => Some(steps.into()),
    }
}
