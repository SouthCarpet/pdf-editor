//! The labels of the pages ("iv", "A-3").
use super::Cut;
use lopdf::{Dictionary, Object};

/// A run of labels: the page (from 0) where it starts, and its rule.
type Run = (usize, Dictionary);

impl Cut<'_> {
    /// Each kept page keeps the label that is printed on it. `places` are the
    /// old places of the pages, from 0. Labels that only count the pages from 1
    /// go: the reader of the new file counts them itself.
    pub(super) fn settle_labels(&mut self, places: &[usize]) {
        let Some(old) = self.dict_in(&self.catalog, b"PageLabels").cloned() else {
            return;
        };
        let runs = self.runs(&old);
        let is_plain = |(start, rule): &Run| {
            let style = rule.get(b"S").and_then(Object::as_name).ok();
            *start == 0 && style == Some(b"D") && !rule.has(b"P") && first_number(rule) == 1
        };
        if runs.is_empty() || (runs.len() == 1 && runs.iter().all(is_plain)) {
            self.catalog.remove(b"PageLabels");
            return;
        }
        let mut pairs = Vec::new();
        let mut last = None;
        for (place, old_place) in places.iter().enumerate() {
            let run = runs.iter().rposition(|(start, _)| start <= old_place);
            let number = run.map_or(old_place + 1, |run| {
                let (start, rule) = &runs[run];
                first_number(rule) + old_place - start
            });
            if last != Some((run, number)) {
                let rule = run.map(|run| runs[run].1.clone());
                let mut rule = rule.unwrap_or_else(decimal);
                rule.set("St", number as i64);
                pairs.push((Object::Integer(place as i64), rule.into()));
            }
            last = Some((run, number + 1));
        }
        let table = Self::table("Nums", pairs);
        self.set_in_catalog("PageLabels", table);
    }

    fn runs(&self, labels: &Dictionary) -> Vec<Run> {
        let mut runs: Vec<Run> = self
            .pairs(labels, b"Nums")
            .into_iter()
            .filter_map(|(start, rule)| {
                let start = usize::try_from(start.as_i64().ok()?).ok()?;
                Some((start, self.resolve(&rule)?.as_dict().ok()?.clone()))
            })
            .collect();
        runs.sort_by_key(|(start, _)| *start);
        runs
    }
}

fn first_number(rule: &Dictionary) -> usize {
    let number = rule.get(b"St").and_then(Object::as_i64).unwrap_or(1);
    usize::try_from(number).unwrap_or(1)
}

fn decimal() -> Dictionary {
    lopdf::dictionary! { "S" => "D" }
}
