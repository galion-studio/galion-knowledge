# Credits

This crate is MIT, the same licence as the Galion Knowledge repository. Copyright (c) 2026 Galion Labs. No model weights are used. There is no weights licence.

## Code

Direct crates, from their package metadata. “Permissive” means commercial use and modification are allowed.

| Crate | Licence | Class |
| --- | --- | --- |
| clap 4.6 | MIT OR Apache-2.0 | permissive |
| reqwest 0.12 | MIT OR Apache-2.0 | permissive |
| serde 1, serde_derive, serde_json | MIT OR Apache-2.0 | permissive |
| sha2 0.10 | MIT OR Apache-2.0 | permissive |
| url 2 | MIT OR Apache-2.0 | permissive |
| tokio 1 | MIT | permissive |
| hyper 1, hyper-util | MIT | permissive |
| hyper-rustls 0.27 | Apache-2.0 OR ISC OR MIT | permissive |
| rustls 0.23 | Apache-2.0 OR ISC OR MIT | permissive |
| rustls-pki-types | MIT OR Apache-2.0 | permissive |
| rustls-webpki | ISC | permissive (BSD-style) |
| tokio-rustls | MIT OR Apache-2.0 | permissive |
| ring 0.17 | Apache-2.0 AND ISC | permissive |
| zeroize | Apache-2.0 OR MIT | permissive |
| webpki-roots 1 | CDLA-Permissive-2.0 | permissive data licence for the CA root list, not a code copyleft |

ISC is the ISC licence, a permissive BSD-style licence. CDLA-Permissive-2.0 is the Community Data License Agreement used by the Mozilla CA bundle that rustls trusts. It is not MIT, Apache-2.0, BSD, or MPL. It allows use, including commercial use. It is pulled in only as the TLS trust roots.

The OpenStax archive URL shape is the one documented by [openstax-cli](https://github.com/johnnyrobot/openstax-cli) (MIT, Johnny Robot / LibreTexts). This crate does not copy that Go code. It is a new Rust client of the same public catalog.

## Sources

Passages are not committed. Each kept passage records the licence on the record that was fetched.

| Source | What we store | Licence we require |
| --- | --- | --- |
| OpenStax archive | One section’s text | The book’s own `license.url`. CC-BY-NC-SA is refused. The editions in the plan returned `http://creativecommons.org/licenses/by/4.0/` when this plan was written. |
| Europe PMC REST API | Abstract | The record’s `license` field: `cc by`, `cc by-sa`, or `cc0`. The field does not name a version, so `licence_url` stays empty. Published cap used here: under 10 requests/second. |
| World Bank API | Indicator JSON | CC-BY-4.0 for World Bank datasets, per the dataset terms. A series whose `sourceOrganization` names UN, FAO, WHO, OECD, IMF, ILO, IEA, or UNESCO is not stored. |
| NASA NTRS | Abstract | `belongsToUsGov`, or determination `PUBLIC_USE_PERMITTED` / `GOV_PUBLIC_USE_PERMITTED`, distribution `PUBLIC`. `MAY_INCLUDE_COPYRIGHT_MATERIAL` is refused. |
| NIST CODATA listing | One row of `allascii.txt` | Recorded as `US-PD`. The file header identifies the 2022 CODATA adjustment and `physics.nist.gov`. |
| Gutendex and Project Gutenberg | Excerpt after the start marker | Gutendex `copyright` must be false. No code from Gutendex is vendored. Date is left empty because that API does not give a publication date. |
| Art Institute of Chicago API | Catalog fields for `is_public_domain: true` | CC0, as the museum’s image-licensing page describes public-domain images and their caption data. The prose description field is not requested. |

World Bank dataset terms: [Terms of Use for Datasets](https://www.worldbank.org/ext/en/legal/terms-conditions/datasets) and [Data Access and Licensing](https://datacatalog.worldbank.org/public-licenses). The general website terms are narrower. The dataset terms say they prevail, and that the default for World Bank datasets is CC-BY-4.0 unless a series is labeled otherwise.

Art Institute image licensing: [Image Licensing](https://www.artic.edu/image-licensing). API overview: [Public API](https://www.artic.edu/open-access/public-api).

Europe PMC staff stated a limit of 10 requests per second per address ([API usage reply, Dec 2024](https://groups.google.com/a/ebi.ac.uk/g/epmc-webservices/c/cZLnV1JhCj8)). This crate waits 250 ms between calls to `www.ebi.ac.uk`. arXiv’s API terms ask for one request every three seconds; this plan does not call arXiv, and the client still waits 3 seconds if a host is `export.arxiv.org`.
