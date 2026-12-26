//! CV analysis engine: reads the text of a CV, extracts its information and
//! judges it against a company's requirements.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

// ---------- Request / Response ----------

#[derive(Deserialize)]
pub struct AnalyzeRequest {
    pub cv_text: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub min_years: Option<f32>,
    #[serde(default)]
    pub min_education: Option<String>,
    #[serde(default)]
    pub min_gpa: Option<f32>,
    #[serde(default)]
    pub pass_score: Option<u32>,
}

#[derive(Serialize)]
pub struct Section {
    pub title: String,
    pub lines: Vec<String>,
}

#[derive(Serialize)]
pub struct Criterion {
    pub label: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Serialize)]
pub struct AnalyzeResponse {
    pub name: String,
    pub email: String,
    pub phone: String,
    pub gpa: Option<f32>,
    pub education_level: String,
    pub years_experience: f32,
    pub sections: Vec<Section>,
    pub criteria: Vec<Criterion>,
    pub score: u32,
    pub fit: bool,
    pub verdict: String,
}

// ---------- Text helpers ----------

// Lowercase, strip punctuation, collapse spaces, pad with spaces
// so " sql " matches the word "sql" but not "mysql".
fn normalize(s: &str) -> String {
    let cleaned: String = s
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '+' || c == '#' { c } else { ' ' })
        .collect();
    format!(" {} ", cleaned.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn fmt_num(v: f32) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{}", v.round() as i32)
    } else {
        format!("{:.1}", v)
    }
}

// ---------- Section detection ----------

fn section_title(line: &str) -> Option<&'static str> {
    let l = line.trim().trim_end_matches(':').trim().to_lowercase();
    let l = l.split_whitespace().collect::<Vec<_>>().join(" ");
    if l.is_empty() || l.chars().count() > 40 {
        return None;
    }
    let t = match l.as_str() {
        "profil" | "profile" | "profil singkat" | "professional summary" | "summary"
        | "ringkasan" | "ringkasan profesional" | "tentang saya" | "about me" | "objective"
        | "career objective" | "tujuan karir" | "tujuan karier" => "Ringkasan / Profil",
        "pendidikan" | "riwayat pendidikan" | "pendidikan formal" | "education"
        | "educational background" | "academic background" => "Pendidikan",
        "pengalaman kerja" | "pengalaman" | "riwayat pekerjaan" | "pengalaman profesional"
        | "work experience" | "professional experience" | "experience" | "employment history"
        | "work history" => "Pengalaman Kerja",
        "pengalaman organisasi" | "organisasi" | "pengalaman kepanitiaan" | "organization"
        | "organizational experience" | "volunteer" => "Organisasi",
        "keahlian" | "skill" | "skills" | "hard skill" | "hard skills" | "soft skill"
        | "soft skills" | "keterampilan" | "kemampuan" | "technical skills" | "kompetensi"
        | "keahlian teknis" => "Keahlian",
        "sertifikat" | "sertifikasi" | "certificate" | "certificates" | "certification"
        | "certifications" | "pelatihan" | "training" | "kursus" | "courses" => {
            "Sertifikasi & Pelatihan"
        }
        "proyek" | "project" | "projects" | "portfolio" | "portofolio" => "Proyek",
        "bahasa" | "language" | "languages" | "kemampuan bahasa" => "Bahasa",
        "penghargaan" | "prestasi" | "awards" | "achievements" | "honors" => "Penghargaan",
        "kontak" | "contact" | "informasi kontak" | "data diri" | "personal information"
        | "personal details" => "Kontak / Data Diri",
        "referensi" | "references" => "Referensi",
        _ => return None,
    };
    Some(t)
}

