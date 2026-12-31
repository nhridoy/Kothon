//! Local, fully offline transcript cleanup, vocabulary substitution, and rewrites.
//!
//! Privacy invariant: text is processed in memory only and is never logged.

use crate::store::StoredVocabEntry;

/// Cleans a raw transcript using local rules.
///
/// `smart_cleanup`: remove fillers, fix self-corrections, small grammar fixes,
/// spoken lists, and learned vocabulary.
/// `auto_punctuation`: spacing, capitalization, and closing punctuation.
pub fn clean_transcript(
    input: &str,
    smart_cleanup: bool,
    auto_punctuation: bool,
    vocabulary: &[StoredVocabEntry],
) -> String {
    let mut text = input.trim().to_string();
    if text.is_empty() {
        return String::new();
    }
    if smart_cleanup {
        text = remove_fillers(&text);
        text = apply_self_corrections(&text);
        text = apply_grammar(&text);
        text = apply_vocabulary(&text, vocabulary);
        text = spoken_list(&text);
    }
    if auto_punctuation {
        text = fix_punctuation(&text);
    } else {
        text = collapse_spaces(&text);
    }
    text.trim().to_string()
}

/// Applies a named rewrite. `polish` runs full cleanup + punctuation;
/// `prompt` turns the text into a short goal plus requirements list.
pub fn rewrite_text(
    input: &str,
    mode: &str,
    vocabulary: &[StoredVocabEntry],
) -> String {
    let cleaned = clean_transcript(input, true, true, vocabulary);
    match mode {
        "prompt" => build_prompt(&cleaned),
        _ => cleaned,
    }
}

fn is_edit_punct(c: char) -> bool {
    matches!(
        c,
        '.' | ',' | '!' | '?' | ';' | ':' | ')' | ']' | '}' | '"' | '\'' | '।' | '。' | '，' | '！' | '？'
    )
}

fn split_edges(token: &str) -> (&str, &str, &str) {
    let start = token
        .char_indices()
        .find(|(_, c)| !is_edit_punct(*c))
        .map(|(i, _)| i)
        .unwrap_or(token.len());
    if start == token.len() {
        return ("", token, "");
    }
    let end = token
        .char_indices()
        .rev()
        .find(|(_, c)| !is_edit_punct(*c))
        .map(|(i, c)| i + c.len_utf8())
        .unwrap_or(token.len());
    (&token[..start], &token[start..end], &token[end..])
}

fn core_lower(token: &str) -> String {
    split_edges(token).1.to_lowercase()
}

fn replace_core(token: &str, new_core: &str, preserve_case: bool) -> String {
    let (prefix, core, suffix) = split_edges(token);
    if !preserve_case {
        return format!("{prefix}{new_core}{suffix}");
    }
    let starts_upper = core.chars().next().is_some_and(|c| c.is_uppercase());
    let all_caps = core.chars().filter(|c| c.is_alphabetic()).count() > 1
        && core.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase());
    let out = if all_caps {
        new_core.to_uppercase()
    } else if starts_upper {
        let mut chars = new_core.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            None => String::new(),
        }
    } else {
        new_core.to_string()
    };
    format!("{prefix}{out}{suffix}")
}

fn collapse_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last_space = false;
    for c in text.chars() {
        if c == ' ' || c == '\t' {
            if !last_space {
                out.push(' ');
            }
            last_space = true;
        } else {
            out.push(c);
            last_space = false;
        }
    }
    out.lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n")
}

fn remove_fillers(text: &str) -> String {
    const FILLERS: &[&str] = &[
        "um", "umm", "uhm", "uh", "uhh", "erm", "hmm", "hm",
    ];
    let kept: Vec<&str> = text
        .split_whitespace()
        .filter(|tok| {
            let core = core_lower(tok);
            !FILLERS.contains(&core.as_str())
        })
        .collect();
    kept.join(" ")
}

