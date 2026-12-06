//! Subtitles drawn by the app itself (Android, where no ffmpeg burns them in): the dialogue of an
//! ASS file as timed plain-text cues.

/// One line of dialogue, shown from `start` to `end` (seconds).
#[derive(Debug, PartialEq)]
pub(crate) struct Cue {
    pub(crate) start: f32,
    pub(crate) end: f32,
    pub(crate) text: String,
}

/// The `Dialogue:` lines of an ASS file, in start order. Styling (fonts, positions, karaoke) is
/// dropped; line breaks are kept.
// shortcut: every cue is drawn bottom-centred in one style; signs positioned elsewhere on screen
// land there too. Honour \pos and styles if typesetting matters.
pub(crate) fn parse_ass(ass: &str) -> Vec<Cue> {
    // Field order comes from the [Events] Format line (the last Format before the dialogue);
    // Text is always last, so splitting into that many parts keeps its commas.
    let mut fields: Vec<String> = ["Layer", "Start", "End", "Style", "Name", "MarginL", "MarginR", "MarginV", "Effect", "Text"].map(String::from).to_vec();
    let mut cues = Vec::new();
    for line in ass.lines() {
        if let Some(f) = line.strip_prefix("Format:") {
            fields = f.split(',').map(|s| s.trim().to_owned()).collect();
        } else if let Some(d) = line.strip_prefix("Dialogue:") {
            let parts: Vec<&str> = d.splitn(fields.len(), ',').collect();
            let field = |name: &str| fields.iter().position(|f| f == name).and_then(|i| parts.get(i)).map(|s| s.trim());
            let (Some(start), Some(end), Some(text)) = (field("Start").and_then(time), field("End").and_then(time), field("Text")) else { continue };
            let text = plain(text);
            if !text.is_empty() {
                cues.push(Cue { start, end, text });
            }
        }
    }
    cues.sort_by(|a, b| a.start.total_cmp(&b.start));
    cues
}

/// "0:01:02.50" as seconds.
fn time(t: &str) -> Option<f32> {
    let mut parts = t.split(':');
    let (h, m, s) = (parts.next()?.parse::<f32>().ok()?, parts.next()?.parse::<f32>().ok()?, parts.next()?.parse::<f32>().ok()?);
    Some(h * 3600.0 + m * 60.0 + s)
}

/// Text without `{...}` override tags, with ASS line breaks and hard spaces made plain.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for ch in text.chars() {
        match ch {
            '{' => depth += 1,
            '}' => depth = (depth - 1).max(0),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out.replace("\\N", "\n").replace("\\n", "\n").replace("\\h", " ").trim().to_owned()
}

/// The cues showing at `t`, joined line by line; None when nothing is on screen.
pub(crate) fn at(cues: &[Cue], t: f32) -> Option<String> {
    let lines: Vec<&str> = cues.iter().take_while(|c| c.start <= t).filter(|c| t < c.end).map(|c| c.text.as_str()).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_dialogue_without_styling() {
        let ass = "[Script Info]\nTitle: x\n\n[V4+ Styles]\nFormat: Name, Fontname\nStyle: Default,Arial\n\n[Events]\n\
                   Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n\
                   Dialogue: 0,0:00:05.00,0:00:07.50,Default,,0,0,0,,{\\i1}Halo,{\\i0} dunia\\Nbaris dua\n\
                   Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Pertama\n";
        let cues = parse_ass(ass);
        assert_eq!(cues[0], Cue { start: 1.0, end: 2.0, text: "Pertama".into() });
        assert_eq!(cues[1].text, "Halo, dunia\nbaris dua");
        assert_eq!(at(&cues, 6.0).as_deref(), Some("Halo, dunia\nbaris dua"));
        assert_eq!(at(&cues, 3.0), None);
    }
}
