# Local AI spike (D36 step 1): report

2026-12-18; prompt v2, the smaller budget and 27 new questions added 2026-12-19 (the section after the first results). Six small open-weight models answered study questions from sources Barley retrieves. The questions ran on the laptop, and the Android build was checked on the emulator. **The phone measurements are still to do** (speed, memory, heat, battery, Vulkan against CPU). The phone is the user's main one, so it waits for their OK.

## What was built

`ai-spike/` is its own Cargo workspace, not part of Barley.

**Engine**
- llama.cpp through `llama-cpp-2` 0.1.161 (MIT/Apache; a C++ dependency, D4).
- Each model's own chat template, rendered with minijinja (Apache-2.0), with thinking switched off.
- Greedy decoding, at most 400 tokens per answer.

**Retrieval** (barley-core, as the app would do it)
- The passage in the first two English Bibles.
- The commentary sections on those verses, taken in turn from each commentary so that every view is heard.
- A budget of about 6,000 characters, which comes to about 1,550 prompt tokens.

**Checks**
- Every `[n]` citation is resolved against the sources given; a bad one is an error (D6).
- Sentences with no citation are counted.
- Each answer is scored on whether it cited the expected kind of source, or said so when the sources don't answer.
- `attribution.py`: a sentence that names a work must cite that work, and naming a work that wasn't given counts as an invention.
- `sources` prints exactly what each question was given, so answers can be checked by hand.

