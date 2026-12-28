//! Finds one-time codes in notification text. Runs on this PC only.

/// Whole words. A star stands for more letters: endings, or the first half of a compound. Languages written without spaces
/// need none.
const HINTS: &[&str] = &[
    "code",
    "otp",
    "one-time",
    "one time",
    "passcode",
    "*ngscode",
    "*heitscode",
    "*ngskod*",
    "einmalcode",
    "anmeldecode",
    "verificatiecode",
    "inlogcode",
    "logincode",
    "aanmeldcode",
    "accesscode",
    "pincode",
    "prüfcode",
    "codes",
    "passcodes",
    "*ngscodes",
    "*onscode",
    "*ffscode",
    "*rollcode",
    "*rolecode",
    "*onskod*",
    "*tskod*",
    "*dskod*",
    "*eskod*",
    "pinkod*",
    "verification",
    "verify",
    "login",
    "log in",
    "sign in",
    "sign-in",
    "2fa",
    "kod*",
    "hasło jednorazowe",
    "*weryfik*",
    "*logowani*",
    "autoryz*",
    "uwierzyteln*",
    "código*",
    "codigo*",
    "codice",
    "bestätigung*",
    "bestatigung*",
    "код*",
    "*kód*",
    "doğrulama*",
    "şifre*",
    "mã xác",
    "验证码",
    "校验码",
    "动态码",
    "确认码",
    "安全码",
    "登录码",
    "一次性密码",
    "驗證碼",
    "動態碼",
    "確認碼",
    "安全碼",
    "一次性密碼",
    "認証",
    "確認コード",
    "確認番号",
    "ワンタイム",
    "パスコード",
    "인증번호",
    "인증 번호",
    "인증코드",
    "인증 코드",
    "확인 코드",
];

/// How many characters may be between a hint and its code: a long sentence, but not a whole summary.
const NEAR: usize = 60;
/// Banks put more between them, in one sentence. In bytes, so letters outside ASCII count for more.
const SENTENCE: usize = 120;

/// Codex and T3 Code write about programs, where numbers and the word "code" mean nothing. Takes ids and names of the sender.
pub fn from_agent(sender: &[&str]) -> bool {
    sender.iter().map(|s| s.to_lowercase()).any(|s| s == "codex" || ["openai.codex", "t3 code", "t3code"].iter().any(|a| s.contains(a)))
}

/// Where the hints are, first and last, in characters of the text.
fn hints(text: &str) -> Vec<(usize, usize)> {
    // Small letters may be more, or longer, than the letters they come from.
    let (low, from): (String, Vec<usize>) = text.chars().enumerate().flat_map(|(i, c)| c.to_lowercase().map(move |l| (l, i))).unzip();
    // Chinese, Japanese and Korean start at U+2E80.
    let letter = |c: Option<char>| c.is_some_and(|c| c < '\u{2e80}' && (c.is_alphanumeric() || c == '_'));
    let mut found = vec![];
    for h in HINTS {
        let word = h.trim_matches('*');
        for (at, _) in low.match_indices(word) {
            let (before, after) = (&low[..at], &low[at + word.len()..]);
            let starts = h.starts_with('*') || !(letter(before.chars().next_back()) && letter(word.chars().next()));
            let ends = h.ends_with('*') || !(letter(word.chars().next_back()) && letter(after.chars().next()));
            // The name of a program says nothing about a number.
            let program = *h == "code" && ["claude ", "visual studio ", "vs "].iter().any(|p| before.ends_with(p));
            if starts && ends && !program {
                let first = before.chars().count();
                found.push((from[first], from[first + word.chars().count() - 1]));
            }
        }
    }
    found
}

