//! The one rule for the pages that a user chooses (plan 177 A6, controller
//! call 28): Export, Extract, Split, Crop, the page tools and the steps of the
//! Pipeline ask here. A page that the document does not have stops the run
//! before any work, so no file is made with fewer pages than the user asked
//! for.
use crate::error::{on_blocking_thread, AppResult, Reason};
use crate::services::whole_result::count_pages;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;

/// The pages that a run works on. Numbers are the ones that the user sees,
/// from 1.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum PageChoice {
    #[default]
    All,
    Odd,
    Even,
    List(Vec<u32>),
}

impl PageChoice {
    /// The chosen pages of a document with `total` pages, in its order and each
    /// one once. A document with one page has no even page, and that is no
    /// error.
    pub fn of(&self, total: u32) -> Result<Vec<u32>, Reason> {
        match self {
            Self::All => Ok((1..=total).collect()),
            Self::Odd => Ok((1..=total).step_by(2).collect()),
            Self::Even => Ok((2..=total).step_by(2).collect()),
            Self::List(pages) => {
                refuse_empty(pages)?;
                refuse_missing(pages.iter().copied(), total)?;
                let sorted: BTreeSet<u32> = pages.iter().copied().collect();
                Ok(sorted.into_iter().collect())
            }
        }
    }

    /// The chosen pages of the file at `path`. `None` stands for all of them:
    /// the file itself is then the right one, and nobody counts its pages.
    pub async fn in_file(&self, path: &Path) -> AppResult<Option<Vec<u32>>> {
        if *self == Self::All {
            return Ok(None);
        }
        Ok(Some(self.of(page_total(path).await?)?))
    }
}

pub fn refuse_empty(pages: &[u32]) -> Result<(), Reason> {
    match pages.is_empty() {
        true => Err(Reason::NoPages),
        false => Ok(()),
    }
}

/// Names the first page that a document with `total` pages does not have.
pub fn refuse_missing(pages: impl IntoIterator<Item = u32>, total: u32) -> Result<(), Reason> {
    let mut pages = pages.into_iter();
    match pages.find(|page| !(1..=total).contains(page)) {
        Some(page) => Err(Reason::PageMissing { page }),
        None => Ok(()),
    }
}

/// The number of pages of the file at `path`.
pub async fn page_total(path: &Path) -> AppResult<u32> {
    let path = path.to_path_buf();
    let total = on_blocking_thread(move || count_pages(&path)).await?;
    // `count_pages` stops long before this limit.
    Ok(u32::try_from(total).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Oracle: the rows of the brief for a document of five pages.
    #[test]
    fn a_list_gives_each_page_once_in_the_order_of_the_document() {
        let list = |pages: &[u32]| PageChoice::List(pages.to_vec()).of(5);
        assert_eq!(list(&[3, 1, 2]), Ok(vec![1, 2, 3]));
        assert_eq!(list(&[1, 1]), Ok(vec![1]));
        assert_eq!(list(&[]), Err(Reason::NoPages));
        assert_eq!(list(&[0]), Err(Reason::PageMissing { page: 0 }));
        assert_eq!(list(&[2, 99]), Err(Reason::PageMissing { page: 99 }));
        assert_eq!(list(&[5]), Ok(vec![5]), "the last page");
        assert_eq!(list(&[6]), Err(Reason::PageMissing { page: 6 }));
    }

    #[test]
    fn odd_and_even_pages_are_the_ones_with_these_numbers() {
        assert_eq!(PageChoice::All.of(3), Ok(vec![1, 2, 3]));
        assert_eq!(PageChoice::Odd.of(5), Ok(vec![1, 3, 5]));
        assert_eq!(PageChoice::Even.of(5), Ok(vec![2, 4]));
        assert_eq!(PageChoice::Odd.of(1), Ok(vec![1]));
        assert_eq!(
            PageChoice::Even.of(1),
            Ok(vec![]),
            "one page has no even page"
        );
    }
}
