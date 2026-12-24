# Galion Knowledge v2.0.0 data audit

Read-only census of the card JSON on `master` at `f1a91ae63a0953ee294539604766dc879e1ff00c`. This file is the only change in this pull request. No card JSON was edited. No card was added or deleted. `LICENSE`, `README.md`, `v2/serve.py`, and `v2/tools/*` were left untouched.

Laptop gate not run yet — read-only audit doc written on cloud VM (no builds/tests/servers run here).

The laptop `truth-gate` run on `GALION-STUDIO` (24 Dec 2026 CET) reported:

`2201 cards, 0 hard, 14286 warnings, 60 notes`

Warning split from that laptop run: `near_duplicate` 12833, `strong_single_source` 1264, `missing_date` 64, `contested_single_source` 29, `strong_on_preprint` 27, `outlet_dominates` 20, `loaded_language` 19, `fact_house_only` 18, `voice_dominates` 6, `opinion_marked_strong` 5, `mentions_wikipedia` 1.

This audit opened the files under `v2/data/cards/` and `v2/shards/*/cards/` and counted the same pack: 2041 cards in `v2/data/cards/` plus 160 shard cards = **2201**. The lists below are taken from those JSON files. The near-duplicate pair count was recomputed from the card text with the same token, Jaccard, and threshold rules as `v2/tools/truth-gate/src/check.rs` and `v2/tools/truth-gate/truth-gate.toml`. That recomputation produced **12833** pairs, matching the laptop warning count. The gate binary itself was not executed on this VM.

Nothing in this document is a card edit. Maciej Grajczyk reads and approves before any card, gate, or threshold change.

## 1. The `mentions_wikipedia` card

One card in the pack names a listed Wikipedia-family phrase in title, summary, or body. No source URL on any of the 2201 cards uses `wikipedia`, `wikidata`, `wikimedia`, `wikiwand`, or `dbpedia`.

| Field | Value |
| --- | --- |
| File | `v2/data/cards/world/world.science.entropy.json` |
| Card ID | `world.science.entropy` |
| Title | Entropy as Clausius defined it in 1865 |
| Phrase matched | `wikidata` (`mention_phrases` in `truth-gate.toml`) |
| Offending text | `Wikidata's one-line gloss of entropy as a "measure of disorder" is not Clausius's definition and is not used as one.` |
| URL in that sentence | none. The sentence names Wikidata and does not cite a Wikidata URL. |
| Card sources | `https://doi.org/10.1002/andp.18652010702` and `https://web.lemoyne.edu/giunta/Clausius1865.pdf` |

The gate rule is in `check_words` in `check.rs`: any hit on `mention_phrases` is a warning, including when the sentence says the derivative was not used. `TRUTH_GATE.md` already recorded this same card on the 436-card pack of 18 November 2026. The sentence rejects Wikidata as a source. It still names Wikidata, which is the owner's no-Wikipedia rule as the gate implements it.

## 2. The 57 unsourced cards

A card is in this list when `sources` is empty. All 57 also have `status` `unsourced - needs review`, `evidence_strength` `none`, empty `said_by`, and empty `as_of_date`. No card has an unsourced status together with a non-empty `sources` array. 54 are in `world`. 3 are in `horbm`. None are shard cards.

Claim types: 47 `interpretation`, 8 `opinion`, 2 `contested`. The two contested cards are `world.unsourced-nordic-model` and `world.unsourced-buddha-birth-year`.

The truth gate does not emit a warning whose code is `unsourced`. Empty sources on a non-fact card with strength `none` is allowed. These 57 cards are a data census, separate from the 14286 warnings.

### astronomy (1)

- `v2/data/cards/world/world.unsourced-solar-moon-counts.json` — `world.unsourced-solar-moon-counts` — Specific moon counts in the v1 solar-system article are unsourced

### biology (2)

- `v2/data/cards/world/world.unsourced-evolution-appendix.json` — `world.unsourced-evolution-appendix` — The v1 'vestigial appendix' example is not sourced
- `v2/data/cards/world/world.unsourced-photosynthesis-all-life.json` — `world.unsourced-photosynthesis-all-life` — 'Photosynthesis powers almost all life' is unsourced here

### climate (1)

- `v2/data/cards/world/world.unsourced-climate-policy-list.json` — `world.unsourced-climate-policy-list` — The v1 mitigation list and the Paris temperature goals are not sourced here

### conversation (1)

- `v2/data/cards/horbm/horbm-access-do-not-guess-disability.json` — `horbm-access-do-not-guess-disability` — Do not infer a disability from voice, pace, or speech; answer the request

### cosmology (1)

- `v2/data/cards/world/world.unsourced-big-bang-age-number.json` — `world.unsourced-big-bang-age-number` — The v1 Big Bang timeline numerals are still unsourced

### earth (1)

- `v2/data/cards/world/world.unsourced-water-cycle-numbers.json` — `world.unsourced-water-cycle-numbers` — Several v1 water-cycle statistics are unsourced

### economics (2)

- `v2/data/cards/world/world.unsourced-capitalism-lifted-billions.json` — `world.unsourced-capitalism-lifted-billions` — 'Capitalism lifted billions from poverty' is an unsourced causal claim
- `v2/data/cards/world/world.unsourced-nordic-model.json` — `world.unsourced-nordic-model` — Calling the Nordic model socialism is unsourced here

### history (12)

