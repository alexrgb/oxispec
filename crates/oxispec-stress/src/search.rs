//! The stress test of search: facts written in several languages among many generated
//! documents, asked in several ways, at several sizes. It measures what is found, where it
//! ranks, and how long and how large the index is. See ADR-0007.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::run;

/// What a language needs from the engine.
#[derive(Clone, Copy, PartialEq)]
enum Class {
    /// The engine has a stemmer for it.
    Stemmer,
    /// Written with spaces, and no stemmer.
    Words,
    /// Written without spaces between words.
    NoSpaces,
}

struct Concept {
    /// The sentence that holds the fact.
    text: &'static str,
    /// Words of it, as they are written.
    exact: &'static str,
    /// Other forms of the words, or a word inside running text for a language without spaces.
    form: &'static str,
    /// A question about it.
    sentence: &'static str,
    /// Another way to say it, with no word in common.
    synonym: &'static str,
}

struct Language {
    code: &'static str,
    class: Class,
    concepts: [Concept; 3],
    /// Words that fill the other documents.
    filler: &'static [&'static str],
}

const fn c(
    text: &'static str,
    exact: &'static str,
    form: &'static str,
    sentence: &'static str,
    synonym: &'static str,
) -> Concept {
    Concept {
        text,
        exact,
        form,
        sentence,
        synonym,
    }
}

