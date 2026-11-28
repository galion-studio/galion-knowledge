#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 Galion Labs
"""Write data/shards.json and data/queries/*.jsonl. No network and no passage text."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent
QUERIES = ROOT / "queries"
QUERIES.mkdir(exist_ok=True)


def write_jsonl(name, rows, expect):
    if len(rows) != expect:
        raise SystemExit(f"{name}: {len(rows)} rows, expected {expect}")
    titles = [row["title"] for row in rows]
    if len(titles) != len(set(titles)):
        raise SystemExit(f"{name}: duplicate title")
    path = QUERIES / name
    path.write_text(
        "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows),
        encoding="utf-8",
    )
    return f"queries/{name}"


def epmc(name, subjects, foci):
    phrases = [f"{subject}, {focus}" for subject in subjects for focus in foci]
    rows = [
        {
            "title": f"CC-BY paper: {phrase}",
            "query": f'{phrase} AND OPEN_ACCESS:y AND LICENSE:"cc by"',
        }
        for phrase in phrases
    ]
    return write_jsonl(name, rows, 100)


def ntrs(name, subjects):
    foci = ["measurement", "instrument", "validation", "error"]
    phrases = [f"{subject} {focus}" for subject in subjects for focus in foci]
    rows = [
        {
            "title": f"NASA STI record, public-use permitted: {phrase}",
            "query": phrase,
        }
        for phrase in phrases
    ]
    return write_jsonl(name, rows, 100)


def editions(name, pairs, expect):
    rows = [
        {
            "title": f"Public-domain edition: {title}, {author}",
            "query": f"{title} {author}",
        }
        for title, author in pairs
    ]
    return write_jsonl(name, rows, expect)


def os_shard(num, category, intent, book, book_title, start):
    return {
        "id": f"{num:03d}",
        "section": "world",
        "category": category,
        "claim_intent": intent,
        "provider": "openstax",
        "book": book,
        "book_title": book_title,
        "index_start": start,
        "count": 100,
    }


def file_shard(num, category, intent, provider, lines):
    return {
        "id": f"{num:03d}",
        "section": "world",
        "category": category,
        "claim_intent": intent,
        "provider": provider,
        "lines": lines,
    }


MED = [
    "type 2 diabetes",
    "essential hypertension",
    "bronchial asthma",
    "pulmonary tuberculosis",
    "plasmodium falciparum malaria",
    "hiv-1 infection",
    "breast carcinoma",
    "colorectal carcinoma",
    "seasonal influenza",
    "community-acquired pneumonia",
    "chronic heart failure",
    "ischemic stroke",
    "chronic kidney disease",
    "major depressive disorder",
    "alzheimer disease",
    "rheumatoid arthritis",
    "sars-cov-2 infection",
    "hepatitis b virus",
    "postmenopausal osteoporosis",
    "bacterial sepsis",
]
FIVE = [
    "randomized treatment outcome",
    "diagnostic accuracy",
    "population epidemiology",
    "molecular mechanism",
    "reported adverse effects",
]
BIO = [
    "mitochondrial dna replication",
    "eukaryotic transcription initiation",
    "ribosome assembly",
    "homologous recombination",
    "crispr spacer acquisition",
    "photosystem ii repair",
    "circadian clock genes",
    "wnt signalling",
    "notch signalling",
    "apoptosis caspase cascade",
    "autophagy in yeast",
    "bacterial quorum sensing",
    "nitrogen fixation in rhizobia",
    "c4 photosynthesis",
    "telomere maintenance",
    "chromatin remodeling",
    "rna splicing",
    "prion propagation",
    "horizontal gene transfer",
    "synthetic lethal interaction",
]
BIO_F = [
    "experimental evidence",
    "review of mechanism",
    "model organism",
    "structural study",
    "evolutionary comparison",
]
NAT = [
    "coral bleaching",
    "kelp forest decline",
    "peatland carbon",
    "mangrove sediment",
    "pollinator decline",
    "invasive plant spread",
    "wolf reintroduction",
    "soil microbial diversity",
    "freshwater eutrophication",
    "wildfire regime",
    "seagrass restoration",
    "arctic permafrost thaw",
    "tropical forest fragmentation",
    "ocean deoxygenation",
    "bird migration timing",
    "mycorrhizal networks",
    "wetland methane",
    "desertification monitoring",
    "fisheries stock assessment",
    "urban biodiversity",
]
NAT_F = [
    "field measurement",
    "remote sensing",
    "long-term experiment",
    "meta-analysis",
    "restoration trial",
]
METH = [
    "randomized trial reporting",
    "intention to treat analysis",
    "blinding in clinical trials",
    "sample size calculation",
    "confidence interval interpretation",
    "multiple comparison correction",
    "publication bias",
    "study preregistration",
    "experimental replication",
    "measurement error models",
    "missing data imputation",
    "propensity score methods",
    "systematic review protocol",
    "meta analysis heterogeneity",
    "diagnostic test bias",
    "inter rater reliability",
    "cross validation",
    "causal diagram adjustment",
    "bayesian prior sensitivity",
    "outlier handling",
]
METH_F = [
    "method description",
    "worked example",
    "simulation study",
    "stated limitation",
    "reporting guideline",
]
LANG = [
    "phoneme inventory",
    "morphological typology",
    "word order typology",
    "child phonological acquisition",
    "second language phonology",
    "lexical borrowing",
    "code switching",
    "speech perception",
    "reading acquisition",
    "sign language grammar",
    "tone language processing",
    "syntactic dependency length",
    "pronoun resolution",
    "garden path sentences",
    "discourse markers",
    "language contact",
    "historical sound change",
    "bilingual lexicon",
    "aphasia recovery",
    "infant directed speech",
]
LANG_F = [
    "corpus study",
    "experimental study",
    "cross linguistic comparison",
    "acquisition study",
    "review",
]
DEV = [
    "infant visual acuity",
    "object permanence task",
    "joint attention",
    "theory of mind task",
    "vocabulary growth",
    "childhood working memory",
    "executive function development",
    "attachment classification",
    "pubertal timing",
    "adolescent sleep",
    "walking milestone",
    "infant numerical cognition",
    "toddler emotion regulation",
    "school peer acceptance",
    "bilingual child development",
    "prenatal stress and birth weight",
    "early childhood growth",
    "screen media and language",
    "play and self regulation",
    "school readiness assessment",
]
DAY = [
    "hand hygiene and infection",
    "household water treatment",
    "cooking smoke exposure",
    "sleep duration and health",
    "dietary fiber intake",
    "sodium intake and blood pressure",
    "physical activity and mortality",
    "vaccine cold chain",
    "foodborne salmonella",
    "household lead exposure",
    "sunlight and vitamin d",
    "oral rehydration",
    "tobacco smoke exposure",
    "seat belt injury",
    "bicycle helmet injury",
    "occupational hearing protection",
    "hand tool ergonomics",
    "home radon",
    "food energy labelling",
    "community sanitation",
]
SCI = [
    "published experiment reproducibility",
    "open research data",
    "peer review reliability",
    "citation bias",
    "selective reporting",
    "protocol registration",
    "laboratory notebook practice",
    "measurement traceability",
    "interlaboratory comparison",
    "negative result publication",
    "software citation",
    "data repository persistence",
    "authorship contribution statements",
    "conflict of interest disclosure",
    "image duplication detection",
    "statistical power of studies",
    "effect size reporting",
    "preprint version changes",
    "retraction notices",
    "reagent identifiers",
]
REVIEW = ["empirical study", "method", "dataset", "limitation", "review"]

GEO = [
    "SRTM digital elevation",
    "landsat land cover",
    "coastline position",
    "geodetic reference frame",
    "gravity field model",
    "land surface temperature",
    "satellite river discharge",
    "glacier outline",
    "urban extent",
    "soil moisture retrieval",
    "snow cover extent",
    "lake area change",
    "volcanic insar",
    "earthquake surface rupture",
    "satellite bathymetry",
    "geographic gazetteer",
    "night lights settlements",
    "crop type map",
    "wetland extent",
    "dust source region",
    "mangrove extent",
    "ice sheet velocity",
    "permafrost active layer",
    "grace water storage",
    "topographic slope",
]
CLIM = [
    "global surface temperature",
    "sea surface temperature",
    "arctic sea ice extent",
    "greenland mass balance",
    "antarctic ice sheet mass",
    "sea level altimetry",
    "ocean heat content",
    "outgoing longwave radiation",
    "earth radiation budget",
    "aerosol optical depth",
    "stratospheric ozone",
    "tropospheric ozone",
    "carbon dioxide column",
    "methane column",
    "cloud radiative forcing",
    "precipitation extreme",
    "drought index",
    "tropical cyclone intensity",
    "el nino sea surface",
    "meridional overturning",
    "permafrost carbon",
    "glacier mass balance",
    "snow albedo",
    "urban heat island",
    "radiosonde temperature",
]
EARTH = [
    "plate boundary deformation",
    "earthquake early warning",
    "volcanic ash detection",
    "landslide susceptibility",
    "liquefaction map",
    "geomagnetic field model",
    "ionospheric electron content",
    "crustal seismic velocity",
    "mantle tomography",
    "magnetic secular variation",
    "hyperspectral mineral map",
    "soil erosion model",
    "flood inundation",
    "wildfire burned area",
    "groundwater recharge",
    "river sediment",
    "coastal erosion",
    "tsunami runup",
    "meteorite detection",
    "impact crater catalog",
    "paleomagnetic reversal",
    "hotspot track",
    "subduction locking",
    "aftershock forecast",
    "insar correction",
]
COSMO = [
    "cosmic microwave background",
    "hubble constant",
    "type ia supernova distance",
    "baryon acoustic oscillation",
    "weak gravitational lensing",
    "galaxy cluster mass",
    "dark matter halo",
    "reionization depth",
    "primordial gravitational waves",
    "large scale structure",
    "quasar luminosity function",
    "lyman alpha forest",
    "cosmic infrared background",
    "sunyaev zeldovich effect",
    "galaxy rotation curve",
    "stellar population synthesis",
    "neutron star mass",
    "black hole imaging",
    "gravitational wave localization",
    "fast radio burst host",
    "exoplanet transit",
    "asteroseismology",
    "solar neutrino flux",
    "cosmic ray spectrum",
    "gamma ray burst afterglow",
]
TECH = [
    "apollo guidance computer",
    "thermal protection system",
    "ion thruster lifetime",
    "hall thruster erosion",
    "reaction wheel",
    "star tracker",
    "deep space ranging",
    "cubesat radio",
    "radiation hardened processor",
    "spacecraft battery",
    "solar array degradation",
    "entry parachute",
    "heat shield ablation",
    "docking sensor",
    "robotic arm control",
    "sample return capsule",
    "mars rover wheel",
    "mars helicopter flight",
    "lunar dust",
    "resource utilization",
    "life support loop",
    "spacesuit joint",
    "cryogenic propellant",
    "additive rocket hardware",
    "optical downlink",
]

HISTORY = [
    ("The Histories", "Herodotus"),
    ("History of the Peloponnesian War", "Thucydides"),
    ("Anabasis", "Xenophon"),
    ("Hellenica", "Xenophon"),
    ("The Campaigns of Alexander", "Arrian"),
    ("The Histories", "Polybius"),
    ("The Gallic War", "Julius Caesar"),
    ("The Civil Wars", "Julius Caesar"),
    ("The History of Rome", "Livy"),
    ("The Annals", "Tacitus"),
    ("The Histories", "Tacitus"),
    ("Germania", "Tacitus"),
    ("The Twelve Caesars", "Suetonius"),
    ("Parallel Lives", "Plutarch"),
    ("The Jewish War", "Josephus"),
    ("Antiquities of the Jews", "Josephus"),
    ("The Geography", "Strabo"),
    ("The Natural History", "Pliny"),
    ("Description of Greece", "Pausanias"),
    ("The Secret History", "Procopius"),
    ("The Alexiad", "Anna Comnena"),
    ("Ecclesiastical History of the English People", "Bede"),
    ("The Anglo-Saxon Chronicle", "Anonymous"),
    ("Chronicles", "Jean Froissart"),
    ("The Travels of Marco Polo", "Marco Polo"),
    ("The Prince", "Niccolo Machiavelli"),
    ("Discourses on Livy", "Niccolo Machiavelli"),
    ("The History of Italy", "Francesco Guicciardini"),
    ("The Decline and Fall of the Roman Empire", "Edward Gibbon"),
    ("The Age of Louis XIV", "Voltaire"),
    ("History of Charles XII", "Voltaire"),
    ("The History of England", "David Hume"),
    ("The History of England", "Thomas Babington Macaulay"),
    ("The French Revolution", "Thomas Carlyle"),
    ("Democracy in America Volume 1", "Alexis de Tocqueville"),
    ("The Old Regime and the Revolution", "Alexis de Tocqueville"),
    ("The Civilization of the Renaissance in Italy", "Jacob Burckhardt"),
    ("The Rise of the Dutch Republic", "John Lothrop Motley"),
    ("History of the Conquest of Mexico", "William H. Prescott"),
    ("History of the Conquest of Peru", "William H. Prescott"),
    ("The Oregon Trail", "Francis Parkman"),
    ("The Conspiracy of Pontiac", "Francis Parkman"),
    ("Fifteen Decisive Battles", "Edward Creasy"),
    ("Personal Memoirs", "Ulysses S. Grant"),
    ("Memoirs of General William T. Sherman", "William T. Sherman"),
    ("Up from Slavery", "Booker T. Washington"),
    ("The Souls of Black Folk", "W. E. B. Du Bois"),
    ("Narrative of the Life of Frederick Douglass", "Frederick Douglass"),
    ("My Bondage and My Freedom", "Frederick Douglass"),
    ("Incidents in the Life of a Slave Girl", "Harriet Jacobs"),
    ("Twelve Years a Slave", "Solomon Northup"),
    ("The Interesting Narrative", "Olaudah Equiano"),
    ("A Century of Dishonor", "Helen Hunt Jackson"),
    ("Narrative of Sojourner Truth", "Sojourner Truth"),
    ("The Education of Henry Adams", "Henry Adams"),
    ("The Journals of Lewis and Clark", "Meriwether Lewis"),
    ("Two Years Before the Mast", "Richard Henry Dana"),
    ("The Voyage of the Beagle", "Charles Darwin"),
    ("The Malay Archipelago", "Alfred Russel Wallace"),
    ("Travels in the Interior of Africa", "Mungo Park"),
    ("A Journal of the Plague Year", "Daniel Defoe"),
    ("The Diary of Samuel Pepys", "Samuel Pepys"),
    ("Common Sense", "Thomas Paine"),
    ("The Rights of Man", "Thomas Paine"),
    ("Notes on the State of Virginia", "Thomas Jefferson"),
    ("Autobiography", "Benjamin Franklin"),
    ("Walden", "Henry David Thoreau"),
    ("Civil Disobedience", "Henry David Thoreau"),
    ("Rough Riders", "Theodore Roosevelt"),
    ("The Naval War of 1812", "Theodore Roosevelt"),
    ("The Outline of History", "H. G. Wells"),
    ("A Short History of the World", "H. G. Wells"),
    ("Ancient Society", "Lewis H. Morgan"),
    ("Primitive Culture", "Edward B. Tylor"),
    ("The Golden Bough", "James George Frazer"),
    ("The Conquest of Gaul", "Julius Caesar"),
    ("Commentaries on the Gallic War", "Julius Caesar"),
    ("The Peloponnesian War", "Thucydides"),
    ("Lives of the Noble Grecians and Romans", "Plutarch"),
    ("The Early History of Rome", "Livy"),
    ("The War with Hannibal", "Livy"),
    ("The Jugurthine War", "Sallust"),
    ("The Conspiracy of Catiline", "Sallust"),
    ("On the Crown", "Demosthenes"),
    ("The Olynthiacs", "Demosthenes"),
    ("The History of Herodotus Volume 1", "Herodotus"),
    ("The History of the Peloponnesian War Volume 1", "Thucydides"),
    ("The Landmark Herodotus is a later edition", "Herodotus"),
    ("Memoirs of the Author of a Vindication of the Rights of Woman", "William Godwin"),
    ("The History of the Reign of Ferdinand and Isabella", "William H. Prescott"),
    ("The History of Philip II", "William H. Prescott"),
    ("History of Friedrich II of Prussia", "Thomas Carlyle"),
    ("Past and Present", "Thomas Carlyle"),
    ("The Stones of Venice", "John Ruskin"),
    ("Seven Lamps of Architecture", "John Ruskin"),
    ("The American Commonwealth", "James Bryce"),
    ("The Winning of the West Volume 1", "Theodore Roosevelt"),
    ("Montcalm and Wolfe", "Francis Parkman"),
    ("The Beginnings of New England", "John Fiske"),
    ("The Critical Period of American History", "John Fiske"),
    ("The American Revolution", "John Fiske"),
    ("Old Virginia and Her Neighbours", "John Fiske"),
]
HISTORY = [pair for pair in HISTORY if "later edition" not in pair[0]][:100]

PHILOSOPHY = [
    ("Euthyphro", "Plato"),
    ("Apology", "Plato"),
    ("Crito", "Plato"),
    ("Phaedo", "Plato"),
    ("Cratylus", "Plato"),
    ("Theaetetus", "Plato"),
    ("Sophist", "Plato"),
    ("Statesman", "Plato"),
    ("Parmenides", "Plato"),
    ("Philebus", "Plato"),
    ("Symposium", "Plato"),
    ("Phaedrus", "Plato"),
    ("Gorgias", "Plato"),
    ("Meno", "Plato"),
    ("Protagoras", "Plato"),
    ("Euthydemus", "Plato"),
    ("The Republic", "Plato"),
    ("Timaeus", "Plato"),
    ("Critias", "Plato"),
    ("Laws", "Plato"),
    ("Charmides", "Plato"),
    ("Laches", "Plato"),
    ("Lysis", "Plato"),
    ("Ion", "Plato"),
    ("Menexenus", "Plato"),
    ("Alcibiades", "Plato"),
    ("Nicomachean Ethics", "Aristotle"),
    ("Politics", "Aristotle"),
    ("Poetics", "Aristotle"),
    ("Metaphysics", "Aristotle"),
    ("Categories", "Aristotle"),
    ("On Interpretation", "Aristotle"),
    ("Prior Analytics", "Aristotle"),
    ("Posterior Analytics", "Aristotle"),
    ("Physics", "Aristotle"),
    ("On the Soul", "Aristotle"),
    ("Rhetoric", "Aristotle"),
    ("The Enchiridion", "Epictetus"),
    ("Discourses", "Epictetus"),
    ("Meditations", "Marcus Aurelius"),
    ("Letters from a Stoic", "Seneca"),
    ("On the Shortness of Life", "Seneca"),
    ("On the Nature of Things", "Lucretius"),
    ("Lives and Opinions of Eminent Philosophers", "Diogenes Laertius"),
    ("Outlines of Pyrrhonism", "Sextus Empiricus"),
    ("The Handbook of Epictetus", "Epictetus"),
    ("Discourse on Method", "Rene Descartes"),
    ("Meditations on First Philosophy", "Rene Descartes"),
    ("Ethics", "Benedict de Spinoza"),
    ("Leviathan", "Thomas Hobbes"),
    ("An Essay Concerning Human Understanding", "John Locke"),
    ("A Treatise of Human Nature", "David Hume"),
    ("An Enquiry Concerning Human Understanding", "David Hume"),
    ("An Enquiry Concerning the Principles of Morals", "David Hume"),
    ("Dialogues Concerning Natural Religion", "David Hume"),
    ("The Monadology", "Gottfried Wilhelm Leibniz"),
    ("Theodicy", "Gottfried Wilhelm Leibniz"),
    ("Critique of Pure Reason", "Immanuel Kant"),
    ("Critique of Practical Reason", "Immanuel Kant"),
    ("Groundwork of the Metaphysics of Morals", "Immanuel Kant"),
    ("Prolegomena to Any Future Metaphysics", "Immanuel Kant"),
    ("On Liberty", "John Stuart Mill"),
    ("Utilitarianism", "John Stuart Mill"),
    ("A System of Logic", "John Stuart Mill"),
    ("Beyond Good and Evil", "Friedrich Nietzsche"),
    ("The Genealogy of Morals", "Friedrich Nietzsche"),
    ("Thus Spake Zarathustra", "Friedrich Nietzsche"),
    ("The World as Will and Idea", "Arthur Schopenhauer"),
    ("Essays", "Arthur Schopenhauer"),
    ("Pensees", "Blaise Pascal"),
    ("Essays", "Michel de Montaigne"),
    ("In Praise of Folly", "Erasmus"),
    ("The Consolation of Philosophy", "Boethius"),
    ("Summa Theologica", "Thomas Aquinas"),
    ("The Guide for the Perplexed", "Moses Maimonides"),
    ("Either Or is a later translation risk", "Soren Kierkegaard"),
    ("Fear and Trembling", "Soren Kierkegaard"),
    ("The Phenomenology of Mind", "G. W. F. Hegel"),
    ("Science of Logic", "G. W. F. Hegel"),
    ("The Problems of Philosophy", "Bertrand Russell"),
    ("A Free Man's Worship", "Bertrand Russell"),
    ("Pragmatism", "William James"),
    ("The Varieties of Religious Experience", "William James"),
    ("The Principles of Psychology Volume 1", "William James"),
    ("Democracy and Education", "John Dewey"),
    ("How We Think", "John Dewey"),
    ("Mutual Aid", "Peter Kropotkin"),
    ("God and the State", "Mikhail Bakunin"),
    ("What Is Property", "Pierre-Joseph Proudhon"),
    ("The Ego and His Own", "Max Stirner"),
    ("Civilization and Its Discontents", "Sigmund Freud"),
    ("The Interpretation of Dreams", "Sigmund Freud"),
    ("Three Contributions to the Theory of Sex", "Sigmund Freud"),
    ("Totem and Taboo", "Sigmund Freud"),
    ("The Protestant Ethic and the Spirit of Capitalism", "Max Weber"),
    ("Suicide", "Emile Durkheim"),
    ("The Elementary Forms of the Religious Life", "Emile Durkheim"),
    ("The Division of Labor in Society", "Emile Durkheim"),
    ("On Anger", "Seneca"),
    ("Tusculan Disputations", "Cicero"),
    ("On the Ends of Good and Evil", "Cicero"),
]
PHILOSOPHY = [pair for pair in PHILOSOPHY if "later translation" not in pair[0]]

RELIGION = [
    ("The King James Bible", "Anonymous"),
    ("The Book of Common Prayer", "Church of England"),
    ("Confessions", "Saint Augustine"),
    ("The City of God", "Saint Augustine"),
    ("The Imitation of Christ", "Thomas a Kempis"),
    ("The Dhammapada", "Anonymous"),
    ("The Bhagavad Gita", "Edwin Arnold"),
    ("The Tao Te Ching", "Lao Tzu"),
    ("The Analects", "Confucius"),
    ("The Koran", "George Sale"),
    ("The Rig Veda", "Ralph Griffith"),
    ("The Upanishads", "F. Max Muller"),
    ("The Zend Avesta", "James Darmesteter"),
    ("The Egyptian Book of the Dead", "E. A. Wallis Budge"),
    ("The Poetic Edda", "Anonymous"),
    ("The Prose Edda", "Snorri Sturluson"),
    ("The Epic of Gilgamesh", "Anonymous"),
    ("The Homeric Hymns", "Anonymous"),
    ("Theogony", "Hesiod"),
    ("Works and Days", "Hesiod"),
    ("Metamorphoses", "Ovid"),
    ("The Golden Ass", "Apuleius"),
    ("On the Nature of the Gods", "Cicero"),
    ("The Enneads", "Plotinus"),
    ("The Life of Moses", "Gregory of Nyssa"),
    ("The Rule of Saint Benedict", "Benedict of Nursia"),
    ("The Little Flowers of St Francis", "Anonymous"),
    ("The Interior Castle", "Teresa of Avila"),
    ("Dark Night of the Soul", "John of the Cross"),
    ("The Pilgrim's Progress", "John Bunyan"),
    ("Grace Abounding", "John Bunyan"),
    ("Paradise Lost", "John Milton"),
    ("Paradise Regained", "John Milton"),
    ("The Temple", "George Herbert"),
    ("Holy Living", "Jeremy Taylor"),
    ("A Serious Call to a Devout and Holy Life", "William Law"),
    ("The Journal of John Woolman", "John Woolman"),
    ("The Autobiography of a Yogi is later", "Paramahansa Yogananda"),
    ("The Hymns of the Atharva Veda", "Ralph Griffith"),
    ("The Satapatha Brahmana", "Julius Eggeling"),
    ("The Vinaya Texts", "T. W. Rhys Davids"),
    ("The Sacred Books of the East Volume 1", "F. Max Muller"),
    ("The Sacred Books of the East Volume 10", "F. Max Muller"),
    ("The Digha Nikaya", "Anonymous"),
    ("The Majjhima Nikaya", "Anonymous"),
    ("The Questions of King Milinda", "Anonymous"),
    ("The Lotus Sutra", "Anonymous"),
    ("The Diamond Sutra", "Anonymous"),
    ("The Platform Sutra", "Huineng"),
    ("The Gospel of Buddha", "Paul Carus"),
    ("The Life of Buddha", "Andre Ferdinand Herold"),
    ("The Light of Asia", "Edwin Arnold"),
    ("The Song Celestial", "Edwin Arnold"),
    ("The Laws of Manu", "Anonymous"),
    ("The Ramayana", "Valmiki"),
    ("The Mahabharata", "Anonymous"),
    ("The Shahnameh", "Ferdowsi"),
    ("The Masnavi", "Rumi"),
    ("The Conference of the Birds", "Attar"),
    ("The Gulistan", "Saadi"),
    ("The Rubaiyat", "Omar Khayyam"),
    ("The Kabbalah Unveiled", "S. L. MacGregor Mathers"),
    ("The Zohar selections", "Simeon ben Yohai"),
    ("The Sefer Yetzirah", "Anonymous"),
    ("Pirke Aboth", "Anonymous"),
    ("The Mishnah", "Anonymous"),
    ("The Talmud selections", "Anonymous"),
    ("The Apostolic Fathers", "Anonymous"),
    ("The Didache", "Anonymous"),
    ("The Shepherd of Hermas", "Anonymous"),
    ("Against Heresies", "Irenaeus"),
    ("The First Apology", "Justin Martyr"),
    ("The Octavius", "Minucius Felix"),
    ("On the Incarnation", "Athanasius"),
    ("The Confessions of Saint Augustine", "Saint Augustine"),
    ("On Christian Doctrine", "Saint Augustine"),
    ("The Morals", "Gregory the Great"),
    ("On the Trinity", "Saint Augustine"),
    ("The Divine Comedy", "Dante Alighieri"),
    ("The Imitation of Christ Volume 1", "Thomas a Kempis"),
    ("The Practice of the Presence of God", "Brother Lawrence"),
    ("The Journal", "George Fox"),
    ("No Cross No Crown", "William Penn"),
    ("Some Fruits of Solitude", "William Penn"),
    ("The Saints Everlasting Rest", "Richard Baxter"),
    ("The Reformed Pastor", "Richard Baxter"),
    ("Religious Affections", "Jonathan Edwards"),
    ("A Faithful Narrative", "Jonathan Edwards"),
    ("The Journal of John Wesley", "John Wesley"),
    ("A Plain Account of Christian Perfection", "John Wesley"),
    ("Hymns", "Charles Wesley"),
    ("Olney Hymns", "John Newton"),
    ("The Analogy of Religion", "Joseph Butler"),
    ("Natural Theology", "William Paley"),
    ("Ecce Homo", "John Seeley"),
    ("Literature and Dogma", "Matthew Arnold"),
    ("Culture and Anarchy", "Matthew Arnold"),
    ("Revelations of Divine Love", "Julian of Norwich"),
    ("The Cloud of Unknowing", "Anonymous"),
    ("The Scale of Perfection", "Walter Hilton"),
    ("The Life of Saint Teresa", "Teresa of Avila"),
]
RELIGION = [pair for pair in RELIGION if "is later" not in pair[0]]

LAW = [
    ("The Federalist Papers", "Alexander Hamilton"),
    ("Commentaries on the Laws of England", "William Blackstone"),
    ("On Crimes and Punishments", "Cesare Beccaria"),
    ("The Spirit of Laws", "Montesquieu"),
    ("Second Treatise of Government", "John Locke"),
    ("The Constitution of the United States", "United States"),
    ("Magna Carta", "Anonymous"),
    ("The Law of Nations", "Emer de Vattel"),
    ("Ancient Law", "Henry Sumner Maine"),
    ("The Subjection of Women", "John Stuart Mill"),
    ("Considerations on Representative Government", "John Stuart Mill"),
    ("Areopagitica", "John Milton"),
    ("The Social Contract", "Jean-Jacques Rousseau"),
    ("A Letter Concerning Toleration", "John Locke"),
    ("Commentaries on American Law", "James Kent"),
    ("The Rights of War and Peace", "Hugo Grotius"),
    ("The English Constitution", "Walter Bagehot"),
    ("The Province of Jurisprudence Determined", "John Austin"),
    ("Lectures on Jurisprudence", "John Austin"),
    ("The Constitutional History of England", "Henry Hallam"),
    ("Commentaries on the Constitution", "Joseph Story"),
    ("The Bill of Rights 1689", "Parliament of England"),
    ("The Declaration of Independence", "United States"),
    ("The Articles of Confederation", "United States"),
    ("Two Treatises of Government", "John Locke"),
    ("An Introduction to the Principles of Morals and Legislation", "Jeremy Bentham"),
    ("A Fragment on Government", "Jeremy Bentham"),
    ("The Laws", "Plato"),
    ("On Duties", "Cicero"),
    ("The Institutes", "Justinian"),
    ("The Code of Hammurabi", "Anonymous"),
    ("The Edicts of Asoka", "Asoka"),
    ("Utopia", "Thomas More"),
    ("The Commonwealth of Oceana", "James Harrington"),
    ("Political Justice", "William Godwin"),
    ("A Vindication of the Rights of Woman", "Mary Wollstonecraft"),
    ("Appeal", "Mary Wollstonecraft"),
]

ARTS = [
    "Greek kylix",
    "Roman portrait bust",
    "Egyptian coffin",
    "Assyrian relief",
    "Chinese scroll landscape",
    "Japanese woodblock wave",
    "Indian miniature painting",
    "Persian miniature",
    "medieval illuminated initial",
    "Gothic ivory diptych",
    "Renaissance bronze medal",
    "Albrecht Durer print",
    "Rembrandt etching",
    "Dutch still life",
    "French rococo drawing",
    "British watercolor landscape",
    "American portrait miniature",
    "Whistler etching",
    "Impressionist pastel",
    "pointillist study",
    "marble torso fragment",
    "terracotta figurine",
    "bronze horse",
    "jade disc",
    "porcelain vase",
    "lusterware bowl",
    "stained glass panel",
    "tapestry fragment",
    "silk robe",
    "wool carpet",
    "gold coin",
    "silver chalice",
    "iron helmet",
    "bronze mirror",
    "stone stele",
    "papyrus fragment",
    "palm leaf manuscript",
    "woodblock book",
    "lithographic poster",
    "charcoal study",
    "oil sketch landscape",
    "tempera panel",
    "fresco fragment",
    "mosaic floor",
    "enameled reliquary",
    "ivory comb",
    "wooden mask",
    "ceramic whistle",
    "basketry tray",
    "beaded bag",
    "quilt square",
    "sampler embroidery",
    "lace collar",
    "printed cotton",
    "glass bottle",
    "crystal ewer",
    "agate cameo",
    "shell necklace",
    "feather headdress",
    "totem model",
    "canoe model",
    "architectural capital",
    "column base",
    "door knocker",
    "key escutcheon",
    "sundial",
    "astrolabe",
    "globe gore",
    "map engraving",
    "city view print",
    "botanical engraving",
    "bird engraving",
    "anatomy plate",
    "music manuscript",
    "violin",
    "flute",
    "drum",
    "bell",
    "organ pipe",
    "theater mask",
    "puppet head",
    "dance costume",
    "stage design drawing",
    "photograph of a street",
    "daguerreotype portrait",
    "albumen print landscape",
    "cyanotype botanical",
    "platinum print",
    "cabinet card",
    "stereograph",
    "magic lantern slide",
    "film still",
    "poster for an exhibition",
    "bookplate",
    "ex libris",
    "printers ornament",
    "type specimen",
    "wood engraving",
    "steel engraving",
    "mezzotint portrait",
    "aquatint landscape",
]


def main():
    files = {
        "medicine": epmc("medicine.jsonl", MED, FIVE),
        "biology": epmc("biology-papers.jsonl", BIO, BIO_F),
        "nature": epmc("nature.jsonl", NAT, NAT_F),
        "method": epmc("method.jsonl", METH, METH_F),
        "language": epmc("language.jsonl", LANG, LANG_F),
        "development": epmc("development.jsonl", DEV, REVIEW),
        "everyday": epmc("everyday.jsonl", DAY, REVIEW),
        "science": epmc("science.jsonl", SCI, REVIEW),
        "geography": ntrs("geography.jsonl", GEO),
        "climate": ntrs("climate.jsonl", CLIM),
        "earth": ntrs("earth.jsonl", EARTH),
        "cosmology": ntrs("cosmology.jsonl", COSMO),
        "technology": ntrs("technology.jsonl", TECH),
        "history": editions("history.jsonl", HISTORY, 100),
        "philosophy": editions("philosophy.jsonl", PHILOSOPHY, 100),
        "religion": editions("religion.jsonl", RELIGION, 100),
        "law": editions("law.jsonl", LAW, 37),
    }
    arts = [
        {
            "title": f"Art Institute of Chicago public-domain artwork: {query}",
            "query": query,
        }
        for query in ARTS[:100]
    ]
    files["arts"] = write_jsonl("arts.jsonl", arts, 100)
    names = (ROOT / "nist-names.txt").read_text(encoding="utf-8").splitlines()
    names = [name.strip() for name in names if name.strip()][:100]
    nist_rows = [
        {"title": f"2022 CODATA listing: {name}", "query": name} for name in names
    ]
    files["measurement"] = write_jsonl("measurement.jsonl", nist_rows, 100)

    countries = [
        ("NG", "Nigeria"),
        ("KE", "Kenya"),
        ("ET", "Ethiopia"),
        ("GH", "Ghana"),
        ("BD", "Bangladesh"),
        ("PK", "Pakistan"),
        ("TZ", "Tanzania"),
        ("UG", "Uganda"),
        ("IN", "India"),
        ("NP", "Nepal"),
    ]
    indicators = [
        ("SI.POV.DDAY", "Poverty headcount ratio at 3.00 dollars a day"),
        ("SI.POV.GINI", "Gini index"),
        ("SI.POV.NAHC", "Poverty headcount ratio at national poverty lines"),
        ("SI.DST.FRST.20", "Income share held by lowest 20 percent"),
        ("SI.POV.LMIC", "Poverty headcount ratio at 4.20 dollars a day"),
        ("EG.ELC.ACCS.ZS", "Access to electricity, percent of population"),
        ("DT.DOD.DECT.CD", "External debt stocks, total"),
        ("IQ.CPA.PROP.XQ", "CPIA property rights and rule-based governance rating"),
        ("NY.GDP.PCAP.PP.KD", "GDP per capita, PPP"),
        ("HD.HCI.OVRL", "Human Capital Index"),
    ]
    shards = []

    def add(shard):
        shards.append(shard)

    add(os_shard(1, "biology", "fact", "biology", "Biology", 0))
    add(os_shard(2, "biology", "fact", "biology", "Biology", 100))
    add(os_shard(3, "biology", "fact", "biology", "Biology", 200))
    add(os_shard(4, "medicine", "fact", "anatomy-and-physiology", "Anatomy and Physiology", 0))
    add(os_shard(5, "medicine", "fact", "anatomy-and-physiology", "Anatomy and Physiology", 100))
    add(file_shard(6, "medicine", "fact", "europepmc", files["medicine"]))
    add(os_shard(7, "chemistry", "fact", "chemistry", "Chemistry", 0))
    add(os_shard(8, "chemistry", "fact", "chemistry", "Chemistry", 100))
    add(os_shard(9, "physics", "fact", "college-physics", "College Physics", 0))
    add(os_shard(10, "physics", "fact", "college-physics", "College Physics", 100))
    add(os_shard(11, "physics", "fact", "college-physics", "College Physics", 200))
    add(os_shard(12, "astronomy", "fact", "astronomy", "Astronomy", 0))
    add(os_shard(13, "astronomy", "fact", "astronomy", "Astronomy", 100))
    add(os_shard(14, "astronomy", "fact", "astronomy", "Astronomy", 200))
    add(file_shard(15, "cosmology", "fact", "ntrs", files["cosmology"]))
    add(os_shard(16, "mathematics", "fact", "introductory-statistics", "Introductory Statistics", 0))
    add(os_shard(17, "mathematics", "fact", "college-algebra", "College Algebra", 0))
    add(os_shard(18, "mathematics", "fact", "precalculus", "Precalculus", 0))
    add(file_shard(19, "geography", "fact", "ntrs", files["geography"]))
    add(file_shard(20, "measurement", "fact", "nist", files["measurement"]))
    add(os_shard(21, "psychology", "fact", "psychology", "Psychology", 0))
    add(file_shard(22, "method", "fact", "europepmc", files["method"]))
    add(os_shard(23, "society", "fact", "introduction-sociology-2e", "Introduction to Sociology 2e", 0))
    add(os_shard(24, "politics", "fact", "american-government-3e", "American Government 3e", 0))
    add(os_shard(25, "economics", "fact", "principles-economics-2e", "Principles of Economics 2e", 0))
    add(os_shard(26, "economics", "fact", "principles-economics-2e", "Principles of Economics 2e", 100))
    add(os_shard(27, "economics", "fact", "introduction-business", "Introduction to Business", 0))
    add(
        {
            "id": "028",
            "section": "world",
            "category": "economics",
            "claim_intent": "fact",
            "provider": "worldbank",
            "indicators": [{"code": code, "name": name} for code, name in indicators],
            "countries": [{"code": code, "name": name} for code, name in countries],
        }
    )
    add(file_shard(29, "development", "fact", "europepmc", files["development"]))
    add(file_shard(30, "climate", "fact", "ntrs", files["climate"]))
    add(file_shard(31, "earth", "fact", "ntrs", files["earth"]))
    add(file_shard(32, "nature", "fact", "europepmc", files["nature"]))
    add(file_shard(33, "technology", "fact", "ntrs", files["technology"]))
    add(file_shard(34, "history", "fact", "gutendex", files["history"]))
    add(file_shard(35, "philosophy", "interpretation", "gutendex", files["philosophy"]))
    add(
        {
            "id": "036",
            "section": "world",
            "category": "law",
            "claim_intent": "fact",
            "parts": [
                {
                    "provider": "openstax",
                    "book": "introduction-intellectual-property",
                    "book_title": "Introduction to Intellectual Property",
                    "index_start": 0,
                    "count": 63,
                },
                {"provider": "gutendex", "lines": files["law"]},
            ],
        }
    )
    add(file_shard(37, "arts", "fact", "aic", files["arts"]))
    add(file_shard(38, "religion", "interpretation", "gutendex", files["religion"]))
    add(file_shard(39, "language", "fact", "europepmc", files["language"]))
    add(file_shard(40, "everyday", "fact", "europepmc", files["everyday"]))
    add(file_shard(41, "science", "fact", "europepmc", files["science"]))
    add(file_shard(42, "biology", "fact", "europepmc", files["biology"]))
    if len(shards) != 42:
        raise SystemExit(f"shard count {len(shards)}")
    (ROOT / "shards.json").write_text(
        json.dumps({"schema": "galion-cardgen-assignment/1", "shards": shards}, indent=2)
        + "\n",
        encoding="utf-8",
    )
    print(f"wrote {len(shards)} shards")


if __name__ == "__main__":
    main()