// Returns (lines before the first heading, [(heading, lines)]).
fn split_sections(text: &str) -> (Vec<String>, Vec<(String, Vec<String>)>) {
    let mut header: Vec<String> = Vec::new();
    let mut sections: Vec<(String, Vec<String>)> = Vec::new();
    for raw in text.lines() {
        let line = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            continue;
        }
        if let Some(t) = section_title(&line) {
            sections.push((t.to_string(), Vec::new()));
        } else if let Some(last) = sections.last_mut() {
            last.1.push(line);
        } else {
            header.push(line);
        }
    }
    (header, sections)
}

fn section_lines(sections: &[(String, Vec<String>)], title: &str) -> Vec<String> {
    let mut v = Vec::new();
    for (t, l) in sections {
        if t.as_str() == title {
            v.extend(l.iter().cloned());
        }
    }
    v
}

// ---------- Contact info ----------

fn find_email(text: &str) -> String {
    for tok in text.split_whitespace() {
        let t = tok.trim_matches(|c: char| {
            !c.is_alphanumeric() && c != '@' && c != '.' && c != '_' && c != '-' && c != '+'
        });
        let t = t.rsplit(':').next().unwrap_or(t);
        if t.contains('@') && !t.starts_with('@') && !t.ends_with('.') {
            if let Some(domain) = t.rsplit('@').next() {
                if domain.contains('.') {
                    return t.to_string();
                }
            }
        }
    }
    String::new()
}

fn is_phoneish(t: &str) -> bool {
    !t.is_empty()
        && t.chars().any(|c| c.is_ascii_digit())
        && t.chars().all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '(' | ')' | '.'))
}

fn find_phone(text: &str) -> String {
    for line in text.lines() {
        let toks: Vec<&str> = line.split_whitespace().collect();
        let mut i = 0;
        while i < toks.len() {
            if is_phoneish(toks[i]) {
                let mut j = i;
                let mut group: Vec<&str> = Vec::new();
                while j < toks.len() && is_phoneish(toks[j]) {
                    group.push(toks[j]);
                    j += 1;
                }
                let joined = group.join(" ");
                let digits: String = joined.chars().filter(|c| c.is_ascii_digit()).collect();
                let ok_prefix = digits.starts_with("08")
                    || digits.starts_with("62")
                    || (joined.starts_with('+') && digits.len() >= 9);
                if (9..=15).contains(&digits.len()) && ok_prefix {
                    return joined;
                }
                i = j;
            } else {
                i += 1;
            }
        }
    }
    String::new()
}

fn guess_name(text: &str) -> String {
    let lines = text
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .take(12);
    for raw in lines {
        if section_title(&raw).is_some() {
            continue;
        }
        let words = raw.split_whitespace().count();
        let lower = raw.to_lowercase();
        if raw.contains('@')
            || raw.chars().any(|c| c.is_ascii_digit())
            || words == 0
            || words > 5
            || lower.contains("curriculum")
            || lower.contains("resume")
            || lower.contains("http")
            || lower == "cv"
        {
            continue;
        }
        if raw
            .chars()
            .all(|c| c.is_alphabetic() || c == ' ' || c == '.' || c == ',' || c == '\'' || c == '-')
        {
            return raw;
        }
    }
    String::new()
}

// ---------- Education ----------

const EDU: [(u32, &str, &[&str]); 5] = [
    (5, "S3", &[" s3 ", " doktor ", " doctoral ", " phd "]),
    (4, "S2", &[" s2 ", " magister ", " master of ", " masters "]),
    (3, "S1", &[" s1 ", " sarjana ", " bachelor ", " d4 ", " strata 1 "]),
    (2, "D3", &[" d3 ", " diploma ", " d iii "]),
    (1, "SMA/SMK", &[" sma ", " smk ", " slta ", " high school "]),
];

fn education_rank(norm: &str) -> (u32, &'static str) {
    for (rank, label, pats) in EDU.iter() {
        if pats.iter().any(|p| norm.contains(*p)) {
            return (*rank, *label);
        }
    }
    (0, "")
}