fn like_a_year(tok: &str) -> bool {
    tok.len() == 4 && tok.bytes().all(|c| c.is_ascii_digit()) && (tok.starts_with("19") || tok.starts_with("20"))
}
fn plausible(tok: &str) -> bool {
    let n = tok.chars().count();
    let digits = tok.chars().filter(|c| c.is_ascii_digit()).count();
    if digits == n {
        return (4..=8).contains(&n);
    }
    // Mixed codes: 6-8 characters, upper case only, at least one digit.
    (6..=8).contains(&n) && digits >= 1 && tok.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// Something like `2024` is most likely a year. It is a code right after words that say so: "code is 2024", "Kod: 2024".
fn said_to_be(before: &str, after: &str) -> bool {
    const NAMES: [&str; 17] = ["code", "otp", "kod", "código", "codigo", "codice", "код", "kód", "kodu", "kodunuz", "mã xác minh", "mã xác thực", "码", "碼", "コード", "番号", "번호"];
    // The start of a date, a time or a number.
    if after.starts_with(['-', '/', ':']) || after.strip_prefix('.').is_some_and(|a| a.starts_with(|c: char| c.is_ascii_digit())) {
        return false;
    }
    let before = before.trim_end().to_lowercase();
    [":", "：", " is", " to", "是", "为", "為", "は"].iter().any(|s| before.strip_suffix(s).is_some_and(|b| NAMES.iter().any(|n| b.trim_end().ends_with(n))))
}

pub fn find(text: &str) -> Option<String> {
    let hints = hints(text);
    let hint_at = hints.iter().map(|h| h.0).min()?;
    let bytes: Vec<char> = text.chars().collect();
    let mut toks: Vec<(usize, String, bool)> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_alphanumeric() {
            let s = i;
            while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
                i += 1;
            }
            let money = s > 0 && matches!(bytes[s - 1], '$' | '€' | '£' | '#' | '.' | ',' | ':' | '/' | '+' | '@')
                || i < bytes.len() && matches!(bytes[i], ':' | '/' | '%' | '@')
                || i + 1 < bytes.len() && matches!(bytes[i], '.' | ',') && bytes[i + 1].is_ascii_digit();
            let bad = money && !(s > 0 && bytes[s - 1] == ':' && (s < 2 || !bytes[s - 2].is_ascii_digit()));
            toks.push((s, bytes[s..i].iter().collect(), bad));
        } else {
            i += 1;
        }
    }
    // "800 555 0199" and "800-555-0199" are telephone numbers, and no part of them is a code.
    let sign = |a: &(usize, String, bool), b: &(usize, String, bool)| {
        let end = a.0 + a.1.len();
        (b.0 == end + 1 && [a, b].iter().all(|t| t.1.bytes().all(|c| c.is_ascii_digit()))).then(|| bytes[end])
    };
    for i in 2..toks.len() {
        let first = sign(&toks[i - 2], &toks[i - 1]);
        if first.is_some() && first == sign(&toks[i - 1], &toks[i]) {
            toks[i - 2..=i].iter_mut().for_each(|t| t.2 = true);
        }
    }
    // "482 913" and "482-913" are one code.
    let mut cands: Vec<(usize, String)> = Vec::new();
    for w in toks.windows(2) {
        let d3 = |t: &str| t.len() == 3 && t.bytes().all(|c| c.is_ascii_digit());
        if d3(&w[0].1) && d3(&w[1].1) && w[1].0 == w[0].0 + 4 && !w[0].2 && !w[1].2 {
            cands.push((w[0].0, format!("{}{}", w[0].1, w[1].1)));
        }
    }
    let part = |r: &[char]| r.iter().collect::<String>();
    let year = |at: usize, t: &str| like_a_year(t) && !said_to_be(&part(&bytes[..at]), &part(&bytes[at + 4..]));
    cands.extend(toks.iter().filter(|t| !t.2 && plausible(&t.1) && !year(t.0, &t.1)).map(|t| (t.0, t.1.clone())));
    let near = |at: usize, len: usize| {
        hints.iter().any(|&(first, last)| {
            let gap = if at > last { &bytes[last + 1..at] } else { &bytes[at + len..first.max(at + len)] };
            gap.len() <= NEAR
                || gap.len() <= SENTENCE && {
                    let words = part(gap).replace("Rs. ", "Rs ");
                    words.len() <= SENTENCE && !["\n", "|", ". ", "! ", "? "].iter().any(|b| words.contains(b))
                }
        })
    };
    // Only then: another number nearby must not take the place of a code that is too far away.
    let best = cands.into_iter().min_by_key(|(at, c)| (c.len() != 6, (*at as i64 - hint_at as i64).abs()));
    best.filter(|(at, c)| near(*at, c.len())).map(|c| c.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds() {
        assert_eq!(find("Your login code is 482913").as_deref(), Some("482913"));
        assert_eq!(find("482 913 to Twój kod weryfikacyjny").as_deref(), Some("482913"));
        assert_eq!(find("Verification code: 7KQ2XM").as_deref(), Some("7KQ2XM"));
        assert_eq!(find("Kod: 0042. Ważny 10 minut").as_deref(), Some("0042"));
        assert_eq!(find("G-123456 is your Google verification code").as_deref(), Some("123456"));
        for t in [
            "【银行】您的验证码是482913，5分钟内有效，请勿泄露。",
            "驗證碼：482913，請於10分鐘內輸入",
            "認証コードは482913です。10分以内に入力してください",
            "[Web발신] 인증번호 482913 를 입력해 주세요",
            "Ваш код подтверждения: 482913",
            "Váš ověřovací kód je 482913",
            "Doğrulama kodunuz: 482913",
            "Mã xác minh của bạn là 482913",
        ] {
            assert_eq!(find(t).as_deref(), Some("482913"), "{t}");
        }
    }
    /// Letters that take more than one byte must not move the place of the hint.
    #[test]
    fn the_nearest_number_counts() {
        for t in [
            "Zgłoszenie żółć, źródło, świąteczną łączność: kod 482913, nr 771204",
            "🔐🔐🔐🔐🔐 code 482913, ticket 771204",
            "İİİİİİİİİİİİ code 482913, ticket 771204",
            "Ticket 771204: your code is 482913",
        ] {
            assert_eq!(find(t).as_deref(), Some("482913"), "{t}");
        }
    }
    #[test]
    fn a_code_may_look_like_a_year() {
        for t in ["Your verification code is 2024", "Kod: 2024. Ważny 10 minut", "Twój kod to 2024", "Code:2024", "验证码：2024", "認証コードは2024です"] {
            assert_eq!(find(t).as_deref(), Some("2024"), "{t}");
        }
        for t in ["Last login: 2024-12-25", "Login code: 2024-12-25", "New login in 2024", "Verify your account by May 2026", "Your code expires: 2026"] {
            assert_eq!(find(t), None, "{t}");
        }
        assert_eq!(find("Your code is 4821, valid until 2026").as_deref(), Some("4821"));
    }
    #[test]
    fn telephone_numbers_are_no_codes() {
        assert_eq!(find("Your verification code is 48291. Questions? Call 800 555 0199").as_deref(), Some("48291"));
        assert_eq!(find("Twój kod: 7391. Infolinia 801 302 302").as_deref(), Some("7391"));
        assert_eq!(find("Call +1 800-555-0199 if this login was not you"), None);
        // A date after the code does not make it one.
        assert_eq!(find("Login code 482913 24-12-2026 14:30").as_deref(), Some("482913"));
        assert_eq!(find("Login code 482 913, valid until 24.12.2026").as_deref(), Some("482913"));
    }
    #[test]
    fn ignores() {
        for t in ["Meeting at 14:30 in room 204512", "Your code review is ready, 2026", "Kod rabatowy na zakupy za 199,99 zł", "Login from 192.168.1.10", "Order #123456 login to view"] {
            assert_eq!(find(t), None, "{t}");
        }
    }
    #[test]
    fn hints_are_whole_words() {
        for t in [
            "Codex finished: 482913 rows",
            "Encoded 482913 frames",
            "The decoder read 482913 bytes",
            "Postcode 482913",
            "Barcode 482913",
            "VSCode build 482913",
            "status_code 482913",
            "Auftragsbestätigung 482913",
        ] {
            assert_eq!(find(t), None, "{t}");
        }
        for t in [
            "Kodunuz: 482913",
            "Zaloguj się kodem 482913",
            "Użyj 482913, aby zweryfikować konto",
            "Код: 482913",
            "Не сообщайте никому код482913",
            "Введите 482913 для подтверждения кода",
            "Az Ön ellenőrzőkódja: 482913",
            "Ihr Sicherheitscode lautet 482913",
            "482913 ist Ihr Bestätigungscode",
            "Ihr Einmalcode: 482913",
            "Je verificatiecode is 482913",
            "Din verifieringskod är 482913",
            "Din engangskode er 482913",
            "Şifreniz: 482913",
            "Tu código de verificación es 482913",
            "Il tuo codice è 482913",
            "Votre code de connexion : 482913",
            "Google验证码482913",
            "OTPは482913です",
            "OTP는 482913 입니다",
        ] {
            assert_eq!(find(t).as_deref(), Some("482913"), "{t}");
        }
    }
    #[test]
    fn codes_are_near_a_hint() {
        for t in [
            "Refactored the code and removed two unused modules. All tests pass on Windows and Linux.\n| rows | 482913 |",
            "| rows | 482913 |\nAll tests pass on Windows and Linux, and two unused modules are gone. Next up: the code",
            "İİİİ code İİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİİ 482913",
        ] {
            assert_eq!(find(t), None, "{t}");
        }
        for t in [
            "Your verification code for signing in to your Microsoft account is: 482913",
            "Use the code below to finish signing in to Contoso Learning Platform:\n482913",
            "482913 is your Facebook account recovery and confirmation code",
            "Dear Customer, 482913 is your SECRET OTP for a transaction of INR 2,499.00 on your card ending 4521",
            "Your WhatsApp code: 482-913\nDon't share this code with others",
            "Login to your account was requested from a new device in Berlin, Germany. If it was you, the code is 482913",
        ] {
            assert_eq!(find(t).as_deref(), Some("482913"), "{t}");
        }
    }
    #[test]
    fn a_long_sentence_may_hold_a_code() {
        for t in [
            "Your One-Time Password for adding beneficiary Ramesh Kumar with account ending 1234 on SBI Internet Banking is 482913",
            "OTP for your transaction of INR 2,499.00 at AMAZON PAY INDIA on your HDFC Bank Credit Card ending 4521 is 482913. Do not share it",
            "OTP for your transaction of Rs. 2,499.00 at AMAZON PAY INDIA on your HDFC Bank Credit Card ending 4521 is 482913. Do not share it",
            "Use 482913 to approve the payment of INR 2,499.00 from your ICICI Bank account ending 4521 to Amazon Pay with this OTP",
        ] {
            assert_eq!(find(t).as_deref(), Some("482913"), "{t}");
        }
        for t in [
            "Refactored the code and removed two unused modules. All tests pass on Windows and Linux, rows processed: 482913",
            "Rows processed: 482913. All tests pass on Windows and Linux, and two unused modules are gone from the code",
            "Refactored the code and removed two unused modules, all tests pass on Windows and Linux | rows | 482913 |",
        ] {
            assert_eq!(find(t), None, "{t}");
        }
    }
    #[test]
    fn a_number_nearby_does_not_replace_a_code_far_away() {
        for t in [
            "Код для подтверждения перевода с карты 4521 на счёт получателя Иванов Иван Иванович в банке: 482913",
            "Your code for card ending 4521 at Contoso Bank.\nPlease enter this number in the app to approve the payment you made today:\n482913",
        ] {
            assert_eq!(find(t), None, "{t}");
        }
    }
    #[test]
    fn compounds_are_hints_and_programs_are_not() {
        for t in [
            "Your codes: 482913",
            "482913 is your logincode",
            "Ihr Transaktionscode: 482913",
            "Ihr Zugriffscode: 482913",
            "Ihr Kontrollcode: 482913",
            "Ihr Prüfcode: 482913",
            "Je pincode is 482913",
            "Je controlecode is 482913",
            "Din säkerhetskod är 482913",
            "Din sikkerhedskode er 482913",
            "Din verifikationskode er 482913",
            "Din bekræftelseskode er 482913",
            "Claude Code: your login code is 482913",
        ] {
            assert_eq!(find(t).as_deref(), Some("482913"), "{t}");
        }
        for t in ["Claude Code\nProcessed 482913 rows", "Visual Studio Code\nBuild 482913 finished", "VS Code 482913", "Skoda 482913"] {
            assert_eq!(find(t), None, "{t}");
        }
    }
    /// It runs where the bar is drawn.
    #[test]
    fn a_long_text_does_not_take_long() {
        let since = std::time::Instant::now();
        find(&"code 482913 ".repeat(1700));
        assert!(since.elapsed().as_secs() < 2, "{:?}", since.elapsed());
    }
    #[test]
    fn agents_send_no_codes() {
        for s in [["OpenAI.Codex_2p2nqsd0c76g0!App", "ChatGPT"], ["", "Codex"], ["com.t3tools.t3code", ""], ["x", "T3 Code (Alpha)"]] {
            assert!(from_agent(&s), "{s:?}");
        }
        for s in [["OpenAI.ChatGPT-Desktop_2p2nqsd0c76g0!ChatGPT", "ChatGPT"], ["Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal"], ["", ""]] {
            assert!(!from_agent(&s), "{s:?}");
        }
    }
}
