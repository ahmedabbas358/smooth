//! English is the source language; the key is the English text itself.
//!
//! A language is one file in `lang/` plus one line in `LOCALES`. The file holds `@meta = value` lines (how the language
//! names its days and months, which plural rule it follows, whether it is read from right to left) and
//! `English = translation` lines. Forms of a number are a line with `one|many` as the key and one form per `|` as the value.
//! The number goes in front, or where a form has `{}`; a form without it beside others that have it says the number itself.
//!
//! The `@add_` lines are what somebody writes in that language when they add an appointment or a timer: words or phrases with
//! commas between them. They are understood next to the English ones.
//!
//! `build.rs` packs the files. A language that is not in use costs a few kilobytes of the program and no memory.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::OnceLock;

/// What the user's setting says to follow the system.
pub const AUTO: &str = "auto";

/// The one that is always there, and the one every text falls back to.
const SOURCE: usize = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rule {
    /// Always the same.
    One,
    /// `1` against the rest.
    OneOther,
    /// 0 and 1 against the rest.
    French,
    /// 1, 2-4, the rest.
    Czech,
    /// 1, 2-4, the rest, with the teens as the rest.
    Polish,
    /// 1 and 21, 2-4 and 22-24, the rest, with the teens as the rest.
    EastSlavic,
    /// 1, then 0 and what ends in 01-19, the rest.
    Romanian,
    /// What ends in 01, in 02, in 03 and 04, the rest.
    Slovenian,
    /// 1 and 21, 2-9 and 22-29, the rest, with the teens as the rest.
    Lithuanian,
    /// 1 and 21 against the rest, with 11 as the rest.
    Latvian,
    /// 0, 1, 2, a few (3-10 and 103-110), many (11-99 and 111-199), the rest.
    Arabic,
}
impl Rule {
    fn form(self, n: u64) -> usize {
        match (self, n % 10, n % 100) {
            (Rule::One, ..) => 0,
            (Rule::OneOther, ..) => (n != 1) as usize,
            (Rule::French, ..) => (n > 1) as usize,
            (Rule::Czech, ..) => match n {
                1 => 0,
                2..=4 => 1,
                _ => 2,
            },
            (Rule::Polish, ..) if n == 1 => 0,
            (Rule::EastSlavic, 1, t) if t != 11 => 0,
            (Rule::Polish | Rule::EastSlavic, 2..=4, t) if !(12..=14).contains(&t) => 1,
            (Rule::Polish | Rule::EastSlavic, ..) => 2,
            (Rule::Romanian, ..) if n == 1 => 0,
            (Rule::Romanian, _, t) => 2 - (n == 0 || (1..=19).contains(&t)) as usize,
            (Rule::Slovenian, _, t @ 1..=4) => (t as usize - 1).min(2),
            (Rule::Slovenian, ..) => 3,
            (Rule::Lithuanian, _, 11..=19) | (Rule::Lithuanian, 0, _) => 2,
            (Rule::Lithuanian, 1, _) => 0,
            (Rule::Lithuanian, ..) => 1,
            (Rule::Latvian, 1, t) => (t == 11) as usize,
            (Rule::Latvian, ..) => 1,
            (Rule::Arabic, ..) if n < 3 => n as usize,
            (Rule::Arabic, _, 3..=10) => 3,
            (Rule::Arabic, _, 11..) => 4,
            (Rule::Arabic, ..) => 5,
        }
    }
    #[cfg(test)]
    fn forms(self) -> usize {
        match self {
            Rule::One => 1,
            Rule::OneOther | Rule::French | Rule::Latvian => 2,
            Rule::Czech | Rule::Polish | Rule::EastSlavic | Rule::Romanian | Rule::Lithuanian => 3,
            Rule::Slovenian => 4,
            Rule::Arabic => 6,
        }
    }
}

/// The way somebody may write it who leaves out the accents.
pub fn without_accents(text: &str) -> String {
    let one = |c| match c {
        'ı' => 'i',
        'ğ' => 'g',
        c => crate::search::fold(c),
    };
    text.chars().map(one).collect()
}

type Phrases = Vec<&'static str>;
/// One of the names of a month, in small letters.
#[derive(Clone)]
pub struct Month {
    pub name: String,
    pub without_accents: String,
    pub short: bool,
    /// Only written like this in a date, such as `stycznia`.
    pub inflected: bool,
}
impl Month {
    fn new(name: &str, short: bool) -> Month {
        let name = name.to_lowercase();
        Month { without_accents: without_accents(&name), name, short, inflected: false }
    }
}
/// What somebody writes to add something, see `quickadd`.
#[derive(Default)]
pub struct Words {
    pub today: Phrases,
    pub tomorrow: Phrases,
    pub after_tomorrow: Phrases,
    /// From Monday on.
    pub days: Vec<Phrases>,
    /// Those of the days that are also ordinary words.
    pub short: Phrases,
    /// From January on.
    pub months: Vec<Vec<Month>>,
    /// The month stands before the day.
    pub month_first: bool,
    /// Written behind the number of a day, such as `th` in `5th`.
    pub ordinals: Phrases,
    /// Between the day and the month, or the month and the year: `5 de enero`.
    pub of: Phrases,
    /// After one of these a short form of a day is the ordinary word: "the sun", "la mer".
    pub articles: Phrases,
    /// Go with a date like the joiners, but mean something else in front of other days and times: `no dia 5 de março`.
    pub date_joiners: Phrases,
    /// Behind a year: `2028 года`.
    pub year: Phrases,
    /// Stand before a day or a time and go with it, such as "on".
    pub joiners: Phrases,
    /// Those of them that only stand before a time.
    pub at: Phrases,
    pub am: Phrases,
    pub pm: Phrases,
    /// Between the hour and the minutes, or after the hour, such as `h` in `15h30`.
    pub clock: Phrases,
    /// Put behind the number of a time, with or without a space: `15 te`, `15te`.
    pub endings: Phrases,
    /// Written together with a day or a time in front of them, such as the `に` of `明日に`.
    pub particles: Phrases,
    /// Words are not kept apart.
    pub no_spaces: bool,
    pub hours: Phrases,
    pub minutes: Phrases,
    pub seconds: Phrases,
    pub timer: Phrases,
    /// Make an hour of a number beside a day or at the end: "tomorrow at 5".
    pub plain: Phrases,
    pub midday: Phrases,
    /// Half an hour more, behind the hour: "a las 9 y media".
    pub half: Phrases,
    /// Say behind a mere hour that there is more to it, which is not understood: "a las 9 y diez".
    pub more: Phrases,
    /// Those of the words for today that mean its evening.
    pub tonight: Phrases,
}
impl Words {
    fn set(&mut self, name: &str, value: &'static str) {
        let list = |v: &'static str| v.split(',').map(str::trim).filter(|w| !w.is_empty()).collect::<Phrases>();
        let to = match name {
            "today" => &mut self.today,
            "tomorrow" => &mut self.tomorrow,
            "after_tomorrow" => &mut self.after_tomorrow,
            "days" => return self.days = value.split('|').map(list).collect(),
            "short" => &mut self.short,
            "months" => return self.months = value.split('|').map(|m| list(m).into_iter().map(|m| Month::new(m, true)).collect()).collect(),
            "ordinals" => &mut self.ordinals,
            "of" => &mut self.of,
            "articles" => &mut self.articles,
            "date_joiners" => &mut self.date_joiners,
            "year" => &mut self.year,
            "joiners" => &mut self.joiners,
            "at" => &mut self.at,
            "am" => &mut self.am,
            "pm" => &mut self.pm,
            "clock" => &mut self.clock,
            "endings" => &mut self.endings,
            "particles" => &mut self.particles,
            "spaces" => return self.no_spaces = value == "no",
            "hours" => &mut self.hours,
            "minutes" => &mut self.minutes,
            "seconds" => &mut self.seconds,
            "timer" => &mut self.timer,
            "plain" => &mut self.plain,
            "midday" => &mut self.midday,
            "half" => &mut self.half,
            "more" => &mut self.more,
            "tonight" => &mut self.tonight,
            _ => return,
        };
        *to = list(value);
    }
}

/// What the `@` lines at the top of a file say.
struct Head {
    name: &'static str,
    /// What Windows calls it, such as `pl`, or `zh-TW` and `zh-HK`. The code, when the file does not say.
    tags: Vec<&'static str>,
    rule: Rule,
    /// Read from right to left.
    rtl: bool,
    /// The first of its ten digits.
    zero: char,
    decimal_comma: bool,
    /// `{}%`, unless the sign stands elsewhere.
    percent: &'static str,
    /// What stands between a name and what is said about it.
    colon: &'static str,
    /// The first day of a month in a date, where it is not just its number: `1er`.
    first_day: &'static str,
    /// A time before noon and one after it, on a clock with 12 hours.
    half_days: Vec<&'static str>,
    /// How a date is written, with `{weekday}`, `{day}` and `{month}`.
    long_date: &'static str,
    /// The same with `{month}` and `{year}`.
    month_year: &'static str,
    months: Vec<&'static str>,
    months_nominative: Vec<&'static str>,
    days: Vec<&'static str>,
    days_short: Vec<&'static str>,
    /// What stands for days, hours, minutes and seconds.
    units: Vec<&'static str>,
    words: Words,
}
struct Texts {
    one: HashMap<&'static str, &'static str>,
    forms: HashMap<&'static str, Vec<&'static str>>,
}

fn list(v: &'static str) -> Vec<&'static str> {
    v.split('|').map(str::trim).collect()
}

/// The English texts, one on each line. The languages have theirs in the same order.
fn keys() -> &'static str {
    static KEYS: OnceLock<&str> = OnceLock::new();
    KEYS.get_or_init(|| unpack(include_bytes!(concat!(env!("OUT_DIR"), "/keys"))))
}
/// What `build.rs` has packed. It stays for as long as the program runs.
fn unpack(packed: &[u8]) -> &'static str {
    let text = miniz_oxide::inflate::decompress_to_vec(packed).ok().and_then(|b| String::from_utf8(b).ok());
    text.unwrap_or_default().leak()
}