- `v2/data/cards/world/world.history.ancient-greece.json` — `world.history.ancient-greece` — Ancient Greece
- `v2/data/cards/world/world.history.french-revolution.json` — `world.history.french-revolution` — The French Revolution
- `v2/data/cards/world/world.history.renaissance.json` — `world.history.renaissance` — The Renaissance
- `v2/data/cards/world/world.history.scientific-revolution.json` — `world.history.scientific-revolution` — The Scientific Revolution
- `v2/data/cards/world/world.history.world-war-two.json` — `world.history.world-war-two` — World War II
- `v2/data/cards/world/world.unsourced-french-revolution-terror.json` — `world.unsourced-french-revolution-terror` — The v1 Terror death toll and cause list are unsourced
- `v2/data/cards/world/world.unsourced-printing-impact.json` — `world.unsourced-printing-impact` — The v1 claims about literacy rates and the press causing the Reformation are unsourced
- `v2/data/cards/world/world.unsourced-rwanda-toll.json` — `world.unsourced-rwanda-toll` — A Rwandan death toll is not stored
- `v2/data/cards/world/world.unsourced-scientific-revolution-bracket.json` — `world.unsourced-scientific-revolution-bracket` — The bracket 1543–1687 is a textbook frame, not a document
- `v2/data/cards/world/world.unsourced-slave-trade-totals.json` — `world.unsourced-slave-trade-totals` — Voyage totals for the slave trades are not copied here
- `v2/data/cards/world/world.unsourced-wwii-causes.json` — `world.unsourced-wwii-causes` — The v1 list of causes of World War II is an unsourced interpretation
- `v2/data/cards/world/world.unsourced-wwii-death-toll.json` — `world.unsourced-wwii-death-toll` — The v1 worldwide death toll of 70 to 85 million is unsourced

### honesty (1)

- `v2/data/cards/horbm/horbm.honesty.not-settled.json` — `horbm.honesty.not-settled` — The words 'not settled' name a disagreement; that formula is unsourced

### law (2)

- `v2/data/cards/world/world.law.natural-rights.json` — `world.law.natural-rights` — Natural Rights
- `v2/data/cards/world/world.unsourced-udhr-legal-status.json` — `world.unsourced-udhr-legal-status` — Whether the UDHR is 'not a treaty' is unsourced here

### listening-repair (1)

- `v2/data/cards/horbm/horbm-access-repeat-and-slow-down.json` — `horbm-access-repeat-and-slow-down` — When asked to repeat or slow down, repeat the same content more slowly

### mathematics (2)

- `v2/data/cards/world/world.unsourced-ch-independence.json` — `world.unsourced-ch-independence` — The v1 Gödel-Cohen independence claim is not sourced here
- `v2/data/cards/world/world.unsourced-prisoners-dilemma.json` — `world.unsourced-prisoners-dilemma` — The v1 prisoner's-dilemma numbers are an unsourced illustration

### medicine (4)

- `v2/data/cards/world/world.medicine.human-brain.json` — `world.medicine.human-brain` — The Human Brain
- `v2/data/cards/world/world.medicine.immune-system.json` — `world.medicine.immune-system` — The Immune System
- `v2/data/cards/world/world.unsourced-brain-slogan.json` — `world.unsourced-brain-slogan` — 'The most complex organ' and the v1 brain-health list are unsourced
- `v2/data/cards/world/world.unsourced-immune-disorders.json` — `world.unsourced-immune-disorders` — The v1 autoimmune, HIV, and allergy examples are unsourced

### method (1)

- `v2/data/cards/world/world.unsourced-seven-steps.json` — `world.unsourced-seven-steps` — The v1 seven-step scientific method is an unsourced teaching outline

### philosophy (9)

- `v2/data/cards/world/world.philosophy.consciousness.json` — `world.philosophy.consciousness` — Consciousness
- `v2/data/cards/world/world.philosophy.critical-thinking.json` — `world.philosophy.critical-thinking` — Critical Thinking
- `v2/data/cards/world/world.philosophy.ethics-morality.json` — `world.philosophy.ethics-morality` — Ethics and Morality
- `v2/data/cards/world/world.philosophy.existentialism.json` — `world.philosophy.existentialism` — Existentialism
- `v2/data/cards/world/world.unsourced-bentham-rights.json` — `world.unsourced-bentham-rights` — Bentham's 'nonsense upon stilts' is not quoted from a verified edition
- `v2/data/cards/world/world.unsourced-cambridge-declaration.json` — `world.unsourced-cambridge-declaration` — The Cambridge Declaration on Consciousness is not sourced here
- `v2/data/cards/world/world.unsourced-critical-thinking-habits.json` — `world.unsourced-critical-thinking-habits` — The v1 critical-thinking skill list is unsourced
- `v2/data/cards/world/world.unsourced-stoic-cbt.json` — `world.unsourced-stoic-cbt` — The link from Stoicism to cognitive behavioral therapy is unsourced here
- `v2/data/cards/world/world.unsourced-trolley.json` — `world.unsourced-trolley` — The trolley problem is unsourced here

### physics (5)

