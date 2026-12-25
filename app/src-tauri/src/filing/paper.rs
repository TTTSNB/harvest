//! Text of a paper or a file's name as it leaves the core.
use harvest_core::cut::long_numbers;
use serde::{Serialize, Serializer};

/// A text of a paper, one or several or none.
pub trait Paper {
    type Cut: Serialize;
    fn cut(&self) -> Self::Cut;
}

impl Paper for String {
    type Cut = String;
    fn cut(&self) -> String {
        long_numbers(self)
    }
}

impl<T: Paper> Paper for Option<T> {
    type Cut = Option<T::Cut>;
    fn cut(&self) -> Self::Cut {
        self.as_ref().map(Paper::cut)
    }
}

impl<T: Paper> Paper for Vec<T> {
    type Cut = Vec<T::Cut>;
    fn cut(&self) -> Self::Cut {
        self.iter().map(Paper::cut).collect()
    }
}

/// For `serialize_with` on every field the page is sent that holds text of a paper or a file's
/// name: whole inside the core, which compares it, and cut as it is written out. So two answers
/// that show one payment read alike.
pub fn cut_paper<T: Paper, S: Serializer>(value: &T, out: S) -> Result<S::Ok, S::Error> {
    value.cut().serialize(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(text: &str) -> String {
        #[derive(Serialize)]
        struct Sent(#[serde(serialize_with = "cut_paper")] Option<Vec<String>>);
        let out = serde_json::to_value(Sent(Some(vec![text.to_owned()]))).expect("writes");
        out[0].as_str().expect("a string").to_owned()
    }

    /// The rule and its cases are in `harvest_core::cut`; here only that what the page is sent goes
    /// through it, and that a text without a long number is sent as it is.
    #[test]
    fn what_the_page_is_sent_goes_through_the_one_rule() {
        assert_eq!(written("statement-1234567.pdf"), "statement-\u{2026}4567.pdf");
        assert_eq!(written("Statement_2025-06-20_1234.pdf"), "Statement_2025-06-20_1234.pdf");
    }
}
