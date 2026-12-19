//! reader-export's integration tests, over the library (the CLI's are in apps/cli/tests).

mod columns;
#[cfg(feature = "xlsx")]
mod excel;
#[cfg(any(feature = "docx", feature = "xlsx"))]
mod failed_pages;
mod figures;
mod footnotes;
mod furniture;
mod page_marks;
mod security_bounds;
mod tables;
// Replace's own tests need the `edit` feature (the app's, the phones' and the agents' builds).
#[cfg(feature = "edit")]
mod replace_all;
