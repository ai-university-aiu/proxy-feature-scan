<h1 align="center">Proxy Feature Scan</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache-2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>Fails a data job when an ordinary column is too closely tied to a declared protected column.</strong></p>

---

## What it does

A *proxy feature* is an ordinary-looking column, such as a postal code, that is statistically tied to a protected trait, such as ethnic group. A model can learn the trait through it even after the trait's own column is deleted.

`proxy_feature_scan` reads a CSV table, a list of protected columns you declare, and a policy. It scores every other column against every protected column, writes a JSON report with a SHA-256 hash of the data, and exits non-zero when a column is over your maximum or cannot be measured.

**A high score is not proof of unfairness, and a passing scan does not show that your data or any model is fair.**

## Quick start

```
cargo build --release

target/release/proxy_feature_scan check --input conformance/cases/planted_proxy_fails/table.csv \
  --protected conformance/cases/planted_proxy_fails/protected.json \
  --policy conformance/cases/planted_proxy_fails/policy.json --output report.json
target/release/proxy_feature_scan rank --input table.csv --protected protected.json --top 20
target/release/proxy_feature_scan hash --input table.csv
target/release/proxy_feature_scan explain --report report.json --feature postcode
```

`protected.json`:

```json
{"schema_version": "1.0", "protected_columns": ["ethnic_group"]}
```

`policy.json` (only the first two members are required; you choose the maximum, there is no default):

```json
{
  "schema_version": "1.0",
  "maximum_association": 0.3,
  "measure": "cramers_v",
  "exceptions": [{"feature": "postal_code", "protected_column": "ethnic_group", "reason": "why a person accepted it"}],
  "excluded_columns": [{"column": "applicant_identifier", "reason": "row identifier"}],
  "column_types": {"income": "number"},
  "bin_edges": {"age": [30, 50]}
}
```

| Exit code | Meaning |
|---|---|
| 0 | success |
| 1 | a column is over the maximum or could not be measured |
| 2 | configuration or schema error, including a declared column that is not in the table |
| 3 | unreadable input or location |
| 4 | internal error |

## How a score is made

- `cramers_v` (default) is Cramér's V with the Bergsma bias correction. `normalized_mutual_information` is mutual information, less the amount expected by chance, over the smaller entropy. Both run from 0 to 1.
- Numbers are scored in 10 equal-size bins by rank; with more than 20 distinct values they are also scored as labels, and the higher score counts.
- Categories with fewer than 5 rows are pooled. A column with more than 20 percent of rows pooled is `not_measurable`.
- Repeating whole numbers (such as postal codes) that are too sparse to score as labels are `not_measurable` unless you declare them `number`.
- An empty cell is its own category in a feature; rows with an empty protected value are left out and counted.
- Counting only: no model, no random sampling. The same inputs give the same report bytes.

## Read this before using it

- The first line of the table **must** be a header. Without one, the first row is printed as column names.
- Cell values are never written to reports or messages. Column names and your own reasons are.
- Columns are tested one at a time: a proxy made of several columns together is **not** found.
- Label codes written with decimals, and mostly-distinct number columns, are judged on bins only.
- Version 0.1.0 reads CSV only (not Parquet).

## Nearest existing work

[faircode](https://pypi.org/project/faircode/) profiles demographic representation, records an input hash and offers optional chi-squared proxy hints; as of 2026-12-24 its page documents no proxy policy or proxy exit code (its source repository was not reachable, so this is unverified beyond the page). [FairLens](https://github.com/synthesized-io/fairlens) and [insurance-fairness](https://pypi.org/project/insurance-fairness/) list proxy candidates from Python. This tool adds only the gate around that idea.

## Cloud storage (optional)

`cargo build --release --features cloud_storage` adds `gs://`, `s3://` and `abfss://` locations through the open source `object_store` crate, using each platform's standard credential search. The default build is local only.

| Address | Tested against local emulator | Real cloud |
|---|---|---|
| `s3://` | moto: read and write | not tested |
| `abfss://` | Azurite blob endpoint, short address form: read and write | not tested |
| `gs://` | fake-gcs-server: read only; **write not tested** | not tested |

## Tests

`cargo test` runs 26 tests. `EMULATOR_TESTS=1 cargo test --all-features` runs 32, including 3 against storage emulators you start on 127.0.0.1 (moto 5001, fake-gcs-server 4443, Azurite 10000). All passed on one Linux machine; macOS and Windows are untested.

Schemas are in `schemas/`, byte-exact cases in `conformance/`, the design in `docs/`, and the paper in `paper/`.

## License

Apache-2.0. See [LICENSE](LICENSE).
