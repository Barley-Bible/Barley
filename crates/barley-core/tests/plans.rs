use barley_core::plans::{self, Progress};
use barley_core::sheaf_refs::book;

fn dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("barley-plans-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn built_in_plans_cover_their_books_once_in_order() {
    let all = plans::plans();
    assert!(all.len() >= 5);
    let year = plans::plan("bible-year").unwrap();
    assert_eq!(year.days.len(), 365);
    assert_eq!(year.chapter_count(), 1189);
    assert!(year.days.iter().all(|d| !d.is_empty()), "every day has reading");
    // in order, each chapter once
    let chapters: Vec<(&str, u32)> = year.days.iter().flatten().flat_map(|p| p.chapters().map(|(b, c)| (b.osis, c)).collect::<Vec<_>>()).collect();
    assert_eq!(chapters.first(), Some(&("Gen", 1)));
    assert_eq!(chapters.last(), Some(&("Rev", 22)));
    let mut seen = std::collections::HashSet::new();
    assert!(chapters.iter().all(|c| seen.insert(*c)));
    assert_eq!(year.days[0][0].label(), "Genesis 1–3");

    // balanced by verses: Psalm 119 (176 verses) is a day on its own or nearly
    let ps119 = year.days.iter().find(|d| d.iter().any(|p| p.book.osis == "Ps" && (p.first..=p.last).contains(&119))).unwrap();
    let n: u32 = ps119.iter().map(|p| p.last - p.first + 1).sum();
    assert!(n <= 2, "{ps119:?}");

    let pp = plans::plan("psalms-proverbs-31").unwrap();
    assert_eq!(pp.days.len(), 31);
    assert!(pp.days.iter().all(|d| d.len() == 2 && d[0].book.osis == "Ps" && d[1].book.osis == "Prov"));
    assert!(pp.days.iter().enumerate().all(|(i, d)| d[1].first == i as u32 + 1 && d[1].last == i as u32 + 1), "a chapter of Proverbs a day");
    assert_eq!(plans::plan("nt-90").unwrap().chapter_count(), 260);
    assert_eq!(plans::plan("gospels-30").unwrap().chapter_count(), 89);

    // in the order of events: Job after Genesis 11, every chapter once
    let chrono = plans::plan("chronological-year").unwrap();
    assert_eq!((chrono.days.len(), chrono.chapter_count()), (365, 1189));
    let order: Vec<String> = chrono.days.iter().flatten().map(|p| p.label()).collect();
    let at = |l: &str| order.iter().position(|o| o.starts_with(l)).unwrap_or_else(|| panic!("{l} in {order:?}"));
    assert!(order[0].starts_with("Genesis 1") && at("Job") < at("Genesis 12") && at("Psalms 51") > at("2 Samuel 11"), "{:?}", &order[..12]);
    assert!(order.last().unwrap().starts_with("Revelation"));
    if std::env::var("SHOW_PLAN").is_ok() {
        for (i, d) in chrono.days.iter().enumerate() {
            println!("{:3} {}", i + 1, d.iter().map(|p| p.label()).collect::<Vec<_>>().join(", "));
        }
    }
}

#[test]
fn chapters_read_plan_days_and_catching_up() {
    let d = dir("progress");
    let path = d.join("progress.json");
    let mut p = Progress::load(&path).unwrap();
    let genesis = book("Gen").unwrap();
    assert!(!p.any_read());

    // read before the plan starts: counts for the book, not for the plan
    p.set_read(genesis, 1, true);
    assert_eq!(p.book_progress(genesis), (1, 50));

    let today = 20_791;
    // started on the same second as the read: wait for the clock to move
    std::thread::sleep(std::time::Duration::from_millis(1100));
    p.start("gospels-30", today - 3);
    p.start("bible-year", today - 3);
    let year = plans::plan("bible-year").unwrap();
    let (_, s) = p.started().into_iter().find(|(pl, _)| pl.id == "bible-year").unwrap();
    let st = p.status(year, &s, today);
    assert_eq!((st.today, st.next, st.behind, st.chapters_done), (3, Some(0), 3, 0), "Genesis 1 was read before the plan began");

    // reading Genesis 1–3 in the reader does day 1
    for c in 1..=3 {
        p.set_read(genesis, c, true);
    }
    assert!(p.day_done(&s, &year.days[0]));
    let st = p.status(year, &s, today);
    assert_eq!((st.next, st.behind, st.chapters_done), (Some(1), 2, 3));

    // ticking a passage marks its chapters
    p.set_passage(&year.days[1][0], true);
    assert!(p.is_read(genesis, year.days[1][0].last));
    p.set_passage(&year.days[1][0], false);
    assert!(!p.day_done(&s, &year.days[1]));
    p.set_read(genesis, year.days[1][0].first, true);
    assert_eq!(p.passage_chapters_done(&s, &year.days[1][0]), 1, "part of a reading");

    // kept
    p.save().unwrap();
    let back = Progress::load(&path).unwrap();
    assert_eq!(back.book_progress(genesis), (4, 50));
    assert_eq!(back.started().iter().map(|(pl, _)| pl.id).collect::<Vec<_>>(), ["bible-year", "gospels-30"], "in the built-in order");

    // stopping and restarting
    p.stop("gospels-30");
    assert!(!p.is_started("gospels-30"));
    std::thread::sleep(std::time::Duration::from_millis(1100));
    p.start("bible-year", today);
    let (_, s) = p.started().into_iter().next().unwrap();
    assert_eq!(p.status(year, &s, today).chapters_done, 0, "a restarted plan begins with nothing done");
    assert_eq!(p.book_progress(genesis), (4, 50), "but chapters stay read");

    // already part way through: the days before are done
    p.start_at("nt-90", today, 10);
    let nt = plans::plan("nt-90").unwrap();
    let (_, s) = p.started().into_iter().find(|(pl, _)| pl.id == "nt-90").unwrap();
    let st = p.status(nt, &s, today);
    assert_eq!((st.today, st.next, st.behind), (10, Some(10), 0));
    assert!(p.is_read(book("Matt").unwrap(), 1));
}