fn languages() -> Vec<Language> {
    vec![
        Language {
            code: "en",
            class: Class::Stemmer,
            concepts: [
                c(
                    "An idle session ends after thirty minutes. The administrator signs in again.",
                    "idle session ends",
                    "sessions ending",
                    "when does an idle session end",
                    "automatic logout",
                ),
                c(
                    "A refund goes back to the paying card within five business days.",
                    "refund paying card",
                    "refunds cards",
                    "how long does a refund take",
                    "money returned",
                ),
                c(
                    "The database is backed up every night and the copies are kept for ninety days.",
                    "database every night",
                    "databases nights",
                    "how long are the copies kept",
                    "disaster recovery",
                ),
            ],
            filler: &[
                "system", "user", "order", "report", "page", "value", "limit", "course", "student",
                "invoice", "team", "record", "setting", "event", "message", "file", "screen",
                "list", "day", "time",
            ],
        },
        Language {
            code: "de",
            class: Class::Stemmer,
            concepts: [
                c(
                    "Eine inaktive Sitzung endet nach dreißig Minuten. Der Administrator meldet sich erneut an.",
                    "inaktive Sitzung",
                    "inaktiven Sitzungen",
                    "wann endet eine inaktive Sitzung",
                    "automatische Abmeldung",
                ),
                c(
                    "Eine Erstattung geht innerhalb von fünf Werktagen auf die bezahlende Karte zurück.",
                    "Erstattung Karte",
                    "Erstattungen Karten",
                    "wie lange dauert eine Erstattung",
                    "Rückzahlung",
                ),
                c(
                    "Die Datenbank wird jede Nacht gesichert und die Kopien werden neunzig Tage aufbewahrt.",
                    "Datenbank Nacht",
                    "Datenbanken Nächte",
                    "wie lange werden die Kopien gespeichert",
                    "Wiederherstellung nach Ausfall",
                ),
            ],
            filler: &[
                "System",
                "Benutzer",
                "Bestellung",
                "Bericht",
                "Seite",
                "Wert",
                "Grenze",
                "Kurs",
                "Student",
                "Rechnung",
                "Team",
                "Eintrag",
                "Ereignis",
                "Nachricht",
                "Datei",
                "Liste",
                "Tag",
                "Zeit",
            ],
        },
        Language {
            code: "fr",
            class: Class::Stemmer,
            concepts: [
                c(
                    "Une session inactive expire après trente minutes. L'administrateur doit se reconnecter.",
                    "session inactive",
                    "sessions inactives",
                    "quand expire une session inactive",
                    "déconnexion automatique",
                ),
                c(
                    "Un remboursement revient sur la carte de paiement sous cinq jours ouvrés.",
                    "remboursement carte",
                    "remboursements cartes",
                    "combien de temps prend un remboursement",
                    "restitution de l'argent",
                ),
                c(
                    "La base de données est sauvegardée chaque nuit et les copies sont conservées quatre-vingt-dix jours.",
                    "base données nuit",
                    "bases nuits",
                    "combien de temps garde-t-on les copies",
                    "restauration après sinistre",
                ),
            ],
            filler: &[
                "système",
                "utilisateur",
                "commande",
                "rapport",
                "page",
                "valeur",
                "limite",
                "cours",
                "étudiant",
                "facture",
                "équipe",
                "réglage",
                "événement",
                "message",
                "fichier",
                "liste",
                "jour",
                "temps",
            ],
        },
        Language {
            code: "es",
            class: Class::Stemmer,
            concepts: [
                c(
                    "Una sesión inactiva caduca después de treinta minutos. El administrador vuelve a identificarse.",
                    "sesión inactiva",
                    "sesiones inactivas",
                    "cuándo caduca una sesión inactiva",
                    "cierre automático",
                ),
                c(
                    "Un reembolso vuelve a la tarjeta de pago en cinco días hábiles.",
                    "reembolso tarjeta",
                    "reembolsos tarjetas",
                    "cuánto tarda un reembolso",
                    "devolución del dinero",
                ),
                c(
                    "La base de datos se respalda cada noche y las copias se guardan noventa días.",
                    "base datos noche",
                    "bases noches",
                    "cuánto tiempo se conservan las copias",
                    "recuperación ante desastres",
                ),
            ],
            filler: &[
                "sistema",
                "usuario",
                "pedido",
                "informe",
                "página",
                "valor",
                "límite",
                "curso",
                "estudiante",
                "factura",
                "equipo",
                "ajuste",
                "evento",
                "mensaje",
                "archivo",
                "lista",
                "día",
                "tiempo",
            ],
        },
        Language {
            code: "ru",
            class: Class::Stemmer,
            concepts: [
                c(
                    "Неактивный сеанс завершается через тридцать минут. Администратор входит снова.",
                    "неактивный сеанс",
                    "неактивных сеансов",
                    "когда завершается неактивный сеанс",
                    "автоматический выход",
                ),
                c(
                    "Возврат средств поступает на карту оплаты в течение пяти рабочих дней.",
                    "возврат средств карту",
                    "возвраты карты",
                    "сколько занимает возврат средств",
                    "возмещение денег",
                ),
                c(
                    "База данных копируется каждую ночь, а копии хранятся девяносто дней.",
                    "база данных ночь",
                    "базы данных ночи",
                    "как долго хранятся копии",
                    "восстановление после сбоя",
                ),
            ],
            filler: &[
                "система",
                "пользователь",
                "заказ",
                "отчёт",
                "страница",
                "значение",
                "предел",
                "курс",
                "студент",
                "счёт",
                "команда",
                "запись",
                "событие",
                "сообщение",
                "файл",
                "список",
                "день",
                "время",
            ],
        },
        Language {
            code: "pl",
            class: Class::Words,
            concepts: [
                c(
                    "Nieaktywna sesja wygasa po trzydziestu minutach. Administrator loguje się ponownie.",
                    "nieaktywna sesja",
                    "nieaktywnej sesji",
                    "kiedy wygasa nieaktywna sesja",
                    "automatyczne wylogowanie",
                ),
                c(
                    "Zwrot pieniędzy wraca na kartę płatniczą w ciągu pięciu dni roboczych.",
                    "zwrot kartę",
                    "zwroty karty",
                    "jak długo trwa zwrot pieniędzy",
                    "refundacja",
                ),
                c(
                    "Baza danych jest archiwizowana co noc, a kopie są przechowywane przez dziewięćdziesiąt dni.",
                    "baza danych noc",
                    "bazy nocy",
                    "jak długo trzymamy kopie zapasowe",
                    "odzyskiwanie po awarii",
                ),
            ],
            filler: &[
                "system",
                "użytkownik",
                "zamówienie",
                "raport",
                "strona",
                "wartość",
                "limit",
                "kurs",
                "student",
                "faktura",
                "zespół",
                "ustawienie",
                "zdarzenie",
                "wiadomość",
                "plik",
                "lista",
                "dzień",
                "czas",
            ],
        },
        Language {
            code: "ja",
            class: Class::NoSpaces,
            concepts: [
                c(
                    "操作がないセッションは三十分後に終了します。管理者は再びログインします。",
                    "セッション",
                    "終了",
                    "セッションはいつ終了しますか",
                    "自動ログアウト",
                ),
                c(
                    "返金は五営業日以内に支払いカードへ戻ります。",
                    "返金",
                    "支払いカード",
                    "返金には何日かかりますか",
                    "払い戻し",
                ),
                c(
                    "データベースは毎晩バックアップされ、コピーは九十日間保存されます。",
                    "データベース",
                    "バックアップ",
                    "コピーはどのくらい保存されますか",
                    "災害復旧",
                ),
            ],
            filler: &[
                "システム",
                "利用者",
                "注文",
                "報告",
                "画面",
                "値",
                "上限",
                "講座",
                "学生",
                "請求書",
                "設定",
                "通知",
                "一覧",
                "時間",
            ],
        },
        Language {
            code: "zh",
            class: Class::NoSpaces,
            concepts: [
                c(
                    "闲置会话在三十分钟后结束。管理员需要重新登录。",
                    "会话",
                    "重新登录",
                    "闲置会话什么时候结束",
                    "自动注销",
                ),
                c(
                    "退款会在五个工作日内退回到付款卡。",
                    "退款",
                    "付款卡",
                    "退款需要几天",
                    "返还款项",
                ),
                c(
                    "数据库每晚备份，副本保存九十天。",
                    "数据库",
                    "备份",
                    "副本保存多久",
                    "灾难恢复",
                ),
            ],
            filler: &[
                "系统", "用户", "订单", "报告", "页面", "数值", "限制", "课程", "学生", "发票",
                "设置", "通知", "列表", "时间",
            ],
        },
    ]
}