fn rank_of_label(s: &str) -> u32 {
    match s.trim().to_uppercase().as_str() {
        "SMA" | "SMK" | "SMA/SMK" => 1,
        "D3" => 2,
        "S1" | "D4" => 3,
        "S2" => 4,
        "S3" => 5,
        _ => 0,
    }
}

fn find_gpa(text: &str) -> Option<f32> {
    let lower = text.to_lowercase();
    for key in ["ipk", "gpa"] {
        let mut start = 0;
        while let Some(pos) = lower[start..].find(key) {
            let after = &lower[start + pos + key.len()..];
            let mut num = String::new();
            let mut skipped = 0;
            for c in after.chars() {
                if c.is_ascii_digit() || ((c == '.' || c == ',') && !num.is_empty()) {
                    num.push(if c == ',' { '.' } else { c });
                } else if num.is_empty() && skipped < 6 {
                    skipped += 1;
                } else {
                    break;
                }
            }
            if let Ok(v) = num.trim_end_matches('.').parse::<f32>() {
                if (1.0..=4.0).contains(&v) {
                    return Some(v);
                }
            }
            start += pos + key.len();
        }
    }
    None
}

// ---------- Work experience ----------

fn now_months() -> i32 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    1970 * 12 + (secs as f64 / 2_629_746.0) as i32
}

fn month_of(tok: &str) -> Option<i32> {
    let m = match tok {
        "jan" | "januari" | "january" => 0,
        "feb" | "februari" | "february" | "pebruari" => 1,
        "mar" | "maret" | "march" => 2,
        "apr" | "april" => 3,
        "mei" | "may" => 4,
        "jun" | "juni" | "june" => 5,
        "jul" | "juli" | "july" => 6,
        "agu" | "agt" | "agus" | "agustus" | "aug" | "august" => 7,
        "sep" | "sept" | "september" => 8,
        "okt" | "oktober" | "oct" | "october" => 9,
        "nov" | "november" | "nop" | "nopember" => 10,
        "des" | "desember" | "dec" | "december" => 11,
        _ => return None,
    };
    Some(m)
}

// "Feb 2020 - Mei 2026", "2022 - sekarang", "Jun - Sep 2026" -> (start, end) in months.
fn line_interval(line: &str, now: i32) -> Option<(i32, i32)> {
    let norm = normalize(line);
    let toks: Vec<&str> = norm.split_whitespace().collect();
    let mut dates: Vec<i32> = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        if t.len() == 4 {
            if let Ok(y) = t.parse::<i32>() {
                if (1990..=2040).contains(&y) {
                    let m0 = if i >= 1 { month_of(toks[i - 1]) } else { None };
                    let m1 = if i >= 2 { month_of(toks[i - 2]) } else { None };
                    if let (Some(a), Some(b)) = (m1, m0) {
                        dates.push(y * 12 + a);
                        dates.push(y * 12 + b);
                    } else {
                        dates.push(y * 12 + m0.unwrap_or(6));
                    }
                    continue;
                }
            }
        }
        if dates.len() == 1
            && matches!(*t, "sekarang" | "present" | "now" | "kini" | "current")
        {
            dates.push(now);
        }
    }
    if dates.len() >= 2 {
        let a = dates[0].min(dates[1]);
        let b = dates[0].max(dates[1]);
        return Some((a, b));
    }
    None
}

fn merged_years(mut iv: Vec<(i32, i32)>) -> f32 {
    iv.sort();
    let mut total = 0;
    let mut cur: Option<(i32, i32)> = None;
    for (a, b) in iv {
        match cur {
            None => {
                cur = Some((a, b));
            }
            Some((ca, cb)) => {
                if a <= cb {
                    cur = Some((ca, cb.max(b)));
                } else {
                    total += cb - ca;
                    cur = Some((a, b));
                }
            }
        }
    }
    if let Some((a, b)) = cur {
        total += b - a;
    }
    total as f32 / 12.0
}