#[test]
fn unreadable_or_newer_files_are_errors() {
    let d = dir("bad");
    let path = d.join("progress.json");
    std::fs::write(&path, "{not json").unwrap();
    assert!(Progress::load(&path).is_err());
    std::fs::write(&path, r#"{"progress_format": 9}"#).unwrap();
    assert!(Progress::load(&path).unwrap_err().to_string().contains("newer"));
}

#[test]
fn two_copies_merge_newer_wins() {
    let d = dir("merge");
    let mut a = Progress::load(&d.join("a.json")).unwrap();
    let mut b = Progress::load(&d.join("b.json")).unwrap();
    let ps = book("Ps").unwrap();
    a.set_read(ps, 1, true);
    a.start("nt-90", 20_000);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    b.set_read(ps, 2, true);
    assert_eq!(b.merge(&a.export().unwrap()).unwrap(), 2);
    assert!(b.is_read(ps, 1) && b.is_read(ps, 2) && b.is_started("nt-90"));
    assert!(Progress::load(&d.join("b.json")).unwrap().is_read(ps, 1), "saved");

    // a later unmark and stop win over the older marks
    std::thread::sleep(std::time::Duration::from_millis(1100));
    b.set_read(ps, 1, false);
    b.stop("nt-90");
    assert_eq!(a.merge(&b.export().unwrap()).unwrap(), 3);
    assert!(!a.is_read(ps, 1) && a.is_read(ps, 2) && !a.is_started("nt-90"));
    // merging again changes nothing
    assert_eq!(a.merge(&b.export().unwrap()).unwrap(), 0);
    assert!(a.merge(b"{not json").is_err());
}

#[test]
fn reminders_say_what_is_left_to_read() {
    use barley_core::reminder::reminders;
    let d = dir("reminders");
    let mut p = Progress::load(&d.join("progress.json")).unwrap();
    let today = 20_811;
    // nothing followed: a reminder every day, naming the devotionals
    let r = reminders(&p, &["Daily Light".into()], today, 3);
    assert_eq!(r.len(), 3);
    assert_eq!((r[0].title.as_str(), r[0].body.as_str(), r[0].date().as_str()), ("Today's reading", "Daily Light", "2026-12-24"));
    assert_eq!(reminders(&p, &[], today, 1)[0].body, "Time for today's reading.");

    // the Gospels in 30 days, started yesterday with yesterday's reading not done
    std::thread::sleep(std::time::Duration::from_millis(1100));
    p.start("gospels-30", today - 1);
    let r = reminders(&p, &[], today, 2);
    let g = plans::plan("gospels-30").unwrap();
    let label = |d: usize| g.days[d].iter().map(|x| x.label()).collect::<Vec<_>>().join(", ");
    assert_eq!(r[0].body, format!("The Gospels in 30 days: {} (and 1 day to catch up)", label(1)));
    assert_eq!(r[1].body, format!("The Gospels in 30 days: {}", label(2)), "no catching up said of days to come");
    // today's reading done: no reminder today
    for ps in &g.days[1] {
        p.set_passage(ps, true);
    }
    let r = reminders(&p, &[], today, 2);
    assert_eq!(r.iter().map(|r| r.day).collect::<Vec<_>>(), [today + 1]);
}