impl Head {
    fn parse(source: &'static str) -> Head {
        let mut c = Head {
            name: "",
            tags: vec![],
            rule: Rule::OneOther,
            rtl: false,
            zero: '0',
            decimal_comma: false,
            percent: "{}%",
            colon: ": ",
            first_day: "1",
            half_days: vec!["{} AM", "{} PM"],
            long_date: "{weekday}, {month} {day}",
            month_year: "{month} {year}",
            months: vec![],
            months_nominative: vec![],
            days: vec![],
            days_short: vec![],
            units: vec![],
            words: Words::default(),
        };
        for (key, value) in source.lines().filter_map(|l| l.trim_start_matches('@').split_once(" = ")).map(|(k, v)| (k, v.trim())) {
            match key {
                "name" => c.name = value,
                "tags" => c.tags = list(value),
                "plural" => {
                    c.rule = match value {
                        "one" => Rule::One,
                        "french" => Rule::French,
                        "czech" => Rule::Czech,
                        "polish" => Rule::Polish,
                        "east-slavic" => Rule::EastSlavic,
                        "romanian" => Rule::Romanian,
                        "slovenian" => Rule::Slovenian,
                        "lithuanian" => Rule::Lithuanian,
                        "latvian" => Rule::Latvian,
                        "arabic" => Rule::Arabic,
                        _ => Rule::OneOther,
                    }
                }
                "direction" => c.rtl = value == "rtl",
                "digits" => c.zero = value.chars().next().unwrap_or('0'),
                "decimal" => c.decimal_comma = value == ",",
                "percent" => c.percent = value,
                "pair" => c.colon = value.split("{}").nth(1).unwrap_or(c.colon),
                "first_day" => c.first_day = value,
                "half_days" => c.half_days = list(value),
                "long_date" => c.long_date = value,
                "month_year" => c.month_year = value,
                "months" => c.months = list(value),
                "months_nominative" => c.months_nominative = list(value),
                "days" => c.days = list(value),
                "days_short" => c.days_short = list(value),
                "units" => c.units = list(value),
                k => {
                    if let Some(k) = k.strip_prefix("add_") {
                        c.words.set(k, value);
                    }
                }
            }
        }
        c.words.months.resize(12, vec![]);
        for (i, name) in c.months.iter().enumerate().chain(c.months_nominative.iter().enumerate()) {
            let month = Month::new(name, false);
            if let Some(all) = c.words.months.get_mut(i).filter(|m| !m.iter().any(|m| m.name == month.name)) {
                all.push(month);
            }
        }
        for (all, alone) in c.words.months.iter_mut().zip(&c.months_nominative) {
            let alone = alone.to_lowercase();
            all.iter_mut().filter(|m| !m.short).for_each(|m| m.inflected = m.name != alone);
        }
        c.words.month_first = c.long_date.find("{month}") < c.long_date.find("{day}");
        c
    }
}
impl Texts {
    fn parse(packed: &[u8]) -> Texts {
        // English has none, and then there is nothing to unpack.
        let (keys, texts) = if packed.is_empty() { ("", "") } else { (keys(), unpack(packed)) };
        let (forms, one): (Vec<_>, Vec<_>) = keys.split('\n').zip(texts.split('\n')).filter(|(_, t)| !t.is_empty()).partition(|(k, _)| k.contains('|'));
        Texts { one: one.into_iter().collect(), forms: forms.into_iter().map(|(k, v)| (k, list(v))).collect() }
    }
}

pub struct Locale {
    /// What the settings file and `--render` call it, such as `pl`.
    pub code: &'static str,
    /// The `@` lines of its file.
    about: &'static str,
    /// The others, as `build.rs` packed them.
    packed: &'static [u8],
    /// Read when they are needed: of most languages that is only the head, to find the one Windows is in.
    head: OnceLock<Head>,
    texts: OnceLock<Texts>,
}
impl Locale {
    const fn new(code: &'static str, about: &'static str, packed: &'static [u8]) -> Locale {
        Locale { code, about, packed, head: OnceLock::new(), texts: OnceLock::new() }
    }
    fn head(&self) -> &Head {
        self.head.get_or_init(|| Head::parse(self.about))
    }
    fn texts(&self) -> &Texts {
        self.texts.get_or_init(|| Texts::parse(self.packed))
    }
    pub fn words(&self) -> &Words {
        &self.head().words
    }
    #[cfg(test)]
    pub fn text(&self, en: &'static str) -> &'static str {
        self.texts().one.get(en).copied().unwrap_or(en)
    }
    /// In its own language, as the list of languages shows it.
    pub fn name(&self) -> &'static str {
        self.head().name
    }
}

macro_rules! languages {
    ($($code:literal)*) => {
        static LOCALES: [Locale; [$($code),*].len()] = [$(Locale::new(
            $code,
            include_str!(concat!(env!("OUT_DIR"), "/", $code, ".head")),
            include_bytes!(concat!(env!("OUT_DIR"), "/", $code, ".texts")),
        )),*];
    };
}
// English first, then by name. A new language is added here and gets its file in `lang/`.
languages!(
    "en" "id" "ca" "cs" "da" "de" "et" "es" "fr" "hr" "it" "lv" "lt" "hu" "nl" "nb" "pl" "pt" "ro" "sk" "sl" "sr" "fi" "sv" "vi" "tr"
    "el" "bg" "kk" "ru" "uk" "ar" "fa" "hi" "bn" "th" "ja" "zh-cn" "zh-tw" "ko"
);

pub fn locales() -> &'static [Locale] {
    &LOCALES
}
pub fn find(code: &str) -> Option<&'static Locale> {
    LOCALES.iter().find(|l| l.code == code)
}

static LANGUAGE: AtomicUsize = AtomicUsize::new(SOURCE);

fn current() -> &'static Locale {
    &LOCALES[LANGUAGE.load(Ordering::Relaxed)]
}

/// An unknown code leaves the language English.
pub fn set_language(code: &str) {
    LANGUAGE.store(LOCALES.iter().position(|l| l.code == code).unwrap_or(SOURCE), Ordering::Relaxed);
}
pub fn language_code() -> &'static str {
    current().code
}
/// The tag of the language in use, for what draws the letters: the same sign looks different in Chinese and Japanese.
pub fn tag() -> &'static str {
    current().head().tags.first().copied().unwrap_or(language_code())
}
/// Which of the languages Windows means by a name such as `pl-PL`.
fn place(name: &str) -> Option<usize> {
    let name = name.to_ascii_lowercase().replace('_', "-");
    let fits = |tag: &str| name.strip_prefix(tag.to_ascii_lowercase().as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('-')).then_some(tag.len());
    // The most precise one: `zh-TW` rather than `zh`.
    let best = |l: &Locale| if l.head().tags.is_empty() { fits(l.code) } else { l.head().tags.iter().filter_map(|t| fits(t)).max() };
    LOCALES.iter().enumerate().filter_map(|(i, l)| Some((best(l)?, i))).max_by_key(|x| x.0).map(|x| x.1)
}
/// The language Windows shows itself in, by its name there. English if it is none of ours.
pub fn detect(name: &str) -> &'static str {
    LOCALES[place(name).unwrap_or(SOURCE)].code
}
/// The languages somebody has a keyboard for, one bit for each.
static TYPED: AtomicU64 = AtomicU64::new(0);

/// Sets the languages the user writes in, by their names in Windows. They need not be the one on the screen.
pub fn set_typed(names: &[String]) {
    TYPED.store(names.iter().filter_map(|n| place(n)).fold(0, |all, i| all | 1 << i), Ordering::Relaxed);
}
/// What the user chose, or the language of the system for `auto` and for what is no longer known.
pub fn resolve(setting: &str, system: &str) -> &'static str {
    find(setting).or_else(|| find(system)).unwrap_or(&LOCALES[SOURCE]).code
}
pub fn decimal_comma() -> bool {
    current().head().decimal_comma
}
/// Whether the language in use is read from right to left.
pub fn rtl() -> bool {
    current().head().rtl
}
/// The first of the ten digits it is written with, unless Windows says otherwise.
pub fn zero() -> char {
    current().head().zero
}
/// Between two things in a row.
pub fn comma() -> &'static str {
    if rtl() {
        "، "
    } else {
        ", "
    }
}
/// What belongs together in the order it has, such as `1920 × 1080`, also in the middle of a text that runs the other way.
pub fn together(s: String) -> String {
    if rtl() {
        // Marks that show nothing: what is between them runs from left to right, and what follows does not.
        format!("\u{200e}{s}\u{200e}\u{200f}")
    } else {
        s
    }
}