/// English queries for the three facts, asked of the texts in the other languages.
const ENGLISH: [&str; 3] = ["idle session", "refund card", "database backup"];

/// One query and the document it must find.
struct Case {
    kind: &'static str,
    lang: String,
    query: String,
    /// Part of the path of the document that holds the answer.
    want: String,
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn filler_text(lang: &Language, noise: &[&str], rng: &mut Rng) -> String {
    let spaces = lang.class != Class::NoSpaces;
    let mut out = Vec::new();
    for _ in 0..3 + rng.below(10) {
        let mut words: Vec<&str> = (0..5 + rng.below(8))
            .map(|_| lang.filler[rng.below(lang.filler.len())])
            .collect();
        // Now and then a word of a fact, so that ranking has something to get wrong.
        if rng.below(100) < 8 && !noise.is_empty() {
            let at = rng.below(words.len());
            words[at] = noise[rng.below(noise.len())];
        }
        out.push(if spaces {
            format!("{}.", words.join(" "))
        } else {
            format!("{}。", words.concat())
        });
    }
    out.join(if spaces { " " } else { "" })
}

/// The query with two letters of its longest word swapped, as a typing slip.
fn with_typo(query: &str) -> String {
    let words: Vec<&str> = query.split(' ').collect();
    let at = (0..words.len())
        .max_by_key(|&i| words[i].chars().count())
        .unwrap_or(0);
    let mut chars: Vec<char> = words[at].chars().collect();
    if chars.len() > 3 {
        let m = chars.len() / 2;
        chars.swap(m, m - 1);
    }
    let mut out: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    out[at] = chars.into_iter().collect();
    out.join(" ")
}

fn adr(root: &Path, id: &str, front: &str, title: &str, body: &str) -> Result<()> {
    let dir = root.join("oxispec/adr").join(&id[id.len() - 3..]);
    fs::create_dir_all(&dir)?;
    fs::write(
        dir.join(format!("{id}.md")),
        format!(
            "---\nid: {id}\ntype: adr\nstatus: accepted\n{front}---\n# {title}\n\n## Context\n{body}\n"
        ),
    )?;
    Ok(())
}

/// What an agent that followed the `oxispec-write-search-words` skill would have written for the
/// documents that hold the facts: the synonym and the other form in the language of the document,
/// and the English words for the sections of the other languages. The generated filler has none:
/// an agent does not read 50,000 documents.
fn related_words(bin: &Path, root: &Path, langs: &[Language]) -> Result<()> {
    let list = |code: &str| -> Result<Vec<Value>> {
        let out = Command::new(bin)
            .args([
                "search-words",
                "list",
                "--json",
                "--state",
                "all",
                "--limit",
                "1000000",
                "--language",
                code,
            ])
            .current_dir(root)
            .output()?;
        if !out.status.success() {
            bail!(
                "search-words list: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        let v: Value = serde_json::from_slice(&out.stdout)?;
        Ok(v["sections"].as_array().cloned().unwrap_or_default())
    };
    let mut items: Vec<Value> = Vec::new();
    let mut english: Option<Vec<Value>> = None;
    for lang in langs {
        let own = list(lang.code)?;
        if english.is_none() {
            english = Some(list("en")?);
        }
        let english = english.as_ref().unwrap();
        let up = lang.code.to_uppercase();
        for (k, concept) in lang.concepts.iter().enumerate() {
            let file = format!("ADR-{up}-{:04}.md", k + 1);
            let section = format!("Record {} > Context", k + 1);
            let find = |all: &[Value]| -> Option<Value> {
                all.iter()
                    .find(|s| {
                        s["path"].as_str().is_some_and(|p| p.ends_with(&file))
                            && s["section"] == section.as_str()
                    })
                    .cloned()
            };
            let mut write = |section: Option<Value>, code: &str, words: Vec<&str>| {
                if let Some(s) = section {
                    items.push(json!({
                        "path": s["path"], "language": code, "section": s["section"],
                        "part": s["part"], "hash": s["hash"], "words": words,
                    }));
                }
            };
            write(find(&own), lang.code, vec![concept.synonym, concept.form]);
            if lang.code != "en" {
                write(find(english), "en", vec![ENGLISH[k]]);
            }
        }
    }
    let file = root.join(".oxispec/stress-words.json");
    fs::write(&file, serde_json::to_vec(&items)?)?;
    let out = Command::new(bin)
        .args(["search-words", "add"])
        .arg(&file)
        .current_dir(root)
        .output()?;
    if !out.status.success() {
        bail!("search-words add: {}", String::from_utf8_lossy(&out.stderr));
    }
    fs::remove_file(&file)?;
    Ok(())
}

/// Writes the project for `size` documents and returns the cases to ask.
fn build(bin: &Path, root: &Path, size: usize, with_words: bool) -> Result<Vec<Case>> {
    fs::create_dir_all(root)?;
    let git = Command::new("git")
        .args(["init", "-q"])
        .current_dir(root)
        .status()?;
    if !git.success() {
        bail!("git init failed");
    }
    let out = Command::new(bin)
        .args(["init", "--preset", "standard", "--agents", "none"])
        .current_dir(root)
        .output()?;
    if !out.status.success() {
        bail!("oxispec init: {}", String::from_utf8_lossy(&out.stderr));
    }
    let langs = languages();
    // The documents are in eight languages: say so, as an operator would.
    let config = root.join(".oxispec/config.yaml");
    let mut text = fs::read_to_string(&config)?;
    let codes: Vec<&str> = langs.iter().map(|l| l.code).collect();
    text.push_str(&format!(
        "search:\n  document_languages: [{}]\n",
        codes.join(", ")
    ));
    fs::write(&config, text)?;
    let mut cases = Vec::new();
    let mut rng = Rng(0x5eed_1234_abcd_ef01);
    let mut written = 0;
    for lang in &langs {
        let up = lang.code.to_uppercase();
        for (k, concept) in lang.concepts.iter().enumerate() {
            let id = format!("ADR-{up}-{:04}", k + 1);
            adr(
                root,
                &id,
                &format!("language: {}\n", lang.code),
                &format!("Record {}", k + 1),
                concept.text,
            )?;
            written += 1;
            let want = format!("{id}.md");
            let form_kind = if lang.class == Class::NoSpaces {
                "inner"
            } else {
                "form"
            };
            let mut add = |kind: &'static str, query: String| {
                cases.push(Case {
                    kind,
                    lang: lang.code.to_string(),
                    query,
                    want: want.clone(),
                });
            };
            add("exact", concept.exact.to_string());
            add(form_kind, concept.form.to_string());
            add("sentence", concept.sentence.to_string());
            add("synonym", concept.synonym.to_string());
            if lang.code != "en" {
                add("english-query", ENGLISH[k].to_string());
            }
            if lang.class != Class::NoSpaces {
                add("typo", with_typo(concept.exact));
            }
        }
    }
    // Names that are not words of the text, kinds of document, and where the fact is.
    let mut special = |kind: &'static str, lang: &str, query: &str, want: &str| {
        cases.push(Case {
            kind,
            lang: lang.into(),
            query: query.into(),
            want: want.into(),
        });
    };
    special("id", "en", "ADR-EN-0001", "ADR-EN-0001.md");
    special("id", "ja", "ADR-JA-0002", "ADR-JA-0002.md");
    special("id", "ru", "ADR-RU-0003", "ADR-RU-0003.md");
    adr(
        root,
        "ADR-TTL-0001",
        "title: Lighthouse maintenance schedule\n",
        "Record",
        "Nothing about it is written here.",
    )?;
    special(
        "title",
        "en",
        "lighthouse maintenance schedule",
        "ADR-TTL-0001.md",
    );
    adr(
        root,
        "ADR-CODE-0001",
        "",
        "Record",
        "The function `refundPayment` returns the money to the buyer.",
    )?;
    special("code-name", "en", "refund payment", "ADR-CODE-0001.md");
    adr(
        root,
        "ADR-CODE-0002",
        "",
        "Record",
        "The helper `get_user_name` reads the name from the session.",
    )?;
    special("code-name", "en", "get user name", "ADR-CODE-0002.md");
    adr(
        root,
        "ADR-MIX-0001",
        "",
        "Record",
        "The export job runs on Sunday.\n\nDer Export läuft am Sonntag und wird protokolliert.",
    )?;
    special(
        "mixed-language",
        "de",
        "Export Sonntag protokolliert",
        "ADR-MIX-0001.md",
    );
    written += 5;
    // A long document with the fact in its last paragraph.
    let en = &langs[0];
    let mut long = String::new();
    for _ in 0..300 {
        long.push_str(&filler_text(en, &[], &mut rng));
        long.push_str("\n\n");
    }
    long.push_str("The vault key rotates every seventy-one days.");
    adr(root, "ADR-DEEP-0001", "", "Record", &long)?;
    special("deep", "en", "vault key rotates", "ADR-DEEP-0001.md");
    // Documents that are not nodes: no front matter.
    fs::create_dir_all(root.join("oxispec/notes"))?;
    fs::write(
        root.join("oxispec/notes/plain-note.md"),
        "# Plain note\n\nThe harbour crane is inspected every March.\n",
    )?;
    special("non-node", "en", "harbour crane inspected", "plain-note.md");
    fs::write(
        root.join("oxispec/notes/plain-ru.md"),
        "# Заметка\n\nМаяк проверяют каждую весну.\n",
    )?;
    special("non-node", "ru", "маяк проверяют", "plain-ru.md");
    written += 3;
    // Documents that look like the answers, so that ranking is tested.
    let mut similar = 0;
    for lang in langs.iter().filter(|l| l.class != Class::NoSpaces) {
        let up = lang.code.to_uppercase();
        for (k, concept) in lang.concepts.iter().enumerate() {
            for j in 0..2 + size / 1000 {
                let id = format!("ADR-S{up}{}-{:05}", k + 1, j);
                // Two say the words again and again and outrank the answer; the rest have
                // them once in a longer text.
                let body = if j < 2 {
                    format!("{0}. {0}. {0}.", concept.exact)
                } else {
                    let before = filler_text(lang, &[], &mut rng);
                    let after = filler_text(lang, &[], &mut rng);
                    format!("{before} {}. {after}", concept.exact)
                };
                adr(
                    root,
                    &id,
                    &format!("language: {}\n", lang.code),
                    &format!("Similar {j}"),
                    &body,
                )?;
                similar += 1;
            }
        }
    }
    written += similar;
    if with_words {
        related_words(bin, root, &langs)?;
    }
    // The rest is filler, in every language in turn.
    let mut n = 0;
    while written < size {
        let lang = &langs[n % langs.len()];
        let noise: Vec<&str> = lang
            .concepts
            .iter()
            .flat_map(|c| {
                if lang.class == Class::NoSpaces {
                    vec![c.exact, c.form]
                } else {
                    c.exact.split(' ').collect()
                }
            })
            .collect();
        let id = format!("ADR-F{}-{n:06}", lang.code.to_uppercase());
        adr(
            root,
            &id,
            &format!("language: {}\n", lang.code),
            &format!("Note {n}"),
            &filler_text(lang, &noise, &mut rng),
        )?;
        n += 1;
        written += 1;
    }
    Ok(cases)
}

/// How many results a kind of query is read from. An English query names a fact that is written
/// in eight languages, so five results cannot hold the document of every language.
fn limit_of(kind: &str) -> usize {
    if kind == "english-query" { 20 } else { 5 }
}

fn search_args(query: &str, limit: usize) -> Vec<String> {
    let limit = limit.to_string();
    ["search", "--json", "--limit", limit.as_str(), "--", query]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

struct Timed {
    wall: Duration,
    rss: Option<f64>,
}

/// One search: the answer, and how long it took.
fn ask(bin: &Path, root: &Path, query: &str, limit: usize) -> Result<(Duration, Value)> {
    let started = std::time::Instant::now();
    let out = Command::new(bin)
        .args(search_args(query, limit))
        .current_dir(root)
        .output()?;
    let wall = started.elapsed();
    if !out.status.success() {
        bail!("search failed: {}", String::from_utf8_lossy(&out.stderr));
    }
    let v: Value = serde_json::from_slice(&out.stdout).context("search printed no JSON")?;
    Ok((wall, v))
}

fn time_only(bin: &Path, root: &Path, query: &str) -> Result<Timed> {
    let s = run::timed(bin, root, &search_args(query, 5))?;
    if s.code != 0 {
        bail!("search failed: {}", s.stderr);
    }
    Ok(Timed {
        wall: s.wall,
        rss: s.rss_mb,
    })
}

fn dir_mb(dir: &Path) -> f64 {
    fn walk(d: &Path) -> u64 {
        let Ok(rd) = fs::read_dir(d) else { return 0 };
        rd.flatten()
            .map(|e| match e.metadata() {
                Ok(m) if m.is_dir() => walk(&e.path()),
                Ok(m) => m.len(),
                Err(_) => 0,
            })
            .sum()
    }
    walk(dir) as f64 / 1e6
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

/// The figures of one size.
fn measure(bin: &Path, size: usize, scratch: &Path, opts: &Options) -> Result<Value> {
    let root = scratch.join(format!("p{size}"));
    let _ = fs::remove_dir_all(&root);
    let cases = build(bin, &root, size, opts.related_words)?;
    let first = time_only(bin, &root, "idle")?;
    let mut peak = first.rss.unwrap_or(0.0);
    let unchanged = median(
        (0..5)
            .map(|_| time_only(bin, &root, "idle session").map(|t| t.wall.as_secs_f64()))
            .collect::<Result<_>>()?,
    );
    // Edit 1% of the filler documents.
    let mut edited = 0;
    let want = (size / 100).max(1);
    let mut stack = vec![root.join("oxispec")];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d)?.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if edited < want
                && p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("ADR-F"))
            {
                use std::io::Write;
                fs::OpenOptions::new()
                    .append(true)
                    .open(&p)?
                    .write_all(b"\nedited\n")?;
                edited += 1;
            }
        }
    }
    let after = time_only(bin, &root, "idle")?;
    peak = peak.max(after.rss.unwrap_or(0.0));
    let mut times = Vec::new();
    let mut cells = Cells::new();
    for case in &cases {
        let (wall, v) = ask(bin, &root, &case.query, limit_of(case.kind))?;
        times.push(wall.as_secs_f64());
        count(&mut cells, case, &v);
    }
    times.sort_by(|a, b| a.total_cmp(b));
    let p95 = times[(times.len() as f64 * 0.95) as usize];
    let index = dir_mb(&root.join(".oxispec/cache/search"));
    let found: usize = cells.values().map(|c| c.1).sum();
    let first_place: usize = cells.values().map(|c| c.2).sum();
    let with_vectors = if opts.vectors || opts.model.is_some() {
        Some(measure_vectors(
            bin,
            &root,
            &cases,
            scratch,
            opts.model.as_deref(),
        )?)
    } else {
        None
    };
    let _ = fs::remove_dir_all(&root);
    Ok(json!({
        "vectors": with_vectors,
        "documents": size,
        "queries": cases.len(),
        "found": found,
        "first_place": first_place,
        "first_search_s": first.wall.as_secs_f64(),
        "unchanged_s": unchanged,
        "after_edit_s": after.wall.as_secs_f64(),
        "query_p95_s": p95,
        "index_mb": index,
        "peak_mb": if peak > 0.0 { json!(peak) } else { Value::Null },
        "cells": cells_json(&cells),
    }))
}