- `v2/data/cards/world/world.unsourced-black-hole-formation-threshold.json` — `world.unsourced-black-hole-formation-threshold` — The v1 '>20 solar masses' formation rule is unsourced
- `v2/data/cards/world/world.unsourced-black-hole-singularity.json` — `world.unsourced-black-hole-singularity` — 'Infinite density' at the center is not an observation
- `v2/data/cards/world/world.unsourced-entropy-demon.json` — `world.unsourced-entropy-demon` — Maxwell's demon and the low-entropy Big Bang are not sourced here
- `v2/data/cards/world/world.unsourced-qm-precision-slogan.json` — `world.unsourced-qm-precision-slogan` — The v1 claim of '12 decimal places' is unsourced
- `v2/data/cards/world/world.unsourced-relativity-precision-slogan.json` — `world.unsourced-relativity-precision-slogan` — The v1 'extraordinary precision' slogan is not sourced here

### politics (1)

- `v2/data/cards/world/world.unsourced-democracy-percent.json` — `world.unsourced-democracy-percent` — The v1 '~45 percent of countries are democracies' figure is unsourced

### psychology (1)

- `v2/data/cards/world/world.unsourced-bias-remainder.json` — `world.unsourced-bias-remainder` — Several named biases in the v1 article are not this pack's sourced set

### religion (1)

- `v2/data/cards/world/world.unsourced-buddha-birth-year.json` — `world.unsourced-buddha-birth-year` — The v1 birth year for the Buddha is unsourced

### science (2)

- `v2/data/cards/world/world.science.scientific-method.json` — `world.science.scientific-method` — The Scientific Method
- `v2/data/cards/world/world.science.solar-system.json` — `world.science.solar-system` — The Solar System

### society (3)

- `v2/data/cards/world/world.society.capitalism.json` — `world.society.capitalism` — Capitalism
- `v2/data/cards/world/world.society.socialism.json` — `world.society.socialism` — Socialism
- `v2/data/cards/world/world.society.supply-demand.json` — `world.society.supply-demand` — Supply and Demand

### technology (3)

- `v2/data/cards/world/world.technology.artificial-intelligence.json` — `world.technology.artificial-intelligence` — Artificial Intelligence
- `v2/data/cards/world/world.technology.printing-press.json` — `world.technology.printing-press` — The Printing Press
- `v2/data/cards/world/world.unsourced-ai-taxonomy.json` — `world.unsourced-ai-taxonomy` — The v1 narrow/general/superintelligent split is unsourced

## 3. The 64 `missing_date` cards

`check_claim` in `check.rs` emits `missing_date` when `as_of_date` is empty **and** the card is a `fact` or is labeled `strong`. It does not inspect `sources[].date`. All 64 cards below are `fact` cards with `as_of_date` `""`. Strengths: 41 `weak`, 17 `strong`, 6 `moderate`.

A separate census of source dates, which the gate does **not** count as `missing_date`:

- 105 cards have at least one source whose `date` is the empty string. 55 of those are `first-aid` shard cards, 39 are `world-f1-*` cards, 9 are `physics-engineering` shard cards, 1 is `horbm-access-plain-language`, and 1 is the Magna Carta card already in the 64.
- 50 cards have at least one source whose `date` is `n.d.`.
- Many of those 105 cards still have a filled `as_of_date` (often the access day), so they are outside the 64.

On the 64 themselves, source dates fall in three groups: 45 cards whose source `date` is a descriptive period rather than an ISO date, 18 cards whose source `date` is `n.d.`, and 1 card whose source `date` is empty.

### biology (3) — source date `n.d.`

- `v2/data/cards/world/world.core.biology.cell-cycle.json` — `world.core.biology.cell-cycle` — OpenStax: the cell cycle produces two daughter cells
- `v2/data/cards/world/world.core.biology.meiosis.json` — `world.core.biology.meiosis` — OpenStax: meiosis makes haploid nuclei by two divisions after one replication
- `v2/data/cards/world/world.core.biology.mitosis.json` — `world.core.biology.mitosis` — OpenStax: mitosis is nuclear division in five named phases

### earth (11) — source date `n.d.`

- `v2/data/cards/world/world.core.earth.crust-thickness.json` — `world.core.earth.crust-thickness` — Oceanic crust is about 5 km thick; continental crust averages about 30 km
- `v2/data/cards/world/world.core.earth.lithosphere.json` — `world.core.earth.lithosphere` — USGS: the lithosphere is the rigid plate layer, and it is thought to move on the asthenosphere
- `v2/data/cards/world/world.core.earth.magnitude-and-intensity.json` — `world.core.earth.magnitude-and-intensity` — USGS: an earthquake has one magnitude and many intensities
- `v2/data/cards/world/world.core.earth.magnitude-energy.json` — `world.core.earth.magnitude-energy` — USGS: one magnitude unit is about ten times the amplitude and about 32 times the energy
- `v2/data/cards/world/world.core.earth.mantle-and-core.json` — `world.core.earth.mantle-and-core` — USGS: a 2,900 km mantle, a liquid outer core, and a solid inner core
- `v2/data/cards/world/world.core.earth.mercalli.json` — `world.core.earth.mercalli` — USGS: U.S. shaking intensity uses the Modified Mercalli scale
- `v2/data/cards/world/world.core.earth.moho.json` — `world.core.earth.moho` — The crust-mantle boundary is the Mohorovičić discontinuity
- `v2/data/cards/world/world.core.earth.moment-magnitude.json` — `world.core.earth.moment-magnitude` — USGS: moment magnitude comes from rigidity, area, and slip
- `v2/data/cards/world/world.core.earth.richter-scale.json` — `world.core.earth.richter-scale` — USGS: the Richter scale is now mainly for small local earthquakes
- `v2/data/cards/world/world.core.earth.three-shells.json` — `world.core.earth.three-shells` — USGS: crust, mantle, and core, and their share of Earth's volume
- `v2/data/cards/world/world.core.earth.twelve-plates.json` — `world.core.earth.twelve-plates` — USGS interior booklet: about twelve plates, moving a few centimeters a year