const AR_PRIVATE: &[(&str, &str)] = &[
    ("Offline mode", "الوضع غير المتصل"),
    ("Offline build: online lyrics are disabled", "نسخة خاصة غير متصلة: تم تعطيل كلمات الأغاني عبر الإنترنت"),
    ("Location lookup is disabled", "تم تعطيل تحديد الموقع"),
    ("Updates are disabled in this private build", "تم تعطيل التحديثات في هذه النسخة الخاصة"),
    ("External link blocked", "تم حظر الرابط الخارجي"),
    ("Allow web links in Settings → Privacy", "اسمح بفتح روابط الويب من الإعدادات ← الخصوصية"),
    ("Offline shield", "الحماية دون إنترنت"),
    (
        "Private local-only build: WinHTTP networking, geolocation, auto-updates, telemetry, and hidden CLI commands are completely removed.",
        "نسخة خاصة محلية بالكامل: تمت إزالة الاتصال بالشبكة (WinHTTP) وتحديد الموقع والتحديثات التلقائية والتتبع والأوامر المخفية بالكامل.",
    ),
    ("Allow opening web links", "السماح بفتح روابط الويب"),
    ("Let clicking external links or web searches open your browser", "السماح بفتح الروابط الخارجية أو نتائج البحث في متصفحك"),
    ("Memory & performance", "الذاكرة والأداء"),
    ("Memory usage: {}", "استهلاك الذاكرة: {}"),
    ("Memory usage", "استهلاك الذاكرة"),
    ("{}% less RAM than Windows 11 shell", "أقل من واجهة Windows 11 بنسبة {}%"),
    ("Releases unused image caches, heaps, and working set", "تحرير الصور المؤقتة والذاكرة غير المستخدمة"),
    ("Trim memory now", "تحرير الذاكرة الآن"),
    ("Memory trimmed", "تم تحرير الذاكرة"),
    ("{} used · {}% less than Windows", "مستهلك {} · أقل من Windows بنسبة {}%"),
    ("Unused caches released", "تم تحرير الذاكرة المؤقتة غير المستخدمة"),
    ("Low-memory mode", "وضع الذاكرة المنخفضة"),
    ("Lighter glass, smaller icon cache, and automatic working-set trimming", "تأثير زجاج أخف، وذاكرة أيقونات أصغر، وتحرير تلقائي للذاكرة"),
    ("Pause stats when idle", "إيقاف الإحصاءات عند الخمول"),
    ("Stops CPU, RAM, GPU, and disk polling while you are away", "إيقاف قراءة المعالج والذاكرة والقرص أثناء عدم الاستخدام"),
    ("Auto-trim interval", "فترة التحرير التلقائي"),
    ("How often idle memory is compacted in low-memory mode", "كل كم ثانية تُحرَّر الذاكرة في وضع الذاكرة المنخفضة"),
    ("Clear clipboard on exit", "مسح الحافظة عند الإغلاق"),
    ("Removes non-pinned clipboard items when Smooth closes", "يحذف عناصر الحافظة غير المثبتة عند إغلاق البرنامج"),
    ("Clipboard history", "سجل الحافظة"),
    ("Removes non-pinned entries immediately", "يحذف العناصر غير المثبتة فورًا"),
    (
        "Online weather, geolocation, GitHub contributions, lyrics, and remote calendars are completely disabled in this private build.",
        "تم تعطيل الطقس عبر الإنترنت وتحديد الموقع ونشاط GitHub وكلمات الأغاني والتقويمات البعيدة بالكامل في هذه النسخة الخاصة.",
    ),
    ("Local .ics calendar file", "ملف تقويم .ics محلي"),
    ("Local .ics file on this PC", "ملف .ics محلي على هذا الجهاز"),
    ("Background CLI queries are disabled in this private offline build. Only local JSON files are read.", "تم تعطيل تشغيل أوامر CLI المخفية في هذه النسخة الخاصة. تُقرأ ملفات JSON المحلية فقط."),
    ("A local JSON file on this PC", "ملف JSON محلي على هذا الجهاز"),
    ("Reads your limits from local Claude files only", "يقرأ حدودك من ملفات Claude المحلية فقط"),
    ("For another PC or to be safe. Local settings only", "لجهاز آخر أو كنسخة احتياطية. الإعدادات المحلية فقط"),
    ("Private offline build", "نسخة خاصة غير متصلة"),
    (
        "Free software under the GPL 3.0 licence. Custom offline local-only build with no external servers or automatic updates.",
        "برنامج حر بموجب رخصة GPL 3.0. نسخة محلية خاصة بالكامل دون أي سيرفرات خارجية أو تحديثات تلقائية.",
    ),
    ("100% offline: no servers, no updates, no tracking", "غير متصل 100%: بلا سيرفرات ولا تحديثات ولا تتبع"),
    ("Built for ultra-low RAM usage with automatic trimming", "مصمم لأقل استهلاك ممكن للذاكرة مع تحرير تلقائي"),
    ("Lighter glass, smaller icon cache, and automatic trimming", "زجاج أخف، ذاكرة أيقونات أصغر، وتحرير تلقائي للذاكرة"),
    ("Trim", "تحرير"),
    ("Keep awake", "منع السكون"),
    ("Screen and PC will stay awake", "ستبقى الشاشة والجهاز قيد التشغيل"),
    ("Normal sleep restored", "تمت استعادة وضع السكون الطبيعي"),
    ("Trim memory", "تحرير الذاكرة"),
    ("Low-memory", "ذاكرة منخفضة"),
    ("Web links", "روابط الويب"),
    ("Privacy & memory", "الخصوصية والذاكرة"),
    ("Clear clipboard", "مسح الحافظة"),
    ("Open installed app", "فتح التطبيق المثبت"),
    ("Local app", "تطبيق محلي"),
    // Desktop widgets
    ("Desktop widgets", "ويدجيت سطح المكتب"),
    ("Show desktop widgets", "عرض ويدجيت سطح المكتب"),
    ("Persistent glass cards on your desktop with full control", "بطاقات زجاجية ثابتة على سطح المكتب مع تحكم كامل"),
    ("Widget layout presets", "تخطيطات الويدجيت الجاهزة"),
    ("Windows Pro", "ويندوز برو"),
    ("Developer & AI", "المطورين والذكاء الاصطناعي"),
    ("Minimal", "بسيط"),
    ("Productivity", "الإنتاجية"),
    ("Hide all", "إخفاء الكل"),
    ("Snap widgets to grid", "محاذاة الويدجيت للشبكة"),
    ("Aligns dragged widgets cleanly to a grid", "ينظّم الويدجيت بدقة على شبكة عند السحب"),
    ("Lock all widgets", "قفل جميع الويدجيت"),
    ("Prevents accidental dragging or resizing on the desktop", "يمنع تحريك أو تغيير حجم الويدجيت بالخطأ"),
    ("Hide widgets in fullscreen", "إخفاء الويدجيت في ملء الشاشة"),
    ("Pauses and hides desktop widgets during games or fullscreen video", "يوقف ويخفي الويدجيت أثناء الألعاب أو الفيديو بملء الشاشة"),
    ("Widget opacity", "شفافية الويدجيت"),
    ("Reset widget positions", "إعادة ضبط مواضع الويدجيت"),
    ("Clock & World Time", "الساعة والتوقيت العالمي"),
    ("System Monitor", "مراقب النظام"),
    ("AI Command Center", "مركز الذكاء الاصطناعي"),
    ("Live Weather", "الطقس المباشر"),
    ("Media Controller", "مشغّل الوسائط"),
    ("Tasks & Focus", "المهام والتركيز"),
    ("Quick Apps", "التطبيقات السريعة"),
    ("Online Hub", "مركز الأونلاين"),
    ("Quick Notes", "ملاحظات سريعة"),
    ("Pin on top", "تثبيت في المقدمة"),
    ("Pin to desktop", "تثبيت على سطح المكتب"),
    ("Lock widget", "قفل الويدجيت"),
    ("Unlock widget", "فك قفل الويدجيت"),
    ("Cycle size", "تغيير الحجم"),
    ("Resize", "تغيير الحجم"),
    ("Compact", "مضغوط"),
    ("Medium", "متوسط"),
    ("Wide", "عريض"),
    ("Large", "كبير"),
    ("Hide widget", "إخفاء الويدجيت"),
    ("Refresh now", "تحديث الآن"),
    ("Desktop layer", "طبقة سطح المكتب"),
    ("Always on top", "دائمًا في المقدمة"),
    ("Manage widgets", "إدارة الويدجيت"),
    ("Widgets", "الويدجيت"),
    ("Desktop widgets shown", "تم إظهار ويدجيت سطح المكتب"),
    ("Desktop widgets hidden", "تم إخفاء ويدجيت سطح المكتب"),
    ("Drag header to move · Right-click for options", "اسحب العنوان للتحريك · انقر باليمين للخيارات"),
    // Online & integrations
    ("Online", "متصل"),
    ("Online mode", "الوضع المتصل"),
    ("Online features", "ميزات الأونلاين"),
    ("Enable online features", "تفعيل ميزات الأونلاين"),
    ("Live weather, geolocation, lyrics, GitHub, remote calendars, feeds, and updates", "الطقس المباشر وتحديد الموقع وكلمات الأغاني وGitHub والتقويمات والأخبار والتحديثات"),
    ("Online mode enabled", "تم تفعيل الوضع المتصل"),
    ("Offline mode enabled", "تم تفعيل الوضع غير المتصل"),
    ("Weather & air quality", "الطقس وجودة الهواء"),
    ("Fetch live forecasts and AQI from Open-Meteo", "جلب توقعات الطقس وجودة الهواء من Open-Meteo"),
    ("Windows geolocation", "تحديد الموقع عبر ويندوز"),
    ("Use your approximate location for weather automatically", "استخدام موقعك التقريبي للطقس تلقائيًا"),
    ("Synced song lyrics", "كلمات الأغاني المتزامنة"),
    ("Fetch live time-synced lyrics from LRCLIB", "جلب كلمات الأغاني المتزامنة من LRCLIB"),
    ("GitHub activity", "نشاط GitHub"),
    ("Show contribution graph, streak, and weekly stats", "عرض مخطط المساهمات وسلسلة الأيام وإحصاءات الأسبوع"),
    ("Remote calendars", "التقويمات البعيدة"),
    ("Sync HTTPS and webcal .ics calendar links", "مزامنة روابط تقويمات HTTPS وwebcal بصيغة .ics"),
    ("Online feeds & monitors", "الأخبار والأسواق ومراقبة المواقع"),
    ("RSS headlines, crypto prices, website ping status, and custom JSON metrics", "عناوين RSS وأسعار العملات ومراقبة حالة المواقع ومقاييس JSON"),
    ("Local AI servers", "سيرفرات الذكاء الاصطناعي المحلية"),
    ("Detect running Ollama (11434) and LM Studio (1234) models on this PC", "اكتشاف نماذج Ollama وLM Studio العاملة محليًا على الجهاز"),
    ("Feed refresh interval", "فترة تحديث الأونلاين"),
    ("Minutes between background online refreshes", "عدد الدقائق بين التحديثات الخلفية عبر الإنترنت"),
    ("Add online feed or site", "إضافة مصدر أونلاين أو موقع"),
    ("HTTPS RSS feed or website URL to monitor", "رابط RSS أو موقع HTTPS لمراقبته"),
    ("Service status", "حالة المواقع"),
    ("Headlines", "أحدث العناوين"),
    ("Markets", "الأسواق"),
    ("Streak", "السلسلة"),
    ("days", "أيام"),
    ("Online feed added", "تمت إضافة مصدر الأونلاين"),
    // AI programs & limits
    ("AI Hub", "مركز الذكاء الاصطناعي"),
    ("Installed AI programs", "برامج الذكاء الاصطناعي المثبتة"),
    ("Auto-detect AI programs on this PC", "اكتشاف برامج الذكاء الاصطناعي على الجهاز تلقائيًا"),
    ("Detects Claude, Codex, Antigravity, Cursor, Windsurf, Copilot, Ollama, and LM Studio", "يكتشف Claude وCodex وAntigravity وCursor وWindsurf وCopilot وOllama وLM Studio"),
    ("Running", "يعمل الآن"),
    ("Installed", "مثبّت"),
    ("Launch", "تشغيل"),
    ("Features", "الميزات"),
    ("Local models", "النماذج المحلية"),
    ("Unlimited local", "محلي غير محدود"),
    ("No AI programs detected yet", "لم يتم اكتشاف برامج ذكاء اصطناعي بعد"),
    ("Install Claude, Cursor, Windsurf, Antigravity, Codex, or Ollama, or add a JSON/HTTPS source", "ثبّت Claude أو Cursor أو Windsurf أو Antigravity أو Codex أو Ollama أو أضف مصدر JSON/HTTPS"),
    ("AI Editor", "محرر ذكي"),
    ("CLI Agent", "وكيل طرفية"),
    ("Desktop App", "تطبيق سطح مكتب"),
    ("Local LLM", "نموذج محلي"),
    ("Cloud API", "واجهة سحابية"),
    ("Active agents", "الوكلاء النشطون"),
    // Performance & <= 5% budget
    ("Eco-CPU mode", "وضع توفير المعالج (≤ 5%)"),
    ("Adaptive polling, disables 60Hz audio FFT and blur storms to stay under 5% CPU", "تحديث تكيّفي ذكي ويعطّل التحليل الصوتي المستمر للحفاظ على استهلاك أقل من 5%"),
    ("CPU {} · RAM {} ({}%)", "المعالج {} · الرام {} ({}%)"),
    ("Smooth footprint: CPU {} · RAM {}", "استهلاك Smooth: المعالج {} · الرام {}"),
    ("Under 5% target budget", "ضمن حد 5% المستهدف"),
    ("Above 5% budget — tap Trim", "تجاوز 5% — اضغط تحرير"),
    // Windows taskbar & Win+X parity
    ("Taskbar quick tools", "أدوات النظام السريعة"),
    ("Terminal", "الطرفية"),
    ("Device Manager", "إدارة الأجهزة"),
    ("Disk Management", "إدارة الأقراص"),
    ("Installed Apps", "التطبيقات المثبتة"),
    ("Familiar Windows taskbar on startup, fully customizable", "شريط مهام قريب لويندوز عند التشغيل وقابل للتخصيص الكامل"),
    ("Professional desktop widgets with full drag, pin, and size control", "ويدجيت احترافية لسطح المكتب مع تحكم كامل بالسحب والتثبيت والحجم"),
    ("Engineered to stay under 5% CPU and RAM with eco scheduling", "مُهندس ليبقى استهلاك المعالج والرام أقل من 5%"),
    ("Unified AI Hub for limits, quotas, and local/cloud AI programs", "مركز موحد لعرض حدود وميزات جميع برامج الذكاء الاصطناعي على جهازك"),
    (
        "Free software under the GPL 3.0 licence. Smart online & offline mode, desktop widgets, AI hub, and ultra-low resource footprint.",
        "برنامج حر برخصة GPL 3.0. وضع متصل وغير متصل ذكي، ويدجيت احترافية، مركز ذكاء اصطناعي، واستهلاك فائق الانخفاض للموارد.",
    ),
    ("Edit note in settings or click to cycle", "عدّل الملاحظة من الإعدادات أو انقر للتحديث"),
    ("Sticky note text", "نص الملاحظة الثابتة"),
    ("Shown in the Quick Notes desktop widget", "يظهر داخل ويدجيت الملاحظات السريعة على سطح المكتب"),
    // Complete UI coverage for Settings, Desktop Widgets, AI Hub, Online Hub, Welcome, and Menus
    ("A local JSON file or https:// JSON endpoint", "ملف JSON محلي أو رابط https:// JSON"),
    (
        "A modern Windows taskbar shell with persistent desktop widgets, AI Command Center, and a smart central pill.",
        "واجهة شريط مهام عصرية لويندوز مع ويدجيت ثابتة لسطح المكتب ومركز ذكاء اصطناعي وكبسولة مركزية ذكية.",
    ),
    ("AI Hub & limits", "مركز الذكاء الاصطناعي والحدود"),
    ("AI programs on this PC", "برامج الذكاء الاصطناعي على هذا الجهاز"),
    ("Above 5% target", "تجاوز حد 5% المستهدف"),
    ("Adaptive polling intervals, disables background audio FFT, eliminates DWM blur storms", "فترات تحديث تكيّفية، تعطيل تحليل الصوت المستمر، ومنع عواصف تمويه DWM"),
    ("Adaptive polling, lighter glass, and automatic RAM trimming", "تحديث تكيّفي، زجاج أخف، وتحرير تلقائي للذاكرة"),
    ("Add RSS feed or website", "إضافة مصدر RSS أو موقع"),
    ("Air quality index", "مؤشر جودة الهواء"),
    ("Aligns widgets cleanly while dragging or resizing", "يحاذي الويدجيت بدقة أثناء السحب أو تغيير الحجم"),
    ("All caught up", "أنجزت كل شيء"),
    ("Apply a curated widget layout in one click", "طبّق تخطيط ويدجيت جاهز بنقرة واحدة"),
    ("Ask Claude Code when limits are old", "اسأل Claude Code عند تقادم الحدود"),
    ("Ask Codex when limits are old", "اسأل Codex عند تقادم الحدود"),
    ("Auto-detect AI apps & tools", "اكتشاف تطبيقات وأدوات الذكاء الاصطناعي تلقائيًا"),
    ("Auto-detects installed AI tools, quotas, and local Ollama/LM Studio models", "يكتشف أدوات الذكاء الاصطناعي المثبتة والحصص ونماذج Ollama وLM Studio المحلية"),
    ("Automatically pauses desktop widgets while gaming or watching fullscreen videos", "يوقف الويدجيت تلقائيًا أثناء الألعاب أو مشاهدة الفيديو بملء الشاشة"),
    ("Check for updates", "التحقق من التحديثات"),
    ("Check now", "تحقق الآن"),
    ("Checks GitHub releases automatically when Online mode is enabled", "يتحقق من إصدارات GitHub تلقائيًا عند تفعيل الوضع المتصل"),
    ("Choose a town for live weather", "اختر مدينة للطقس المباشر"),
    ("City name…", "اسم المدينة…"),
    ("Click to scan installed AI tools and local servers", "انقر لفحص أدوات الذكاء الاصطناعي المثبتة والسيرفرات المحلية"),
    ("Configure AI Hub", "إعداد مركز الذكاء الاصطناعي"),
    ("Current location", "الموقع الحالي"),
    ("Current weather, hourly strip, and 7-day forecast from Open-Meteo", "الطقس الحالي وتوقعات الساعات و7 أيام من Open-Meteo"),
    ("Custom limit source", "مصدر حدود مخصص"),
    ("Desktop", "سطح المكتب"),
    ("Desktop widget", "ويدجيت سطح المكتب"),
    ("Detected AI tools", "أدوات الذكاء الاصطناعي المكتشفة"),
    ("Detected AI tools on this PC", "أدوات الذكاء الاصطناعي المكتشفة على هذا الجهاز"),
    ("Detects your city automatically via Windows location services", "يكتشف مدينتك تلقائيًا عبر خدمات موقع ويندوز"),
    ("Dev & AI", "المطورين وAI"),
    ("Displays the current lyric line while music is playing", "يعرض سطر كلمات الأغنية الحالية أثناء التشغيل"),
    ("Down", "متوقف"),
    ("Downloads remote .ics/webcal feeds and caches them locally on disk", "ينزّل تقويمات .ics/webcal البعيدة ويحفظ نسخة محلية على القرص"),
    (
        "Drag any widget's header to move it, drag the bottom-right corner to resize, or right-click a widget for full controls.",
        "اسحب عنوان أي ويدجيت لتحريكها، أو الزاوية السفلية لتغيير الحجم، أو انقر باليمين للتحكم الكامل.",
    ),
    ("Eco CPU mode (≤ 5%)", "وضع المعالج الاقتصادي (≤ 5%)"),
    ("Eco performance (≤ 5%)", "أداء اقتصادي (≤ 5%)"),
    ("Edit", "تعديل"),
    ("Enable Online mode and Geolocation in Settings → Online & feeds", "فعّل الوضع المتصل وتحديد الموقع من الإعدادات ← الأونلاين والمصادر"),
    ("Enable Online mode in Settings → Online & feeds", "فعّل الوضع المتصل من الإعدادات ← الأونلاين والمصادر"),
    ("Enable online mode", "تفعيل الوضع المتصل"),
    ("Engineered to stay under 5% CPU and RAM with automatic trimming", "مُهندس ليبقى استهلاك المعالج والذاكرة أقل من 5% مع تحرير تلقائي"),
    ("Fetches time-synced lyrics from LRCLIB for the pill and media widget", "يجلب كلمات الأغاني المتزامنة من LRCLIB للكبسولة وويدجيت الوسائط"),
    ("Fetches your public contribution graph and streak", "يجلب مخطط مساهماتك العامة وسلسلة الأيام"),
    (
        "Free software under the GPL 3.0 licence. Engineered for Windows 11 with desktop widgets, AI Command Center, and ≤ 5% resource usage.",
        "برنامج حر برخصة GPL 3.0. مُهندس لويندوز 11 مع ويدجيت لسطح المكتب ومركز الذكاء الاصطناعي واستهلاك ≤ 5% للموارد.",
    ),
    ("GitHub contributions", "مساهمات GitHub"),
    ("GitHub username", "اسم مستخدم GitHub"),
    ("Glass Clock, System Monitor, and AI Hub pinned to your desktop", "ساعة زجاجية ومراقب نظام ومركز AI مثبتة على سطح مكتبك"),
    ("Grid size", "حجم الشبكة"),
    ("Hide in fullscreen & games", "إخفاء في ملء الشاشة والألعاب"),
    ("How often online feeds refresh in the background", "معدل تحديث مصادر الأونلاين في الخلفية"),
    ("Individual widgets", "الويدجيت الفردية"),
    ("Layer", "الطبقة"),
    ("Let clicking external links, feeds, or web searches open your browser", "السماح بفتح الروابط الخارجية والأخبار ونتائج البحث في المتصفح"),
    ("Live RSS, quotes & uptime monitors", "أخبار RSS وأسعار الأسواق ومراقبة المواقع"),
    ("Live feeds & status", "المصادر المباشرة والحالة"),
    ("Live online widgets & feeds with instant offline toggle anytime", "ويدجيت ومصادر أونلاين مباشرة مع التبديل الفوري للوضع غير المتصل في أي وقت"),
    ("Live weather & forecast", "الطقس المباشر والتوقعات"),
    ("Loading weather…", "جارٍ تحميل الطقس…"),
    ("Lock position", "قفل الموضع"),
    ("Lyrics & GitHub", "كلمات الأغاني وGitHub"),
    ("Manage desktop widgets", "إدارة ويدجيت سطح المكتب"),
    ("No AI tools detected yet", "لم يتم اكتشاف أدوات ذكاء اصطناعي بعد"),
    ("No AI tools or limits yet", "لا توجد أدوات أو حدود ذكاء اصطناعي بعد"),
    ("Not installed on this PC", "غير مثبّت على هذا الجهاز"),
    ("On top", "في المقدمة"),
    ("Online & feeds", "الأونلاين والمصادر"),
    ("Online Hub feeds", "مصادر مركز الأونلاين"),
    ("Online feeds & widgets", "مصادر وويدجيت الأونلاين"),
    ("Online mode is off", "الوضع المتصل متوقف"),
    ("Online mode is paused", "الوضع المتصل متوقف مؤقتًا"),
    ("Opacity", "الشفافية"),
    ("Open Home panel", "فتح اللوحة الرئيسية"),
    ("Performance & privacy", "الأداء والخصوصية"),
    ("Performance budget (≤ 5% CPU & RAM)", "ميزانية الأداء (≤ 5% معالج ورام)"),
    ("Persistent glass cards pinned cleanly to your desktop or floating on top", "بطاقات زجاجية ثابتة على سطح المكتب أو عائمة فوق النوافذ"),
    ("Pin apps to the bar to launch them here", "ثبّت تطبيقات على الشريط لتشغيلها من هنا"),
    ("Powers the Online Hub desktop widget with headlines, crypto/market quotes, and endpoint pings", "يزوّد ويدجيت مركز الأونلاين بالعناوين وأسعار السوق وفحص حالة المواقع"),
    ("Prevents moving or resizing any widget on the desktop", "يمنع تحريك أو تغيير حجم أي ويدجيت على سطح المكتب"),
    ("Privacy & links", "الخصوصية والروابط"),
    ("Queries Codex app-server in the background when needed", "يستعلم من Codex في الخلفية عند الحاجة"),
    ("Query local AI servers", "الاستعلام من سيرفرات AI المحلية"),
    ("RSS/Atom XML URLs become news headlines; other https:// URLs become uptime monitors", "روابط RSS/Atom تصبح عناوين أخبار؛ وروابط https:// الأخرى تصبح مراقبة جاهزية"),
    ("Reads loaded models from Ollama (127.0.0.1:11434) and LM Studio (127.0.0.1:1234)", "يقرأ النماذج المحمّلة من Ollama (11434) وLM Studio (1234)"),
    ("Reads your limits from Claude Desktop and Claude Code", "يقرأ حدودك من Claude Desktop وClaude Code"),
    ("Ready", "جاهز"),
    ("Refresh AI tools", "تحديث أدوات الذكاء الاصطناعي"),
    ("Refresh interval", "فترة التحديث"),
    ("Refresh online feeds", "تحديث مصادر الأونلاين"),
    ("Refreshes live weather, GitHub, RSS headlines, market quotes, and uptime pings", "يحدّث الطقس وGitHub وعناوين RSS وأسعار السوق وحالة المواقع"),
    ("Remote HTTPS calendar (cached)", "تقويم HTTPS بعيد (مخزّن مؤقتًا)"),
    ("Remote https:// .ics URL or local .ics file path", "رابط تقويم https:// .ics أو مسار ملف .ics محلي"),
    ("Resource usage", "استهلاك الموارد"),
    ("Runs a silent background query when local data is stale", "يجري استعلامًا صامتًا في الخلفية عندما تكون البيانات المحلية قديمة"),
    ("Scan now", "فحص الآن"),
    ("Scans installed & running AI editors, CLIs, desktop apps, and agents", "يفحص محررات الذكاء الاصطناعي والطرفيات والتطبيقات والوكلاء المثبتة والعاملة"),
    ("Search town or city", "ابحث عن مدينة"),
    ("Show lyrics in the pill", "عرض الكلمات في الكبسولة"),
    ("Shown on the GitHub island and Online Hub widget", "يظهر في جزيرة GitHub وويدجيت مركز الأونلاين"),
    ("Shown on the Quick Notes desktop widget", "يظهر في ويدجيت الملاحظات السريعة على سطح المكتب"),
    ("Shows AQI alongside weather details", "يعرض مؤشر جودة الهواء بجانب تفاصيل الطقس"),
    ("Snap to grid", "المحاذاة للشبكة"),
    ("Starts familiar like Windows — customize every island and desktop widget", "يبدأ مألوفًا مثل ويندوز — وخصّص كل جزيرة وويدجيت بحرية"),
    ("Stop", "إيقاف"),
    ("Sync remote HTTPS calendars", "مزامنة تقويمات HTTPS البعيدة"),
    ("Temperature units", "وحدة الحرارة"),
    (
        "There is no account and no telemetry. Notes, widgets, clipboard, and screen time live locally on this PC. Online features only contact the providers you enable.",
        "لا حسابات ولا تتبع. الملاحظات والويدجيت والحافظة ووقت الشاشة محفوظة محليًا، وميزات الأونلاين تتصل فقط بالمزودين الذين تفعّلهم.",
    ),
    ("Turn off anytime for 100% local offline mode with zero network requests", "أوقفه في أي وقت للعمل محليًا 100% دون أي اتصال بالشبكة"),
    ("Type at least 2 letters to search", "اكتب حرفين على الأقل للبحث"),
    ("Unlock position", "فك قفل الموضع"),
    ("Updates", "التحديثات"),
    ("Use my location", "استخدم موقعي"),
    ("Uses Windows location to find your weather", "يستخدم موقع ويندوز لمعرفة طقس منطقتك"),
    ("Verifies SHA-256 and rolls back automatically if a new version fails", "يتحقق من بصمة SHA-256 ويعود تلقائيًا إذا فشل الإصدار الجديد"),
    ("Weather settings", "إعدادات الطقس"),
    ("Widget options", "خيارات الويدجيت"),
    ("Widget size", "حجم الويدجيت"),
    ("Windows location access", "الوصول لموقع ويندوز"),
    ("Within ≤ 5% target", "ضمن حد 5% المستهدف"),
    ("Workspace presets", "تخطيطات مساحة العمل"),
    ("Write a note in Settings → Desktop Widgets", "اكتب ملاحظة في الإعدادات ← ويدجيت سطح المكتب"),
    ("Write a quick note…", "اكتب ملاحظة سريعة…"),
    ("active", "نشط"),
    ("detected", "مكتشف"),
    ("models", "نماذج"),
    ("running", "يعمل"),
    ("services online", "خدمات متصلة"),
    ("waiting", "بانتظارك"),
    ("{} detected", "{} مكتشف"),
    ("{} models", "{} نماذج"),
    ("{} open tasks", "{} مهام مفتوحة"),
    // Desktop widgets review polish
    ("Arrange", "ترتيب"),
    ("Auto-arrange widgets", "ترتيب الويدجيت تلقائيًا"),
    ("Card style", "نمط البطاقة"),
    ("Frosted", "مصنفر"),
    ("Loading live feeds…", "جارٍ تحميل المصادر المباشرة…"),
    ("Monitor", "الشاشة"),
    ("Move to monitor", "نقل إلى الشاشة"),
    ("Neatly packs enabled widgets without overlapping", "ينظّم الويدجيت المفعّلة بدقة دون أي تداخل"),
    ("No live feeds configured", "لا توجد مصادر مباشرة مُضافة"),
    ("Online settings", "إعدادات الأونلاين"),
    ("Reset position", "إعادة ضبط الموضع"),
    ("Start music to control playback here", "شغّل الموسيقى للتحكم في التشغيل من هنا"),
    // 2050 Spatial Desktop Control Deck
    ("Active window", "النافذة النشطة"),
    ("Bottom half", "النصف السفلي"),
    ("Bottom left", "أسفل اليسار"),
    ("Bottom right", "أسفل اليمين"),
    ("Center focus", "توسيط التركيز"),
    ("Cinema", "سينما"),
    ("Clean desktop · Icons & widgets hidden", "سطح مكتب نقي · إخفاء الأيقونات والويدجيت"),
    ("Coding", "برمجة"),
    ("Columns", "أعمدة متساوية"),
    ("Control Deck", "لوحة التحكم 2050"),
    ("Deep Focus", "تركيز عميق"),
    ("Desktop & system controls", "التحكم بسطح المكتب والنظام"),
    ("Desktop Control", "التحكم الفضائي"),
    ("Desktop Control Deck", "لوحة التحكم الفضائية 2050"),
    ("Desktop icons", "أيقونات سطح المكتب"),
    ("Desktop icons hidden", "تم إخفاء أيقونات سطح المكتب"),
    ("Desktop icons shown", "تم إظهار أيقونات سطح المكتب"),
    ("Dev & AI widgets · Master-Stack tiling", "ويدجيت المطورين وAI · ترتيب رئيسي ومكدس"),
    ("Distractions hidden for deep focus", "تم إخفاء المشتتات للتركيز العميق"),
    ("Fill screen", "ملء الشاشة"),
    ("Focus Stage", "مسرح التركيز"),
    ("Glass opacity (80%)", "شفافية زجاجية (80%)"),
    ("Hide desktop icons", "إخفاء أيقونات سطح المكتب"),
    ("Left 2/3", "ثلثا اليسار"),
    ("Left half", "النصف الأيسر"),
    ("Master & Stack", "رئيسي ومكدس"),
    ("Next screen", "الشاشة التالية"),
    ("No active window selected", "لا توجد نافذة نشطة حاليًا"),
    ("Normal desktop restored", "تمت استعادة سطح المكتب الطبيعي"),
    ("Presentation", "عرض تقديمي"),
    ("Previous window layout restored", "تمت استعادة تخطيط النوافذ السابق"),
    ("Quiet on · Center focus · Minimal widgets", "الهدوء مفعل · توسيط التركيز · ويدجيت بسيطة"),
    ("Quiet on · Icons hidden · Keep awake", "الهدوء مفعل · إخفاء الأيقونات · منع السكون"),
    ("Restore opacity", "استعادة الشفافية الكاملة"),
    ("Right 1/3", "ثلث اليمين"),
    ("Right half", "النصف الأيمن"),
    ("Show desktop icons", "إظهار أيقونات سطح المكتب"),
    ("Smart Grid", "شبكة ذكية"),
    ("Spatial window tiling", "التنظيم المكاني للنوافذ"),
    ("Toggle desktop icons", "إخفاء/إظهار أيقونات سطح المكتب"),
    ("Top half", "النصف العلوي"),
    ("Top left", "أعلى اليسار"),
    ("Top right", "أعلى اليمين"),
    ("Turn off display", "إطفاء الشاشة الآن"),
    ("Undo layout", "تراجع عن الترتيب"),
    ("Unpin window", "إلغاء تثبيت النافذة"),
    ("Window opacity", "شفافية النافذة"),
    ("Window pinned above other apps", "تم تثبيت النافذة فوق جميع التطبيقات"),
    ("Window unpinned", "تم إلغاء تثبيت النافذة"),
    ("Windows Pro widgets · Icons shown", "ويدجيت ويندوز برو · إظهار الأيقونات"),
    ("Workspace scenes", "مشاهد العمل الفورية"),
    ("Zen focus", "وضع Zen للتركيز"),
    ("windows", "نوافذ"),
    // 2050 Individual & Collective Controls
    (
        "A modern Windows taskbar shell with persistent desktop widgets, AI Command Center, and a smart central pill.",
        "واجهة شريط مهام حديثة لويندوز مع ويدجيت ثابتة لسطح المكتب ومركز تحكم للذكاء الاصطناعي وكبسولة مركزية ذكية.",
    ),
    ("Adjust per-window translucency (60% to 100%)", "ضبط شفافية أي نافذة مفتوحة مباشرة (من 60% إلى 100%)"),
    ("All 2050 features", "جميع ميزات 2050"),
    ("All 2050 features enabled", "تم تفعيل جميع ميزات 2050"),
    ("All 2050 features paused", "تم إيقاف جميع ميزات 2050 مؤقتًا"),
    ("All windows restored to normal state", "تمت استعادة جميع النوافذ إلى وضعها الطبيعي"),
    ("Auto-tile all visible windows into Split, Master, Grid, or Focus layouts", "تنظيم النوافذ الظاهرة تلقائيًا في تخطيطات مقسّمة أو رئيسية أو شبكة أو مسرح تركيز"),
    ("Boost", "تعزيز"),
    ("Collective control", "التحكم الجماعي"),
    ("Control Deck 2050", "لوحة التحكم 2050"),
    ("Control Deck 2050 is paused", "لوحة التحكم 2050 متوقفة مؤقتًا"),
    ("Default opacity used by taskbar right-click window controls", "الشفافية الافتراضية المستخدمة في قائمة الزر الأيمن لشريط المهام"),
    ("Desktop icons toggle", "تبديل أيقونات سطح المكتب"),
    ("Disable all", "تعطيل الكل"),
    (
        "Drag any widget's header to move it, drag the bottom-right corner to resize, or right-click a widget for full controls.",
        "اسحب شريط عنوان أي ويدجيت لتحريكها، واسحب الزاوية السفلية لتغيير حجمها، أو انقر بالزر الأيمن للتحكم الكامل.",
    ),
    ("Enable Control Deck 2050", "تفعيل لوحة التحكم 2050"),
    ("Enable all", "تفعيل الكل"),
    (
        "Free software under the GPL 3.0 licence. Engineered for Windows 11 with desktop widgets, AI Command Center, and ≤ 5% resource usage.",
        "برنامج مجاني برخصة GPL 3.0. مُهندس لويندوز 11 مع ويدجيت لسطح المكتب ومركز ذكاء اصطناعي واستهلاك موارد لا يتجاوز 5%.",
    ),
    ("Glass opacity", "شفافية زجاجية"),
    ("Hide or restore desktop icons cleanly from the HUD or widget", "إخفاء أو إظهار أيقونات سطح المكتب بسلاسة من اللوحة أو الويدجيت"),
    ("Individual controls", "التحكم الفردي بكل ميزة"),
    ("Keep any active window floating above all others", "إبقاء أي نافذة نشطة عائمة فوق جميع النوافذ الأخرى"),
    ("Master switch for all futuristic desktop, window, and scene controls", "المفتاح الرئيسي للتحكم الجماعي بجميع ميزات سطح المكتب والنوافذ والمشاهد"),
    ("One-click Deep Focus, Dev Command, Presentation, Cinema, and Balanced modes", "أوضاع فورية بنقرة واحدة: التركيز العميق، البرمجة، العرض التقديمي، السينما، والمتوازن"),
    ("One-click distraction-free workspace with DND, clean desktop, and centered window", "مساحة عمل خالية من المشتتات بنقرة واحدة مع عدم الإزعاج وإخفاء الأيقونات وتوسيط النافذة"),
    ("Open the floating 2050 desktop command HUD", "فتح لوحة القيادة الفضائية العائمة للتحكم بسطح المكتب 2050"),
    ("Pin always on top", "تثبيت النافذة دائمًا في الأعلى"),
    ("Quick glass opacity", "الشفافية الزجاجية السريعة"),
    ("RAM trimmed and desktop optimized", "تم تحسين الذاكرة وترتيب سطح المكتب"),
    ("Reset all windows", "إعادة ضبط كل النوافذ"),
    ("Restore", "استعادة"),
    ("Restore 100% opacity, unpin topmost windows, and undo last layout", "إعادة الشفافية 100% وإلغاء تثبيت النوافذ والتراجع عن آخر ترتيب"),
    ("Restore desktop icons, Balanced widgets, and normal windows", "استعادة أيقونات سطح المكتب والوضع المتوازن للويدجيت والنوافذ الطبيعية"),
    ("Safe restore all", "استعادة آمنة شاملة"),
    ("Show Pin, Cinema center, and Glass opacity in taskbar right-click menus", "إظهار خيارات التثبيت والتوسيط والشفافية الزجاجية في قائمة النقر الأيمن بشريط المهام"),
    ("Sleep display", "إطفاء الشاشة الفوري"),
    ("Snap the active window to halves, thirds, quarters, or cinema center", "محاذاة النافذة النشطة إلى أنصاف أو أثلاث أو أرباع أو توسيط سينمائي"),
    ("Space between tiled and snapped windows", "المسافة الفاصلة بين النوافذ المرتبة والمحاذية"),
    ("Spatial geometry", "الهندسة المكانية"),
    ("Spatial snap zones", "مناطق المحاذاة المكانية"),
    ("System boost", "تعزيز النظام الشامل"),
    ("Taskbar window superpowers", "قدرات النوافذ في شريط المهام"),
    (
        "There is no account and no telemetry. Notes, widgets, clipboard, and screen time live locally on this PC. Online features only contact the providers you enable.",
        "لا يوجد حساب ولا تتبع. الملاحظات والويدجيت والحافظة ووقت الشاشة تبقى محليًا على جهازك، وميزات الأونلاين تتصل فقط بالمزودين الذين تفعلهم.",
    ),
    ("Toggle any 2050 capability independently without affecting the rest.", "فعّل أو عطّل أي ميزة من ميزات 2050 بشكل مستقل دون التأثير على البقية."),
    ("Trim RAM, auto-arrange widgets, and refresh telemetry in one click", "تنظيف الرام وترتيب الويدجيت تلقائيًا وتحديث القياسات بنقرة واحدة"),
    ("Turn off the monitor immediately without locking or sleeping the PC", "إطفاء الشاشة فورًا دون قفل الجهاز أو إدخاله في وضع السكون"),
    ("Window gap", "الفجوة بين النوافذ"),
    ("Window glass opacity", "شفافية النوافذ الزجاجية"),
    ("Zen mode", "وضع التركيز العميق Zen"),
];