// Finds statements like "3 tahun" / "5 years" (ignores numbers above 15, e.g. age).
fn find_years(norm: &str) -> Option<f32> {
    let toks: Vec<&str> = norm.split_whitespace().collect();
    let mut best: Option<f32> = None;
    for w in toks.windows(2) {
        if matches!(w[1], "tahun" | "thn" | "year" | "years") {
            if let Ok(n) = w[0].parse::<f32>() {
                if n <= 15.0 {
                    best = Some(best.map_or(n, |b| b.max(n)));
                }
            }
        }
    }
    best
}

// ---------- Main analysis ----------

pub fn analyze(req: &AnalyzeRequest) -> AnalyzeResponse {
    let text = req.cv_text.clone();
    let text_norm = normalize(&text);
    let (header, sections) = split_sections(&text);
    let now = now_months();

    // Basic info
    let name = guess_name(&text);
    let email = find_email(&text);
    let phone = find_phone(&text);
    let gpa = find_gpa(&text);

    // Education
    let edu_lines = section_lines(&sections, "Pendidikan");
    let edu_norm = if edu_lines.is_empty() {
        text_norm.clone()
    } else {
        normalize(&edu_lines.join(" "))
    };
    let (edu_rank, edu_label) = education_rank(&edu_norm);

    // Work experience
    let mut exp_lines = section_lines(&sections, "Pengalaman Kerja");
    if exp_lines.is_empty() {
        for (t, l) in &sections {
            if t.as_str() != "Pendidikan" {
                exp_lines.extend(l.iter().cloned());
            }
        }
        exp_lines.extend(header.iter().cloned());
    }
    let intervals: Vec<(i32, i32)> = exp_lines
        .iter()
        .filter_map(|l| line_interval(l, now))
        .filter(|&(a, b)| b >= a && b - a <= 12 * 45)
        .collect();
    let computed = merged_years(intervals);
    let stated = find_years(&text_norm).unwrap_or(0.0);
    let years = (computed.max(stated) * 10.0).round() / 10.0;

    // Company requirements
    let pass = req.pass_score.unwrap_or(70).clamp(1, 100);
    let mut criteria: Vec<Criterion> = Vec::new();
    let mut weight_sum = 0.0f32;
    let mut got = 0.0f32;
    let mut hard_fail = false;

    if let Some(min) = req.min_years.filter(|m| *m > 0.0) {
        let ok = years >= min;
        weight_sum += 15.0;
        got += 15.0 * (years / min).min(1.0);
        if !ok {
            hard_fail = true;
        }
        criteria.push(Criterion {
            label: format!("Pengalaman minimal {} tahun", fmt_num(min)),
            passed: ok,
            detail: format!("terbaca sekitar {} tahun", fmt_num(years)),
        });
    }

    if let Some(req_edu) = req
        .min_education
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        let need = rank_of_label(req_edu);
        if need > 0 {
            let ok = edu_rank >= need;
            weight_sum += 15.0;
            if ok {
                got += 15.0;
            } else {
                hard_fail = true;
            }
            criteria.push(Criterion {
                label: format!("Pendidikan minimal {}", req_edu),
                passed: ok,
                detail: if edu_label.is_empty() {
                    "jenjang tidak terbaca di CV".to_string()
                } else {
                    format!("terbaca: {}", edu_label)
                },
            });
        }
    }

    if let Some(min) = req.min_gpa.filter(|g| *g > 0.0) {
        let ok = gpa.map_or(false, |g| g + 0.001 >= min);
        weight_sum += 10.0;
        if ok {
            got += 10.0;
        } else {
            hard_fail = true;
        }
        criteria.push(Criterion {
            label: format!("IPK minimal {:.2}", min),
            passed: ok,
            detail: match gpa {
                Some(g) => format!("terbaca {:.2}", g),
                None => "IPK tidak terbaca di CV".to_string(),
            },
        });
    }

    let mut seen = HashSet::new();
    let mut kw_total = 0usize;
    let mut kw_hit = 0usize;
    let mut kw_criteria: Vec<Criterion> = Vec::new();
    for kw in req.keywords.iter().map(|k| k.trim()).filter(|k| !k.is_empty()) {
        if !seen.insert(kw.to_lowercase()) {
            continue;
        }
        kw_total += 1;
        let hit = text_norm.contains(&normalize(kw));
        if hit {
            kw_hit += 1;
        }
        kw_criteria.push(Criterion {
            label: format!("Keyword: {}", kw),
            passed: hit,
            detail: if hit { "ditemukan di CV" } else { "tidak ditemukan di CV" }.to_string(),
        });
    }
    if kw_total > 0 {
        weight_sum += 60.0;
        got += 60.0 * kw_hit as f32 / kw_total as f32;
    }
    criteria.extend(kw_criteria);

    let score = if weight_sum > 0.0 {
        (got / weight_sum * 100.0).round() as u32
    } else {
        0
    };
    let fit = score >= pass && !hard_fail;
    let verdict = if fit { "Cocok" } else { "Tidak cocok" };

    // Output sections (everything that was read from the CV)
    let mut out: Vec<Section> = Vec::new();
    if !header.is_empty() {
        let title = if sections.is_empty() {
            "Isi CV (judul bagian tidak terdeteksi)"
        } else {
            "Bagian Atas CV"
        };
        out.push(Section {
            title: title.to_string(),
            lines: header.clone(),
        });
    }
    for (title, lines) in &sections {
        if let Some(s) = out.iter_mut().find(|s| s.title == *title) {
            s.lines.extend(lines.iter().cloned());
        } else {
            out.push(Section {
                title: title.clone(),
                lines: lines.clone(),
            });
        }
    }

    AnalyzeResponse {
        name,
        email,
        phone,
        gpa,
        education_level: edu_label.to_string(),
        years_experience: years,
        sections: out,
        criteria,
        score,
        fit,
        verdict: verdict.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CV: &str = "HILMI FAILASUF
Batang, Jawa Tengah
0812-3456-7890
hilmi@example.com

Profil
Lulusan S1 Teknologi Informasi.

Pendidikan
ITSNU Pekalongan
S1 Teknologi Informasi 2021 - 2025
IPK: 3,70

Pengalaman Kerja
Store Staff - Gudang Sufa Grosir
Feb 2020 - Mei 2026
Operator Produksi
Jun - Sep 2026

Keahlian
Microsoft Excel, Recruitment, Laravel
";

    fn req(min_years: Option<f32>, edu: Option<&str>, gpa: Option<f32>) -> AnalyzeRequest {
        AnalyzeRequest {
            cv_text: CV.to_string(),
            keywords: vec!["excel".into(), "recruitment".into(), "sql".into(), "laravel".into()],
            min_years,
            min_education: edu.map(|s| s.to_string()),
            min_gpa: gpa,
            pass_score: Some(70),
        }
    }

    #[test]
    fn extracts_basic_info() {
        let r = analyze(&req(None, None, None));
        assert_eq!(r.name, "HILMI FAILASUF");
        assert_eq!(r.email, "hilmi@example.com");
        assert_eq!(r.phone, "0812-3456-7890");
        assert_eq!(r.education_level, "S1");
        assert_eq!(r.gpa, Some(3.7));
        assert!(r.years_experience >= 6.0);
    }

    #[test]
    fn fits_when_requirements_met() {
        let r = analyze(&req(Some(3.0), Some("S1"), Some(3.0)));
        assert!(r.fit, "score {}", r.score);
    }

    #[test]
    fn fails_when_education_too_low() {
        let r = analyze(&req(Some(3.0), Some("S2"), Some(3.0)));
        assert!(!r.fit);
        assert_eq!(r.verdict, "Tidak cocok");
    }
}