### history (6) — source date is a period phrase

- `v2/data/cards/world/world.history.arthashastra-duties.json` — `world.history.arthashastra-duties` — Fordham's Arthashastra selection includes a chapter on the duties of a king — source date `classical Sanskrit treatise, English selection`
- `v2/data/cards/world/world.history.hammurabi-law-196.json` — `world.history.hammurabi-law-196` — Hammurabi law 196, in King's English, puts out the eye of the man who puts out an eye — source date `Old Babylonian code; King English translation`
- `v2/data/cards/world/world.history.hammurabi-slave-eye.json` — `world.history.hammurabi-slave-eye` — Hammurabi law 199, in King's English, prices a slave's eye at half the slave's value — source date `Old Babylonian code; King English translation`
- `v2/data/cards/world/world.history.pact-of-umar-page.json` — `world.history.pact-of-umar-page` — Fordham publishes a text it titles the Pact of Umar on the status of non-Muslims — source date `7th century, as the page titles it`
- `v2/data/cards/world/world.history.salic-wergeld-count.json` — `world.history.salic-wergeld-count` — The Salic Law, in this English, sets 600 shillings for killing a count — source date `early medieval Frankish law`
- `v2/data/cards/world/world.history.saxons-wergild-note.json` — `world.history.saxons-wergild-note` — Avalon's Anglo-Saxon laws page lists wergild among the institutions in the extracts — source date `early English laws`

### history-primary-documents (1) — source date empty

- `v2/shards/history-primary-documents/cards/history-primary-documents.magna-carta-clause-29.json` — `history-primary-documents.magna-carta-clause-29` — A National Archives translation: no freeman imprisoned except by lawful judgement or the law of the land — source date `""`. The card body says the opened page does not print the year 1215 or the year 1297, and that those years were not supplied.

### medicine (2) — source date `n.d.`

- `v2/data/cards/world/world.core.body.alveoli.json` — `world.core.body.alveoli` — OpenStax: gas exchange is placed in alveolar sacs
- `v2/data/cards/world/world.core.body.heart-chambers.json` — `world.core.body.heart-chambers` — OpenStax: the human heart has four chambers

### nature (2) — source date `n.d.`

- `v2/data/cards/world/world.core.nature.fixed-nitrogen.json` — `world.core.nature.fixed-nitrogen` — USGS: plants and animals cannot use nitrogen gas; they need fixed nitrogen
- `v2/data/cards/world/world.core.nature.nutrient-excess.json` — `world.core.nature.nutrient-excess` — USGS: nitrogen and phosphorus are essential, and too much in water causes harm

### religion (39) — source date is a period or work name