pub fn tr(en: &'static str) -> &'static str {
    let loc = current();
    if let Some(t) = loc.texts().one.get(en).copied() {
        return t;
    }
    if loc.code == "ar" {
        if let Some((_, ar)) = AR_PRIVATE.iter().find(|(k, _)| *k == en) {
            return ar;
        }
    }
    en
}
/// The English text behind one that `tr` gave out, or nothing if it is English already.
pub fn english(shown: &str) -> Option<&'static str> {
    let loc = current();
    loc.texts().one.iter().find(|(_, t)| **t == shown).map(|(en, _)| *en).or_else(|| (loc.code == "ar").then(|| AR_PRIVATE.iter().find(|(_, ar)| *ar == shown).map(|(en, _)| *en)).flatten())
}
/// Whether every language other than English has this text (or the private Arabic fallback table covers it).
pub fn known(en: &str) -> bool {
    LOCALES.iter().skip(1).all(|l| l.texts().one.contains_key(en)) || AR_PRIVATE.iter().any(|(k, v)| *k == en && !v.is_empty())
}

/// What to understand: English, the language in use, and those the user has a keyboard for.
pub fn words() -> Vec<&'static Words> {
    let (now, typed) = (LANGUAGE.load(Ordering::Relaxed), TYPED.load(Ordering::Relaxed));
    LOCALES.iter().enumerate().filter(|(i, _)| *i == SOURCE || *i == now || typed >> i & 1 == 1).map(|(_, l)| l.words()).collect()
}
/// `1 file`, `2 files`: the forms of the language are under `one|many` in its file, English is used without them.
pub fn plural(n: u64, one: &str, many: &str) -> String {
    let c = current();
    let forms = c.texts().forms.get(format!("{one}|{many}").as_str());
    let form = forms.and_then(|f| f.get(c.head().rule.form(n)).copied());
    match form.unwrap_or(if n == 1 { one } else { many }) {
        f if f.contains("{}") => f.replace("{}", &n.to_string()),
        // "Two windows" is one word in Arabic.
        f if forms.is_some_and(|all| all.iter().any(|f| f.contains("{}"))) => f.into(),
        f => format!("{n} {f}"),
    }
}