/// For each kind of query in a language: how many were asked, found, and found first.
type Cells = BTreeMap<String, (usize, usize, usize)>;

/// Adds the answer to one query to its cell.
fn count(cells: &mut Cells, case: &Case, answer: &Value) {
    let at = answer["hits"].as_array().and_then(|h| {
        h.iter()
            .position(|x| x["path"].as_str().is_some_and(|p| p.contains(&case.want)))
    });
    let cell = cells
        .entry(format!("{}/{}", case.kind, case.lang))
        .or_default();
    cell.0 += 1;
    cell.1 += usize::from(at.is_some());
    cell.2 += usize::from(at == Some(0));
}

fn cells_json(cells: &Cells) -> Value {
    Value::Object(
        cells
            .iter()
            .map(|(k, c)| (k.clone(), json!({"of": c.0, "found": c.1, "first": c.2})))
            .collect(),
    )
}

const NO_SETTINGS: &str = "/no/such/oxispec-settings.yaml";

/// With vectors: how long they take to make, how much room they take, and what a search costs and
/// finds when they are there. With no `model` the embedder is `embed`, a stand-in with no model,
/// so what it finds says nothing about a model and the costs are the point.
fn measure_vectors(
    bin: &Path,
    root: &Path,
    cases: &[Case],
    scratch: &Path,
    model: Option<&str>,
) -> Result<Value> {
    let (program, argument) = match model {
        Some(_) => {
            let name = format!("oxispec-embed{}", std::env::consts::EXE_SUFFIX);
            let program = fs::canonicalize(bin.with_file_name(name))
                .context("`--model` needs oxispec-embed next to the tested binary")?;
            (program, "ollama")
        }
        None => (std::env::current_exe()?, "embed"),
    };
    let settings = scratch.join("user-settings.yaml");
    fs::write(
        &settings,
        format!(
            "embedding:\n  command: ['{}', {argument}]\n  model: '{}'\n",
            program.display(),
            model.unwrap_or("hashed")
        ),
    )?;
    // SAFETY: nothing else runs yet that reads the environment.
    unsafe { std::env::set_var("OXISPEC_USER_CONFIG", &settings) };
    let result = (|| -> Result<Value> {
        let made = run::timed(bin, root, &["index".into(), "--vectors".into()])?;
        if made.code != 0 {
            bail!("index --vectors failed: {}", made.stderr);
        }
        let again = run::timed(bin, root, &["index".into(), "--vectors".into()])?;
        let unchanged = median(
            (0..5)
                .map(|_| time_only(bin, root, "idle session").map(|t| t.wall.as_secs_f64()))
                .collect::<Result<_>>()?,
        );
        let mut times = Vec::new();
        let mut cells = Cells::new();
        for case in cases {
            let (wall, v) = ask(bin, root, &case.query, limit_of(case.kind))?;
            times.push(wall.as_secs_f64());
            count(&mut cells, case, &v);
        }
        let found: usize = cells.values().map(|c| c.1).sum();
        let first_place: usize = cells.values().map(|c| c.2).sum();
        times.sort_by(|a, b| a.total_cmp(b));
        Ok(json!({
            "make_s": made.wall.as_secs_f64(),
            "nothing_to_make_s": again.wall.as_secs_f64(),
            "store_mb": dir_mb(&root.join(".oxispec/cache/vectors")),
            "unchanged_s": unchanged,
            "query_p95_s": times[(times.len() as f64 * 0.95) as usize],
            "found": found,
            "first_place": first_place,
            "model": model,
            "cells": cells_json(&cells),
        }))
    })();
    unsafe { std::env::set_var("OXISPEC_USER_CONFIG", NO_SETTINGS) };
    result
}