- `v2/data/cards/world/world.religion.ashoka-exertion.json` — `world.religion.ashoka-exertion` — An Ashokan rock edict, in this English, says the king joined the order and exerted himself
- `v2/data/cards/world/world.religion.ghazali-death-page.json` — `world.religion.ghazali-death-page` — Fordham's Ghazali selection is about remembrance of death and the afterlife
- `v2/data/cards/world/world.religion.gita-edwin-arnold-duty.json` — `world.religion.gita-edwin-arnold-duty` — Edwin Arnold's Gita tells Arjuna that abandoning a known duty is sin
- `v2/data/cards/world/world.religion.hadith-bukhari-fasting.json` — `world.religion.hadith-bukhari-fasting` — Fordham's Bukhari fasting page is a hadith collection on the fast
- `v2/data/cards/world/world.religion.hadith-regular-deeds.json` — `world.religion.hadith-regular-deeds` — A Fordham hadith selection quotes Aisha: small regular deeds are the most loved
- `v2/data/cards/world/world.religion.hadith-tongue-and-hand.json` — `world.religion.hadith-tongue-and-hand` — A Fordham hadith selection defines a Muslim as one from whose tongue and hand others are safe
- `v2/data/cards/world/world.religion.laozi-deification-page.json` — `world.religion.laozi-deification-page` — A Fordham page records a text on the deification of Lao Zi
- `v2/data/cards/world/world.religion.maimonides-principles-page.json` — `world.religion.maimonides-principles-page` — Fordham's Maimonides page says thirteen principles are recited as 'I believe'
- `v2/data/cards/world/world.religion.manu-dharma-ages.json` — `world.religion.manu-dharma-ages` — The Laws of Manu, in this English, say dharma has four feet in the Krita age and loses them later
- `v2/data/cards/world/world.religion.manu-varna-words.json` — `world.religion.manu-varna-words` — The Laws of Manu, in this English, use the words Brahmana and Sudra
- `v2/data/cards/world/world.religion.quran-9-5.json` — `world.religion.quran-9-5` — Quran 9:5 in Sahih International tells the reader to kill the polytheists after the sacred months
- `v2/data/cards/world/world.religion.quran-enjoin-right.json` — `world.religion.quran-enjoin-right` — Quran 3:104 in Sahih International calls for a community that enjoins right and forbids wrong
- `v2/data/cards/world/world.religion.quran-fasting-prescribed.json` — `world.religion.quran-fasting-prescribed` — Quran 2:183 in Sahih International prescribes fasting
- `v2/data/cards/world/world.religion.quran-fatiha-bismillah.json` — `world.religion.quran-fatiha-bismillah` — Sahih International opens the Quran with the name of God and a request for the straight path
- `v2/data/cards/world/world.religion.quran-fatiha-fordham.json` — `world.religion.quran-fatiha-fordham` — A Fordham selection of surah 1 praises God as Lord of the worlds
- `v2/data/cards/world/world.religion.quran-ikhlas.json` — `world.religion.quran-ikhlas` — Sahih International of surah 112 says Allah is one
- `v2/data/cards/world/world.religion.quran-nations-and-tribes.json` — `world.religion.quran-nations-and-tribes` — Quran 49:13 in Sahih International says peoples and tribes exist so that they may know one another
- `v2/data/cards/world/world.religion.quran-no-compulsion.json` — `world.religion.quran-no-compulsion` — Quran 2:256 in Sahih International says there is no compulsion in religion
- `v2/data/cards/world/world.religion.quran-one-soul-as-mankind.json` — `world.religion.quran-one-soul-as-mankind` — Quran 5:32 in Sahih International compares killing one soul to killing mankind
- `v2/data/cards/world/world.religion.quran-righteousness-not-the-east.json` — `world.religion.quran-righteousness-not-the-east` — Quran 2:177 in Sahih International defines righteousness beyond facing east or west
- `v2/data/cards/world/world.religion.quran-stand-for-justice.json` — `world.religion.quran-stand-for-justice` — Quran 4:135 in Sahih International tells believers to stand firm in justice even against themselves
- `v2/data/cards/world/world.religion.quran-throne-verse.json` — `world.religion.quran-throne-verse` — The Throne Verse in Sahih International says God does not sleep
- `v2/data/cards/world/world.religion.rigveda-nasadiya.json` — `world.religion.rigveda-nasadiya` — A Rig Veda selection says that at first the non-existent was not, and the existent was not
- `v2/data/cards/world/world.religion.rsv-amos-justice.json` — `world.religion.rsv-amos-justice` — Amos 5 in the RSV rejects festival offerings without justice
- `v2/data/cards/world/world.religion.rsv-beatitudes.json` — `world.religion.rsv-beatitudes` — The RSV beatitudes call the poor in spirit blessed
- `v2/data/cards/world/world.religion.rsv-corinthians-raised.json` — `world.religion.rsv-corinthians-raised` — First Corinthians 15 in the RSV states that Christ was raised on the third day
- `v2/data/cards/world/world.religion.rsv-exodus-no-other-gods.json` — `world.religion.rsv-exodus-no-other-gods` — The RSV Ten Commandments begin by forbidding other gods
- `v2/data/cards/world/world.religion.rsv-galatians-neither-jew-nor-greek.json` — `world.religion.rsv-galatians-neither-jew-nor-greek` — Galatians 3 in the RSV says there is neither Jew nor Greek in Christ
- `v2/data/cards/world/world.religion.rsv-genesis-created.json` — `world.religion.rsv-genesis-created` — The RSV Genesis opening says God created the heavens and the earth
- `v2/data/cards/world/world.religion.rsv-good-samaritan.json` — `world.religion.rsv-good-samaritan` — Luke 10 in the RSV answers 'who is my neighbor' with a Samaritan
- `v2/data/cards/world/world.religion.rsv-great-commission.json` — `world.religion.rsv-great-commission` — Matthew 28 in the RSV sends the disciples to all nations
- `v2/data/cards/world/world.religion.rsv-isaiah-swords.json` — `world.religion.rsv-isaiah-swords` — Isaiah 2 in the RSV pictures swords beaten into plowshares
- `v2/data/cards/world/world.religion.rsv-james-works.json` — `world.religion.rsv-james-works` — James 2 in the RSV says faith apart from works is dead
- `v2/data/cards/world/world.religion.rsv-john-word.json` — `world.religion.rsv-john-word` — John 1 in the RSV identifies the Word with God and with the beginning
- `v2/data/cards/world/world.religion.rsv-micah-justice.json` — `world.religion.rsv-micah-justice` — Micah 6:8 in the RSV requires justice, kindness, and a humble walk
- `v2/data/cards/world/world.religion.rsv-resurrection-not-here.json` — `world.religion.rsv-resurrection-not-here` — Matthew 28 in the RSV says the tomb is empty and Jesus is not there
- `v2/data/cards/world/world.religion.rsv-shema.json` — `world.religion.rsv-shema` — The Shema in the RSV: one God, and the command to recite it
- `v2/data/cards/world/world.religion.rsv-unknown-god.json` — `world.religion.rsv-unknown-god` — Acts 17 in the RSV has Paul address an altar to an unknown god
- `v2/data/cards/world/world.religion.rumi-masnavi-page.json` — `world.religion.rumi-masnavi-page` — Fordham publishes English from Rumi's Masnavi

## 4. Why there are 12,833 `near_duplicate` warnings

`check_duplicates` compares every pair of cards. Tokens are ASCII alphanumeric runs, lowercased (`textutil.rs`). A pair warns when either:

1. **text rule:** Jaccard of title + summary + body ≥ `0.40`, and each card has at least 25 tokens, or
2. **title-and-body rule:** title Jaccard ≥ `0.45` and body Jaccard ≥ `0.22`, with at least 3 title tokens and 20 body tokens on each side.

Thresholds are from `truth-gate.toml`. The gate emits one warning per pair. It does not merge cards and it does not delete files. 12,800 of the 12,833 pairs fire the text rule. 33 fire only the title-and-body rule. 611 cards appear in at least one pair. 489 pairs have shared-word score ≥ 0.90.

The 12,833 count is pairwise. A family of *n* cards that all share a template can produce up to *n(n−1)/2* warnings even when each card states a different number.

### Catalog-row templates (the bulk)

These families reuse the same explanatory sentences and change the row name and the printed figure.

| Family | Cards in family | Near-duplicate pairs inside the family | Shared boilerplate seen in the JSON |
| --- | ---: | ---: | --- |
| `world.chemistry.element-*` | 118 | 6630 of 6903 possible pairs | `A relative atomic mass is scaled to carbon-12` is on all 118. 72 also carry `The parenthesis is the uncertainty NIST prints`. Example files: `v2/data/cards/world/world.chemistry.element-he.json`, `world.chemistry.element-ag.json`. Helium vs silver differs in the element name, Z, weight, and isotope rows. The NIST caveat paragraph is the same. |
| Other `world.chemistry.*` (WebBook identity rows, thermo rows, abundances) | 103 | 3184 | `The NIST Chemistry WebBook entry for` is on 78 cards. `This card reports the catalog entry. It does not convert either field into a molar mass` is on those same 78. Example: `world.chemistry.acetic-acid.json`, `world.chemistry.webbook-acetone.json`. The 43 ids named `world.chemistry.webbook-*` form 903 pairs, which is every pair among those 43. |
| `world.physics.codata-*` | 59 | 1306 | Short CODATA row template. Example: `world.physics.codata-muon-mass.json` — “The 2022 CODATA complete listing, from NIST, gives … The row is not marked exact. … This card records that 2022 CODATA row and does not rederive it.” |
| `world.physics.nndc-*-half-life` | 41 | 820 (every pair) | All 41 contain `The October 2023 Nuclear Wallet Cards row for`. 40 contain `This is an evaluated half-life from that compilation`. Median Jaccard inside this family is 0.90. Example: `world.physics.nndc-tc-99-half-life.json`. |
| `world.astronomy.*` | 57 | 275 | 20 satellite cards contain `The sheet does not say, on this row, which cells are a spacecraft measurement` and form 190 pairs (every pair). Example: `world.astronomy.satellite-io.json`. Planet fact sheets and sun-parameter cards add the rest. |
| `world.physics.*` other than `codata-` and `nndc-` | 41 | 211 | Includes the older half-life ids (`world.physics.14c-half-life` and siblings) and named constants that share CODATA wording with the `codata-` cards (52 further pairs cross those two id styles). |
| `world.energy.eia-*` | 19 | 45 | Nine cards share `In the EIA table of U.S. utility-scale electricity generation by source for 2023`. Highest pair in the whole pack: `world.energy.eia-us-2023-geothermal` vs `world.energy.eia-us-2023-petroleum`, Jaccard 0.97. Both rows print 16 billion kWh and 0.4%. The source names differ. |
| `history-primary-documents.*` | 52 | 71 | Bill of Rights amendments and UDHR articles share the Archives / UN transcription frame. Example: `history-primary-documents.bill-amendment-i.json`. |

Chemistry alone accounts for 9815 pairs (`element` 6630 + other chemistry 3184 + 1 cross pair). Physics id families account for most of the rest.

The older 436-card report of 18 November 2026 listed 7 near-duplicate pairs. The jump to 12,833 follows the later catalog tranches: 118 element cards, 78 WebBook-template cards, 59 `codata-` cards, 41 NNDC half-life cards, satellite sheets, and EIA generation rows.

### Same claim filed twice

These pairs are a different problem from catalog boilerplate. The wording overlaps because two files state the same finding.

HORBM, already in the 18 November report:

- `v2/data/cards/horbm/horbm-withdrawal.json` (`horbm-withdrawal`) and `v2/data/cards/horbm/horbm.safety.withdrawal.json` (`horbm.safety.withdrawal`), Jaccard 0.48
- `v2/data/cards/horbm/horbm-say-i-dont-know.json` and `v2/data/cards/horbm/horbm.honesty.i-dont-know.json`, Jaccard 0.41
- `v2/data/cards/horbm/horbm.age.do-not-guess.json` and `v2/data/cards/horbm/horbm.culture.do-not-infer.json`, title-and-body rule, Jaccard 0.26

Foundations pack vs later foundations rewrite:

- `world-f1-cause-push-or-pull` vs `world-f1-physics-push-or-pull` (title-and-body, Jaccard 0.25). Both cite OpenStax Physics 4.1 Force.
- `world-f1-cause-friction-slows` vs `world-f1-physics-friction-slows-sliding` (title-and-body, Jaccard 0.34)

Core pack, world history, and the primary-documents shard repeating one article:

- `world.core.power.un-article-51` vs `world.history.un-charter-article-51` (Jaccard 0.63)
- `history-primary-documents.un-charter-article-51` vs `world.history.un-charter-article-51` (0.58)
- `history-primary-documents.un-charter-article-51` vs `world.core.power.un-article-51` (0.58)
- Further Bill of Rights / amendment pairs between `history-primary-documents.bill-amendment-*` and `world.core.power.us-amendment-*`