/// `50%`, or `%50` in Turkish.
pub fn percent(n: impl std::fmt::Display) -> String {
    current().head().percent.replace("{}", &n.to_string())
}

/// `Wi-Fi: off`, or `Wi-Fi : désactivé` in French.
pub fn pair(name: impl std::fmt::Display, said: impl std::fmt::Display) -> String {
    format!("{name}{}{said}", current().head().colon)
}

/// `{} PM`, or `下午{}` in Chinese.
pub(crate) fn half_day(after_noon: bool) -> &'static str {
    current().head().half_days[after_noon as usize]
}

/// A name from the list of the language, or from English where it has none.
fn name(of: fn(&Head) -> &Vec<&'static str>, i: usize) -> &'static str {
    of(current().head()).get(i).or_else(|| of(LOCALES[SOURCE].head()).get(i)).copied().unwrap_or_default()
}
pub fn weekday(w: usize) -> &'static str {
    name(|c| &c.days, w % 7)
}
pub fn weekday_short(w: usize) -> &'static str {
    name(|c| &c.days_short, w % 7)
}
/// The short one where it stands alone. Persian shortens to a letter, which only says something in a row of seven.
pub fn weekday_alone(w: usize) -> &'static str {
    let short = weekday_short(w);
    if rtl() && short.chars().count() == 1 {
        weekday(w)
    } else {
        short
    }
}
pub fn month(m: u8) -> &'static str {
    name(|c| &c.months_nominative, (m.max(1) as usize - 1) % 12)
}
/// `December 2026`.
pub fn month_year(d: crate::date::Date) -> String {
    month_and_year(month(d.m), &d.y.to_string())
}
/// The same with the month and the year of another calendar.
pub fn month_and_year(month: &str, year: &str) -> String {
    current().head().month_year.replace("{month}", month).replace("{year}", year)
}
/// Polish names of days are written small, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// The number of the first day of a month in a date: `1`, or `1er` in French.
pub fn first_day() -> &'static str {
    current().head().first_day
}
/// `Thursday, December 24` / `czwartek, 24 grudnia`.
pub fn long_date(d: crate::date::Date) -> String {
    let month = name(|c| &c.months, (d.m.max(1) as usize - 1) % 12);
    weekday_and_day(d.weekday(), &d.d.to_string(), month)
}
/// The same with the day and the month of another calendar.
pub fn weekday_and_day(w: usize, day: &str, month: &str) -> String {
    let day = if day == "1" { first_day() } else { day };
    current().head().long_date.replace("{weekday}", weekday(w)).replace("{day}", day).replace("{month}", month)
}