/// The embedding command of the test, `oxispec-stress embed`: a vector of hashed trigrams of
/// characters for each line of input, with no model.
pub fn embed_stdio() -> Result<()> {
    use std::io::{BufRead, Write};
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let v: Value = serde_json::from_str(&line)?;
        let text: Vec<char> = v["text"]
            .as_str()
            .unwrap_or("")
            .to_lowercase()
            .chars()
            .collect();
        let mut vector = vec![0f32; 256];
        for w in text.windows(3) {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for c in w {
                h ^= *c as u64;
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
            vector[(h % 256) as usize] += 1.0;
        }
        writeln!(out, "{}", json!({"id": v["id"], "vector": vector}))?;
    }
    Ok(())
}

fn print(report: &Value) {
    println!(
        "\n=== {} documents, {} queries: found in the first five {}, in first place {}",
        report["documents"], report["queries"], report["found"], report["first_place"]
    );
    println!(
        "first search {:.2} s, nothing changed {:.3} s, after editing 1% {:.2} s, query p95 {:.3} s, index {:.1} MB, peak memory {} MB",
        report["first_search_s"].as_f64().unwrap_or(0.0),
        report["unchanged_s"].as_f64().unwrap_or(0.0),
        report["after_edit_s"].as_f64().unwrap_or(0.0),
        report["query_p95_s"].as_f64().unwrap_or(0.0),
        report["index_mb"].as_f64().unwrap_or(0.0),
        report["peak_mb"]
            .as_f64()
            .map_or("-".to_string(), |m| format!("{m:.0}")),
    );
    if let Some(v) = report["vectors"].as_object() {
        println!(
            "with vectors ({}): made in {:.1} s, {:.1} MB, nothing changed {:.3} s, query p95 {:.3} s, found {}, in first place {}",
            v["model"].as_str().unwrap_or("no model, hashed trigrams"),
            v["make_s"].as_f64().unwrap_or(0.0),
            v["store_mb"].as_f64().unwrap_or(0.0),
            v["unchanged_s"].as_f64().unwrap_or(0.0),
            v["query_p95_s"].as_f64().unwrap_or(0.0),
            v["found"],
            v["first_place"]
        );
    }
    println!("by words:");
    print_cells(&report["cells"]);
    if report["vectors"]["model"].is_string() {
        println!("with vectors:");
        print_cells(&report["vectors"]["cells"]);
    }
}