**Questions**
- `questions.json`: 26 questions on 22 passages across both Testaments, 4 of them ones the sources can't answer (C. S. Lewis, a date, the Catholic Catechism, a poll). Prompt v2 was written after reading these answers.
- `questions-more.json`: 27 new questions, kept apart to check that v2 wasn't tuned to the first set. 3 of them can't be answered from the sources (Vatican II, Augustine's *Confessions*, the year Henry finished).

**Library**: BSB, KJV, Barnes, JFB, Wesley, Matthew Henry Concise.

**Commands**
- `build.sh [host|android|android-x86_64]`. The arm64 build targets Tensor G3 cores (`armv8.6-a+dotprod+i8mm`).
- `run-laptop.sh MODELS LIBRARY [THREADS]` runs every model.
- `run-v2.sh LIBRARY THREADS QUESTIONS PREFIX MODEL...` runs prompt v2 at 6,000 and 3,000 characters.
- `ai-spike ask|sources --v 1|2 --budget CHARS` picks the prompt and retrieval version and the amount of source text.
- `python3 -I summarize.py results/*.json` and `python3 -I attribution.py results/*.json` make the tables. `verdicts.json` holds answers found wrong by checking them against the sources by hand. The summary counts those as failures and says which answers were checked. `python3 -I score.py results/*.json` scores answers against `rubric.json` (see below).

## Laptop results

Machine: Core Ultra 5 125H, 12 threads (the best of 4, 6, 12 and 16), Q4_K_M files, all Apache-2.0 and checked by SHA-256.

| model | file | peak memory | reading tokens/s | writing tokens/s | first word | whole answer | words/answer |
|---|---|---|---|---|---|---|---|
| Qwen3.5-2B | 1.28 GB | 2.0 GB | 102 | 22.0 | 15 s | 21 s | 105 |
| Gemma 4 E2B | 3.11 GB | 4.3 GB | 73 | 15.6 | 21 s | 26 s | 57 |
| SmolLM3-3B | 1.92 GB | 3.6 GB | 53 | 14.5 | 29 s | 43 s | 152 |
| Ministral 3 3B | 2.15 GB | 4.0 GB | 49 | 12.5 | 32 s | 42 s | 79 |
| Qwen3.5-4B | 2.74 GB | 4.3 GB | 40 | 10.3 | 40 s | 52 s | 94 |
| Gemma 4 E4B | 4.98 GB | 7.4 GB | 38 | 9.1 | 40 s | 49 s | 60 |

Peak memory is the process's high-water mark. It includes the model file's mapped pages, which Android can drop under pressure, so the phone figure needs measuring.

### Quality

| model | automatic score | uncited sentences | problems found by checking against the sources |
|---|---|---|---|
| **Gemma 4 E4B** | 26/26 | 1/92 | none serious. It stays closest to the text, often near-quotation, and stitches commentaries together more than it answers. |
| **Gemma 4 E2B** | 26/26 | 1/87 | 1. In Gen 3 it gave the woman's reply to the serpent. Otherwise as faithful as E4B, and short. |
| **Qwen3.5-4B** | 26/26 | 9/115 | 2. It passed off Matthew Henry as "The Catechism of the Catholic Church states…", and in Gen 1 it invented a disagreement. It has the best synthesis: it answers the question asked. |
| **Qwen3.5-2B** | 25/26 | 20/130 | 5: labelled commentary text "The BSB explains…" and "The KJV implies…"; named a "New King James Version" that wasn't given; invented disagreements (Gen 1, John 3:14, where it said Wesley holds the opposite of what he says); looped once until stopped at 400 tokens. |
| Ministral 3 3B | 26/26 | 10/103 | invented disagreements where every source agreed ("[3][5] imply the days were not ordinary"). It over-cites, piling Bibles onto commentary claims, and writes Markdown bold in 16/26 answers. |
| SmolLM3-3B | 15/26 | 120/170 | rarely cites; it made up Catechism content and a "New American Standard Bible". **Dropped.** |

The automatic score is too generous. Every model gets 25 or 26 of 26 apart from SmolLM3, but checking against the sources finds real faults. The question set needs hand-judged expected answers (see "Next").

### What the answers teach

1. **"Where the sources disagree, say so" makes them invent disagreements.** Ministral and both Qwens set agreeing commentators against each other. Prompt v2 will say to mention disagreement only where two sources say opposite things, or will leave it to Barley, which can show which commentaries were used.
2. **Models name works wrongly.** The prompt gave only abbreviations ("BARNES", "BSB"), and the small Qwen called commentary text "the BSB" and invented an NKJV. In prompt v2 the model will not name works at all, only cite numbers, and Barley shows each citation with its full title. That also makes attribution checkable.
3. **Questions naming an outside work are a trap.** Barley can catch these before the model sees them: if a question names a work that isn't in scope (a catechism, an author), say so first.
4. **Repetition:** the app must stop on repeated sentences, and a light repetition penalty is worth trying.
5. **Markdown:** say plain text, or render it. Ministral alone used it.
6. **Retrieval:** skip placeholder sections ("No Barnes text on this verse", three in this set) and generic chapter introductions when verse notes are there. The 6,000-character budget is what costs time on a phone (below).

## Prompt v2, a smaller budget, and 27 new questions (2026-12-19)

**What changed in v2**
- **Source headers** give the kind and full title ("[3] Commentary: Albert Barnes' Notes on the New Testament, John 3:14").
- **The model is told:**
  - cite only by number and don't name works, because Barley shows the names;
  - never present one source as another;
  - say sources differ only where they say opposite things;
  - plain sentences, no Markdown;
  - decline a question about a person or work that isn't among the sources.
- **Retrieval** drops placeholder sections, and a commentary's chapter introduction when it has notes on the verses.
- **Generation** stops when a sentence repeats.

**The two budgets**: 6,000 characters of sources is about 1,630 prompt tokens, and 3,000 is about 1,050. The two Bibles' text is a fixed cost, so halving the characters saves about 35% of the reading time.

| model | budget | first 26 questions: good (wrong by hand) | new 27: good (wrong by hand) | uncited sentences | first word (laptop) |
|---|---|---|---|---|---|
| Gemma 4 E2B | 6000 | 26/26 (0) | 22/27 (2) | 6% / 2% | 22 s |
| Gemma 4 E2B | 3000 | 25/26 (1) | 26/27 (0)* | 6% / 3% | 14 s |
| Qwen3.5-4B | 6000 | 24/26 (2) | 22/27 (1) | 16% | 40 s |
| Qwen3.5-4B | 3000 | 26/26 (0) | 23/27 (1)* | 13% / 16% | 26 s |
| Qwen3.5-2B | 6000 | 26/26 (0) | 23/27 (4) | 5% / 6% | 16 s |
| Qwen3.5-2B | 3000 | 22/26 (4) | 23/27 (3)* | 6% / 5% | 10 s |

\* For these runs only six questions were checked by hand (the ones where some model went wrong). Every answer of the Gemma 6000 runs and of all new-question 6000 runs was checked. "Good" also fails answers that miss the expected kind of source; on the new questions, Gemma lost three that way (Gen 2, Jer 31 and Rev 20, answered from the Bible text alone or declined).

**What v2 fixed**
- **Misnaming is gone** where it mattered. Gemma names nothing. The Qwens still name works (they ignore that instruction), but now correctly, because the headers give full titles. The one exception: Qwen 2B, with less text, calls commentary "the Berean Standard Version".
- **The outside-work trap works:** all three declined the Catechism, Vatican II and Augustine.
- **Answers are better cited:** Qwen 2B's uncited sentences fell from 15% to 5%.

**What it didn't fix**
- **The tuning set flattered v2.** The small Qwen went from 22/26 to 26/26 on the first set, then made 4 mistakes in 27 on the new one:
  - it put commentary in the Bible's mouth;
  - it invented a conflict in Job 1 and a difference between commentaries on Mark 4;
  - it missed the reason Exodus 20 gives for the Sabbath.
- **Invented disagreements are rarer but not gone** (Qwen 4B, Gen 1).
- **Every model sometimes reads badly:**
  - Gemma said Satan claims Job has *no* hedge, and gave the woman's words to the serpent again with less text;
  - Qwen 4B made the "sons of God" prophets.
- **Gemma sometimes opens with a false "The text does not state why…"** and then answers anyway (1 Sam 16, James 2).

**Less text didn't clearly hurt the two better models.** For Gemma E2B and Qwen 4B the error counts at 3,000 characters match those at 6,000, and the answers are a little thinner. The small Qwen does worse with less. One retrieval fault showed: the JFB note that answers the Revelation 20 question ("a thousand implies perfection") was cut at its start. Clipping should keep each section's first sentences whole and prefer verse notes that name the words asked about.

**Conclusion so far**
- **No model is safe without Barley's checks.** Every one gets about 1 answer in 15 to 25 wrong in a way a reader could believe. The design in D36 stands: show the quotes from the library beside the answer, mark uncited sentences, offer strict mode, and make every citation one tap to its source.
- **Gemma 4 E2B is the best phone candidate:** the fewest errors and nearly every sentence cited, at 14 s to the first word on the laptop with 3,000 characters.
- **Qwen3.5-4B** writes the best answers to the question asked, but 13–16% of its sentences are uncited (strict mode would drop them) and it is the slowest.
- **Qwen3.5-2B** is too error-prone to offer on its own. It could stay as a "fast" choice only with strict mode on.

## barley-ai's pipeline on all 53 questions (v3, 2026-12-19)

`crates/barley-ai` now does the retrieval, prompt and checks. The spike runs it with `--v 3` (`run-v3.sh`). Compared with v2:

**Retrieval**
- Long notes are cut to their opening and the sentences with the question's words, not at a fixed length.
- The room is shared among all the notes that mention those words.
- Plurals match ("days" finds "day").

**Prompt**
- Nothing is to be said of the Bible text that only a commentary says.
- No opening "the sources don't say".

**Checker**
- Quotations are checked against what they cite.
- Works named but not cited are caught.
- Strict mode is applied.

Every answer was read by hand: Gemma's in full, the Qwens' first 450–500 characters.

| model (3,000 characters) | good | wrong by hand | declined wrongly | uncited sentences | strict mode keeps | first word (laptop) |
|---|---|---|---|---|---|---|
| Gemma 4 E2B | 49/53 | 1 | 1 | 5% | 95% | 13.5 s |
| Qwen3.5-4B | 51/53 | 2 | 0 | 15% | 84% | 25.5 s |
| Qwen3.5-2B | 42/53 | 6 | 1 | 5% | 95% | 10 s |

**What changed**
- **Revelation 20 is now answered.** The models got Barnes's "three ways the phrase can be understood" and JFB's "a thousand implies perfection", which the fixed cut lost.
- **Gemma had declined two questions in an earlier v3 run** (Gen 1:3-5, John 3:3-8), because JFB's "a natural day" note was left out. The fixes above brought it back, and both are answered now.

**The checker found no misnamed works and only one quotation not in its source**, across 159 answers. It is blind to the commonest remaining fault, though: the small Qwen puts a commentary's reading in the Bible's mouth *while citing the Bible* ("The Bible states that Christ will build His church on Peter [1]"). The names and citations agree, so nothing looks wrong. Catching it needs a support check: does the cited source contain what the sentence claims? Word overlap is a cheap first try; a small model judging each sentence is the stronger one.

**Conclusions (revised)**
- **Gemma 4 E2B stays the phone choice.** It makes the fewest errors, nearly everything is cited, and it is fast. Its one persistent misreading (Genesis 3: the woman's words given to the serpent) shows up in four of five runs.
- **Qwen3.5-4B is the best-written and most complete,** with no wrong refusals. About a sixth of its sentences are uncited, so strict mode trims it hardest.
- **Qwen3.5-2B is not good enough to offer:** 6 of 53 answers were wrong in ways a reader would believe.
- These v3 timings are roughly comparable to v2's. Short builds ran during part of the Gemma run.

## Does the cited source say it? A support check (2026-12-19)

`ai-spike recheck` takes a v3 run's saved answers, retrieves the same sources again (and refuses if they differ), and checks each cited sentence two ways. `recheck_score.py` scores the results against the hand verdicts. The results are in `results/recheck-judge-*.json`.

- **Word support** (barley-ai `Sentence::support`, no model): the share of the sentence's own words found in what it cites. Works' names, the passage and words about sources ("commentary", "explains") are left out, since no source contains them. `elsewhere` gives the best source it doesn't cite.
- **A judge:** Gemma 4 E2B gets only the cited sources and the sentence, and answers YES or NO (`verify_prompt`, `verdict`). It took 3.4–3.9 s a sentence on the laptop. Every reply was a clear YES or NO.

Answers flagged (out of 53), and the hand-found wrong answers caught:

| rule | Gemma 4 E2B (1 wrong) | Qwen3.5-4B (2 wrong) | Qwen3.5-2B (6 wrong) |
|---|---|---|---|
| words: support < 0.4, or another source 0.3 better | 7 flagged, 0 caught | 17, 2 caught | 21, 6 caught |
| judge says NO (every cited sentence judged) | 2, 0 | 11, 2 | 21, 5 |
| **support < 0.6, then judge says NO** | **1, 0** | **10, 2** | **15, 5** |
| sentences that would be judged under that rule | 6 of 176 | 54 of 179 | 59 of 228 |

**What it shows**
- **Both catch the Qwen faults.** Together they flag 7 of the 8 wrong Qwen answers. That includes the blind spot above ("The Bible states that a neighbor is every man [2]", "The meek are those who … as described in the Berean Standard Bible [1]"). The one missed is Isaiah 53, where the fault is setting the text against the commentaries, not saying something the sources lack.
- **Neither catches Gemma's Genesis 3 error.** The woman's words given to the serpent are all in the cited verse; only the speaker is wrong. Word checks and a small judge both pass it.
- **Using words first and the judge second is the best trade.** It is the most precise, and it judges a third of the sentences (Gemma's: 6 of 176, about one sentence per nine answers), not all of them.
- **The "false alarms" are mostly real, if minor.** Read by hand, Qwen 4B's flagged sentences in good answers are things the cited source doesn't quite say: comparisons with a source not cited, "the texts do not explicitly state …", a paraphrase stretched past its note. The hand verdicts had read only the first 450–500 characters of Qwen answers.
- **Answer-level counts flatter the judge a little.** In two answers it flagged a sentence other than the one found wrong by hand (Micah 6: it passed "love to oneself").
- Gemma judging its own answers may be lenient; the Qwen answers are the fairer test.

**In barley-ai:** `Sentence::weakly_supported()` (support below `WEAK_SUPPORT`, 0.6) picks the sentences to judge. On a phone, at an expected 10–15 s a sentence, judging only those is affordable with Gemma's answers (rarely more than one sentence an answer). The app would mark a sentence the judge rejects ("the sources may not say this"), not hide it.

## Scoring answers without reading them: a rubric (2026-12-19)

Each answerable question now has a short rubric. `make_rubric.py` writes it to `rubric.json`, and `score.py` applies it. The rubric has:
- **must say:** regexes for the points a faithful answer makes (the reason in Exodus 20 is the six days of creation).
- **must not say:** the faults the sources rule out:
  - the serpent given the woman's words;
  - "the Bible states … on Peter";
  - "love to oneself" in Micah 6.
- **faults any answer can make:**
  - a Bible translation said to define, explain or interpret something;
  - a translation named that wasn't given (NKJV, NASB);
  - disagreement invented where the sources agree;
  - "no source explains" where one does.

`score.py` reports two counts: answers that say what they must not ("wrong"), and answers that leave out what they must say ("incomplete"). The harness already scored declining and the "no-" questions.

Scored against the 409 answers that have hand verdicts:

| hand verdict | the rubric: wrong | incomplete | passed |
|---|---|---|---|
| wrong (32) | 26 | 2 | 4 |

- **It also found four faults the hand reading missed:**
  - Qwen 4B's "differ on whether it was an ordinary day";
  - Qwen 2B's "the Bible states that Christ will build his church upon Peter";
  - Qwen 2B's "loved his son more than his father";
  - Ministral's "sources disagree slightly".
  The Qwens had been read only in their first 450–500 characters.
- **It wrongly flags no good answer.** That held after the pattern faults it showed up were fixed: "the BSB and KJV differ on the phrasing", "did not bear his own sins", and "the verse defines faith" in a question asking for exactly that.
- **The four it misses are garbled or subtle:**
  - a sentence that makes no sense;
  - "the BSB doesn't mention seeking one's own", when it says "not self-seeking";
  - "another view suggests they were prophets";
  - Satan "stating that Job is blameless".
- **Incomplete answers are a separate count, not a verdict.** Gemma's Job 1 answer never says *why* Satan claims Job fears God (the hedge and the blessings); Qwen 2B's Exodus 20 answer never gives the six days. Neither was marked wrong by hand.
- **This is not an independent test.** The rubric was written after reading these answers. Some must-not entries are the very faults found by hand, and the general patterns come from them. It is a regression suite: a known fault can't come back unnoticed. New runs still need reading, and each new fault goes into `make_rubric.py`. The first fair test is the next run: the phone, or a new prompt.

## Gemma 4 E4B on v3, and the rubric's first fair test (2026-12-19)

Gemma 4 E4B, the provisional laptop model, ran the 53 questions with barley-ai (3,000 characters). `score.py` scored it before I read it; then every answer was read in full.

| model (3,000 characters) | good | wrong by hand | declined wrongly | uncited sentences | strict mode keeps | first word (laptop) | peak |
|---|---|---|---|---|---|---|---|
| Gemma 4 E4B | 50/53 | 2 | 0 | 4% | 96% | 27.1 s | 7.4 GB |
| Gemma 4 E2B (above) | 49/53 | 1 | 1 | 5% | 95% | 13.5 s | 4.3 GB |

- **Its two faults are both subtle:**
  - "James contrasts with Paul, who urged the need for works as evidence of faith". JFB says Paul urged it "as strongly as James".
  - "Satan suggested that Job feared God for nothing". That reverses Satan's question, and the answer never says why (the hedge).
- **It gets Genesis 3 right**, which E2B gets wrong in four of five runs. Its answers are more complete; Isaiah 53, Romans 3 and Jeremiah 31 are thorough.
- **E4B is no more faithful than E2B on these questions, at twice the time and 1.7 times the memory.** The laptop tier stays open: a larger model (8–14B, D36) is still unmeasured.

**The rubric, on answers it hadn't seen:**
- It marked none of E4B's answers wrong, and so missed both faults. They are new kinds.
- It marked 7 incomplete:
  - 4 rightly: John 3:16 without "perish" and "eternal life", Job 1, Mark 4 (it never says what each soil stands for), and Revelation 20 (only "literally").
  - 3 were patterns too strict ("the iniquity of all", "access to God", Proverbs 3 without "God"), now loosened.

So the rubric does what the section above says and no more. It keeps known faults from coming back, and it points at thin answers. It does not replace reading new answers. Both new faults, and the inverted-question pattern, are now in `make_rubric.py`.

## Models on a server: Groq's free tier (2026-12-20)

Barley can now use a model on a server the user chooses (D22, `barley_ai::server`). The spike asks one the same way: `--server ADDRESS --server-model NAME --key-file FILE`, with the same retrieval, prompt and checker (sources sent to a server also need `redistribute`; all six here have it). The user lent a Groq free-tier key with Zero Data Retention on, for this test only. Same 53 questions, 3,000 characters, then every answer read.

| model (3,000 characters) | wrong by hand | rubric: incomplete | uncited sentences | first word |
|---|---|---|---|---|
| Qwen3.8-27B (Groq) | 0 | 4 | 6% | 0.3 s |
| gpt-oss-120b (Groq) | 2 | 4 | 14% | 0.7 s |
| gpt-oss-20b (Groq) | not finished (below) | | | |
| Gemma 4 E4B (laptop, above) | 2 | 3 | 4% | 27.1 s |
| Gemma 4 E2B (laptop, above) | 1 | 1 | 5% | 13.5 s |

- **Qwen3.8-27B is the one to suggest.** None of its answers is wrong by hand. The rubric's one "wrong" is a pattern quirk ("differing" in Mark 4). Of its 4 "incomplete":
  - 2 are real: Mark 4 doesn't go through each soil, and John 3:16 leaves out love.
  - 2 are false alarms: Revelation 3 and Job 1.
  - Philippians 4 also leaves out "peace", a minor point.
- **gpt-oss-120b's two faults are subtle:**
  - James 2: "suggesting a tension" between Paul and James, when Wesley reconciles them.
  - Revelation 20: Barnes "implying a literal span", when Barnes only names the millennium.
  Both are now in `make_rubric.py`. Of its 4 "incomplete", 2 are pattern misses ("only (only begotten) Son", "works all things together"); Exodus 20 leaves out the six days, and Job 1 the hedge.
- **The gpt-oss models first scored badly for reasons in Barley, not in them.** Barley now handles both:
  - They cite in full-width brackets, 【1】, sometimes with a place in the source, 【1†L4-L7】. `plain_citations` writes these as [1] before the checker and the reader see them.
  - Their reasoning counts against `max_tokens`. With Barley's 400, they often thought through all of it and wrote nothing, or stopped mid-sentence (19 empty answers for 20b). Barley now adds `REASONING_ROOM` (1,600 tokens) on a server. The tokens counted as written leave reasoning out (`completion_tokens_details.reasoning_tokens`). An answer that is still empty is an error ("The model used all its room thinking…"), never an empty answer passed off as one.
  The poor answers were asked again after these changes (`…-120b-fixed.json`, logs in `…-redo.log`). gpt-oss-120b went from 31 to 52 of 53 good. Jeremiah 31 still cites as (1)(2), which Barley doesn't read and shouldn't guess at.
- **gpt-oss-20b reasons too long.** 19 of the 21 answers asked again were good. On the 22nd (Matthew 16) it used all 2,000 tokens thinking, and the run stopped there. The free tier's 100 requests a day left no room to finish. The spike now scores such an answer as empty and goes on. It isn't worth suggesting.
- **The free tier is enough for one person's study.** Its limits are 100 requests a day per model and 8,000 tokens a minute. One question is about 1,200 tokens read plus the answer. Asking quickly meets the per-minute limit; the spike waits it out, and the app says what the server answered.
- **Privacy:** it is someone else's computer. Groq keeps nothing by default and offers Zero Data Retention. Only resources whose licence allows redistribution are sent, and the Ask tab says where text goes.

## Word studies and the whole Bible (2026-12-20)

`barley-ai` can now add lexicon entries and dictionary articles to a passage's sources (`Ask.words`), and answer questions about the whole Bible (no passage). The spike asks with `--words`; a question with an empty passage is about the whole Bible. Gemma 4 E2B, 3,000 characters, the 53 questions, with and without word sources (`v3w-3000-plain-…` and `v3w-3000-words-…`):

| E2B, 53 questions | harness: good | rubric: wrong | rubric: incomplete |
|---|---|---|---|
| plain | 50 | 1 | 3 |
| with word sources | 45 | 0 | 13 |

- **Word sources made a small model's answers worse.** They take a third of the room the Bibles leave, which pushes commentary out, and the model then writes about the Greek instead of the passage:
  - Mark 4 got the entry for γῆ ("earth") and lost the commentary that goes through the soils.
  - 1 Samuel 16 declined to answer, misled by a dictionary article on Eliab.
  - Luke 15 lost Matthew Henry's point about the Pharisees.
  - Revelation 3 wrote the Greek as LaTeX.
  On the 10 questions that ask what a word means, 10 were good without them and 9 with them.
- **So word studies are the reader's choice, off by default** (the Ask tab's Word studies switch). They haven't been measured with a larger model on a server, where the room they take may matter less.
- **Whole-Bible questions** (`questions-topic.json`, 6 questions, `v3t-3000-…`): the first Bible's verses holding the question's words in any form, ranked by how many of the words they hold, then how often, then shortest (at most 2 from a book, 8 in all), and dictionary articles on the topic. E2B wrote 5 good answers of 6, none wrong, every sentence cited. But they are verse-by-verse paraphrases, not summaries, and only as good as the verses found:
  - "riches" brings Genesis 26:13 (Isaac became rich) and Genesis 49:20 (Asher's rich food): matching words is not finding a topic. That is semantic search's job (D36 step 6).
  - "What is grace?" was answered only from the dictionary article, citing none of the 8 verses.
  - "Riches and honor are with the one who is with the one who has…": a garbled first sentence (Proverbs 8:18), which the support check doesn't mark.
  Commentaries for whole-Bible questions are still to add.

## Follow-up questions (2026-12-20)

`barley-ai` can now answer a question about an answer (`follow_up`, `ask_with`). The earlier sources keep their numbers and the new question's sources are added after them; the model is given the earlier questions and only the sentences of their answers that passed the checks (at most 1,500 characters, the latest first), marked as "not a source". `questions-followup.json` has 12 two-step questions; the second (`id+`) leans on the first ("they", "he", "it", "How many times?"). Gemma 4 E2B, 3,000 characters (`v3f-3000-…`, then `v3f2-3000-…` after the fix below):

- **Every follow-up understood what it referred to.** 24 of 24 good by the harness, 1 uncited sentence of 74, no bad citations. A follow-up prompt averages 1,470 tokens (first questions 1,270), so the first word comes after 21 s instead of 17 s on this laptop.
- **Forgiveness was wrong, and the cause was retrieval.** "How many times should we forgive?" was answered "The Bible does not specify a set number of times we should forgive [10]". The whole-Bible search found Matthew 18:21 (Peter's question) but not 18:22 (Jesus's answer), which doesn't say "forgive". Now a verse found that ends in a question comes with the next verse ("Matthew 18:21-22"), and the answer is "Jesus answered that you should forgive seventy-seven times [10]".
- **Ruth 1:16 quoted the BSB under the KJV's number.** The quotation check caught it (strict mode keeps none of it).
- **Luke 24 gave the wrong cause:** "They were afraid when they found the stone rolled away" (they were afraid when the two men appeared). The checks don't catch it; the sentence's words are all in the passage.
- **Jonah 1** was somewhat incomplete (the storm and the lots left out).

## Android

- The arm64 and x86_64 Android binaries build with the SDK's CMake 3.31.5 (newly installed in `~/Android/Sdk/cmake`) and the NDK's clang. They link statically to libc++ and need only libc, libm and libdl.
- On the AOSP emulator (x86_64, 4 cores, 2.5 GB, no Google APIs) the full pipeline ran: barley-core opened the six library files, retrieved sources, and Qwen3.5-2B answered a question correctly with citations, at a peak of 1.46 GB. The model file's hash was checked on the device first.
- Emulator speed (10 tokens/s reading, 6/s writing) says nothing about a phone.

## Pixel 8a, first attempt (2026-12-24, stopped early)

Pixel 8a (Tensor G3: cores 0–3 A510, 4–7 A715, 8 X3), Android 17, on USB power, rebuilt binaries (CPU and Vulkan). The library was the six laptop files, checked on the laptop to give the same sources (1,139 prompt tokens and the same answer on `jn3-born-again`). Only Gemma 4 E2B's speed test ran, and no questions: the run was restarted twice, then stopped because the phone was needed. Raw output is in `results/phone-20261224-*-aborted-*` and `-stopped`.

| threads | screen | reading tokens/s | writing tokens/s | first word (1,081 tokens) | peak memory |
|---|---|---|---|---|---|
| 4 | on (probably) | 42.2 | **4.1** | 25.6 s | 3.85 GB |
| 6 | dozing? | 36.3 | 2.8 | 29.8 s | 3.90 GB |
| 8 | dozing? | 38.6 | 1.1 | 28.0 s | 4.15 GB |
| 3 | dozing | 29.7 | 1.1 | 36.4 s | 3.48 GB |
| 3 | on | 30.1 | 1.1 | 35.9 s | 4.05 GB |

What it already shows (one sample each, so still to confirm):
- **About 4 threads is best.** At 6 and 8, threads land on the A510 little cores, and writing (one token at a time, gated by the slowest thread) falls to 1–3 tokens/s. The app should use the big and middle cores only (4–5 threads, perhaps pinned to cores 4–8), not the core count.
- **Writing is the problem, not reading.** At 4 threads, first word in about 26 s at the 3,000-character budget, then about 4 tokens/s: a 75-token answer takes about 20 s more. That is about half the laptop's reading speed, as expected, but only a quarter of its writing speed.
- **The screen state matters.** With the screen off (Doze) the scheduler moved the threads onto little cores. The app is in the foreground while it asks, so later runs keep the screen on (`svc power stayon usb`, now done by `run-phone.sh`, which puts the setting back after).
- **Heat:** after about 10 minutes of the speed test the CPU cores were at 61–66 °C (little 74 °C at its peak), the battery at 36.5 °C, thermal status 0 (no throttling), but the charger was limiting its current (`dc_icl`). The phone was charging throughout, so battery current readings mean nothing for this run.
- **Memory:** a peak of 3.5–4.2 GB for Gemma 4 E2B, as on the laptop; on an 8 GB phone it ran without being killed.

## Expected on a phone, and the tiers

Published llama.cpp figures for Tensor-class phones put reading at roughly a third to a half of this laptop's speed. At the current budget, about 1,550 tokens:

- Qwen3.5-2B: roughly 30–45 s to the first word.
- Gemma 4 E2B: roughly 40–60 s.
- The 4B models: over a minute.

That is too slow for questions. Ways to bring it down:
- A phone budget of about 800 tokens (3,000 characters: the passage and the best section from each commentary).
- Showing the retrieved sources at once, so there is something to read while it writes.
- Keeping the system prompt's evaluated state cached between questions.

Provisional tiers, to be confirmed on the phone (revised 2026-12-19 after v2):
- **Phone: Gemma 4 E2B** with about 3,000 characters of sources (about 1,050 tokens). Its 4.3 GB peak on an 8 GB phone, and how hot it gets, are what the phone has to answer. Qwen3.5-4B is the alternative where fuller answers matter more than speed.
- **Phone, small devices: Qwen3.5-2B** only with strict mode on, if offered at all. It is the only model under 1.5 GB.
- **Laptop: Gemma 4 E4B** for now, the most faithful. D36's laptop tier (8–14B) wasn't measured.
- Dropped: SmolLM3 (doesn't cite) and Ministral 3 3B (no better than Qwen3.5-2B, at twice the memory and half the speed).

## Next

1. **On a phone:** begun 2026-12-24 (above); still to run: the questions, Qwen3.5-4B and 2B, and Vulkan. Resume with `THREADS="3 4 5" ASK_THREADS=4 run-phone.sh ~/.cache/ai-spike-phone-lib MODEL...` (the library copied there; any folder with the six files will do), the phone plugged in, about 50 minutes for three models on the CPU and 30–40 for Vulkan. It was ready as `run-phone.sh LIBRARY MODEL...`. It was dry-run on the AOSP emulator with one question: push, hash check on the device, bench, questions, temperature and battery samples every 10 s, pull, and the folder deleted after. For the GPU: `build.sh android-vulkan` (Khronos Vulkan-Headers and SPIRV-Headers, both permissive, unpacked in `data/sources/vulkan/`), then `BIN=target/vulkan/aarch64-linux-android/release/ai-spike GPU_LAYERS=99 run-phone.sh …`. Plan: `adb push` the arm64 binary, the library and two or three models to `/data/local/tmp` (no app install). Measure the following, then delete everything:
   - reading and writing speed at 4, 6 and 8 threads;
   - peak memory;
   - temperature and battery over ten questions;
   - the Vulkan build against the CPU.
2. ~~Prompt v2~~ and ~~the phone budget~~: done (above). Next for the prompt: no opening "the text does not state" when it then answers, and a stronger "say only what the source says".
3. ~~**Question set:** a "must say / must not say" for each~~: done (`rubric.json`, `score.py`). New runs: score them, read what it flags and a sample of what it passes, and add new faults to `make_rubric.py`.
4. ~~**Retrieval:** clip at whole sentences, prefer notes with the question's words~~: done in barley-ai.
5. ~~`barley-ai`~~: begun (the section above). ~~A support check~~: done (above). Next in it: lexicon and dictionary entries, token budgets, and scopes beyond one passage.
