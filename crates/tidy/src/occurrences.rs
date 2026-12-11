//! Where a line stands in a longer text, however it is wrapped or spaced.

use crate::comments::tidy;
use crate::lines::is_word;

/// A cited item longer than this many lines is watched along the path to its cited line, not whole.
pub const LARGE: usize = 60;

/// How many times `line` stands in `item`, however it is wrapped or spaced: whole words only, so `send(x)` is not in `resend(x)`.
/// Places that overlap are all counted.
#[must_use]
pub fn count_occurrences(item: &str, line: &str) -> usize {
    let tokens = tokens_of(&tidy(line));
    let Some(first) = tokens.first() else { return 0 };
    let Some(last) = tokens.last() else { return 0 };
    let word_first = first.chars().next().is_some_and(is_word);
    let word_last = last.chars().next().is_some_and(is_word);
    let characters: Vec<char> = item.chars().collect();
    (0..characters.len())
        .filter(|&start| {
            if word_first && start > 0 && characters.get(start - 1).copied().is_some_and(is_word) {
                return false;
            }
            matches_at(&characters, start, &tokens).is_some_and(|end| !(word_last && characters.get(end).copied().is_some_and(is_word)))
        })
        .count()
}

/// Words, and every other character that is not a space on its own.
fn tokens_of(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut word = String::new();
    for character in text.chars() {
        if is_word(character) {
            word.push(character);
            continue;
        }
        if !word.is_empty() {
            tokens.push(std::mem::take(&mut word));
        }
        if !character.is_whitespace() {
            tokens.push(character.to_string());
        }
    }
    if !word.is_empty() {
        tokens.push(word);
    }
    tokens
}

/// Where the tokens end when they start at `start`, with white space between two words and optionally between the rest.
fn matches_at(characters: &[char], start: usize, tokens: &[String]) -> Option<usize> {
    let mut at = start;
    let mut previous_word = false;
    for (index, token) in tokens.iter().enumerate() {
        let is_word_token = token.chars().next().is_some_and(is_word);
        if index > 0 {
            let spaces = characters.iter().skip(at).take_while(|character| character.is_whitespace()).count();
            if previous_word && is_word_token && spaces == 0 {
                return None;
            }
            at += spaces;
        }
        for expected in token.chars() {
            if characters.get(at).copied() != Some(expected) {
                return None;
            }
            at += 1;
        }
        previous_word = is_word_token;
    }
    Some(at)
}