/// The table of what was found, a row for each kind of query and a column for each language.
fn print_cells(cells: &Value) {
    let cells = cells.as_object().cloned().unwrap_or_default();
    let mut kinds: Vec<&str> = cells.keys().filter_map(|k| k.split('/').next()).collect();
    kinds.dedup();
    let codes: Vec<String> = languages().iter().map(|l| l.code.to_string()).collect();
    print!("{:<15}", "kind");
    for l in &codes {
        print!("{l:<8}");
    }
    println!(" (found, first place in brackets)");
    for k in kinds {
        print!("{k:<15}");
        for l in codes.iter().map(String::as_str).chain(["mixed"]) {
            let cell = cells.get(&format!("{k}/{l}"));
            let text = cell.map_or("-".to_string(), |c| {
                format!("{}/{}({})", c["found"], c["of"], c["first"])
            });
            if l == "mixed" && cell.is_none() {
                continue;
            }
            print!("{text:<8}");
        }
        println!();
    }
}

/// Cells that found fewer than the baseline did.
fn worse(report: &Value, baseline: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let Some(base) = baseline["sizes"].get(report["documents"].to_string()) else {
        return out;
    };
    for (cell, b) in base["cells"].as_object().into_iter().flatten() {
        let now = &report["cells"][cell];
        for (what, key) in [("found", "found"), ("first place", "first")] {
            let (n, o) = (now[key].as_u64().unwrap_or(0), b[key].as_u64().unwrap_or(0));
            if n < o {
                out.push(format!(
                    "{} documents, {cell}: {what} {n} of {}, was {o}",
                    report["documents"], b["of"]
                ));
            }
        }
    }
    out
}