pub fn span(secs: i64) -> String {
    duration_units(crate::date::span(secs))
}
pub fn exact(secs: i64) -> String {
    duration_units(crate::date::exact(secs))
}
fn duration_units(s: String) -> String {
    let units = &current().head().units;
    s.chars().map(|c| ["d", "h", "m", "s"].iter().position(|u| u.starts_with(c)).and_then(|i| units.get(i)).map_or(c.to_string(), |u| u.to_string())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    // The language is one for the whole program, so the tests that change it take turns.
    fn alone() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn rules_of_numbers() {
        let of = |r: Rule| [0, 1, 2, 3, 5, 11, 12, 19, 20, 21, 22, 101, 102, 111, 120].map(|n| r.form(n));
        assert_eq!(of(Rule::Romanian), [1, 0, 1, 1, 1, 1, 1, 1, 2, 2, 2, 1, 1, 1, 2]);
        assert_eq!(of(Rule::Slovenian), [3, 0, 1, 2, 3, 3, 3, 3, 3, 3, 3, 0, 1, 3, 3]);
        assert_eq!(of(Rule::Lithuanian), [2, 0, 1, 1, 1, 2, 2, 2, 2, 0, 1, 0, 1, 2, 2]);
        assert_eq!(of(Rule::Latvian), [1, 0, 1, 1, 1, 1, 1, 1, 1, 0, 1, 0, 1, 1, 1]);
    }
    #[test]
    fn plurals_and_dates() {
        let _g = alone();
        let f = |n| plural(n, "window", "windows");
        set_language("en");
        assert_eq!((f(1), f(2)), ("1 window".into(), "2 windows".into()));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");
        assert_eq!(tr("Settings"), "Settings");
        assert_eq!((weekday_short(0), weekday_short(7), month(12)), ("Mon", "Mon", "December"));
        assert_eq!(language_code(), "en");
        assert!(!decimal_comma());
        assert_eq!((exact(90), pair("Wi-Fi", 1)), ("1m 30s".into(), "Wi-Fi: 1".into()));

        set_language("pl");
        assert_eq!((0..7).map(|d| capital(weekday(d))).collect::<String>(), "PoniedziałekWtorekŚrodaCzwartekPiątekSobotaNiedziela");
        assert_eq!([f(1), f(3), f(5), f(12), f(22)], ["1 okno", "3 okna", "5 okien", "12 okien", "22 okna"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "czwartek, 24 grudnia");
        assert_eq!(tr("Settings"), "Ustawienia");
        assert_eq!(language_code(), "pl");
        assert!(decimal_comma());
        assert_eq!(exact(90), "1m 30s");

        set_language("ru");
        assert_eq!(tr("Settings"), "Настройки");
        assert_eq!(tr("A missing translation"), "A missing translation");
        assert_eq!(language_code(), "ru");
        assert!(decimal_comma());
        assert_eq!(capital(weekday(3)), "Четверг");
        assert_eq!((weekday_short(0), weekday_short(6), weekday_short(7)), ("пн", "вс", "пн"));
        assert_eq!((month(1), month(12)), ("Январь", "Декабрь"));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "четверг, 24 декабря");
        assert_eq!(long_date(crate::date::Date::new(2026, 1, 1)), "четверг, 1 января");
        assert_eq!(
            [f(0), f(1), f(2), f(5), f(11), f(12), f(14), f(21), f(22), f(101), f(111), f(112), f(122)],
            ["0 окон", "1 окно", "2 окна", "5 окон", "11 окон", "12 окон", "14 окон", "21 окно", "22 окна", "101 окно", "111 окон", "112 окон", "122 окна"].map(String::from)
        );
        assert_eq!(plural(2, "agent at work", "agents at work"), "2 агента работают");
        assert_eq!(plural(5, "account with limits", "accounts with limits"), "5 аккаунтов с лимитами");
        assert_eq!(plural(3, "a thing", "things"), "3 things");
        assert_eq!((span(4 * 3600 + 13 * 60), exact(90)), ("4ч 13м".into(), "1м 30с".into()));

        set_language("klingon");
        assert_eq!(language_code(), "en");
    }
    #[test]
    fn from_right_to_left() {
        let _g = alone();
        let d = crate::date::Date::new(2026, 12, 24);
        set_language("en");
        assert_eq!((rtl(), zero(), together("4 × 3".into())), (false, '0', "4 × 3".into()));
        set_language("ar");
        assert_eq!((rtl(), zero()), (true, '0'), "which digits they are depends on the country");
        let f = |n| plural(n, "window", "windows");
        assert_eq!([0, 1, 2, 3, 10, 11, 99].map(f), ["لا نوافذ", "نافذة واحدة", "نافذتان", "3 نوافذ", "10 نوافذ", "11 نافذة", "99 نافذة"].map(String::from));
        assert_eq!([100, 102, 103, 111, 1000].map(f), ["100 نافذة", "102 نافذة", "103 نوافذ", "111 نافذة", "1000 نافذة"].map(String::from));
        assert_eq!((long_date(d), month_year(d)), ("الخميس، 24 ديسمبر".into(), "ديسمبر 2026".into()));
        assert_eq!(crate::date::clock(13 * 60 + 5, false), "1:05 م");
        set_language("fa");
        assert_eq!((rtl(), zero()), (true, '۰'));
        assert_eq!((f(1), f(5)), ("1 پنجره".into(), "5 پنجره".into()));
        assert_eq!((long_date(d), month_year(d)), ("پنجشنبه، 24 دسامبر".into(), "دسامبر 2026".into()));
        assert_eq!((weekday_short(5), weekday_alone(5)), ("ش", "شنبه"));
        assert_eq!(crate::date::clock(0, false), "12:00 ق.ظ");
        assert_eq!(comma(), "، ");
        assert_eq!(together("4 × 3".into()), "\u{200e}4 × 3\u{200e}\u{200f}");
        set_language("en");
    }
    #[test]
    fn the_system_language_and_the_choice() {
        assert_eq!(["ru-RU", "pl", "PL_pl", "en-US", "plt-MG", ""].map(detect), ["ru", "pl", "pl", "en", "en", "en"]);
        assert_eq!([resolve("auto", "pl"), resolve("ru", "pl"), resolve("klingon", "pl"), resolve("klingon", "klingon"), resolve("en", "pl")], ["pl", "ru", "pl", "en", "en"]);
    }
    #[test]
    fn every_name_of_a_language_in_windows() {
        let some = [
            ("zh-CN", "zh-cn"),
            ("zh-Hans-SG", "zh-cn"),
            ("zh-TW", "zh-tw"),
            ("zh-HK", "zh-tw"),
            ("zh-Hant-MO", "zh-tw"),
            ("pt-BR", "pt"),
            ("pt-PT", "pt"),
            ("es-MX", "es"),
            ("de-AT", "de"),
            ("ja-JP", "ja"),
            ("uk-UA", "uk"),
            ("hi-IN", "hi"),
            ("et-EE", "et"),
            ("lv-LV", "lv"),
            ("lt-LT", "lt"),
            ("sl-SI", "sl"),
            ("sr-Cyrl-RS", "sr"),
            ("sr-Latn-RS", "sr"),
            ("hr-BA", "hr"),
            ("hr-HR", "hr"),
            ("bg-BG", "bg"),
            ("ro-MD", "ro"),
            ("ro-RO", "ro"),
            ("el-GR", "el"),
            ("fi-FI", "fi"),
            ("nn-NO", "nb"),
            ("nb-NO", "nb"),
            ("da-DK", "da"),
            ("sv-SE", "sv"),
            ("nl-BE", "nl"),
            ("nl-NL", "nl"),
            ("kk-KZ", "kk"),
            ("th-TH", "th"),
            ("bn-IN", "bn"),
            ("bn-BD", "bn"),
            ("sk-SK", "sk"),
            ("id-ID", "id"),
            ("ca-ES", "ca"),
            ("ar-SA", "ar"),
            ("ar-EG", "ar"),
            ("fa-IR", "fa"),
            ("sw-KE", "en"),
        ];
        for (name, code) in some {
            assert_eq!(detect(name), code, "{name}");
        }
    }
    #[test]
    fn numbers_and_dates_of_other_languages() {
        let _g = alone();
        let d = crate::date::Date::new(2026, 12, 24);
        let all = [
            ("cs", "čtvrtek 24. prosince", "Prosinec 2026", "5 oken"),
            ("de", "Donnerstag, 24. Dezember", "Dezember 2026", "5 Fenster"),
            ("es", "jueves, 24 de diciembre", "Diciembre de 2026", "5 ventanas"),
            ("hu", "december 24., csütörtök", "2026. december", "5 ablak"),
            ("vi", "Thứ Năm, 24 tháng 12", "Tháng 12, 2026", "5 cửa sổ"),
            ("ja", "12月24日 木曜日", "2026年12月", "5 個のウィンドウ"),
            ("ko", "12월 24일 목요일", "2026년 12월", "창 5개"),
            ("zh-cn", "12月24日 星期四", "2026年12月", "5 个窗口"),
        ];
        for (code, day, month, windows) in all {
            set_language(code);
            assert_eq!([long_date(d), month_year(d), plural(5, "window", "windows")], [day, month, windows].map(String::from), "{code}");
        }
        let noon = |code: &str| {
            set_language(code);
            [0, 13 * 60 + 5].map(|m| crate::date::clock(m, false))
        };
        assert_eq!(noon("en"), ["12:00 AM", "1:05 PM"]);
        assert_eq!(noon("zh-tw"), ["上午12:00", "下午1:05"]);
        assert_eq!(noon("es"), ["12:00 a. m.", "1:05 p. m."]);
        set_language("tr");
        assert_eq!((percent(50), exact(90)), ("%50".into(), "1dk 30sn".into()));
        set_language("fr");
        assert_eq!([plural(0, "day", "days"), plural(1, "day", "days"), plural(2, "day", "days")], ["0 jour", "1 jour", "2 jours"].map(String::from));
        assert_eq!((long_date(crate::date::Date::new(2027, 1, 1)), pair("Wi-Fi", 1)), ("vendredi 1er janvier".into(), "Wi-Fi\u{a0}: 1".into()));
        assert_eq!(crate::calendars::Day::read("1|rajab|rajab|1448|1 rajab|1/7/1448").unwrap().full, "1er rajab");
        assert_eq!(weekday_and_day(4, "1", "farvardin"), "vendredi 1er farvardin");
        set_language("en");
    }
    #[test]
    fn catalogs_are_whole() {
        assert_eq!(LOCALES[SOURCE].code, "en");
        assert!(LOCALES[SOURCE].texts().one.is_empty());
        let codes: HashSet<_> = LOCALES.iter().map(|l| l.code).collect();
        assert_eq!(codes.len(), LOCALES.len(), "a code is used twice");
        let mut tags = HashSet::new();
        for l in &LOCALES {
            let c = l.head();
            assert!(!c.name.is_empty(), "{}: no name", l.code);
            assert!(c.tags.iter().all(|t| tags.insert(t)), "{}: a tag is used twice", l.code);
            for (what, n, v) in [("months", 12, &c.months), ("months_nominative", 12, &c.months_nominative), ("days", 7, &c.days), ("days_short", 7, &c.days_short), ("units", 4, &c.units)] {
                assert_eq!(v.len(), n, "{}: {what}", l.code);
                assert!(v.iter().all(|x| !x.is_empty()), "{}: {what} has an empty one", l.code);
            }
            assert!(c.percent.matches("{}").count() == 1 && c.colon.contains(':'), "{}: percent or pair", l.code);
            assert!(c.half_days.len() == 2 && c.half_days.iter().all(|t| t.matches("{}").count() == 1), "{}: half_days", l.code);
            assert!(["{weekday}", "{day}", "{month}"].iter().all(|p| c.long_date.contains(p)), "{}: long_date", l.code);
            assert!(["{month}", "{year}"].iter().all(|p| c.month_year.contains(p)), "{}: month_year", l.code);
            let w = &c.words;
            assert!(w.days.len() == 7 && w.days.iter().chain([&w.today, &w.tomorrow, &w.hours, &w.minutes, &w.seconds, &w.timer]).all(|p| !p.is_empty()), "{}: @add_", l.code);
            assert!(w.short.iter().all(|s| w.days.iter().any(|d| d.contains(s))) && w.at.iter().all(|a| w.joiners.contains(a)), "{}: @add_short or @add_at", l.code);
            assert!(w.months.len() == 12 && w.months.iter().all(|m| m.iter().any(|m| !m.short)), "{}: @add_months", l.code);
        }
        let first = find("pl").unwrap().texts();
        for l in LOCALES.iter().skip(1) {
            let c = l.texts();
            let mut lines = HashSet::new();
            let file = std::fs::read_to_string(format!("{}/src/lang/{}.txt", env!("CARGO_MANIFEST_DIR"), l.code)).unwrap();
            for line in file.lines().filter(|l| !l.starts_with('@')) {
                let (key, value) = line.split_once(" = ").expect("invalid translation entry");
                assert!(lines.insert(key), "{}: duplicate key: {key}", l.code);
                assert!(!value.trim().is_empty(), "{}: empty translation: {key}", l.code);
                if key.contains('|') {
                    assert_eq!(c.forms[key].join("|"), value.split('|').map(str::trim).collect::<Vec<_>>().join("|"), "{}: packed wrongly: {key}", l.code);
                    assert_eq!(c.forms[key].len(), l.head().rule.forms(), "{}: forms of {key}", l.code);
                    assert!(c.forms[key].iter().all(|f| !f.is_empty()), "{}: empty form of {key}", l.code);
                } else {
                    assert_eq!(c.one[key], value.trim(), "{}: packed wrongly: {key}", l.code);
                    assert_eq!(key.matches("{}").count(), value.matches("{}").count(), "{}: placeholders: {key}", l.code);
                }
            }
            let (a, b): (HashSet<_>, HashSet<_>) = (c.one.keys().collect(), first.one.keys().collect());
            assert_eq!(a, b, "{}: not the same texts as {}", l.code, "pl");
            let (a, b): (HashSet<_>, HashSet<_>) = (c.forms.keys().collect(), first.forms.keys().collect());
            assert_eq!(a, b, "{}: not the same forms as {}", l.code, "pl");
        }
    }
}