Shard standing on its own, repeating a core constant. `v2/shards/physics-engineering/cards/physics-engineering.speed-of-light.json` says the shard repeats the figure so the add-on pack can stand alone. Cross pairs of that kind include:

- `physics-engineering.proton-mass` vs `world.physics.proton-mass` (0.42)
- `physics-engineering.fine-structure` vs `world.physics.fine-structure` (0.45)
- `physics-engineering.bohr-radius` vs `world.physics.bohr-radius` (0.45)
- `physics-engineering.standard-gravity` vs `world.physics.codata-standard-acceleration-of-gravity` (0.42)

Older world cards already listed on 18 November, still present:

- `world.eht-m87-2019` vs `world.eht-sgr-a-2022` (0.43)
- `world.history.eclipse-1919-light-deflection` vs `world.light-deflection-1919` (0.27, title-and-body)
- `world.metre-speed-of-light` vs `world.science.speed-of-light-exact` (0.27, title-and-body)
- `world.photoelectric-1905` vs `world.science.photoelectric-effect` (0.43)

CDC milestone boilerplate also produces a handful of `world-f1-*` pairs near the 0.40 line, for example `world-f1-cause-cdc-most-not-every` vs `world-f1-words-three-quarters` (0.43). Those cards are different claims that share the “most children / 75 percent” sentence.

## 5. Recommendations

Each pick has (a) the recommendation, (b) why it was chosen, and (c) the alternatives that lost. Nothing below is applied until Maciej reads and approves.

### 5.1 Wikidata mention on `world.science.entropy`

**(a) Recommendation.** Ship v2.0.0 with the warning visible. For v2.0.1, rewrite the one sentence on `world.science.entropy` so it no longer names Wikidata, and keep the Clausius sources unchanged. After that edit, re-run the laptop gate and confirm `mentions_wikipedia` is 0.

**(b) Why it was chosen.** The laptop run has 0 hard failures, so this warning does not block publication. The sentence already refuses to use Wikidata as a definition. The owner rule is still “no Wikipedia”, and the gate treats a Wikidata mention as that rule. A one-sentence rewrite is the smallest honest fix. The sources on the card are a DOI and a Le Moyne excerpt.

**(c) Alternatives that lost.**

- Delete the card. The Clausius 1865 claim is sourced and is not the defect.
- Leave the sentence forever. The warning will remain on every later gate run, and the card text will keep naming a banned family.
- Add a Wikidata URL “for completeness”. That would be a hard `banned_source` failure.
- Change `mention_phrases` so a rejection sentence is ignored. That weakens the owner rule and touches `v2/tools/*`, which this release audit does not own.

### 5.2 The 57 unsourced cards

**(a) Recommendation.** Ship v2.0.0 with these 57 cards still marked `unsourced - needs review`, `sources: []`, and `evidence_strength: none`. For v2.0.1, source a card only after a named page is opened, or leave it unsourced. Do not invent a URL, a speaker, or a date to clear the list. Keep the v1 remainder cards (`world.unsourced-*`) as the honest record of claims that were not re-sourced.

**(b) Why it was chosen.** The status, empty sources, and `none` strength already tell a reader that the card is not evidence. The gate allows that shape. Filling sources from memory would violate the truth rule. Several of these cards exist specifically to say that a v1 numeral or slogan is unsourced.

**(c) Alternatives that lost.**

- Hide or delete the 57 files before v2.0.0. The review policy says a missing source stays an empty list, and card files are not deleted to tidy a report.
- Relabel them `fact` and attach a remembered URL. A fact needs a real URL, and an invented URL is a hard failure of the truth rule even if the host happens to exist.
- Treat unsourced status as a hard gate failure for v2.0.0. That would block a pack whose laptop run is 0 hard, and it would punish cards that already admit they have no source.

### 5.3 The 64 `missing_date` cards

**(a) Recommendation.** Ship v2.0.0 with empty `as_of_date` where the opened page did not print a usable date. For v2.0.1, fill `as_of_date` only from a date the source actually prints. Where the source date is `n.d.`, a period phrase, or empty, leave `as_of_date` empty. Do not copy `accessed` into `as_of_date` unless the page date is that access day and the card says so.

**(b) Why it was chosen.** The gate text is “as_of_date is empty on a fact or a strong card.” Empty stays empty when the date is unknown. 45 of the 64 are primary-text cards whose source `date` is a period such as `Quran` or `Old Babylonian code; King English translation`. 18 are USGS or OpenStax cards dated `n.d.`. The Magna Carta card leaves both `as_of_date` and the source date empty because the translation page, as opened, did not print 1215 or 1297. Inventing those years would be a false date.

**(c) Alternatives that lost.**

- Set every empty `as_of_date` to the `accessed` day (`2026-11-18` or `2026-11-26`). That would clear the warning and would also claim a publication date the page did not print.
- Put the period phrase into `as_of_date`. The schema pattern is `^$|^-?[0-9]{1,6}(-[0-9]{2}){0,2}$`, so `Quran` or `n.d.` would fail schema.
- Treat the 105 empty source-date cards as the `missing_date` set. That is a different field. Those cards often already have `as_of_date`, and the laptop count of 64 matches empty `as_of_date` on fact/strong cards.