pub struct Options {
    pub sizes: Vec<usize>,
    pub json: Option<PathBuf>,
    pub baseline: Option<PathBuf>,
    pub no_budget: bool,
    /// Also make vectors with a stand-in embedder and measure what a search costs with them.
    pub vectors: bool,
    /// Make the vectors with this model of Ollama instead of the stand-in.
    pub model: Option<String>,
    /// Write the related words an agent would.
    pub related_words: bool,
}

/// Runs the test. Returns the number of problems found.
pub fn run_all(bin: &Path, opts: &Options) -> Result<usize> {
    let scratch = tempfile::tempdir()?;
    // The settings of whoever runs the test are not read.
    // SAFETY: nothing else runs yet that reads the environment.
    unsafe { std::env::set_var("OXISPEC_USER_CONFIG", NO_SETTINGS) };
    let baseline: Option<Value> = match &opts.baseline {
        Some(p) => Some(serde_json::from_str(&fs::read_to_string(p)?)?),
        None => None,
    };
    let mut reports = Vec::new();
    let mut problems = Vec::new();
    for &size in &opts.sizes {
        let report = measure(bin, size, scratch.path(), opts)?;
        print(&report);
        if let Some(b) = &baseline {
            problems.extend(worse(&report, b));
        }
        // ADR-0007: with 10,000 documents, a search with nothing changed and a query at the
        // 95th percentile are each under one second.
        if size == 10_000 && !opts.no_budget {
            for key in ["unchanged_s", "query_p95_s"] {
                let v = report[key].as_f64().unwrap_or(0.0);
                if v >= 1.0 {
                    problems.push(format!("10000 documents, {key} is {v:.2} s, over 1 s"));
                }
                let v = report["vectors"][key].as_f64().unwrap_or(0.0);
                if v >= 1.0 {
                    problems.push(format!(
                        "10000 documents with vectors, {key} is {v:.2} s, over 1 s"
                    ));
                }
            }
        }
        reports.push(report);
    }
    if let Some(path) = &opts.json {
        let sizes: serde_json::Map<String, Value> = reports
            .iter()
            .map(|r| (r["documents"].to_string(), r.clone()))
            .collect();
        fs::write(
            path,
            serde_json::to_string_pretty(&json!({"sizes": sizes}))?,
        )?;
    }
    for p in &problems {
        eprintln!("PROBLEM {p}");
    }
    Ok(problems.len())
}