fn apply_self_corrections(text: &str) -> String {
    let mut tokens: Vec<String> = text.split_whitespace().map(str::to_string).collect();
    if tokens.len() < 3 {
        return tokens.join(" ");
    }

    // Run at most three passes so repeated corrections settle.
    for _ in 0..3 {
        let cores: Vec<String> = tokens.iter().map(|t| core_lower(t)).collect();
        let mut marker: Option<(usize, usize)> = None;
        let mut i = 0;
        while i < cores.len() {
            if i > 0 && i + 1 < cores.len() {
                let two = (cores[i].as_str(), cores[i + 1].as_str());
                if two == ("no", "wait") || two == ("wait", "no") || two == ("i", "mean") || two == ("make", "that") {
                    marker = Some((i, i + 2));
                    break;
                }
            }
            if i > 0 && i + 1 < cores.len() && cores[i] == "sorry" {
                marker = Some((i, i + 1));
                break;
            }
            i += 1;
        }
        let Some((marker_start, mut right_start)) = marker else {
            break;
        };
        // Skip comma-only tokens right of the marker.
        while right_start < tokens.len() && split_edges(&tokens[right_start]).1.is_empty() {
            right_start += 1;
        }
        if right_start >= tokens.len() {
            break;
        }

        // Find the start of the clause on the left. The token right before the
        // marker may end with a comma; that comma closes the left clause, so
        // start the scan before it.
        let mut clause_start = 0usize;
        let mut scan_end = marker_start;
        if marker_start > 0 {
            let (_, prev_core, prev_suffix) = split_edges(&tokens[marker_start - 1]);
            if !prev_core.is_empty()
                && (prev_suffix.contains(',')
                    || prev_suffix.contains(';')
                    || prev_suffix.contains('.')
                    || prev_suffix.contains('!')
                    || prev_suffix.contains('?')
                    || prev_suffix.contains('।'))
            {
                scan_end = marker_start - 1;
            }
        }
        for idx in (0..scan_end).rev() {
            let (_, core, suffix) = split_edges(&tokens[idx]);
            let comma_only = core.is_empty();
            let boundary = comma_only
                || suffix.contains('.')
                || suffix.contains('!')
                || suffix.contains('?')
                || suffix.contains('।')
                || suffix.contains(',')
                || suffix.contains(';');
            if boundary {
                clause_start = idx + 1;
                break;
            }
        }
        if clause_start >= marker_start {
            break;
        }

        let left_clause: Vec<String> = tokens[clause_start..marker_start]
            .iter()
            .map(|t| split_edges(t).1.to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if left_clause.is_empty() {
            break;
        }

        // The right clause ends at the next comma/semicolon/sentence break.
        let mut right_end = right_start;
        let mut right_clause: Vec<String> = Vec::new();
        while right_end < tokens.len() {
            let (_, core, suffix) = split_edges(&tokens[right_end]);
            if core.is_empty() {
                right_end += 1;
                continue;
            }
            right_clause.push(core.to_string());
            right_end += 1;
            if suffix.contains(',')
                || suffix.contains(';')
                || suffix.contains('.')
                || suffix.contains('!')
                || suffix.contains('?')
                || suffix.contains('।')
            {
                break;
            }
        }
        if right_clause.is_empty() {
            break;
        }

        let left_len = left_clause.len();
        let right_len = right_clause.len();
        let mut suffix_len = 0usize;
        while suffix_len < left_len
            && suffix_len < right_len
            && left_clause[left_len - 1 - suffix_len].eq_ignore_ascii_case(&right_clause[right_len - 1 - suffix_len])
        {
            suffix_len += 1;
        }
        let right_prefix_len = right_len - suffix_len;
        let left_prefix_len = left_len - suffix_len;
        let remove = right_prefix_len.min(left_prefix_len);
        let keep_len = left_prefix_len - remove;
        let mut new_clause: Vec<String> = left_clause[..keep_len].to_vec();
        new_clause.extend(right_clause);

        let mut rebuilt: Vec<String> = Vec::new();
        rebuilt.extend_from_slice(&tokens[..clause_start]);
        rebuilt.extend(new_clause);
        if right_end < tokens.len() {
            // Preserve the separator between the new clause and the remaining words.
            rebuilt.push(",".to_string());
            rebuilt.extend_from_slice(&tokens[right_end..]);
        }
        let next = rebuilt.join(" ");
        if next == tokens.join(" ") {
            break;
        }
        tokens = rebuilt;
    }
    tokens.join(" ")
}

fn apply_vocabulary(text: &str, vocabulary: &[StoredVocabEntry]) -> String {
    let mut tokens: Vec<String> = text.split_whitespace().map(str::to_string).collect();
    let active: Vec<&StoredVocabEntry> = vocabulary
        .iter()
        .filter(|v| v.uses >= 2 && !v.from.trim().is_empty() && !v.to.trim().is_empty())
        .collect();
    if active.is_empty() {
        return tokens.join(" ");
    }
    for entry in active {
        let from_words: Vec<String> = entry
            .from
            .split_whitespace()
            .map(|w| core_lower(w))
            .filter(|w| !w.is_empty())
            .collect();
        let to_words: Vec<String> = entry.to.split_whitespace().map(str::to_string).collect();
        if from_words.is_empty() || to_words.is_empty() {
            continue;
        }
        let mut out: Vec<String> = Vec::with_capacity(tokens.len());
        let mut i = 0;
        while i < tokens.len() {
            if i + from_words.len() <= tokens.len() {
                let matches = (0..from_words.len()).all(|k| {
                    let (_, core, suffix) = split_edges(&tokens[i + k]);
                    core.to_lowercase() == from_words[k]
                        && (k + 1 < from_words.len() || from_words.len() > 0)
                        && !suffix.is_empty()
                        && (k + 1 < from_words.len() || true)
                });
                // Require punctuation on the last matched token to be preserved below.
                let _ = matches;
                let core_matches = (0..from_words.len()).all(|k| {
                    let (_, core, _) = split_edges(&tokens[i + k]);
                    core.to_lowercase() == from_words[k]
                });
                if core_matches {
                    let (prefix, core, suffix) = split_edges(&tokens[i + from_words.len() - 1]);
                    let preserve = core.chars().next().is_some_and(|c| c.is_uppercase());
                    let replacement = to_words
                        .iter()
                        .map(|w| {
                            if preserve {
                                let mut c = w.chars();
                                match c.next() {
                                    Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                                    None => String::new(),
                                }
                            } else {
                                w.clone()
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(" ");
                    let first_prefix = split_edges(&tokens[i]).0;
                    out.push(format!("{first_prefix}{replacement}{suffix}"));
                    let _ = (prefix, core);
                    i += from_words.len();
                    continue;
                }
            }
            out.push(tokens[i].clone());
            i += 1;
        }
        tokens = out;
    }
    tokens.join(" ")
}

fn spoken_list(text: &str) -> String {
    let ordinals = [
        ("first", 1usize),
        ("second", 2),
        ("third", 3),
        ("fourth", 4),
        ("fifth", 5),
        ("sixth", 6),
        ("seventh", 7),
        ("eighth", 8),
        ("ninth", 9),
        ("tenth", 10),
    ];
    let clauses: Vec<String> = text
        .split(['\n', ',', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    if clauses.len() < 2 {
        return text.to_string();
    }
    let mut items: Vec<(usize, String)> = Vec::new();
    for clause in &clauses {
        let mut words = clause.split_whitespace();
        let Some(first) = words.next() else {
            continue;
        };
        let lower = core_lower(first);
        let ordinal = ordinals.iter().find(|(name, _)| *name == lower);
        let Some((_, number)) = ordinal else {
            // Non-list text in the middle means this is not a spoken list.
            if !items.is_empty() {
                return text.to_string();
            }
            continue;
        };
        let rest: Vec<&str> = words.collect();
        if rest.is_empty() {
            return text.to_string();
        }
        items.push((*number, rest.join(" ")));
    }
    if items.len() < 2 || items[0].0 != 1 || items[1].0 != 2 {
        return text.to_string();
    }
    items
        .into_iter()
        .map(|(n, item)| {
            let mut chars = item.chars();
            let body = match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            };
            format!("{n}. {body}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn apply_grammar(text: &str) -> String {
    let mut tokens: Vec<String> = text.split_whitespace().map(str::to_string).collect();
    if tokens.is_empty() {
        return text.to_string();
    }
    let aux_do = ["do", "does", "did", "don't", "doesn't", "didn't", "dont", "doesnt", "didnt"];
    let have_words = ["have", "has", "had", "'ve", "ve"];
    let past_to_base = [
        ("went", "go"),
        ("saw", "see"),
        ("came", "come"),
        ("took", "take"),
        ("made", "make"),
        ("got", "get"),
        ("ran", "run"),
        ("ate", "eat"),
        ("gave", "give"),
        ("knew", "know"),
        ("said", "say"),
        ("told", "tell"),
        ("found", "find"),
        ("thought", "think"),
        ("bought", "buy"),
        ("brought", "bring"),
        ("wrote", "write"),
        ("drove", "drive"),
        ("spoke", "speak"),
        ("chose", "choose"),
        ("began", "begin"),
        ("drank", "drink"),
        ("sang", "sing"),
        ("swam", "swim"),
        ("broke", "break"),
        ("was", "be"),
        ("were", "be"),
        ("had", "have"),
    ];
    let perfect = [
        ("went", "gone"),
        ("saw", "seen"),
        ("did", "done"),
        ("came", "come"),
        ("took", "taken"),
        ("ate", "eaten"),
        ("gave", "given"),
        ("wrote", "written"),
        ("drove", "driven"),
        ("spoke", "spoken"),
        ("chose", "chosen"),
        ("began", "begun"),
        ("drank", "drunk"),
        ("broke", "broken"),
        ("fell", "fallen"),
        ("knew", "known"),
    ];

    for i in 0..tokens.len() {
        let (_, core, _) = split_edges(&tokens[i]);
        let lower = core.to_lowercase();
        if lower.is_empty() {
            continue;
        }
        // "could of" -> "could have"
        if lower == "of" && i > 0 {
            let prev = core_lower(&tokens[i - 1]);
            if matches!(prev.as_str(), "could" | "would" | "should" | "must" | "might") {
                tokens[i] = replace_core(&tokens[i], "have", true);
                continue;
            }
        }
        // "does she has" -> "does she have"
        if lower == "has" && i > 0 {
            let near_do = tokens[..i]
                .iter()
                .rev()
                .take(3)
                .any(|t| aux_do.contains(&core_lower(t).as_str()));
            if near_do {
                tokens[i] = replace_core(&tokens[i], "have", true);
                continue;
            }
        }
        // Past tense after do/does/did -> base form.
        if let Some((_, base)) = past_to_base.iter().find(|(p, _)| *p == lower) {
            let near_do = tokens[..i]
                .iter()
                .rev()
                .take(3)
                .any(|t| aux_do.contains(&core_lower(t).as_str()));
            if near_do {
                tokens[i] = replace_core(&tokens[i], base, true);
                continue;
            }
        }
        // Past form after have/has/had -> past participle.
        if let Some((_, part)) = perfect.iter().find(|(p, _)| *p == lower) {
            let near_have = tokens[..i]
                .iter()
                .rev()
                .take(2)
                .any(|t| have_words.contains(&core_lower(t).as_str()));
            if near_have {
                tokens[i] = replace_core(&tokens[i], part, true);
            }
        }
    }
    tokens.join(" ")
}

fn fix_punctuation(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 4);
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == ' ' || c == '\t' {
            // Drop spaces before punctuation and before a newline.
            let prev = out.chars().last();
            let next = chars[i + 1..].iter().find(|ch| **ch != ' ' && **ch != '\t');
            let before_punct = next.is_some_and(|n| matches!(n, ',' | '.' | '!' | '?' | ';' | ':' | '।'));
            if prev.is_some_and(|p| p == '\n') || before_punct {
                i += 1;
                continue;
            }
            if !out.ends_with(' ') {
                out.push(' ');
            }
            i += 1;
            continue;
        }
        if c == '\n' {
            while out.ends_with(' ') {
                out.pop();
            }
            if !out.ends_with('\n') {
                out.push('\n');
            }
            i += 1;
            continue;
        }
        out.push(c);
        // Ensure one space after comma/semicolon/colon when followed by a word.
        if matches!(c, ',' | ';' | ':') {
            if i + 1 < chars.len() && chars[i + 1] != ' ' && chars[i + 1] != '\n' {
                out.push(' ');
            }
        }
        i += 1;
    }

    let mut text = out.trim().to_string();
    if text.is_empty() {
        return text;
    }

    // Capitalize sentence starts and the standalone English "i".
    let mut result = String::with_capacity(text.len() + 2);
    let mut capitalize_next = true;
    let mut word_start = true;
    let mut prev_char = ' ';
    let chars: Vec<char> = text.chars().collect();
    for (idx, c) in chars.iter().copied().enumerate() {
        if c.is_alphabetic() {
            if word_start && capitalize_next {
                result.extend(c.to_uppercase());
                capitalize_next = false;
            } else {
                result.push(c);
            }
            word_start = false;
        } else {
            result.push(c);
            word_start = !c.is_alphanumeric();
            if matches!(c, '.' | '!' | '?' | '।' | '\n') {
                capitalize_next = true;
            }
            // Standalone "i"
            if c == 'i'
                && !prev_char.is_alphabetic()
                && chars.get(idx + 1).is_none_or(|n| !n.is_alphabetic())
            {
                result.pop();
                result.push('I');
                word_start = false;
            }
        }
        prev_char = c;
    }
    text = result;

    // Fix standalone "i" punctuation attached: " i." -> " I." while keeping list newlines.
    text = text
        .split('\n')
        .map(|line| {
            line.split_whitespace()
                .map(|tok| {
                    let (prefix, core, suffix) = split_edges(tok);
                    if core == "i" {
                        format!("{prefix}I{suffix}")
                    } else {
                        tok.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n");

    // Fix trailing punctuation.
    while text.ends_with(',') || text.ends_with(';') || text.ends_with(':') || text.ends_with(' ') {
        text.pop();
    }
    if text.is_empty() {
        return text;
    }
    let last = text.chars().last().unwrap_or('.');
    if !matches!(last, '.' | '!' | '?' | '।' | '。' | '？' | '！') {
        let first_word = text
            .split_whitespace()
            .next()
            .map(core_lower)
            .unwrap_or_default();
        let is_question = matches!(
            first_word.as_str(),
            "who" | "what" | "where" | "when" | "why" | "which" | "how" | "do" | "does"
                | "did" | "can" | "could" | "will" | "would" | "should" | "is" | "are" | "am"
                | "was" | "were" | "have" | "has" | "had"
        );
        text.push(if is_question { '?' } else { '.' });
    }
    text
}

fn build_prompt(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return String::new();
    }
    let mut sentences: Vec<String> = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        current.push(c);
        if matches!(c, '.' | '!' | '?' | '।' | '\n') {
            let part = current.trim().trim_end_matches(['.', '!', '?', '।', '\n']).trim();
            if !part.is_empty() {
                sentences.push(part.to_string());
            }
            current.clear();
        }
    }
    let tail = current.trim();
    if !tail.is_empty() {
        sentences.push(tail.to_string());
    }
    if sentences.is_empty() {
        sentences.push(text.to_string());
    }
    let mut goal = sentences.remove(0);
    let mut requirements: Vec<String> = sentences
        .into_iter()
        .flat_map(|s| {
            s.split(';')
                .flat_map(|p| p.split(" and then "))
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .collect();

    if requirements.is_empty() {
        let lower = goal.to_lowercase();
        if let Some(pos) = lower.find(" with ") {
            let rest = goal[pos + 6..].trim().to_string();
            goal = goal[..pos].trim().to_string();
            requirements.extend(
                rest.split(" and ")
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .map(str::to_string),
            );
        }
    }

    let cap_first = |s: &str| {
        let mut chars = s.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            None => String::new(),
        }
    };
    let mut out = format!("Goal: {}.", cap_first(goal.trim_end_matches(['.', '!', '?'])));
    if !requirements.is_empty() {
        out.push_str("\n\nRequirements:\n");
        for req in requirements {
            out.push_str(&format!("- {}.\n", cap_first(req.trim_end_matches(['.', '!', '?']))));
        }
        out = out.trim_end().to_string();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vocab(from: &str, to: &str, uses: u32) -> StoredVocabEntry {
        StoredVocabEntry {
            from: from.to_string(),
            to: to.to_string(),
            uses,
        }
    }

    #[test]
    fn removes_fillers_and_fixes_corrections() {
        assert_eq!(
            clean_transcript("I um think this is uh good", true, true, &[]),
            "I think this is good."
        );
        assert_eq!(
            clean_transcript("Get apples first, no wait, oranges first, then milk", true, true, &[]),
            "Get oranges first, then milk."
        );
        assert_eq!(
            clean_transcript("I want tea, sorry, coffee", true, true, &[]),
            "I want coffee."
        );
    }

    #[test]
    fn spoken_list_and_grammar_fixes() {
        assert_eq!(
            clean_transcript("first buy milk, second call mom, third send email", true, true, &[]),
            "1. Buy milk\n2. Call mom\n3. Send email."
        );
        assert_eq!(
            clean_transcript("did he went home", true, true, &[]),
            "Did he go home?"
        );
        assert_eq!(
            clean_transcript("she could of went earlier", true, true, &[]),
            "She could have gone earlier."
        );
    }

    #[test]
    fn vocabulary_applies_after_two_uses() {
        let list = vec![vocab("koto vox", "KotoVox", 2), vocab("new york", "New York", 1)];
        assert_eq!(
            clean_transcript("open koto vox in new york", true, true, &list),
            "Open KotoVox in new york."
        );
    }

    #[test]
    fn prompt_rewrite_creates_goal_and_requirements() {
        let out = rewrite_text("Make a coffee shop page with a menu and contact form", "prompt", &[]);
        assert!(out.starts_with("Goal: Make a coffee shop page."));
        assert!(out.contains("Requirements:\n- A menu."));
        assert!(out.contains("- Contact form."));
    }

    #[test]
    fn punctuation_can_be_disabled() {
        assert_eq!(
            clean_transcript("uh hello world", true, false, &[]),
            "hello world"
        );
        assert_eq!(
            clean_transcript("hello um world", false, true, &[]),
            "Hello um world."
        );
    }
}