### 5.4 Empty source `date` strings (105 cards; not the 64)

**(a) Recommendation.** Ship v2.0.0 as-is. For v2.0.1, when a page prints no date, keep `date` empty or `n.d.` and keep the note that says no date was printed. Fill a source date only from a line on the opened page.

**(b) Why it was chosen.** First-aid, NASA Glenn, NHTSA, CPSC, and OpenStax pages in this pack often print no revision date. The cards already say that in `note`. The gate does not warn on an empty source date. An invented source date would look more complete and would be false.

**(c) Alternatives that lost.**

- Require ISO source dates as a hard gate check before v2.0.0. Many official pages do not print one, and the current schema allows an empty `date`.
- Copy `accessed` into every empty source `date`. Access day and publication day are different facts.

### 5.5 Near-duplicates from catalog templates

**(a) Recommendation.** Ship v2.0.0 with the 12,833 warnings visible. For v2.0.1, shorten the repeated caveat paragraphs on catalog-row cards so each card keeps the row, the source, and one short pointer to the notation card, and stop copying the same NIST / NNDC / WebBook / satellite / EIA frame onto every sibling. Keep one card per row. Do not merge helium with silver, or 99Tc with 233U, because the numbers differ.

**(b) Why it was chosen.** The pair count matches a quadratic blow-up of shared templates: 118 element cards, 78 WebBook-template cards, 41 NNDC cards that pair with every sibling, 20 satellite cards that pair with every sibling. The claims are different catalog rows. The warning is real under the current 0.40 Jaccard rule, and most of those pairs are template overlap rather than two cards saying the same thing.

**(c) Alternatives that lost.**

- Raise `near_duplicate_jaccard` so catalog families fall silent. That would also hide true double-filed claims, and it edits `v2/tools/*`.
- Collapse each catalog family into one mega-card. That breaks “one card is one claim” and would drop row-level sources and figures.
- Delete sibling cards until the warning count looks small. Card files stay. The gate already says the cards were not merged and neither file was deleted.

### 5.6 Near-duplicates that are the same claim in two files

**(a) Recommendation.** Ship v2.0.0 with both files kept. For v2.0.1, review the double-filed pairs listed in section 4: HORBM hyphen vs dotted ids, `world-f1-cause-*` vs `world-f1-physics-*`, UN Charter Article 51 in three places, Bill of Rights amendments in the shard and in `world.core.power`, and physics-engineering shard constants that repeat core cards. Where two files are the same claim, keep both files, point `related` / `aliases` at the surviving id, and stop copying the paragraph. A shard may still repeat a constant when the shard text already says the add-on pack must stand alone; that repeat should stay labeled as a repeat.

**(b) Why it was chosen.** These pairs are the ones a reader can mistake for two findings. The gate’s own message is that the cards were not merged. Aliases already exist in the schema for other ids of the same card. Deleting a file is outside this audit and outside the review policy.

**(c) Alternatives that lost.**

- Delete one file of each pair before v2.0.0. Publication does not require that, and deletion is forbidden without an owner decision.
- Ignore these pairs because the catalog families dominate the count. The 7 pairs already named in the November report are still in the pack, and the later packs added more double filings.
- Auto-merge on Jaccard ≥ 0.40. Most pairs above that line are different catalog rows.

### 5.7 What is safe to ship in v2.0.0, and what waits for v2.0.1

**(a) Recommendation.** v2.0.0 can ship on the laptop result already reported: 2201 cards, 0 hard failures. Keep the warnings in the report. Do not edit cards in the v2.0.0 tag to chase warning counts. v2.0.1, after approval, is the pass for the Wikidata sentence, any source or date that a newly opened page actually prints, shorter catalog boilerplate, and alias links on true double filings.

**(b) Why it was chosen.** Hard failures block publication. Warnings stay visible. The 0 hard / 14286 warning split is the gate working as documented. The large warning count is mostly `near_duplicate` from catalog templates and `strong_single_source` (1264), which this audit was not asked to relist card by card. Shipping with warnings is honest. Silent card edits on the cloud VM would not be.

**(c) Alternatives that lost.**

- Block v2.0.0 until warnings are near zero. Catalog rows will keep producing pairwise warnings unless the template or the threshold changes, and neither change belongs in an unapproved data edit.
- Rewrite cards on this VM so the laptop gate looks cleaner. This VM is for the audit document only. Card JSON stays read-only here.
- Replace `v2/docs/truth-gate-report.md` in this pull request. That report is the 18 November 436-card run. Updating it is a laptop gate output, and this pull request adds only this audit file.

## Method notes

- Card files read: every `*.json` in `v2/data/cards/world/`, `v2/data/cards/horbm/`, and `v2/shards/<id>/cards/`. `shard.json` and `manifest.json` are not cards.
- Wikipedia-family scan: title, summary, and body, using the gate’s word-boundary phrase rule; source URLs scanned separately.
- Unsourced scan: empty `sources`, cross-checked against status containing `unsourced`.
- `missing_date` scan: empty `as_of_date` on `claim_type` `fact` or `evidence_strength` `strong`, matching `check.rs`.
- Near-duplicate scan: same tokenizer, Jaccard, token minima, and thresholds as the gate. Pair count 12833 matched the laptop warning count.
- Existing `v2/docs/truth-gate-report.md` is the 18 November 2026 run on 436 cards. It is not the 24 December 2026 laptop run on 2201 cards.
