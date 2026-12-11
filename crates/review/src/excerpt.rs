/// The part of a statement the file shows: what a reader needs to know which one it is.
#[must_use]
pub fn excerpt(body: &str) -> String {
    if body.chars().count() > 220 {
        let mut shown: String = body.chars().take(220).collect();
        shown.truncate(shown.trim_end().len());
        shown.push_str(" …");
        shown
    } else {
        body.to_owned()
    }
}
